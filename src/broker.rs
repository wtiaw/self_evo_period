use std::{fs, path::Path, time::{SystemTime, UNIX_EPOCH}};

use hmac::{Hmac, Mac};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trade {
    pub time: i64,
    pub symbol: String,
    pub interval: String,
    pub label: String,
    #[serde(rename = "result_R")]
    pub result_r: Option<f64>,
    pub pnl: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PaperAccount {
    pub initial_capital: f64,
    pub realized_pnl: f64,
    pub trades: Vec<Trade>,
}

impl Default for PaperAccount {
    fn default() -> Self {
        Self {
            initial_capital: 10_000.0,
            realized_pnl: 0.0,
            trades: Vec::new(),
        }
    }
}

pub fn sign_query(secret: &str, query: &str) -> Result<String, String> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).map_err(|e| e.to_string())?;
    mac.update(query.as_bytes());
    Ok(mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect())
}

/// 读取币安合约账户与最近资金流水（即使 enabled=false 也允许只读查看模拟盘收益）。
pub async fn binance_pnl(client: &Client, config: &crate::config::BinanceConfig) -> Result<serde_json::Value, String> {
    if config.api_key.is_empty() || config.secret_key.is_empty() {
        return Err("未配置币安合约凭据（~/.config/self-evolving-trader/binance.json）".into());
    }
    let base = if config.base.is_empty() {
        "https://demo-fapi.binance.com"
    } else {
        config.base.trim_end_matches('/')
    };
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let query = format!("timestamp={timestamp}&recvWindow=5000");
    let signature = sign_query(&config.secret_key, &query)?;
    let account_url = format!("{base}/fapi/v2/account?{query}&signature={signature}");
    let account_resp = client
        .get(&account_url)
        .header("X-MBX-APIKEY", &config.api_key)
        .send()
        .await
        .map_err(|e| format!("币安账户请求失败：{e}"))?;
    if !account_resp.status().is_success() {
        let code = account_resp.status();
        let text = account_resp.text().await.unwrap_or_default();
        return Err(format!("币安接口返回 HTTP {code}: {}", text.chars().take(160).collect::<String>()));
    }
    let account: serde_json::Value = account_resp.json().await.map_err(|e| e.to_string())?;

    let income_query = format!("timestamp={timestamp}&recvWindow=5000&limit=30");
    let income_sig = sign_query(&config.secret_key, &income_query)?;
    let income_url = format!("{base}/fapi/v1/income?{income_query}&signature={income_sig}");
    let income: Vec<serde_json::Value> = match client
        .get(&income_url)
        .header("X-MBX-APIKEY", &config.api_key)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => resp.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };

    let wallet = number(&account, "totalWalletBalance");
    let available = number(&account, "availableBalance");
    let unrealized = number(&account, "totalUnrealizedProfit");
    let equity = wallet + unrealized;

    let mut realized = 0.0f64;
    let mut wins = 0usize;
    let mut losses = 0usize;
    let mut flats = 0usize;
    let mut recent_trades = Vec::new();
    for row in income.iter().rev() {
        let amt = number(row, "income");
        let kind = row.get("incomeType").and_then(|v| v.as_str()).unwrap_or("INCOME");
        let sym = row.get("symbol").and_then(|v| v.as_str()).unwrap_or("ACCOUNT");
        let ts = row.get("time").and_then(|v| v.as_i64()).unwrap_or(timestamp as i64);
        if kind != "TRANSFER" {
            realized += amt;
            if amt > 0.0 { wins += 1; } else if amt < 0.0 { losses += 1; } else { flats += 1; }
        }
        let label = match kind {
            "REALIZED_PNL" => "已实现盈亏",
            "COMMISSION" => "手续费",
            "FUNDING_FEE" => "资金费",
            "TRANSFER" => "划转",
            other => other,
        };
        recent_trades.push(serde_json::json!({
            "time": ts,
            "symbol": sym,
            "interval": "PERP",
            "label": label,
            "result_R": serde_json::Value::Null,
            "pnl": (amt * 10000.0).round() / 10000.0,
        }));
    }

    // Active position snapshot (first non-zero futures position).
    let active_pos = account
        .get("positions")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|p| {
                let amt = number(p, "positionAmt");
                if amt.abs() <= 1e-12 {
                    return None;
                }
                let entry = number(p, "entryPrice");
                let upl = number(p, "unrealizedProfit");
                let sym = p.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
                Some(serde_json::json!({
                    "symbol": sym,
                    "interval": "PERP",
                    "side": if amt > 0.0 { "buy" } else { "sell" },
                    "units": amt.abs(),
                    "entry": entry,
                    "price": entry + if amt != 0.0 { upl / amt } else { 0.0 },
                    "unrealized_pnl": (upl * 100.0).round() / 100.0,
                    "locked_pnl": 0.0,
                }))
            })
        });

    let total_pnl = realized + unrealized;
    let initial = (wallet - realized).max(1.0);
    let mode_label = if config.mode == "live" { "BINANCE 实盘 · 累计收益" } else { "BINANCE TESTNET · 模拟盘累计收益" };

    Ok(serde_json::json!({
        "ok": true,
        "account": "binance",
        "title": mode_label,
        "mode": if config.mode.is_empty() { "testnet" } else { &config.mode },
        "currency": "USDT",
        "currency_symbol": "USDT",
        "equity": (equity * 100.0).round() / 100.0,
        "initial_capital": (initial * 100.0).round() / 100.0,
        "available": (available * 100.0).round() / 100.0,
        "realized_pnl": (realized * 10000.0).round() / 10000.0,
        "unrealized_pnl": (unrealized * 10000.0).round() / 10000.0,
        "total_pnl": (total_pnl * 10000.0).round() / 10000.0,
        "return_pct": (total_pnl / initial * 100.0 * 10000.0).round() / 10000.0,
        "trade_count": wins + losses + flats,
        "wins": wins,
        "losses": losses,
        "flats": flats,
        "position": active_pos,
        "recent_trades": recent_trades,
        "updated_at": timestamp as i64,
        "note": if config.enabled {
            format!("已连接 {}，自动同步下单已开启（单笔保证金 {} USDT / {}x）。", base, config.margin_usdt, config.leverage)
        } else {
            format!("已连接 {}（只读模式，enabled=false 不自动提交委托）。", base)
        },
        "error": "",
    }))
}

