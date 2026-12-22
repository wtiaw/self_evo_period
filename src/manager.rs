use std::{collections::HashMap, sync::Arc};

use tokio::{
    sync::{mpsc, RwLock, Semaphore},
    task::JoinHandle,
};

use crate::{
    broker::{self, Trade},
    cards,
    config::{self, MarketSpec, PersistedMarkets, Settings},
    engine::{self, MarketSignal, MarketState, TickEvent},
    net,
    risk::{self, OrderEval, OrderRequest, PortfolioConfig},
};

#[derive(Clone)]
pub struct AppState {
    pub manager: Arc<RwLock<Manager>>,
}

pub struct Manager {
    pub settings: Settings,
    pub markets: HashMap<String, Arc<RwLock<MarketState>>>,
    pub tasks: HashMap<String, JoinHandle<()>>,
    pub active: String,
    pub risk: PortfolioConfig,
    pub cards: Vec<cards::Card>,
    pub seed: String,
    pub client: reqwest::Client,
    pub signal_tx: mpsc::UnboundedSender<MarketSignal>,
    pub ai_sem: Arc<Semaphore>,
}

impl AppState {
    pub async fn load() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let settings = Settings::load()?;
        let client = net::shared_client()?;
        let persisted: PersistedMarkets = config::load_json(&settings.data_dir.join("markets.json"))
            .unwrap_or_else(|_| config::default_markets());
        let risk = config::load_json(&settings.data_dir.join("portfolio_risk.json")).unwrap_or_default();
        let cards = cards::load_cards(&settings.root, None).unwrap_or_default();
        let seed = cards::load_seed_prompt(&settings.root).unwrap_or_default();
        let (signal_tx, signal_rx) = mpsc::unbounded_channel();
        let mut manager = Manager {
            settings,
            markets: HashMap::new(),
            tasks: HashMap::new(),
            active: persisted.active,
            risk,
            cards,
            seed,
            client,
            signal_tx,
            ai_sem: Arc::new(Semaphore::new(1)),
        };
        for spec in persisted.markets {
            manager.spawn_market(spec).await;
        }
        if !manager.markets.contains_key(&manager.active) {
            manager.active = manager.markets.keys().next().cloned().unwrap_or_default();
        }
        let shared = Arc::new(RwLock::new(manager));
        spawn_signal_coordinator(shared.clone(), signal_rx);
        Ok(Self { manager: shared })
    }

    pub async fn settings(&self) -> Settings {
        self.manager.read().await.settings.clone()
    }
}

fn spawn_signal_coordinator(
    manager: Arc<RwLock<Manager>>,
    mut rx: mpsc::UnboundedReceiver<MarketSignal>,
) {
    tokio::spawn(async move {
        while let Some(signal) = rx.recv().await {
            match signal {
                MarketSignal::BarClosed(id, _bar_time) => {
                    let mgr = manager.read().await;
                    let _ = mgr.analyze(&id).await;
                }
                MarketSignal::AutoOrder(id, req) => {
                    let mgr = manager.read().await;
                    let _ = mgr.order(&id, req).await;
                }
                MarketSignal::AutoCancel(id) => {
                    let mgr = manager.read().await;
                    let _ = mgr.cancel(&id).await;
                }
                MarketSignal::AutoClose(id) => {
                    let mgr = manager.read().await;
                    let _ = mgr.close(&id).await;
                }
                MarketSignal::Tick(id, event) => {
                    let mgr = manager.read().await;
                    mgr.handle_tick_event(&id, event).await;
                }
            }
        }
    });
}

impl Manager {
    async fn spawn_market(&mut self, spec: MarketSpec) {
        let id = spec.id.clone();
        let cp_path = self.settings.data_dir.join("checkpoints").join(format!("{id}.json"));
        let market = Arc::new(RwLock::new(MarketState::with_checkpoint(spec, cp_path)));
        let task_market = market.clone();
        let client = self.client.clone();
        let signal_tx = self.signal_tx.clone();
        let task = tokio::spawn(async move {
            engine::run_market(task_market, client, signal_tx).await;
        });
        self.markets.insert(id.clone(), market);
        self.tasks.insert(id, task);
    }

