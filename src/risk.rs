use serde::{Deserialize, Serialize};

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
            min_order_notional_usd: 25.0,
        }
    }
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

/// 80% 美股 / 20% 加密四重约束自动定仓与硬拦截。反向平仓永远放行。
pub fn evaluate_order(
    config: &PortfolioConfig,
    positions: &[RiskPosition],
    source: &str,
    entry: f64,
    sl: f64,
    reverse_exit: bool,
) -> Result<OrderEval, OrderEval> {
    let bucket = bucket_for(source);
    let bucket_label = if bucket == "us_stocks" { "美股" } else { "加密" };
    let total_cap = config.total_capital_usd.max(1.0);
    let stop_pct = ((entry - sl).abs() / entry.max(f64::EPSILON)).max(0.001);

    if reverse_exit || !config.enabled {
        let notional = (total_cap * config.max_single_risk_pct / 100.0 / stop_pct).min(total_cap * 0.2);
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
    let cur_total_risk: f64 = positions.iter().map(|p| p.risk_usd).sum();
    let cur_bucket_risk: f64 = positions.iter().filter(|p| p.bucket == bucket).map(|p| p.risk_usd).sum();

    let cap_by_single_risk = max_single_risk_usd / stop_pct;
    let cap_by_bucket = (bucket_limit - cur_bucket_notional).max(0.0);
    let cap_by_total_lev = (max_total_notional - cur_total_notional).max(0.0);
    let rem_risk = (max_total_risk_usd - cur_total_risk)
        .min(max_bucket_risk_usd - cur_bucket_risk)
        .max(0.0);
    let cap_by_total_risk = rem_risk / stop_pct;

    let sized_notional = cap_by_single_risk
        .min(cap_by_bucket)
        .min(cap_by_total_lev)
        .min(cap_by_total_risk);

    if sized_notional < config.min_order_notional_usd {
        let reason = if cap_by_bucket < config.min_order_notional_usd {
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
            "【80/20定仓】{bucket_label}分配 ${sized_notional:.0}（约 {qty:.4}，止损风险 ${order_risk:.0}/{:.2}%，总杠杆 {:.2}x，总风险 {:.2}%）",
            order_risk / total_cap * 100.0,
            proj_notional / total_cap,
            proj_risk / total_cap * 100.0,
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
    fn enforces_80_20_bucket_and_allows_reverse_exit() {
        let cfg = PortfolioConfig::default();
        // Empty portfolio, 2% stop on crypto -> single risk $100 / 0.02 = $5000, clipped to 20% crypto bucket ($2000)!
        let ev = evaluate_order(&cfg, &[], "binance_spot", 100.0, 98.0, false).expect("allowed");
        assert_eq!(ev.sized_notional_usd, 2_000.0);
        // Now crypto bucket is full ($2000), a second crypto order must be blocked!
        let full_crypto = vec![RiskPosition {
            bucket: "crypto".into(), notional_usd: 2_000.0, risk_usd: 40.0, ..Default::default()
        }];
        let err = evaluate_order(&cfg, &full_crypto, "binance_spot", 100.0, 98.0, false).unwrap_err();
        assert!(!err.allowed && err.reason.contains("加密"));
        // Reverse exit is always allowed!
        assert!(evaluate_order(&cfg, &full_crypto, "binance_spot", 100.0, 98.0, true).is_ok());
        // US stocks still have their 80% bucket available!
        let us = evaluate_order(&cfg, &full_crypto, "us_stocks", 100.0, 98.0, false).expect("us allowed");
        assert_eq!(us.sized_notional_usd, 5_000.0);
    }

    #[test]
    fn geometry_is_enforced() {
        assert!(validate_order(&OrderRequest { kind: "stop".into(), side: "buy".into(), entry: 100.0, sl: 98.0, tp1: 103.0, tp2: 106.0 }).is_ok());
        assert!(validate_order(&OrderRequest { kind: "stop".into(), side: "buy".into(), entry: 100.0, sl: 101.0, tp1: 103.0, tp2: 106.0 }).is_err());
    }
}
