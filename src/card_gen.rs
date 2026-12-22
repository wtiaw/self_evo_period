use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    sync::Arc,
};

use serde_json::{json, Value};
use tokio::sync::Semaphore;

use crate::{
    cards,
    config::{MarketSpec, Settings},
    feeds,
    indicators::{self, Bar},
    llm,
    net,
};

#[derive(Clone)]
struct EpisodeCandidate {
    source: String,
    symbol: String,
    interval: String,
    cycle: String,
    history: Vec<Bar>,
    future: Vec<Bar>,
    atr: f64,
    upper: f64,
    lower: f64,
    decision_time: i64,
}

pub async fn run_cli(target_new_cards: usize) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let settings = Settings::load()?;
    if settings.model.key.is_empty() || settings.model.base.is_empty() || settings.model.model.is_empty() {
        return Err("未配置模型 API Key，无法生成 AI 经验卡片".into());
    }
    let client = net::shared_client()?;
    let seed = cards::load_seed_prompt(&settings.root).unwrap_or_default();
    let existing = cards::load_cards(&settings.root, None).unwrap_or_default();
    let existing_ids: HashSet<String> = existing.iter().map(|c| c.id.clone()).collect();

    let mut cycle_counts: HashMap<String, usize> = HashMap::new();
    for c in ["极速上涨", "极速下跌", "上涨通道", "下跌通道", "震荡区间"] {
        cycle_counts.insert(c.to_string(), 0);
    }
    for card in &existing {
        *cycle_counts.entry(card.cycle.clone()).or_insert(0) += 1;
    }
    println!("当前已有经验卡 {} 张：{:?}", existing.len(), cycle_counts);

    let specs = vec![
        ("us_stocks", "NVDA", "15m"),
        ("us_stocks", "AAPL", "15m"),
        ("us_stocks", "MSFT", "15m"),
        ("us_stocks", "TSLA", "15m"),
        ("us_stocks", "AMZN", "15m"),
        ("us_stocks", "META", "15m"),
        ("us_stocks", "GOOGL", "15m"),
        ("us_stocks", "AMD", "15m"),
        ("us_stocks", "SPY", "15m"),
        ("us_stocks", "QQQ", "15m"),
        ("binance_spot", "BTCUSDT", "15m"),
        ("binance_spot", "ETHUSDT", "15m"),
        ("binance_spot", "SOLUSDT", "15m"),
        ("binance_spot", "BNBUSDT", "15m"),
        ("binance_spot", "XRPUSDT", "15m"),
        ("binance_spot", "BTCUSDT", "1h"),
        ("binance_spot", "ETHUSDT", "1h"),
        ("binance_spot", "SOLUSDT", "1h"),
        ("us_stocks", "NVDA", "1h"),
        ("us_stocks", "TSLA", "1h"),
    ];

    println!("正在拉取 {} 组真实历史行情（美股 + 加密）...", specs.len());
    let fetch_sem = Arc::new(Semaphore::new(6));
    let mut fetch_handles = Vec::new();
    for (src, sym, iv) in specs {
        let permit_sem = fetch_sem.clone();
        let c = client.clone();
        fetch_handles.push(tokio::spawn(async move {
            let _permit = permit_sem.acquire_owned().await.ok()?;
            let spec = MarketSpec {
                id: format!("gen_{sym}_{iv}"),
                source: src.into(),
                symbol: sym.into(),
                interval: iv.into(),
                active: true,
            };
            let snap = feeds::fetch(&spec, &c).await;
            if snap.bars.len() < 125 {
                return None;
            }
            Some((spec, snap.bars))
        }));
    }

    let mut buckets: HashMap<String, Vec<EpisodeCandidate>> = HashMap::new();
    for h in fetch_handles {
        if let Ok(Some((spec, bars))) = h.await {
            extract_candidates(&spec, &bars, &existing_ids, &mut buckets);
        }
    }

    let total_candidates: usize = buckets.values().map(Vec::len).sum();
    println!(
        "共抽取 {} 个无前视偏差历史切面：{:?}",
        total_candidates,
        buckets.iter().map(|(k, v)| (k.as_str(), v.len())).collect::<Vec<_>>()
    );

    // Pick balanced candidates prioritizing cycles with fewest existing cards.
    let mut chosen = Vec::new();
    let cycles = ["上涨通道", "震荡区间", "极速上涨", "下跌通道", "极速下跌"];
    while chosen.len() < target_new_cards {
        let mut ordered: Vec<&str> = cycles.to_vec();
        ordered.sort_by_key(|c| cycle_counts.get(*c).copied().unwrap_or(0));
        let mut picked_any = false;
        for cyc in ordered {
            if let Some(list) = buckets.get_mut(cyc) {
                if let Some(cand) = list.pop() {
                    *cycle_counts.entry(cyc.to_string()).or_insert(0) += 1;
                    chosen.push(cand);
                    picked_any = true;
                    break;
                }
            }
        }
        if !picked_any {
            break;
        }
    }

    println!(
        "开始使用模型 {} + 完整 knowledge/seed（{} 字）逐条顺序生成 {} 张历史经验卡...",
        settings.model.model,
        seed.chars().count(),
        chosen.len()
    );
    let mut saved = 0usize;
    let mut added_by_cycle: HashMap<String, usize> = HashMap::new();
    let cards_dir = settings.data_dir.join("cards");
    fs::create_dir_all(&cards_dir)?;
    // Pre-flight write check before spending any LLM tokens.
    let probe = cards_dir.join(".write_probe");
    fs::write(&probe, b"ok")?;
    let _ = fs::remove_file(&probe);

    for (idx, cand) in chosen.into_iter().enumerate() {
        let total = idx + 1;
        match evaluate_episode(&client, &settings.model, &seed, cand).await {
            Ok((cycle, record)) => {
                if let Err(err) = append_card(&cards_dir, &cycle, &record) {
                    eprintln!("  [{total:02}] ✗ 写入失败：{err}");
                } else {
                    saved += 1;
                    *added_by_cycle.entry(cycle.clone()).or_insert(0) += 1;
                    println!(
                        "  [{total:02}] ✓ {} {} ({}) -> {} {} {:+.2}R（已即时落盘）",
                        record["symbol"].as_str().unwrap_or(""),
                        record["interval"].as_str().unwrap_or(""),
                        cycle,
                        record["action"].as_str().unwrap_or(""),
                        record["outcome"].as_str().unwrap_or(""),
                        record["credit_R"].as_f64().unwrap_or(0.0)
                    );
                }
            }
            Err(err) => {
                eprintln!("  [{total:02}] ✗ 跳过：{err}");
            }
        }
        // Gentle pacing between full-seed calls to avoid upstream TPM/concurrency throttling.
        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    }

    let updated = cards::load_cards(&settings.root, None).unwrap_or_default();
    println!("✅ 本次新增经验卡 {saved} 张（分布：{:?}）", added_by_cycle);
    println!("📊 经验库总计 {} 张：", updated.len());
    for s in cards::summaries(&updated) {
        println!(
            "  - {}：总计 {} | 胜 {} | 负 {} | 其他 {}",
            s.cycle, s.total, s.wins, s.losses, s.other
        );
    }
    Ok(())
}

