use std::{env, fs, io, path::{Path, PathBuf}};

use serde::{Deserialize, Serialize};

pub const VERSION: &str = "1.0.0";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarketSpec {
    pub id: String,
    pub source: String,
    pub symbol: String,
    pub interval: String,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedMarkets {
    pub active: String,
    pub markets: Vec<MarketSpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rules {
    pub atr_mult: f64,
    pub min_tp1_atr: f64,
    pub cards_per_side: usize,
    pub pyramid_add: bool,
}

impl Default for Rules {
    fn default() -> Self { Self { atr_mult: 0.75, min_tp1_atr: 3.0, cards_per_side: 30, pyramid_add: true } }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ModelConfig {
    #[serde(default)] pub base: String,
    #[serde(default)] pub model: String,
    #[serde(default)] pub key: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BinanceConfig {
    #[serde(default)] pub enabled: bool,
    #[serde(default)] pub mode: String,
    #[serde(default)] pub base: String,
    #[serde(default)] pub symbol: String,
    #[serde(default)] pub margin_usdt: f64,
    #[serde(default)] pub leverage: f64,
    #[serde(default, alias = "key", alias = "apiKey")] pub api_key: String,
    #[serde(default, alias = "secret", alias = "secretKey")] pub secret_key: String,
}

impl Default for BinanceConfig {
    fn default() -> Self { Self { enabled: false, mode: "testnet".into(), base: "https://demo-fapi.binance.com".into(), symbol: "BTCUSDT".into(), margin_usdt: 100.0, leverage: 1.0, api_key: String::new(), secret_key: String::new() } }
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub root: PathBuf,
    pub data_dir: PathBuf,
    pub bind_host: String,
    pub bind_port: u16,
    pub rules: Rules,
    pub model: ModelConfig,
    pub binance: BinanceConfig,
}

pub fn root_dir() -> PathBuf {
    env::var_os("TRADER_ROOT").map(PathBuf::from).unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

pub fn data_dir(root: &Path) -> PathBuf { root.join(".trader_data") }

pub fn load_json<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8_lossy(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes));
    serde_json::from_str(&text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    let temp = path.with_extension("tmp");
    let text = serde_json::to_vec_pretty(value).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    fs::write(&temp, text)?;
    fs::rename(temp, path)
}

pub fn default_markets() -> PersistedMarkets {
    PersistedMarkets { active: "m1".into(), markets: vec![
        MarketSpec { id: "m1".into(), active: true, source: "us_stocks".into(), symbol: "NVDA".into(), interval: "15m".into() },
        MarketSpec { id: "m2".into(), active: true, source: "binance_spot".into(), symbol: "BTCUSDT".into(), interval: "15m".into() },
    ] }
}

pub fn intervals() -> Vec<&'static str> { vec!["1m", "5m", "15m", "30m", "1h", "4h"] }

pub fn valid_source(source: &str) -> bool { matches!(source, "us_stocks" | "binance_spot" | "binance") }

pub fn valid_interval(interval: &str) -> bool { intervals().contains(&interval) }

pub fn normalize_symbol(source: &str, symbol: &str) -> Option<String> {
    let mut value = symbol.trim().to_ascii_uppercase();
    if let Some((_, suffix)) = value.split_once(':') { value = suffix.to_owned(); }
    if source == "us_stocks" && value == "BRK.B" { value = "BRK-B".into(); }
    let valid = value.len() >= 2 && value.len() <= 15 && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    valid.then_some(value)
}

pub fn default_preset(source: &str) -> Vec<&'static str> {
    match source {
        "us_stocks" => vec!["AAPL", "NVDA", "MSFT", "TSLA", "AMZN", "GOOGL", "META", "SPY", "QQQ", "AMD", "AVGO", "NFLX", "JPM", "BRK-B"],
        "binance_spot" => vec!["BTCUSDT", "ETHUSDT", "SOLUSDT", "XAUTUSDT", "BNBUSDT", "XRPUSDT", "PAXGUSDT"],
        "binance" => vec!["BTCUSDT", "ETHUSDT", "SOLUSDT", "XAUUSDT", "XRPUSDT"],
        _ => Vec::new(),
    }
}

pub fn mask_key(key: &str) -> String {
    if key.is_empty() { return String::new(); }
    if key.len() <= 8 { return "********".into(); }
    format!("{}...{}", &key[..4], &key[key.len() - 4..])
}

pub fn validate_bind_host(host: &str) -> Result<(), String> {
    let allowed = env::var("TRADER_ALLOWED_HOSTS").unwrap_or_default().split(',').map(|item| item.trim().to_ascii_lowercase()).any(|item| item == host.to_ascii_lowercase());
    let local = matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]");
    if local || allowed || env::var("TRADER_ALLOW_REMOTE").ok().as_deref() == Some("1") { Ok(()) } else { Err(format!("remote bind host '{host}' requires TRADER_ALLOW_REMOTE=1")) }
}

impl Settings {
    pub fn load() -> io::Result<Self> {
        let root = root_dir();
        let data = data_dir(&root);
        fs::create_dir_all(&data)?;
        let rules = load_json(&data.join("rules.json")).unwrap_or_default();
        let model = load_json(&data.join("model_cfg.json")).unwrap_or_default();
        let external = dirs_from_config().and_then(|path| load_json::<BinanceConfig>(&path).ok()).unwrap_or_default();
        let host = env::var("TRADER_HOST").unwrap_or_else(|_| "127.0.0.1".into());
        let port = env::var("TRADER_PORT").ok().and_then(|value| value.parse().ok()).unwrap_or(8777);
        Ok(Self { root, data_dir: data, bind_host: host, bind_port: port, rules, model, binance: external })
    }
}

fn dirs_from_config() -> Option<PathBuf> {
    let user = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"))?;
    Some(PathBuf::from(user).join(".config/self-evolving-trader/binance.json"))
}

fn default_true() -> bool { true }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_symbols_and_reads_bom() {
        assert_eq!(normalize_symbol("us_stocks", "NASDAQ:BRK.B").as_deref(), Some("BRK-B"));
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock").as_nanos();
        let path = std::path::PathBuf::from("target").join(format!("trader-bom-{}-{nonce}.json", std::process::id()));
        fs::write(&path, b"\xef\xbb\xbf{\"enabled\":true}").expect("write");
        let value: BinanceConfig = load_json(&path).expect("load");
        assert!(value.enabled);
        let _ = fs::remove_file(path);
    }
}
