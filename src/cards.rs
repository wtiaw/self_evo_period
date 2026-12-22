use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub cycle: String,
    pub source: String,
    pub symbol: String,
    pub interval: String,
    pub action: String,
    pub side: String,
    pub outcome: String,
    pub r: f64,
    #[serde(rename = "credit_R")]
    pub credit_r: f64,
    pub reason: String,
    pub zone_text: String,
    pub after: String,
    pub decision_time: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct CycleSummary {
    pub cycle: String,
    pub total: usize,
    pub wins: usize,
    pub losses: usize,
    pub other: usize,
}

pub fn load_cards(root: &Path, cycle: Option<&str>) -> io::Result<Vec<Card>> {
    let mut cards = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for directory in [
        root.join("knowledge/cards"),
        root.join("knowledge/cards_live"),
        root.join(".trader_data/cards"),
    ] {
        if !directory.exists() {
            continue;
        }
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("jsonl") {
                continue;
            }
            let file_cycle = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_string();
            if cycle.is_some_and(|wanted| wanted != file_cycle) {
                continue;
            }
            let text = fs::read_to_string(path)?;
            for line in text.lines().filter(|line| !line.trim().is_empty()) {
                if let Ok(value) = serde_json::from_str::<Value>(line) {
                    let card = normalize(value, &file_cycle);
                    if card.id.is_empty() || seen.insert(card.id.clone()) {
                        cards.push(card);
                    }
                }
            }
        }
    }
    cards.sort_by(|a, b| b.decision_time.cmp(&a.decision_time));
    Ok(cards)
}

pub fn load_seed_prompt(root: &Path) -> io::Result<String> {
    let directory = root.join("knowledge/seed");
    if !directory.exists() {
        return Ok(String::new());
    }
    let mut paths: Vec<_> = fs::read_dir(directory)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("txt"))
        .collect();
    paths.sort();
    let mut prompt = String::new();
    for path in paths {
        prompt.push_str(&fs::read_to_string(path)?);
        prompt.push_str("\n\n");
    }
    Ok(prompt)
}

pub fn summaries(cards: &[Card]) -> Vec<CycleSummary> {
    let cycles = ["极速上涨", "极速下跌", "上涨通道", "下跌通道", "震荡区间"];
    cycles
        .iter()
        .map(|cycle| {
            let selected: Vec<_> = cards.iter().filter(|card| card.cycle == *cycle).collect();
            let mut wins = 0usize;
            let mut losses = 0usize;
            for c in &selected {
                let score = if c.credit_r.abs() > 1e-9 { c.credit_r } else { c.r };
                if score > 0.0 {
                    wins += 1;
                } else if score < 0.0 {
                    losses += 1;
                }
            }
            CycleSummary {
                cycle: (*cycle).into(),
                total: selected.len(),
                wins,
                losses,
                other: selected.len().saturating_sub(wins + losses),
            }
        })
        .collect()
}

pub fn prompt_examples(cards: &[Card], cycle: &str, max_per_side: usize) -> String {
    let mut wins = Vec::new();
    let mut losses = Vec::new();
    for c in cards.iter().filter(|c| c.cycle == cycle) {
        let score = if c.credit_r.abs() > 1e-9 { c.credit_r } else { c.r };
        if score > 0.0 && wins.len() < max_per_side {
            wins.push(c);
        } else if score < 0.0 && losses.len() < max_per_side {
            losses.push(c);
        }
    }
    let mut out = String::new();
    for (idx, c) in wins.into_iter().chain(losses).enumerate() {
        out.push_str(&format!(
            "[经验例{} 周期={} {} {} ΔR={:+.2} 整局={} {:.2}R] {} | 动作: {} {} | 理由: {}\n",
            idx + 1, c.cycle, c.symbol, c.interval, c.credit_r, c.outcome, c.r,
            c.zone_text, c.action, c.side, c.reason.chars().take(240).collect::<String>()
        ));
    }
    out
}

fn normalize(value: Value, cycle: &str) -> Card {
    let text = |name: &str| value.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
    let number = |name: &str| value.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    let nested_text = |object: &str, name: &str| {
        value.get(object).and_then(|item| item.get(name)).and_then(Value::as_str).unwrap_or_default().to_string()
    };
    let nested_number = |object: &str, name: &str| {
        value.get(object).and_then(|item| item.get(name)).and_then(Value::as_f64).unwrap_or(0.0)
    };
    Card {
        id: text("id").if_empty(&text("card_id")),
        cycle: text("cycle").if_empty(cycle),
        source: text("source").if_empty(&nested_text("meta", "source")).if_empty(&nested_text("market_context", "source")),
        symbol: text("symbol").if_empty(&nested_text("meta", "symbol")).if_empty(&nested_text("market_context", "symbol")),
        interval: text("interval").if_empty(&nested_text("meta", "interval")).if_empty(&nested_text("market_context", "interval")),
        action: text("action").if_empty(&nested_text("decision", "action")),
        side: text("side").if_empty(&nested_text("decision", "side")),
        outcome: text("outcome").if_empty(&nested_text("result", "outcome")),
        r: if number("r") != 0.0 { number("r") } else { nested_number("result", "R") },
        credit_r: value
            .get("credit_R")
            .and_then(Value::as_f64)
            .or_else(|| value.get("credit_r").and_then(Value::as_f64))
            .unwrap_or(0.0),
        reason: text("reason"),
        zone_text: text("zone_text"),
        after: text("after"),
        decision_time: value
            .get("decision_time")
            .and_then(Value::as_i64)
            .or_else(|| value.pointer("/meta/decision_time").and_then(Value::as_i64))
            .unwrap_or(0),
    }
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.is_empty() { fallback.into() } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_credit_r_variants_and_counts_wins_losses() {
        let c1 = normalize(serde_json::json!({"card_id":"x1","credit_R":1.2,"result":{"outcome":"止盈","R":1.5}}), "上涨通道");
        let c2 = normalize(serde_json::json!({"card_id":"x2","credit_R":-0.8,"result":{"outcome":"止损","R":-1.0}}), "上涨通道");
        assert_eq!(c1.credit_r, 1.2);
        let sums = summaries(&[c1, c2]);
        let up = sums.iter().find(|s| s.cycle == "上涨通道").expect("up");
        assert_eq!((up.total, up.wins, up.losses), (2, 1, 1));
    }
}