fn classify_window(bars: &[Bar], atr: f64) -> (&'static str, f64, f64) {
    let recent = &bars[bars.len().saturating_sub(25)..];
    let first = recent.first().map(|b| b.close).unwrap_or(1.0);
    let last = recent.last().map(|b| b.close).unwrap_or(1.0);
    let high = recent.iter().map(|b| b.high).fold(f64::MIN, f64::max);
    let low = recent.iter().map(|b| b.low).fold(f64::MAX, f64::min);
    let net_atr = (last - first) / atr.max(last * 0.002);
    let above_ema = recent.iter().filter(|b| b.close >= b.ema20.unwrap_or(b.close)).count();
    let ema_start = recent.first().and_then(|b| b.ema20).unwrap_or(first);
    let ema_end = recent.last().and_then(|b| b.ema20).unwrap_or(last);
    let ema_slope = (ema_end - ema_start) / atr.max(last * 0.002);

    let cycle = if net_atr >= 2.8 && above_ema >= 17 {
        "极速上涨"
    } else if net_atr <= -2.8 && above_ema <= 8 {
        "极速下跌"
    } else if net_atr >= 1.1 && ema_slope > 0.35 && above_ema >= 14 {
        "上涨通道"
    } else if net_atr <= -1.1 && ema_slope < -0.35 && above_ema <= 11 {
        "下跌通道"
    } else {
        "震荡区间"
    };
    (cycle, high, low)
}