    async fn save_markets(&self) -> Result<(), String> {
        let mut specs = Vec::new();
        for market in self.markets.values() {
            specs.push(market.read().await.spec.clone());
        }
        specs.sort_by(|a, b| a.id.cmp(&b.id));
        config::save_json(
            &self.settings.data_dir.join("markets.json"),
            &PersistedMarkets {
                active: self.active.clone(),
                markets: specs,
            },
        )
        .map_err(|e| e.to_string())
    }

    pub async fn summaries(&self) -> serde_json::Value {
        let mut ids: Vec<_> = self.markets.keys().cloned().collect();
        ids.sort();
        let mut markets = Vec::new();
        for id in ids {
            if let Some(market) = self.markets.get(&id) {
                markets.push(market.read().await.summary(id == self.active));
            }
        }
        serde_json::json!({
            "ok": true,
            "active": self.active,
            "max_markets": 12,
            "markets": markets,
        })
    }

    pub async fn add_markets(&mut self, source: &str, symbols: Vec<String>, interval: &str) -> Result<usize, String> {
        if !config::valid_source(source) || !config::valid_interval(interval) {
            return Err("不支持的数据源或周期".into());
        }
        if self.markets.len() >= 12 {
            return Err("最多同时监控 12 个后台市场".into());
        }
        let mut added = 0;
        for raw in symbols {
            let Some(symbol) = config::normalize_symbol(source, &raw) else {
                return Err(format!("无效品种代码：{raw}"));
            };
            let mut duplicate = false;
            for market in self.markets.values() {
                let current = market.read().await;
                if current.spec.source == source && current.spec.symbol == symbol && current.spec.interval == interval {
                    self.active = current.spec.id.clone();
                    duplicate = true;
                    break;
                }
            }
            if duplicate {
                continue;
            }
            let id = next_id(&self.markets);
            self.spawn_market(MarketSpec {
                id: id.clone(),
                source: source.into(),
                symbol,
                interval: interval.into(),
                active: true,
            })
            .await;
            self.active = id;
            added += 1;
            if self.markets.len() >= 12 {
                break;
            }
        }
        self.save_markets().await?;
        Ok(added)
    }

    pub async fn select(&mut self, id: &str) -> Result<(), String> {
        if self.markets.contains_key(id) {
            self.active = id.into();
            self.save_markets().await
        } else {
            Err("未找到对应市场".into())
        }
    }

    pub async fn remove(&mut self, id: &str) -> Result<(), String> {
        if self.markets.len() <= 1 {
            return Err("至少保留一个后台市场".into());
        }
        if let Some(task) = self.tasks.remove(id) {
            task.abort();
        }
        if self.markets.remove(id).is_none() {
            return Err("未找到对应市场".into());
        }
        let _ = std::fs::remove_file(self.settings.data_dir.join("checkpoints").join(format!("{id}.json")));
        if self.active == id {
            let mut ids: Vec<_> = self.markets.keys().cloned().collect();
            ids.sort();
            self.active = ids.into_iter().next().unwrap_or_default();
        }
        self.save_markets().await
    }

    pub async fn toggle(&self, id: &str) -> Result<bool, String> {
        let market = self.markets.get(id).ok_or_else(|| "未找到对应市场".to_string())?;
        let mut current = market.write().await;
        current.paused = !current.paused;
        current.save_checkpoint();
        Ok(current.paused)
    }

