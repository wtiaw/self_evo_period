use serde::{Deserialize, Serialize};

fn default_max_single_position_pct() -> f64 {
    15.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortfolioConfig {
    pub enabled: bool,
    pub total_capital_usd: f64,
    pub us_stock_ratio: f64,
    pub crypto_ratio: f64,
    pub max_total_leverage: f64,
    pub max_crypto_leverage: f64,
    pub max_single_risk_pct: f64,
    pub max_total_risk_pct: f64,
    #[serde(default = "default_max_single_position_pct")]
    pub max_single_position_pct: f64,
    pub min_order_notional_usd: f64,
}

impl Default for PortfolioConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            total_capital_usd: 10_000.0,
            us_stock_ratio: 0.80,
            crypto_ratio: 0.20,
            max_total_leverage: 1.0,
            max_crypto_leverage: 2.0,
            max_single_risk_pct: 1.0,
            max_total_risk_pct: 6.0,
            max_single_position_pct: 15.0,
            min_order_notional_usd: 25.0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SizingContext {
    pub symbol: String,
    pub bucket_market_count: usize,
    pub tp1: f64,
    pub atr: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct RiskPosition {
    pub market_id: String,
    pub source: String,
    pub bucket: String,
    pub symbol: String,
    pub interval: String,
    pub status: String,
    pub side: String,
    pub entry: f64,
    pub sl: f64,
    pub units: f64,
    pub half_closed: bool,
    pub notional_usd: f64,
    pub risk_usd: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct RiskSnapshot {
    pub ok: bool,
    pub config: PortfolioConfig,
    pub total_capital_usd: f64,
    pub max_total_notional_usd: f64,
    pub total_notional_usd: f64,
    pub total_exposure_pct: f64,
    pub effective_leverage: f64,
    pub max_total_leverage: f64,
    pub total_risk_usd: f64,
    pub total_risk_pct: f64,
    pub max_total_risk_pct: f64,
    pub remaining_risk_usd: f64,
    pub cash_reserve_usd: f64,
    pub cash_reserve_pct: f64,
    pub buckets: serde_json::Value,
    pub positions: Vec<serde_json::Value>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OrderEval {
    pub allowed: bool,
    pub bucket: String,
    pub reason: String,
    pub sized_notional_usd: f64,
    pub sized_qty: f64,
    pub order_risk_usd: f64,
    pub order_risk_pct: f64,
    pub bucket_used_pct: f64,
    pub projected_leverage: f64,
    pub projected_risk_pct: f64,
}

#[derive(Clone, Debug)]
pub struct OrderRequest {
    pub kind: String,
    pub side: String,
    pub entry: f64,
    pub sl: f64,
    pub tp1: f64,
    pub tp2: f64,
}

pub fn bucket_for(source: &str) -> &'static str {
    if source == "us_stocks" { "us_stocks" } else { "crypto" }
}

pub fn validate_order(order: &OrderRequest) -> Result<(), String> {
    if !matches!(order.kind.as_str(), "stop" | "limit") || !matches!(order.side.as_str(), "buy" | "sell") {
        return Err("挂单类型必须是 stop/limit，方向必须是 buy/sell".into());
    }
    if ![order.entry, order.sl, order.tp1, order.tp2].iter().all(|v| v.is_finite() && *v > 0.0) {
        return Err("入场价、止损与止盈必须为正数".into());
    }
    let valid = if order.side == "buy" {
        order.sl < order.entry && order.entry < order.tp1 && order.tp1 < order.tp2
    } else {
        order.sl > order.entry && order.entry > order.tp1 && order.tp1 > order.tp2
    };
    if valid {
        Ok(())
    } else {
        Err("做多需满足 止损 < 入场 < TP1 < TP2，做空需满足 止损 > 入场 > TP1 > TP2".into())
    }
}

/// 80% 美股 / 20% 加密五重约束动态定仓与硬拦截（按在监控标的数动态分槽 + 盈亏比/波动率调节 + 单标的集中度上限）。反向平仓永远放行。
pub fn evaluate_order(
    config: &PortfolioConfig,
    positions: &[RiskPosition],
    source: &str,
    entry: f64,
    sl: f64,
    reverse_exit: bool,
    ctx: &SizingContext,
) -> Result<OrderEval, OrderEval> {
    let bucket = bucket_for(source);
    let bucket_label = if bucket == "us_stocks" { "美股" } else { "加密" };
    let total_cap = config.total_capital_usd.max(1.0);
    let stop_pct = ((entry - sl).abs() / entry.max(f64::EPSILON)).max(0.001);

    if reverse_exit || !config.enabled {
        let notional = (total_cap * config.max_single_risk_pct / 100.0 / stop_pct)
            .min(total_cap * (config.max_single_position_pct.clamp(5.0, 50.0) / 100.0));
        return Ok(OrderEval {
            allowed: true,
            bucket: bucket.into(),
            reason: if reverse_exit { "反向平仓单放行".into() } else { "组合风控已关闭".into() },
            sized_notional_usd: (notional * 100.0).round() / 100.0,
            sized_qty: ((notional / entry) * 1e6).round() / 1e6,
            order_risk_usd: (notional * stop_pct * 100.0).round() / 100.0,
            order_risk_pct: (notional * stop_pct / total_cap * 100.0 * 1000.0).round() / 1000.0,
            bucket_used_pct: 0.0,
            projected_leverage: 0.0,
            projected_risk_pct: 0.0,
        });
    }

    let ratio = if bucket == "us_stocks" { config.us_stock_ratio } else { config.crypto_ratio };
    let max_total_notional = total_cap * config.max_total_leverage;
    let bucket_limit = max_total_notional * ratio;
    let max_single_risk_usd = total_cap * config.max_single_risk_pct / 100.0;
    let max_total_risk_usd = total_cap * config.max_total_risk_pct / 100.0;
    let max_bucket_risk_usd = max_total_risk_usd * ratio;

    let cur_total_notional: f64 = positions.iter().map(|p| p.notional_usd).sum();
    let cur_bucket_notional: f64 = positions.iter().filter(|p| p.bucket == bucket).map(|p| p.notional_usd).sum();
    let cur_symbol_notional: f64 = if ctx.symbol.is_empty() {
        0.0
    } else {
        positions
            .iter()
            .filter(|p| p.bucket == bucket && p.symbol.eq_ignore_ascii_case(&ctx.symbol))
            .map(|p| p.notional_usd)
            .sum()
    };
    let cur_total_risk: f64 = positions.iter().map(|p| p.risk_usd).sum();
    let cur_bucket_risk: f64 = positions.iter().filter(|p| p.bucket == bucket).map(|p| p.risk_usd).sum();

    // Dynamic slot allocation: split bucket across monitored markets (min 4 US / 2 Crypto slots),
    // scaled by reward-to-risk quality and inverse intraday volatility, capped by hard single-symbol %.
    let min_slots = if bucket == "us_stocks" { 4 } else { 2 };
    let effective_slots = ctx.bucket_market_count.max(min_slots);
    let slot_base = bucket_limit / effective_slots as f64;

    let rr = if ctx.tp1 > 0.0 && (entry - sl).abs() > f64::EPSILON {
        (ctx.tp1 - entry).abs() / (entry - sl).abs()
    } else {
        1.5
    };
    let rr_factor = if rr >= 2.2 {
        1.15
    } else if rr >= 1.4 {
        1.0
    } else {
        0.80
    };

    let ref_vol = if bucket == "us_stocks" { 0.005 } else { 0.008 };
    let vol_metric = if ctx.atr > 0.0 && entry > 0.0 {
        ctx.atr / entry
    } else {
        stop_pct * 0.5
    };
    let vol_factor = if vol_metric > f64::EPSILON {
        (ref_vol / vol_metric).sqrt().clamp(0.65, 1.15)
    } else {
        1.0
    };

    let single_pct = config.max_single_position_pct.clamp(2.0, 100.0);
    let hard_single_cap = total_cap * single_pct / 100.0;
    let dynamic_symbol_limit = (slot_base * rr_factor * vol_factor).min(hard_single_cap).min(bucket_limit);
    let cap_by_symbol = (dynamic_symbol_limit - cur_symbol_notional).max(0.0);

    let cap_by_single_risk = max_single_risk_usd / stop_pct;
    let cap_by_bucket = (bucket_limit - cur_bucket_notional).max(0.0);
    let cap_by_total_lev = (max_total_notional - cur_total_notional).max(0.0);
    let rem_risk = (max_total_risk_usd - cur_total_risk)
        .min(max_bucket_risk_usd - cur_bucket_risk)
        .max(0.0);
    let cap_by_total_risk = rem_risk / stop_pct;

    let sized_notional = cap_by_single_risk
        .min(cap_by_symbol)
        .min(cap_by_bucket)
        .min(cap_by_total_lev)
        .min(cap_by_total_risk);

    if sized_notional < config.min_order_notional_usd {
        let reason = if cap_by_symbol < config.min_order_notional_usd && cap_by_bucket >= config.min_order_notional_usd {
            format!(
                "【组合风控拦截】单标的仓位已达动态上限（已用 ${cur_symbol_notional:.0} / 上限 ${dynamic_symbol_limit:.0}，单标上限 {single_pct:.0}%）"
            )
        } else if cap_by_bucket < config.min_order_notional_usd {
            format!(
                "【组合风控拦截】{bucket_label} {:.0}% 预算桶已满（已用 ${cur_bucket_notional:.0} / 上限 ${bucket_limit:.0}）",
                ratio * 100.0
            )
        } else if cap_by_total_lev < config.min_order_notional_usd {
            format!(
                "【组合风控拦截】总有效杠杆已达上限 {:.2}x（已用 ${cur_total_notional:.0} / 上限 ${max_total_notional:.0}）",
                config.max_total_leverage
            )
        } else {
            format!(
                "【组合风控拦截】组合总止损风险已达上限（当前 {:.2}% / 上限 {:.1}%，{bucket_label}剩余风险额度 ${rem_risk:.0}）",
                cur_total_risk / total_cap * 100.0,
                config.max_total_risk_pct
            )
        };
        return Err(OrderEval {
            allowed: false,
            bucket: bucket.into(),
            reason,
            sized_notional_usd: 0.0,
            sized_qty: 0.0,
            order_risk_usd: 0.0,
            order_risk_pct: 0.0,
            bucket_used_pct: (cur_bucket_notional / total_cap * 100.0 * 100.0).round() / 100.0,
            projected_leverage: (cur_total_notional / total_cap * 1000.0).round() / 1000.0,
            projected_risk_pct: (cur_total_risk / total_cap * 100.0 * 1000.0).round() / 1000.0,
        });
    }

    let order_risk = sized_notional * stop_pct;
    let proj_notional = cur_total_notional + sized_notional;
    let proj_risk = cur_total_risk + order_risk;
    let proj_bucket = cur_bucket_notional + sized_notional;
    let qty = sized_notional / entry;

    Ok(OrderEval {
        allowed: true,
        bucket: bucket.into(),
        reason: format!(
            "【动态定仓】{bucket_label}按{effective_slots}标的动态分配 ${sized_notional:.0}（{qty:.4}股/币，R:R={rr:.1} 波动系数{vol_factor:.2}，单标上限${dynamic_symbol_limit:.0}，止损风险${order_risk:.0}/{:.2}%）",
            order_risk / total_cap * 100.0,
        ),
        sized_notional_usd: (sized_notional * 100.0).round() / 100.0,
        sized_qty: (qty * 1e6).round() / 1e6,
        order_risk_usd: (order_risk * 100.0).round() / 100.0,
        order_risk_pct: (order_risk / total_cap * 100.0 * 1000.0).round() / 1000.0,
        bucket_used_pct: (proj_bucket / total_cap * 100.0 * 100.0).round() / 100.0,
        projected_leverage: (proj_notional / total_cap * 1000.0).round() / 1000.0,
        projected_risk_pct: (proj_risk / total_cap * 100.0 * 1000.0).round() / 1000.0,
    })
}

pub fn snapshot(config: &PortfolioConfig, positions: &[RiskPosition]) -> RiskSnapshot {
    let total = config.total_capital_usd.max(1.0);
    let max_total_notional = total * config.max_total_leverage;
    let total_notional: f64 = positions.iter().map(|p| p.notional_usd).sum();
    let total_risk: f64 = positions.iter().map(|p| p.risk_usd).sum();
    let bucket = |name: &str, title: &str, ratio: f64| {
        let used: f64 = positions.iter().filter(|p| p.bucket == name).map(|p| p.notional_usd).sum();
        let risk: f64 = positions.iter().filter(|p| p.bucket == name).map(|p| p.risk_usd).sum();
        let limit = max_total_notional * ratio;
        serde_json::json!({
            "label": format!("{title} ({:.0}%)", ratio * 100.0),
            "target_ratio_pct": (ratio * 1000.0).round() / 10.0,
            "limit_usd": (limit * 100.0).round() / 100.0,
            "used_usd": (used * 100.0).round() / 100.0,
            "remaining_usd": ((limit - used).max(0.0) * 100.0).round() / 100.0,
            "used_of_total_pct": (used / total * 100.0 * 100.0).round() / 100.0,
            "utilization_pct": if limit > 0.0 { (used / limit * 100.0 * 100.0).round() / 100.0 } else { 0.0 },
            "risk_usd": (risk * 100.0).round() / 100.0,
            "risk_pct": (risk / total * 100.0 * 1000.0).round() / 1000.0,
        })
    };
    let positions_json = positions
        .iter()
        .map(|p| {
            serde_json::json!({
                "market_id": p.market_id, "source": p.source, "bucket": p.bucket,
                "symbol": p.symbol, "interval": p.interval,
                "status": if p.status.is_empty() { "持仓" } else { &p.status },
                "side": p.side, "entry": p.entry, "sl": p.sl, "units": p.units,
                "half_closed": p.half_closed,
                "notional_usd": (p.notional_usd * 100.0).round() / 100.0,
                "weight_pct": (p.notional_usd / total * 100.0 * 100.0).round() / 100.0,
                "risk_usd": (p.risk_usd * 100.0).round() / 100.0,
                "risk_pct": (p.risk_usd / total * 100.0 * 1000.0).round() / 1000.0,
            })
        })
        .collect();
    RiskSnapshot {
        ok: true,
        config: config.clone(),
        total_capital_usd: (total * 100.0).round() / 100.0,
        max_total_notional_usd: (max_total_notional * 100.0).round() / 100.0,
        total_notional_usd: (total_notional * 100.0).round() / 100.0,
        total_exposure_pct: (total_notional / total * 100.0 * 100.0).round() / 100.0,
        effective_leverage: (total_notional / total * 1000.0).round() / 1000.0,
        max_total_leverage: config.max_total_leverage,
        total_risk_usd: (total_risk * 100.0).round() / 100.0,
        total_risk_pct: (total_risk / total * 100.0 * 1000.0).round() / 1000.0,
        max_total_risk_pct: config.max_total_risk_pct,
        remaining_risk_usd: ((total * config.max_total_risk_pct / 100.0 - total_risk).max(0.0) * 100.0).round() / 100.0,
        cash_reserve_usd: ((total - total_notional).max(0.0) * 100.0).round() / 100.0,
        cash_reserve_pct: (((total - total_notional).max(0.0) / total) * 100.0 * 100.0).round() / 100.0,
        buckets: serde_json::json!({
            "us_stocks": bucket("us_stocks", "美股", config.us_stock_ratio),
            "crypto": bucket("crypto", "加密", config.crypto_ratio),
        }),
        positions: positions_json,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_80_20_bucket_dynamic_slot_and_reverse_exit() {
        let mut cfg = PortfolioConfig::default();
        cfg.total_capital_usd = 25_000.0;
        cfg.max_single_risk_pct = 0.8;
        cfg.max_total_risk_pct = 5.0;
        cfg.max_single_position_pct = 15.0;
        // 7 US stocks monitored + tight 0.36% stop (like 5m TSLA) -> MUST NOT all-in $20,000!
        let tsla_ctx = SizingContext {
            symbol: "TSLA".into(),
            bucket_market_count: 7,
            tp1: 386.2,
            atr: 2.0,
        };
        let tsla = evaluate_order(&cfg, &[], "us_stocks", 388.36, 389.76, false, &tsla_ctx).expect("tsla allowed");
        assert!(tsla.sized_notional_usd >= 1_500.0 && tsla.sized_notional_usd <= 3_750.0);

        // Crypto bucket full ($5000) blocks next crypto order, allows reverse exit & US stocks.
        let full_crypto = vec![RiskPosition {
            bucket: "crypto".into(), symbol: "BTCUSDT".into(), notional_usd: 5_000.0, risk_usd: 100.0, ..Default::default()
        }];
        let crypto_ctx = SizingContext { symbol: "ETHUSDT".into(), bucket_market_count: 2, tp1: 103.0, atr: 0.8 };
        let err = evaluate_order(&cfg, &full_crypto, "binance_spot", 100.0, 98.0, false, &crypto_ctx).unwrap_err();
        assert!(!err.allowed && err.reason.contains("加密"));
        assert!(evaluate_order(&cfg, &full_crypto, "binance_spot", 100.0, 98.0, true, &crypto_ctx).is_ok());
        assert!(evaluate_order(&cfg, &full_crypto, "us_stocks", 388.36, 389.76, false, &tsla_ctx).is_ok());
    }

    #[test]
    fn geometry_is_enforced() {
        assert!(validate_order(&OrderRequest { kind: "stop".into(), side: "buy".into(), entry: 100.0, sl: 98.0, tp1: 103.0, tp2: 106.0 }).is_ok());
        assert!(validate_order(&OrderRequest { kind: "stop".into(), side: "buy".into(), entry: 100.0, sl: 101.0, tp1: 103.0, tp2: 106.0 }).is_err());
    }
}