fn number(value: &serde_json::Value, key: &str) -> f64 {
    value
        .get(key)
        .and_then(|item| item.as_str().and_then(|t| t.parse().ok()).or_else(|| item.as_f64()))
        .unwrap_or(0.0)
}

pub fn load_paper(path: &Path) -> PaperAccount {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_paper(path: &Path, account: &PaperAccount) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(account).map_err(std::io::Error::other)?)?;
    fs::rename(tmp, path)
}

pub fn compute_binance_order_qty(notional_usd: f64, margin_usdt: f64, leverage: f64, price: f64) -> f64 {
    if !(price.is_finite() && price > 0.0 && notional_usd.is_finite() && notional_usd > 0.0) {
        return 0.0;
    }
    let broker_cap = margin_usdt.max(0.0) * leverage.max(1.0);
    let capped_notional = if broker_cap > 0.0 {
        notional_usd.min(broker_cap)
    } else {
        notional_usd
    };
    let raw_qty = capped_notional / price;
    if price >= 1000.0 {
        (raw_qty * 1000.0).floor() / 1000.0
    } else {
        (raw_qty * 100.0).floor() / 100.0
    }
}

/// 设置币安合约模拟盘杠杆倍数（失败不阻塞，仅返回提示）。
pub async fn set_binance_leverage(
    client: &Client,
    config: &crate::config::BinanceConfig,
    symbol: &str,
) -> Result<(), String> {
    if !config.enabled || config.api_key.is_empty() || config.secret_key.is_empty() {
        return Ok(());
    }
    let base = if config.base.is_empty() {
        "https://demo-fapi.binance.com"
    } else {
        config.base.trim_end_matches('/')
    };
    let lev = config.leverage.round().clamp(1.0, 20.0) as u32;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let query = format!(
        "symbol={}&leverage={}&timestamp={}&recvWindow=5000",
        symbol.to_ascii_uppercase(),
        lev,
        timestamp
    );
    let sig = sign_query(&config.secret_key, &query)?;
    let url = format!("{base}/fapi/v1/leverage?{query}&signature={sig}");
    let resp = client
        .post(&url)
        .header("X-MBX-APIKEY", &config.api_key)
        .send()
        .await
        .map_err(|e| format!("设置杠杆网络错误：{e}"))?;
    if !resp.status().is_success() {
        let code = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("设置杠杆 HTTP {code}: {}", text.chars().take(120).collect::<String>()));
    }
    Ok(())
}