    pub async fn analyze(&self, id: &str) -> Result<(), String> {
        let market = self.markets.get(id).ok_or_else(|| "未找到对应市场".to_string())?.clone();
        let (cycle, symbol, interval, bars, atr, price, atr_mult) = {
            let mut cur = market.write().await;
            if cur.busy {
                return Ok(());
            }
            cur.busy = true;
            cur.task = "AI 实时分析".into();
            (
                cur.episode.cycle.clone(),
                cur.spec.symbol.clone(),
                cur.spec.interval.clone(),
                cur.bars.clone(),
                cur.atr,
                cur.price,
                self.settings.rules.atr_mult,
            )
        };
        let latest_cards = cards::load_cards(&self.settings.root, None).unwrap_or_else(|_| self.cards.clone());
        let cards_text = cards::prompt_examples(&latest_cards, &cycle, self.settings.rules.cards_per_side.min(6));
        let prompt = crate::llm::build_prompt(&cycle, &symbol, &interval, &bars, atr, &cards_text);
        let client = self.client.clone();
        let model = self.settings.model.clone();
        let seed = self.seed.clone();
        let ai_sem = self.ai_sem.clone();
        let signal_tx = self.signal_tx.clone();
        let market_id = id.to_string();

        tokio::spawn(async move {
            let _permit = ai_sem.acquire_owned().await;
            let res = crate::llm::decide(&client, &model, &seed, &prompt).await;
            let mut auto_signal: Option<MarketSignal> = None;
            {
                let mut cur = market.write().await;
                cur.busy = false;
                cur.task.clear();
                match res {
                    Ok((reasoning, content)) => {
                        if let Some(parsed) = crate::llm::extract_json(&content) {
                            let new_cycle = parsed.get("cycle").and_then(|v| v.as_str()).unwrap_or(&cycle).to_string();
                            let upper = parsed.get("upper").and_then(|v| v.as_f64()).unwrap_or(price + atr.max(price * 0.005));
                            let lower = parsed.get("lower").and_then(|v| v.as_f64()).unwrap_or(price - atr.max(price * 0.005));
                            let reason = parsed.get("reason").and_then(|v| v.as_str()).unwrap_or(&content).to_string();
                            if upper > lower && lower > 0.0 {
                                cur.apply_plan(new_cycle, upper, lower, reason, atr_mult);
                            }
                            let action = parsed.get("action").and_then(|v| v.as_str()).unwrap_or("hold");
                            if matches!(action, "place_stop" | "place_limit") && cur.position.is_none() && cur.pending.is_none() {
                                let side = parsed.get("side").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                                let entry = parsed.get("entry").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let sl = parsed.get("sl").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let tp1 = parsed.get("tp1").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let tp2 = parsed.get("tp2").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let req = OrderRequest {
                                    kind: if action == "place_stop" { "stop".into() } else { "limit".into() },
                                    side,
                                    entry,
                                    sl,
                                    tp1,
                                    tp2,
                                };
                                if risk::validate_order(&req).is_ok() {
                                    auto_signal = Some(MarketSignal::AutoOrder(market_id.clone(), req));
                                }
                            } else if action == "cancel" && cur.pending.is_some() {
                                auto_signal = Some(MarketSignal::AutoCancel(market_id.clone()));
                            } else if action == "close" && cur.position.is_some() {
                                auto_signal = Some(MarketSignal::AutoClose(market_id.clone()));
                            }
                        }
                        let event = engine::StreamEvent {
                            id: cur.stream_log.len() as u64 + 1,
                            t: chrono::Utc::now().timestamp(),
                            phase: "decide".into(),
                            reasoning,
                            content,
                            done: true,
                        };
                        cur.stream_cur = Some(event.clone());
                        cur.stream_log.push(event.clone());
                        if cur.stream_log.len() > 20 {
                            cur.stream_log.remove(0);
                        }
                        cur.save_checkpoint();
                        let _ = cur.stream_tx.send(event);
                    }
                    Err(err) => {
                        let event = engine::StreamEvent {
                            id: cur.stream_log.len() as u64 + 1,
                            t: chrono::Utc::now().timestamp(),
                            phase: "decide".into(),
                            reasoning: String::new(),
                            content: format!("模型调用失败：{err}"),
                            done: true,
                        };
                        cur.stream_cur = Some(event.clone());
                        cur.stream_log.push(event.clone());
                        if cur.stream_log.len() > 20 {
                            cur.stream_log.remove(0);
                        }
                        cur.save_checkpoint();
                        let _ = cur.stream_tx.send(event);
                    }
                }
            }
            if let Some(sig) = auto_signal {
                let _ = signal_tx.send(sig);
            }
        });
        Ok(())
    }

    pub async fn detail(&self, id: &str) -> Result<serde_json::Value, String> {
        Ok(self.markets.get(id).ok_or_else(|| "未找到对应市场".to_string())?.read().await.detail())
    }