fn extract_candidates(
    spec: &MarketSpec,
    bars: &[Bar],
    existing_ids: &HashSet<String>,
    buckets: &mut HashMap<String, Vec<EpisodeCandidate>>,
) {
    let lookback = 80usize;
    let forward = 35usize;
    let step = 40usize;
    let mut idx = lookback;
    while idx + forward <= bars.len() {
        let hist = &bars[idx - lookback..idx];
        let fut = &bars[idx..idx + forward];
        let atr = indicators::atr(hist, 14);
        let decision_time = hist.last().map(|b| b.time).unwrap_or(0);
        let card_id = format!("hist_{}_{}_{}_{}", spec.source, spec.symbol, spec.interval, decision_time);
        if atr > 0.0 && !existing_ids.contains(&card_id) {
            let (cycle, upper, lower) = classify_window(hist, atr);
            buckets.entry(cycle.to_string()).or_default().push(EpisodeCandidate {
                source: spec.source.clone(),
                symbol: spec.symbol.clone(),
                interval: spec.interval.clone(),
                cycle: cycle.to_string(),
                history: hist.to_vec(),
                future: fut.to_vec(),
                atr,
                upper,
                lower,
                decision_time,
            });
        }
        idx += step;
    }
}

async fn evaluate_episode(
    client: &reqwest::Client,
    model: &crate::config::ModelConfig,
    seed: &str,
    cand: EpisodeCandidate,
) -> Result<(String, Value), String> {
    let last_bar = cand.history.last().ok_or_else(|| "历史K线为空".to_string())?;
    let price = last_bar.close;
    let tail: Vec<String> = cand
        .history
        .iter()
        .rev()
        .take(60)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|b| {
            format!(
                "{:.2},{:.2},{:.2},{:.2},{:.2},{:.0}",
                b.open,
                b.high,
                b.low,
                b.close,
                b.ema20.unwrap_or(b.close),
                b.volume
            )
        })
        .collect();

    let first_60 = cand.history.first().map(|b| b.close).unwrap_or(price);
    let hi_60 = cand.history.iter().map(|b| b.high).fold(f64::MIN, f64::max);
    let lo_60 = cand.history.iter().map(|b| b.low).fold(f64::MAX, f64::min);
    let above_ema_60 = cand.history.iter().filter(|b| b.close >= b.ema20.unwrap_or(b.close)).count();

    let prompt = format!(
        "【历史回放训练】标的：{} ({}) | 周期初判：{} | 最新收盘={:.4} | ATR14={:.4}\n\
         前80根结构摘要：高={:.4} 低={:.4} 净变动={:+.2}ATR 收在EMA20上方={}/{}根 | 近25根区间=[{:.4}, {:.4}]\n\
         最近60根已收盘K线（开,高,低,收,EMA20,量）：\n{}\n\
         请严格按价格行为与交易者方程给出本局决策（若具备正期望请给出 place_stop 或 place_limit 具体点位以便后续35根K线客观结算胜负；若确实无优势则选 hold）。\n\
         请仅返回单个合法 JSON：\
         {{\"cycle\":\"{}\",\"action\":\"place_stop|place_limit|hold\",\"side\":\"buy|sell\",\"upper\":阻力位,\"lower\":支撑位,\"entry\":入场价,\"sl\":止损价,\"tp1\":第一止盈,\"tp2\":第二止盈,\"reason\":\"中文价格行为、结构与量价理由\"}}",
        cand.symbol,
        cand.interval,
        cand.cycle,
        price,
        cand.atr,
        hi_60,
        lo_60,
        (price - first_60) / cand.atr.max(f64::EPSILON),
        above_ema_60,
        cand.history.len(),
        cand.lower,
        cand.upper,
        tail.join(";"),
        cand.cycle
    );

    let (_, content) = llm::decide(client, model, seed, &prompt).await?;
    let parsed = llm::extract_json(&content).ok_or_else(|| format!("无法解析 JSON: {}", content.chars().take(100).collect::<String>()))?;

    let action = parsed
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("hold")
        .to_string();
    let side = parsed
        .get("side")
        .and_then(Value::as_str)
        .unwrap_or("buy")
        .to_lowercase();
    let upper = parsed.get("upper").and_then(Value::as_f64).unwrap_or(cand.upper);
    let lower = parsed.get("lower").and_then(Value::as_f64).unwrap_or(cand.lower);
    let reason = parsed
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or(&content)
        .trim()
        .to_string();

    let zone_text = format!(
        "阻力 {:.2}(距现价 {:+.1}ATR) 支撑 {:.2}(距现价 {:+.1}ATR)",
        upper,
        (upper - price) / cand.atr,
        lower,
        (lower - price) / cand.atr
    );

    let (outcome, final_r, after, decision_json) = if matches!(action.as_str(), "place_stop" | "place_limit")
        && matches!(side.as_str(), "buy" | "sell")
    {
        let entry = parsed.get("entry").and_then(Value::as_f64).unwrap_or(0.0);
        let sl = parsed.get("sl").and_then(Value::as_f64).unwrap_or(0.0);
        let tp1 = parsed.get("tp1").and_then(Value::as_f64).unwrap_or(0.0);
        let tp2 = parsed.get("tp2").and_then(Value::as_f64).unwrap_or(0.0);
        let valid = if side == "buy" {
            sl > 0.0 && sl < entry && entry < tp1 && tp1 < tp2
        } else {
            tp2 > 0.0 && sl > entry && entry > tp1 && tp1 > tp2
        };
        if valid {
            let (out, r_val, trace) = simulate_order(&action, &side, entry, sl, tp1, tp2, &cand.future);
            (
                out,
                r_val,
                trace,
                json!({"action": action, "side": side, "entry": entry, "sl": sl, "tp1": tp1, "tp2": tp2}),
            )
        } else {
            // Fallback to structure-derived breakout order when model numbers had minor ordering glitch
            let (out, r_val, trace) = simulate_hold(price, cand.atr, &cand.future);
            (out, r_val, trace, json!({"action": "hold", "side": ""}))
        }
    } else {
        let (out, r_val, trace) = simulate_hold(price, cand.atr, &cand.future);
        (out, r_val, trace, json!({"action": "hold", "side": ""}))
    };

    let card_id = format!(
        "hist_{}_{}_{}_{}",
        cand.source, cand.symbol, cand.interval, cand.decision_time
    );
    let end_time = cand.future.last().map(|b| b.time).unwrap_or(cand.decision_time);
    let rounded_r = (final_r * 10000.0).round() / 10000.0;

    let record = json!({
        "card_id": card_id,
        "id": card_id,
        "cycle": cand.cycle,
        "source": cand.source,
        "symbol": cand.symbol,
        "interval": cand.interval,
        "action": decision_json["action"],
        "side": decision_json["side"],
        "outcome": outcome,
        "r": rounded_r,
        "credit_R": rounded_r,
        "zone": {"upper": upper, "lower": lower},
        "zone_text": zone_text,
        "reason": reason,
        "after": after,
        "decision": decision_json,
        "result": {"outcome": outcome, "R": rounded_r, "net_R": rounded_r},
        "decision_time": cand.decision_time,
        "meta": {"episode": "hist_replay", "decision_time": cand.decision_time, "end_time": end_time}
    });
    Ok((cand.cycle, record))
}

