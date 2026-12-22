use reqwest::Client;
use serde_json::{json, Value};

use crate::{config::ModelConfig, indicators::Bar};

pub fn build_prompt(
    cycle: &str,
    symbol: &str,
    interval: &str,
    bars: &[Bar],
    atr: f64,
    cards_text: &str,
) -> String {
    let tail: Vec<String> = bars
        .iter()
        .rev()
        .take(40)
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
    let mut out = String::new();
    if !cards_text.is_empty() {
        out.push_str("【历史经验卡参考】\n");
        out.push_str(cards_text);
        out.push('\n');
    }
    out.push_str(&format!(
        "当前标的：{symbol} ({interval}) | 当前周期初判：{cycle} | ATR14={atr:.4}\n\
         最近已收盘 K 线（开,高,低,收,EMA20,量）：\n{}\n\
         请仅基于已收盘 K 线返回结构化 JSON：\n\
         - 若观望：{{\"cycle\":\"上涨通道|下跌通道|极速上涨|极速下跌|震荡区间\",\"upper\":阻力位,\"lower\":支撑位,\"action\":\"hold\",\"reason\":\"简明中文价格行为理由\"}}\n\
         - 若具备明确价格行为优势需挂单：{{\"cycle\":\"...\",\"upper\":阻力位,\"lower\":支撑位,\"action\":\"place_stop|place_limit\",\"side\":\"buy|sell\",\"entry\":入场价,\"sl\":止损价,\"tp1\":第一止盈,\"tp2\":第二止盈,\"reason\":\"简明中文价格行为理由\"}}",
        tail.join(";")
    ));
    out
}

fn format_reqwest_error(err: &reqwest::Error) -> String {
    use std::error::Error;
    let mut parts = vec![err.to_string()];
    let mut cur = err.source();
    while let Some(src) = cur {
        let msg = src.to_string();
        if !parts.last().is_some_and(|p| p == &msg) {
            parts.push(msg);
        }
        cur = src.source();
    }
    parts.join(" -> ")
}

pub async fn decide(
    client: &Client,
    config: &ModelConfig,
    system: &str,
    prompt: &str,
) -> Result<(String, String), String> {
    if config.base.is_empty() || config.model.is_empty() || config.key.is_empty() {
        return Err("未配置模型 API Key，请先在设置页保存模型配置".into());
    }
    let url = format!("{}/chat/completions", config.base.trim_end_matches('/'));
    let payload = json!({
        "model": config.model,
        "stream": false,
        "temperature": 0.3,
        "reasoning_effort": "low",
        "max_tokens": 1024,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": prompt}
        ]
    });

    // Attempt 1: shared client; Attempt 2: fresh proxied client (avoids stale proxy keep-alive);
    // Attempt 3: fresh direct client (bypasses flaky local proxy). Also retries HTTP 429/5xx.
    let mut last_err = String::new();
    let mut response = None;
    for attempt in 0..3 {
        let active_client = match attempt {
            0 => client.clone(),
            1 => crate::net::llm_client(true).unwrap_or_else(|_| client.clone()),
            _ => crate::net::llm_client(false).unwrap_or_else(|_| client.clone()),
        };
        match active_client
            .post(&url)
            .timeout(std::time::Duration::from_secs(90))
            .bearer_auth(&config.key)
            .json(&payload)
            .send()
            .await
        {
            Ok(resp) if resp.status().as_u16() == 429 || resp.status().is_server_error() => {
                let code = resp.status();
                let text = resp.text().await.unwrap_or_default();
                last_err = format!("HTTP {code}: {}", text.chars().take(180).collect::<String>());
                if attempt < 2 {
                    tokio::time::sleep(std::time::Duration::from_millis(1200 * (attempt as u64 + 1))).await;
                }
            }
            Ok(resp) => {
                response = Some(resp);
                break;
            }
            Err(e) => {
                last_err = format_reqwest_error(&e);
                if attempt < 2 {
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                }
            }
        }
    }
    let response = response.ok_or_else(|| format!("模型请求失败（已重试代理与直连）：{last_err}"))?;
    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {}", text.chars().take(180).collect::<String>()));
    }
    let body: Value = response.json().await.map_err(|e| e.to_string())?;
    let msg = body.pointer("/choices/0/message");
    let reasoning = msg
        .and_then(|m| m.get("reasoning_content"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let content = msg
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .unwrap_or("模型未返回正文")
        .to_string();
    Ok((reasoning, content))
}

pub fn extract_json(text: &str) -> Option<Value> {
    let cleaned = text.replace("```json", "").replace("```", "");
    let start = cleaned.find('{')?;
    let end = cleaned.rfind('}')?;
    if end < start {
        return None;
    }
    serde_json::from_str(&cleaned[start..=end]).ok()
}