    pub async fn bars(&self, id: &str) -> Result<serde_json::Value, String> {
        Ok(self.markets.get(id).ok_or_else(|| "未找到对应市场".to_string())?.read().await.bars_json())
    }

    pub async fn order(&self, id: &str, request: OrderRequest) -> Result<OrderEval, (String, Option<OrderEval>)> {
        if let Err(msg) = risk::validate_order(&request) {
            return Err((msg, None));
        }
        let market = self.markets.get(id).ok_or_else(|| ("未找到对应市场".to_string(), None))?;
        let (source, symbol, atr, reverse) = {
            let current = market.read().await;
            let rev = current.position.as_ref().is_some_and(|p| p.side != request.side);
            (current.spec.source.clone(), current.spec.symbol.clone(), current.atr, rev)
        };
        let target_bucket = risk::bucket_for(&source);
        let mut bucket_market_count = 0usize;
        for m in self.markets.values() {
            let cur = m.read().await;
            if risk::bucket_for(&cur.spec.source) == target_bucket {
                bucket_market_count += 1;
            }
        }
        let ctx = risk::SizingContext {
            symbol,
            bucket_market_count,
            tp1: request.tp1,
            atr,
        };
        let positions = self.positions_excluding_pending(id).await;
        match risk::evaluate_order(&self.risk, &positions, &source, request.entry, request.sl, reverse, &ctx) {
            Ok(mut eval) => {
                let immediate_ev = {
                    let mut cur = market.write().await;
                    cur.open_pending(&request, &eval);
                    cur.try_fill_pending()
                };
                if let Some(ev) = immediate_ev {
                    self.handle_tick_event(id, ev).await;
                    if self.settings.binance.enabled && source != "us_stocks" {
                        eval.reason.push_str(" · 已触价并同步币安模拟盘");
                    }
                } else if self.settings.binance.enabled && source != "us_stocks" {
                    eval.reason.push_str(" · 已挂单等待触价（触价后自动同步币安模拟盘）");
                }
                Ok(eval)
            }
            Err(eval) => {
                let reason = eval.reason.clone();
                market.write().await.record_blocked_order(&request, &reason);
                Err((reason, Some(eval)))
            }
        }
    }

    async fn positions(&self) -> Vec<risk::RiskPosition> {
        let mut result = Vec::new();
        for market in self.markets.values() {
            result.extend(market.read().await.risk_positions());
        }
        result
    }

    async fn positions_excluding_pending(&self, market_id: &str) -> Vec<risk::RiskPosition> {
        let mut result = Vec::new();
        for (id, market) in &self.markets {
            for pos in market.read().await.risk_positions() {
                if id == market_id && pos.status.contains("挂单") {
                    continue;
                }
                result.push(pos);
            }
        }
        result
    }

    pub async fn cancel(&self, id: &str) -> Result<(), String> {
        let market = self.markets.get(id).ok_or_else(|| "未找到对应市场".to_string())?;
        let mut cur = market.write().await;
        cur.pending = None;
        cur.last_action = "cancel".into();
        cur.save_checkpoint();
        Ok(())
    }