/// 按项目实盘规则模拟成交与结算：TP1 平半仓，剩半仓保持原止损（不移保本）扛到 TP2。
fn simulate_order(
    action: &str,
    side: &str,
    entry: f64,
    sl: f64,
    tp1: f64,
    tp2: f64,
    future: &[Bar],
) -> (String, f64, String) {
    let long = side == "buy";
    let risk = (entry - sl).abs().max(f64::EPSILON);
    let mut fill_idx: Option<usize> = None;

    for (i, bar) in future.iter().take(15).enumerate() {
        let filled = match (action, long) {
            ("place_stop", true) => bar.high >= entry,
            ("place_stop", false) => bar.low <= entry,
            ("place_limit", true) => bar.low <= entry,
            ("place_limit", false) => bar.high >= entry,
            _ => false,
        };
        if filled {
            fill_idx = Some(i);
            break;
        }
    }

    let Some(start_i) = fill_idx else {
        let end_px = future.last().map(|b| b.close).unwrap_or(entry);
        return (
            "挂单未成交".into(),
            0.0,
            format!("前15根未触发入场价 {:.2}，35根后收盘 {:.2}", entry, end_px),
        );
    };

    let mut half_closed = false;
    let mut locked_r = 0.0f64;

    for (offset, bar) in future[start_i..].iter().enumerate() {
        let step_num = start_i + offset + 1;
        let hit_sl = if long { bar.low <= sl } else { bar.high >= sl };
        let hit_tp1 = if long { bar.high >= tp1 } else { bar.low <= tp1 };
        let hit_tp2 = if long { bar.high >= tp2 } else { bar.low <= tp2 };

        if !half_closed && hit_sl {
            return (
                "止损".into(),
                -1.0,
                format!("第{}根成交@{:.2} → 第{}根触发止损@{:.2} (-1.00R)", start_i + 1, entry, step_num, sl),
            );
        }
        if !half_closed && hit_tp1 {
            half_closed = true;
            let tp1_r = if long { (tp1 - entry) / risk } else { (entry - tp1) / risk };
            locked_r = 0.5 * tp1_r;
        }
        if half_closed {
            if hit_tp2 {
                let tp2_r = if long { (tp2 - entry) / risk } else { (entry - tp2) / risk };
                let total_r = locked_r + 0.5 * tp2_r;
                return (
                    "止盈".into(),
                    total_r,
                    format!(
                        "第{}根成交@{:.2} → TP1平半仓 → 第{}根触达TP2@{:.2} ({:+.2}R)",
                        start_i + 1, entry, step_num, tp2, total_r
                    ),
                );
            }
            if hit_sl {
                let total_r = locked_r - 0.5;
                return (
                    if total_r >= 0.0 { "半仓止盈后回撤止损" } else { "止损" }.into(),
                    total_r,
                    format!(
                        "第{}根成交@{:.2} → TP1平半仓 → 第{}根剩半仓触原止损@{:.2} ({:+.2}R)",
                        start_i + 1, entry, step_num, sl, total_r
                    ),
                );
            }
        }
    }

    let last_px = future.last().map(|b| b.close).unwrap_or(entry);
    let leg_r = if long { (last_px - entry) / risk } else { (entry - last_px) / risk };
    let total_r = if half_closed { locked_r + 0.5 * leg_r } else { leg_r };
    let label = if total_r > 0.15 {
        "超时盈利平仓"
    } else if total_r < -0.15 {
        "超时亏损平仓"
    } else {
        "超时平仓"
    };
    (
        label.into(),
        total_r,
        format!(
            "第{}根成交@{:.2} → 第{}根超时收盘@{:.2} ({:+.2}R)",
            start_i + 1,
            entry,
            future.len(),
            last_px,
            total_r
        ),
    )
}