/// 当 binance.json 中 enabled=true 时，按 80/20 风控定仓向币安合约模拟盘提交市价开仓或 reduceOnly 平仓单。
pub async fn submit_binance_order(
    client: &Client,
    config: &crate::config::BinanceConfig,
    symbol: &str,
    side: &str,
    notional_usd: f64,
    price: f64,
    reduce_only: bool,
) -> Result<serde_json::Value, String> {
    if !config.enabled || config.api_key.is_empty() || config.secret_key.is_empty() {
        return Err("币安自动下单未启用或未配置凭据".into());
    }
    if !(price.is_finite() && price > 0.0 && notional_usd.is_finite() && notional_usd > 0.0) {
        return Err("无效的下单价格或名义金额".into());
    }
    let base = if config.base.is_empty() {
        "https://demo-fapi.binance.com"
    } else {
        config.base.trim_end_matches('/')
    };
    if !reduce_only {
        let _ = set_binance_leverage(client, config, symbol).await;
    }
    let qty = if reduce_only {
        compute_binance_order_qty(notional_usd, 0.0, 1.0, price)
    } else {
        compute_binance_order_qty(notional_usd, config.margin_usdt, config.leverage, price)
    };
    if qty <= 0.0 {
        return Err("换算下单数量过小，低于合约最小步进".into());
    }
    let binance_side = if side == "buy" { "BUY" } else { "SELL" };
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let reduce_flag = if reduce_only { "&reduceOnly=true" } else { "" };
    let query = format!(
        "symbol={}&side={}&type=MARKET&quantity={}{}&timestamp={}&recvWindow=5000",
        symbol.to_ascii_uppercase(),
        binance_side,
        qty,
        reduce_flag,
        timestamp
    );
    let sig = sign_query(&config.secret_key, &query)?;
    let url = format!("{base}/fapi/v1/order?{query}&signature={sig}");
    let resp = client
        .post(&url)
        .header("X-MBX-APIKEY", &config.api_key)
        .send()
        .await
        .map_err(|e| format!("币安下单网络错误：{e}"))?;
    if !resp.status().is_success() {
        let code = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("币安下单失败 HTTP {code}: {}", text.chars().take(180).collect::<String>()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hmac_matches_binance_example() {
        assert_eq!(
            sign_query("NhqPtmdSN8", "symbol=LTCBTC&side=BUY&type=LIMIT&timeInForce=GTC&quantity=1&price=0.1&recvWindow=5000&timestamp=1499827319559").expect("sign"),
            "88bf1faefe4462725d464e6cf5d18a563d3dcc33206444ea6bdb0ad1723fc5e1"
        );
    }

    #[test]
    fn binance_qty_respects_broker_cap_and_precision() {
        // Notional $5000 capped by margin 500 * 3x = $1500 -> 1500 / 50000 = 0.030 BTC
        assert!((compute_binance_order_qty(5000.0, 500.0, 3.0, 50_000.0) - 0.03).abs() < 1e-9);
        // Notional $800 below cap $1500 -> 800 / 200 = 4.00 units
        assert!((compute_binance_order_qty(800.0, 500.0, 3.0, 200.0) - 4.0).abs() < 1e-9);
    }
}
