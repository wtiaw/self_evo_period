use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::{config::MarketSpec, indicators::{self, Bar}};

#[derive(Clone, Debug)]
pub struct FeedSnapshot {
    pub bars: Vec<Bar>,
    pub forming: Option<Bar>,
    pub high_bars: Vec<Bar>,
    pub error: String,
}

pub fn interval_seconds(interval: &str) -> i64 {
    match interval {
        "1m" => 60,
        "5m" => 300,
        "15m" => 900,
        "30m" => 1_800,
        "1h" => 3_600,
        "2h" => 7_200,
        "4h" => 14_400,
        "1d" => 86_400,
        _ => 900,
    }
}

pub fn high_interval(interval: &str) -> &'static str {
    match interval {
        "1m" => "15m",
        "5m" => "30m",
        "15m" => "1h",
        "30m" => "2h",
        "1h" => "4h",
        "4h" => "1d",
        _ => "1h",
    }
}

pub async fn fetch(spec: &MarketSpec, client: &reqwest::Client) -> FeedSnapshot {
    let higher = high_interval(&spec.interval);
    let (base_res, high_res) = tokio::join!(
        fetch_one(spec, &spec.interval, client),
        fetch_one(spec, higher, client),
    );
    match (base_res, high_res) {
        (Ok((bars, forming)), Ok((high_bars, _))) => FeedSnapshot {
            bars,
            forming,
            high_bars,
            error: String::new(),
        },
        (Ok((bars, forming)), Err(err)) => FeedSnapshot {
            bars,
            forming,
            high_bars: Vec::new(),
            error: format!("大周期行情获取失败：{err}"),
        },
        (Err(err), Ok((high_bars, _))) => FeedSnapshot {
            bars: Vec::new(),
            forming: None,
            high_bars,
            error: format!("主周期行情获取失败：{err}"),
        },
        (Err(e1), Err(e2)) => FeedSnapshot {
            bars: Vec::new(),
            forming: None,
            high_bars: Vec::new(),
            error: format!("行情获取失败：{e1} / {e2}"),
        },
    }
}

async fn fetch_one(
    spec: &MarketSpec,
    interval: &str,
    client: &reqwest::Client,
) -> Result<(Vec<Bar>, Option<Bar>), String> {
    if spec.source == "us_stocks" {
        fetch_yahoo(&spec.symbol, interval, client).await
    } else {
        fetch_binance(&spec.source, &spec.symbol, interval, client).await
    }
}

async fn fetch_yahoo(
    symbol: &str,
    interval: &str,
    client: &reqwest::Client,
) -> Result<(Vec<Bar>, Option<Bar>), String> {
    let range = match interval {
        "1m" => "5d",
        "5m" => "15d",
        "15m" => "30d",
        "30m" => "60d",
        "1h" => "3mo",
        "2h" => "6mo",
        "4h" => "1y",
        "1d" => "2y",
        _ => "30d",
    };
    let yahoo_interval = if matches!(interval, "2h" | "4h") { "60m" } else { interval };
    let url = format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{}?range={range}&interval={yahoo_interval}&includePrePost=false",
        urlencoding::encode(symbol)
    );
    let response = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Yahoo HTTP {}", response.status()));
    }
    let root: Value = response.json().await.map_err(|e| e.to_string())?;
    parse_chart(&root, interval)
}

async fn fetch_binance(
    source: &str,
    symbol: &str,
    interval: &str,
    client: &reqwest::Client,
) -> Result<(Vec<Bar>, Option<Bar>), String> {
    let bases: &[&str] = if source == "binance" {
        &["https://fapi.binance.com"]
    } else {
        &["https://data-api.binance.vision", "https://api.binance.com"]
    };
    let prefix = if source == "binance" { "fapi/v1/" } else { "api/v3/" };
    let mut last_err = String::from("无可用端点");
    for base in bases {
        let url = format!("{base}/{prefix}klines?symbol={symbol}&interval={interval}&limit=450");
        match client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                let rows: Vec<Vec<Value>> = resp.json().await.map_err(|e| e.to_string())?;
                let mut bars = Vec::with_capacity(rows.len());
                for row in rows {
                    if row.len() < 6 {
                        continue;
                    }
                    let time = row[0].as_i64().unwrap_or(0) / 1000;
                    bars.push(Bar::new(
                        time,
                        number(&row[1]),
                        number(&row[2]),
                        number(&row[3]),
                        number(&row[4]),
                        number(&row[5]),
                    ));
                }
                return Ok(indicators::split_closed_forming(bars, now(), interval_seconds(interval)));
            }
            Ok(resp) => last_err = format!("HTTP {}", resp.status()),
            Err(err) => last_err = err.to_string(),
        }
    }
    Err(last_err)
}