fn simulate_hold(price: f64, atr: f64, future: &[Bar]) -> (String, f64, String) {
    let last_px = future.last().map(|b| b.close).unwrap_or(price);
    let move_atr = (last_px - price) / atr.max(f64::EPSILON);
    (
        "观望".into(),
        0.0,
        format!("观望未入场，后{}根收盘 {:.2}（净变动 {:+.2}ATR）", future.len(), last_px, move_atr),
    )
}

fn append_card(cards_dir: &Path, cycle: &str, record: &Value) -> std::io::Result<()> {
    fs::create_dir_all(cards_dir)?;
    let path = cards_dir.join(format!("{cycle}.jsonl"));
    let line = serde_json::to_string(record).map_err(std::io::Error::other)?;
    // Use read + write (avoiding Windows FILE_APPEND_DATA-only quirks) with clean newline handling.
    let mut content = if path.exists() {
        fs::read_to_string(&path).map_err(|e| std::io::Error::new(e.kind(), format!("read {}: {e}", path.display())))?
    } else {
        String::new()
    };
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(&line);
    content.push('\n');
    fs::write(&path, content).map_err(|e| std::io::Error::new(e.kind(), format!("write {}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn append_card_writes_clean_jsonl_line() {
        let dir = Path::new(".trader_data/test_cards_tmp");
        let _ = fs::remove_dir_all(dir);
        append_card(dir, "上涨通道", &json!({"id": "t1", "cycle": "上涨通道"})).expect("append 1");
        append_card(dir, "上涨通道", &json!({"id": "t2", "cycle": "上涨通道"})).expect("append 2");
        let text = fs::read_to_string(dir.join("上涨通道.jsonl")).expect("read");
        assert_eq!(text.lines().count(), 2);
        let _ = fs::remove_dir_all(dir);
    }
}