    pub async fn handle_tick_event(&self, id: &str, event: TickEvent) {
        match event {
            TickEvent::Filled { source, symbol, side, notional_usd, price, reduce_only } => {
                if self.settings.binance.enabled && source != "us_stocks" {
                    let note = match broker::submit_binance_order(
                        &self.client,
                        &self.settings.binance,
                        &symbol,
                        &side,
                        notional_usd,
                        price,
                        reduce_only,
                    )
                    .await
                    {
                        Ok(res) => format!("已同步币安模拟盘开仓(orderId={})", res.get("orderId").and_then(|v| v.as_i64()).unwrap_or(0)),
                        Err(err) => format!("币安模拟盘开仓同步提示：{err}"),
                    };
                    self.append_step_note(id, &note).await;
                }
            }
            TickEvent::Tp1Partial { source, symbol, close_side, half_notional_usd, price } => {
                if self.settings.binance.enabled && source != "us_stocks" {
                    let note = match broker::submit_binance_order(
                        &self.client,
                        &self.settings.binance,
                        &symbol,
                        &close_side,
                        half_notional_usd,
                        price,
                        true,
                    )
                    .await
                    {
                        Ok(res) => format!("币安模拟盘 TP1 半仓平仓成功(orderId={})", res.get("orderId").and_then(|v| v.as_i64()).unwrap_or(0)),
                        Err(err) => format!("币安模拟盘半仓同步提示：{err}"),
                    };
                    self.append_step_note(id, &note).await;
                }
            }
            TickEvent::Closed {
                source,
                symbol,
                interval,
                close_side,
                remaining_notional_usd,
                price,
                outcome,
                final_r,
                pnl,
            } => {
                if source == "us_stocks" {
                    let path = self.settings.data_dir.join("us_paper_account.json");
                    let mut acct = broker::load_paper(&path);
                    let rounded_pnl = (pnl * 100.0).round() / 100.0;
                    acct.realized_pnl = ((acct.realized_pnl + rounded_pnl) * 100.0).round() / 100.0;
                    acct.trades.push(Trade {
                        time: chrono::Utc::now().timestamp_millis(),
                        symbol,
                        interval,
                        label: outcome,
                        result_r: Some((final_r * 1000.0).round() / 1000.0),
                        pnl: rounded_pnl,
                    });
                    let _ = broker::save_paper(&path, &acct);
                } else if self.settings.binance.enabled {
                    let note = match broker::submit_binance_order(
                        &self.client,
                        &self.settings.binance,
                        &symbol,
                        &close_side,
                        remaining_notional_usd,
                        price,
                        true,
                    )
                    .await
                    {
                        Ok(res) => format!("币安模拟盘自动平仓成功(orderId={})", res.get("orderId").and_then(|v| v.as_i64()).unwrap_or(0)),
                        Err(err) => format!("币安模拟盘平仓同步提示：{err}"),
                    };
                    self.append_step_note(id, &note).await;
                }
            }
        }
    }

    async fn append_step_note(&self, id: &str, note: &str) {
        if let Some(market) = self.markets.get(id) {
            let mut cur = market.write().await;
            if let Some(last) = cur.steps.last_mut() {
                if last.risk_note.is_empty() {
                    last.risk_note = note.to_string();
                } else {
                    last.risk_note.push_str(" · ");
                    last.risk_note.push_str(note);
                }
                cur.save_checkpoint();
            }
        }
    }

    pub async fn close(&self, id: &str) -> Result<(), String> {
        let market = self.markets.get(id).ok_or_else(|| "未找到对应市场".to_string())?;
        let (closed_record, binance_close) = {
            let mut cur = market.write().await;
            let Some(pos) = cur.position.take() else {
                return Err("当前市场无持仓".into());
            };
            let px = if cur.price > 0.0 { cur.price } else { pos.entry };
            let risk = (pos.entry - pos.sl).abs().max(f64::EPSILON);
            let long = pos.side == "buy";
            let leg_r = if long { (px - pos.entry) / risk } else { (pos.entry - px) / risk };
            let final_r = if pos.half_closed { pos.locked_r.unwrap_or(0.0) + 0.5 * leg_r } else { leg_r };
            let full_notional = pos.notional_usd.unwrap_or(pos.entry * pos.units);
            let rem_notional = if pos.half_closed { full_notional * 0.5 } else { full_notional };
            let pnl = (final_r * full_notional * (risk / pos.entry.max(f64::EPSILON)) * 100.0).round() / 100.0;
            let close_side = if pos.side == "buy" { "sell".to_string() } else { "buy".to_string() };
            cur.last_action = "close".into();
            cur.steps.push(engine::Step {
                time: chrono::Utc::now().timestamp(),
                kind: "decision".into(),
                action: "close".into(),
                side: pos.side,
                entry: pos.entry,
                sl: pos.sl,
                tp1: pos.tp1,
                tp2: pos.tp2,
                reason: format!("手动平仓 @ {:.2} ({:+.2}R / ${:+.2})", px, final_r, pnl),
                applied: true,
                risk_note: String::new(),
            });
            cur.save_checkpoint();
            if cur.spec.source == "us_stocks" {
                (
                    Some(Trade {
                        time: chrono::Utc::now().timestamp_millis(),
                        symbol: cur.spec.symbol.clone(),
                        interval: cur.spec.interval.clone(),
                        label: "手动平仓".into(),
                        result_r: Some((final_r * 1000.0).round() / 1000.0),
                        pnl,
                    }),
                    None,
                )
            } else {
                (None, Some((cur.spec.symbol.clone(), close_side, rem_notional, px)))
            }
        };
        if let Some(trade) = closed_record {
            let path = self.settings.data_dir.join("us_paper_account.json");
            let mut acct = broker::load_paper(&path);
            acct.realized_pnl = ((acct.realized_pnl + trade.pnl) * 100.0).round() / 100.0;
            acct.trades.push(trade);
            let _ = broker::save_paper(&path, &acct);
        }
        if let Some((sym, close_side, rem_notional, px)) = binance_close {
            if self.settings.binance.enabled {
                let note = match broker::submit_binance_order(
                    &self.client,
                    &self.settings.binance,
                    &sym,
                    &close_side,
                    rem_notional,
                    px,
                    true,
                )
                .await
                {
                    Ok(res) => format!("币安模拟盘平仓成功(orderId={})", res.get("orderId").and_then(|v| v.as_i64()).unwrap_or(0)),
                    Err(err) => format!("币安模拟盘平仓提示：{err}"),
                };
                self.append_step_note(id, &note).await;
            }
        }
        Ok(())
    }