fn resample_bars(bars: Vec<Bar>, bucket_sec: i64) -> Vec<Bar> {
    if bars.is_empty() || bucket_sec <= 0 {
        return bars;
    }
    let mut out: Vec<Bar> = Vec::new();
    for b in bars {
        let key = b.time - b.time.rem_euclid(bucket_sec);
        if let Some(last) = out.last_mut() {
            if last.time == key {
                last.high = last.high.max(b.high);
                last.low = last.low.min(b.low);
                last.close = b.close;
                last.volume += b.volume;
                continue;
            }
        }
        out.push(Bar::new(key, b.open, b.high, b.low, b.close, b.volume));
    }
    out
}

fn parse_chart(root: &Value, interval: &str) -> Result<(Vec<Bar>, Option<Bar>), String> {
    if let Some(err) = root.pointer("/chart/error") {
        if !err.is_null() {
            let desc = err.get("description").and_then(Value::as_str).unwrap_or("未找到美股代码");
            return Err(desc.to_string());
        }
    }
    let result = root.pointer("/chart/result/0").ok_or_else(|| "Yahoo chart result missing".to_string())?;
    let timestamps = result.get("timestamp").and_then(Value::as_array).ok_or_else(|| "Yahoo timestamps missing".to_string())?;
    let quote = result.pointer("/indicators/quote/0").ok_or_else(|| "Yahoo quote missing".to_string())?;
    let open = quote.get("open").and_then(Value::as_array).ok_or_else(|| "Yahoo open missing".to_string())?;
    let high = quote.get("high").and_then(Value::as_array).ok_or_else(|| "Yahoo high missing".to_string())?;
    let low = quote.get("low").and_then(Value::as_array).ok_or_else(|| "Yahoo low missing".to_string())?;
    let close = quote.get("close").and_then(Value::as_array).ok_or_else(|| "Yahoo close missing".to_string())?;
    let volume = quote.get("volume").and_then(Value::as_array).ok_or_else(|| "Yahoo volume missing".to_string())?;

    let mut bars = Vec::new();
    let len = timestamps.len().min(open.len()).min(high.len()).min(low.len()).min(close.len()).min(volume.len());
    for index in 0..len {
        let Some(time) = timestamps[index].as_i64() else { continue };
        let Some(o) = open[index].as_f64() else { continue };
        let Some(h) = high[index].as_f64() else { continue };
        let Some(l) = low[index].as_f64() else { continue };
        let Some(c) = close[index].as_f64() else { continue };
        if !c.is_finite() || c <= 0.0 {
            continue;
        }
        let v = volume[index].as_f64().unwrap_or(0.0);
        bars.push(Bar::new(time, o, h, l, c, v));
    }
    let bars = if interval == "1d" { bars } else { indicators::filter_yahoo_stub(bars) };
    let bars = if matches!(interval, "2h" | "4h") {
        resample_bars(bars, interval_seconds(interval))
    } else {
        bars
    };
    let (closed, mut forming) = indicators::split_closed_forming(bars, now(), interval_seconds(interval));
    // Refresh active forming candle close with regularMarketPrice if fresh.
    if let (Some(f), Some(px)) = (forming.as_mut(), result.pointer("/meta/regularMarketPrice").and_then(Value::as_f64)) {
        if px.is_finite() && px > 0.0 {
            f.close = px;
            f.high = f.high.max(px);
            f.low = f.low.min(px);
        }
    }
    Ok((closed, forming))
}

fn number(value: &Value) -> f64 {
    value.as_str().and_then(|v| v.parse().ok()).or_else(|| value.as_f64()).unwrap_or(0.0)
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn high_timeframe_mapping_is_deterministic() {
        assert_eq!(high_interval("5m"), "30m");
        assert_eq!(high_interval("15m"), "1h");
        assert_eq!(high_interval("1h"), "4h");
        assert_eq!(high_interval("4h"), "1d");
    }
}
