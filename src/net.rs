use std::env;
use std::process::Command;

use reqwest::{Client, Proxy};

fn detect_windows_proxy() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut enabled = false;
        let mut server = None;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("ProxyEnable") && trimmed.ends_with("0x1") {
                enabled = true;
            } else if trimmed.starts_with("ProxyServer") {
                if let Some(val) = trimmed.split_whitespace().last() {
                    if !val.is_empty() {
                        server = Some(val.to_string());
                    }
                }
            }
        }
        if !enabled {
            return None;
        }
        let raw = server?;
        // Handle either "127.0.0.1:7900" or "http=127.0.0.1:7900;https=127.0.0.1:7900"
        let picked = if raw.contains('=') {
            raw.split(';')
                .find_map(|part| part.strip_prefix("https=").or_else(|| part.strip_prefix("http=")))
                .unwrap_or(&raw)
                .to_string()
        } else {
            raw
        };
        if picked.contains("://") {
            Some(picked)
        } else {
            Some(format!("http://{picked}"))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

pub fn resolve_proxy() -> Option<String> {
    match env::var("TRADER_EXCHANGE_PROXY").ok().as_deref() {
        Some("direct" | "off" | "0") => return None,
        Some(p) if !p.trim().is_empty() => return Some(p.trim().to_string()),
        _ => {}
    }
    for key in ["HTTPS_PROXY", "ALL_PROXY", "HTTP_PROXY", "https_proxy", "all_proxy", "http_proxy"] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(if trimmed.contains("://") {
                    trimmed.to_string()
                } else {
                    format!("http://{trimmed}")
                });
            }
        }
    }
    detect_windows_proxy()
}

pub fn shared_client() -> Result<Client, reqwest::Error> {
    // Always call no_proxy() first so reqwest never crashes parsing bracketed [::1] in NO_PROXY.
    let mut builder = Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .timeout(std::time::Duration::from_secs(20))
        .connect_timeout(std::time::Duration::from_secs(12))
        .pool_idle_timeout(std::time::Duration::from_secs(15))
        .tcp_keepalive(std::time::Duration::from_secs(30))
        .no_proxy();
    if let Some(proxy_url) = resolve_proxy() {
        let proxy = Proxy::custom(move |url| {
            let host = url.host_str().unwrap_or("");
            if matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]") || no_proxy_host(host) {
                None
            } else {
                Some(proxy_url.clone())
            }
        });
        builder = builder.proxy(proxy);
    }
    builder.build()
}

/// Fresh client without stale keep-alive pool for LLM retries / direct fallback.
pub fn llm_client(use_proxy: bool) -> Result<Client, reqwest::Error> {
    let mut builder = Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .timeout(std::time::Duration::from_secs(90))
        .connect_timeout(std::time::Duration::from_secs(15))
        .pool_max_idle_per_host(0)
        .no_proxy();
    if use_proxy {
        if let Some(proxy_url) = resolve_proxy() {
            let proxy = Proxy::custom(move |url| {
                let host = url.host_str().unwrap_or("");
                if matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]") || no_proxy_host(host) {
                    None
                } else {
                    Some(proxy_url.clone())
                }
            });
            builder = builder.proxy(proxy);
        }
    }
    builder.build()
}

pub fn no_proxy_host(host: &str) -> bool {
    let normalized = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if normalized.is_empty() {
        return false;
    }
    let raw = env::var("NO_PROXY")
        .or_else(|_| env::var("no_proxy"))
        .unwrap_or_default();
    raw.split(',').any(|item| {
        let entry = item.trim().trim_matches(['[', ']']).to_ascii_lowercase();
        if entry.is_empty() {
            return false;
        }
        entry == normalized
            || (entry.starts_with('.') && normalized.ends_with(&entry))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ipv6_no_proxy_is_safe_and_client_builds() {
        let _ = no_proxy_host("[::1]");
        assert!(shared_client().is_ok());
    }
}