    pub async fn risk_snapshot(&self) -> risk::RiskSnapshot {
        risk::snapshot(&self.risk, &self.positions().await)
    }

    pub async fn save_risk(&mut self, value: serde_json::Value) -> Result<(), String> {
        let mut next = self.risk.clone();
        if let Some(v) = value.get("total_capital_usd").and_then(|v| v.as_f64()) {
            next.total_capital_usd = v.clamp(100.0, 1e9);
        }
        if let Some(v) = value.get("us_stock_ratio").and_then(|v| v.as_f64()) {
            next.us_stock_ratio = v.clamp(0.0, 1.0);
            if value.get("crypto_ratio").is_none() {
                next.crypto_ratio = ((1.0 - next.us_stock_ratio) * 10000.0).round() / 10000.0;
            }
        }
        if let Some(v) = value.get("crypto_ratio").and_then(|v| v.as_f64()) {
            next.crypto_ratio = v.clamp(0.0, 1.0);
            if value.get("us_stock_ratio").is_none() {
                next.us_stock_ratio = ((1.0 - next.crypto_ratio) * 10000.0).round() / 10000.0;
            }
        }
        if next.us_stock_ratio + next.crypto_ratio > 1.0001 {
            return Err("美股与加密配比之和不能超过 100%".into());
        }
        for (key, target) in [
            ("max_total_leverage", &mut next.max_total_leverage),
            ("max_crypto_leverage", &mut next.max_crypto_leverage),
            ("max_single_risk_pct", &mut next.max_single_risk_pct),
            ("max_total_risk_pct", &mut next.max_total_risk_pct),
            ("max_single_position_pct", &mut next.max_single_position_pct),
            ("min_order_notional_usd", &mut next.min_order_notional_usd),
        ] {
            if let Some(v) = value.get(key).and_then(|v| v.as_f64()) {
                *target = v.max(0.01);
            }
        }
        if let Some(v) = value.get("enabled").and_then(|v| v.as_bool()) {
            next.enabled = v;
        }
        self.risk = next;
        config::save_json(&self.settings.data_dir.join("portfolio_risk.json"), &self.risk)
            .map_err(|e| e.to_string())
    }

    pub async fn pnl(&self, account: &str) -> serde_json::Value {
        if account == "binance" {
            match broker::binance_pnl(&self.client, &self.settings.binance).await {
                Ok(value) => return value,
                Err(error) => {
                    return serde_json::json!({
                        "ok": false,
                        "account": "binance",
                        "title": "BINANCE TESTNET · 模拟盘累计收益",
                        "mode": if self.settings.binance.mode.is_empty() { "testnet" } else { &self.settings.binance.mode },
                        "currency": "USDT",
                        "currency_symbol": "USDT",
                        "equity": 0.0, "initial_capital": 0.0, "available": 0.0,
                        "realized_pnl": 0.0, "unrealized_pnl": 0.0, "total_pnl": 0.0, "return_pct": 0.0,
                        "trade_count": 0, "wins": 0, "losses": 0, "flats": 0,
                        "position": serde_json::Value::Null,
                        "recent_trades": [],
                        "updated_at": chrono::Utc::now().timestamp_millis(),
                        "note": "读取币安合约账户失败，请检查 ~/.config/self-evolving-trader/binance.json 与网络代理。",
                        "error": error,
                    });
                }
            }
        }
        self.paper_pnl().await
    }

    async fn paper_pnl(&self) -> serde_json::Value {
        let paper = broker::load_paper(&self.settings.data_dir.join("us_paper_account.json"));
        let initial = if paper.initial_capital > 0.0 {
            paper.initial_capital
        } else {
            self.risk.total_capital_usd * self.risk.us_stock_ratio
        };
        let mut unrealized = 0.0f64;
        let mut active_pos = serde_json::Value::Null;
        for market in self.markets.values() {
            let cur = market.read().await;
            if cur.spec.source != "us_stocks" {
                continue;
            }
            if let Some(pos) = &cur.position {
                let px = if cur.price > 0.0 { cur.price } else { pos.entry };
                let risk = (pos.entry - pos.sl).abs().max(f64::EPSILON);
                let notional = pos.notional_usd.unwrap_or(pos.entry * pos.units);
                let upl = pos.unrealized_r * notional * (risk / pos.entry.max(f64::EPSILON));
                unrealized += upl;
                if active_pos.is_null() {
                    active_pos = serde_json::json!({
                        "symbol": cur.spec.symbol,
                        "interval": cur.spec.interval,
                        "side": pos.side,
                        "units": pos.units,
                        "entry": pos.entry,
                        "price": px,
                        "unrealized_pnl": (upl * 100.0).round() / 100.0,
                        "locked_pnl": (pos.locked_r.unwrap_or(0.0) * notional * (risk / pos.entry.max(f64::EPSILON)) * 100.0).round() / 100.0,
                    });
                }
            }
        }
        let total_pnl = paper.realized_pnl + unrealized;
        let equity = initial + total_pnl;
        let wins = paper.trades.iter().filter(|t| t.pnl > 0.0).count();
        let losses = paper.trades.iter().filter(|t| t.pnl < 0.0).count();
        let flats = paper.trades.len().saturating_sub(wins + losses);
        serde_json::json!({
            "ok": true,
            "account": "us_stocks",
            "title": "US STOCKS · 模拟盘累计收益",
            "mode": "paper",
            "currency": "USD",
            "currency_symbol": "$",
            "equity": (equity * 100.0).round() / 100.0,
            "initial_capital": (initial * 100.0).round() / 100.0,
            "available": (equity * 100.0).round() / 100.0,
            "realized_pnl": (paper.realized_pnl * 100.0).round() / 100.0,
            "unrealized_pnl": (unrealized * 100.0).round() / 100.0,
            "total_pnl": (total_pnl * 100.0).round() / 100.0,
            "return_pct": if initial > 0.0 { (total_pnl / initial * 100.0 * 10000.0).round() / 10000.0 } else { 0.0 },
            "trade_count": paper.trades.len(),
            "wins": wins,
            "losses": losses,
            "flats": flats,
            "position": active_pos,
            "recent_trades": paper.trades.iter().rev().take(30).collect::<Vec<_>>(),
            "updated_at": chrono::Utc::now().timestamp_millis(),
            "note": "美股本地 USD 模拟盘，受 80/20 组合风控定仓约束，不向真实券商下单。",
            "error": "",
        })
    }
}

fn next_id(markets: &HashMap<String, Arc<RwLock<MarketState>>>) -> String {
    for number in 1..1000 {
        let id = format!("m{number}");
        if !markets.contains_key(&id) {
            return id;
        }
    }
    "m_new".into()
}
