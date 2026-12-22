use std::{sync::Arc, time::{SystemTime, UNIX_EPOCH}};

use serde::Serialize;
use tokio::sync::broadcast;

use crate::{
    config::MarketSpec,
    feeds::{self, FeedSnapshot},
    indicators::{self, Bar},
    risk::{OrderEval, OrderRequest, RiskPosition},
};

#[derive(Clone, Debug, Serialize)]
pub struct Position {
    pub side: String,
    pub entry: f64,
    pub sl: f64,
    pub tp1: f64,
    pub tp2: f64,
    pub units: f64,
    pub half_closed: bool,
    #[serde(rename = "unrealized_R")]
    pub unrealized_r: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notional_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_r: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Pending {
    pub kind: String,
    pub side: String,
    pub entry: f64,
    pub sl: f64,
    pub tp1: f64,
    pub tp2: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notional_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qty: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub time: i64,
    pub kind: String,
    pub action: String,
    pub side: String,
    pub entry: f64,
    pub sl: f64,
    pub tp1: f64,
    pub tp2: f64,
    pub reason: String,
    pub applied: bool,
    pub risk_note: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    pub cycle: String,
    pub upper: f64,
    pub lower: f64,
    pub upper_band: [f64; 2],
    pub lower_band: [f64; 2],
    pub reason: String,
    pub skip: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Episode {
    pub id: String,
    pub cycle: String,
    pub step: usize,
    pub max_bars: usize,
    pub start_time: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct StreamEvent {
    pub id: u64,
    pub t: i64,
    pub phase: String,
    pub reasoning: String,
    pub content: String,
    pub done: bool,
}

#[derive(Clone, Debug)]
pub struct MarketState {
    pub spec: MarketSpec,
    pub high_interval: String,
    pub price: f64,
    pub previous_price: f64,
    pub atr: f64,
    pub bars: Vec<Bar>,
    pub forming: Option<Bar>,
    pub high_bars: Vec<Bar>,
    pub booting: bool,
    pub error: String,
    pub paused: bool,
    pub busy: bool,
    pub task: String,
    pub phase: String,
    pub position: Option<Position>,
    pub pending: Option<Pending>,
    pub last_action: String,
    pub updated_at: i64,
    pub episode: Episode,
    pub plan: Option<Plan>,
    pub steps: Vec<Step>,
    pub stream_log: Vec<StreamEvent>,
    pub stream_cur: Option<StreamEvent>,
    pub stream_tx: broadcast::Sender<StreamEvent>,
}

impl MarketState {
    pub fn new(spec: MarketSpec) -> Self {
        let (stream_tx, _) = broadcast::channel(64);
        let now_s = now();
        let high_iv = feeds::high_interval(&spec.interval).to_string();
        Self {
            high_interval: high_iv,
            price: 0.0,
            previous_price: 0.0,
            atr: 0.0,
            bars: Vec::new(),
            forming: None,
            high_bars: Vec::new(),
            booting: true,
            error: String::new(),
            paused: false,
            busy: false,
            task: String::new(),
            phase: "waiting".into(),
            position: None,
            pending: None,
            last_action: "hold".into(),
            updated_at: now_millis(),
            episode: Episode {
                id: format!("live_{}_1", spec.id),
                cycle: "震荡区间".into(),
                step: 0,
                max_bars: 80,
                start_time: now_s,
            },
            plan: None,
            steps: Vec::new(),
            stream_log: Vec::new(),
            stream_cur: None,
            stream_tx,
            spec,
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: FeedSnapshot) {
        self.error = snapshot.error;
        if !snapshot.bars.is_empty() {
            self.bars = snapshot.bars;
            self.forming = snapshot.forming;
            if !snapshot.high_bars.is_empty() {
                self.high_bars = snapshot.high_bars;
            }
            let live_px = self
                .forming
                .as_ref()
                .map(|b| b.close)
                .or_else(|| self.bars.last().map(|b| b.close))
                .unwrap_or(0.0);
            if live_px > 0.0 {
                self.price = live_px;
            }
            if self.bars.len() >= 2 {
                self.previous_price = self.bars[self.bars.len() - 2].close;
            } else if self.previous_price == 0.0 {
                self.previous_price = self.price;
            }
            self.atr = indicators::atr(&self.bars, 14);
            self.booting = false;
            self.updated_at = now_millis();
            self.try_fill_pending();
            self.settle_position();
        } else if self.bars.is_empty() {
            self.booting = false;
            self.updated_at = now_millis();
        }
    }

    fn try_fill_pending(&mut self) {
        let Some(pend) = self.pending.clone() else { return };
        if self.price <= 0.0 {
            return;
        }
        let triggered = match (pend.kind.as_str(), pend.side.as_str()) {
            ("stop", "buy") => self.price >= pend.entry,
            ("stop", "sell") => self.price <= pend.entry,
            ("limit", "buy") => self.price <= pend.entry,
            ("limit", "sell") => self.price >= pend.entry,
            _ => false,
        };
        if !triggered {
            return;
        }
        self.pending = None;
        // Reverse pending order closes existing opposite position cleanly.
        if let Some(pos) = &self.position {
            if pos.side != pend.side {
                self.steps.push(Step {
                    time: now(),
                    kind: "event".into(),
                    action: "close".into(),
                    side: pos.side.clone(),
                    entry: pos.entry,
                    sl: pos.sl,
                    tp1: pos.tp1,
                    tp2: pos.tp2,
                    reason: format!("反向挂单触价平仓 @ {:.2}", self.price),
                    applied: true,
                    risk_note: String::new(),
                });
                self.position = None;
                self.last_action = "close".into();
                return;
            }
        }
        self.position = Some(Position {
            side: pend.side.clone(),
            entry: self.price,
            sl: pend.sl,
            tp1: pend.tp1,
            tp2: pend.tp2,
            units: pend.qty.unwrap_or(1.0),
            half_closed: false,
            unrealized_r: 0.0,
            notional_usd: pend.notional_usd,
            locked_r: Some(0.0),
        });
        self.last_action = "filled".into();
        self.steps.push(Step {
            time: now(),
            kind: "event".into(),
            action: "filled".into(),
            side: pend.side,
            entry: self.price,
            sl: pend.sl,
            tp1: pend.tp1,
            tp2: pend.tp2,
            reason: format!("挂单触发成交 @ {:.2}", self.price),
            applied: true,
            risk_note: pend
                .notional_usd
                .map(|n| format!("名义仓位 ${n:.0}"))
                .unwrap_or_default(),
        });
    }

    pub fn settle_position(&mut self) -> Option<(String, f64, f64)> {
        let Some(position) = self.position.as_mut() else { return None };
        let long = position.side == "buy";
        let risk = (position.entry - position.sl).abs().max(f64::EPSILON);
        let stop_hit = if long { self.price <= position.sl } else { self.price >= position.sl };
        let tp2_hit = if long { self.price >= position.tp2 } else { self.price <= position.tp2 };
        let tp1_hit = if long { self.price >= position.tp1 } else { self.price <= position.tp1 };

        if stop_hit {
            let locked = position.locked_r.unwrap_or(0.0);
            let final_r = if position.half_closed { locked - 0.5 } else { -1.0 };
            let notional = position.notional_usd.unwrap_or(position.entry * position.units);
            let pnl = final_r * notional * (risk / position.entry.max(f64::EPSILON));
            let pos = self.position.take().unwrap();
            self.steps.push(Step {
                time: now(),
                kind: "event".into(),
                action: "auto_exit".into(),
                side: pos.side,
                entry: pos.entry,
                sl: pos.sl,
                tp1: pos.tp1,
                tp2: pos.tp2,
                reason: format!("止损出场 @ {:.2} ({:+.2}R)", self.price, final_r),
                applied: true,
                risk_note: String::new(),
            });
            self.last_action = "auto_exit".into();
            return Some(("止损".into(), final_r, pnl));
        }

        if tp2_hit {
            let tp2_r = (position.tp2 - position.entry).abs() / risk;
            let locked = position.locked_r.unwrap_or(0.0);
            let final_r = if position.half_closed { locked + 0.5 * tp2_r } else { tp2_r };
            let notional = position.notional_usd.unwrap_or(position.entry * position.units);
            let pnl = final_r * notional * (risk / position.entry.max(f64::EPSILON));
            let pos = self.position.take().unwrap();
            self.steps.push(Step {
                time: now(),
                kind: "event".into(),
                action: "auto_exit".into(),
                side: pos.side,
                entry: pos.entry,
                sl: pos.sl,
                tp1: pos.tp1,
                tp2: pos.tp2,
                reason: format!("TP2 全部止盈 @ {:.2} ({:+.2}R)", self.price, final_r),
                applied: true,
                risk_note: String::new(),
            });
            self.last_action = "auto_exit".into();
            return Some(("止盈".into(), final_r, pnl));
        }

        // 半仓出场规则：到 TP1 平一半，剩半仓保持原止损扛到 TP2（不移保本）。
        if tp1_hit && !position.half_closed {
            let tp1_r = (position.tp1 - position.entry).abs() / risk;
            position.half_closed = true;
            position.locked_r = Some(0.5 * tp1_r);
            self.last_action = "tp1_partial".into();
            self.steps.push(Step {
                time: now(),
                kind: "event".into(),
                action: "tp1_partial".into(),
                side: position.side.clone(),
                entry: position.entry,
                sl: position.sl,
                tp1: position.tp1,
                tp2: position.tp2,
                reason: format!("TP1 半仓止盈 @ {:.2}，剩半仓维持原止损扛至 TP2", self.price),
                applied: true,
                risk_note: String::new(),
            });
        }

        if let Some(pos) = self.position.as_mut() {
            let leg_r = if long { (self.price - pos.entry) / risk } else { (pos.entry - self.price) / risk };
            pos.unrealized_r = if pos.half_closed {
                pos.locked_r.unwrap_or(0.0) + 0.5 * leg_r
            } else {
                leg_r
            };
        }
        None
    }

    pub fn open_pending(&mut self, order: &OrderRequest, eval: &OrderEval) {
        self.pending = Some(Pending {
            kind: order.kind.clone(),
            side: order.side.clone(),
            entry: order.entry,
            sl: order.sl,
            tp1: order.tp1,
            tp2: order.tp2,
            notional_usd: Some(eval.sized_notional_usd),
            qty: Some(eval.sized_qty),
        });
        let action = if order.kind == "stop" { "place_stop" } else { "place_limit" };
        self.last_action = action.into();
        self.steps.push(Step {
            time: now(),
            kind: "decision".into(),
            action: action.into(),
            side: order.side.clone(),
            entry: order.entry,
            sl: order.sl,
            tp1: order.tp1,
            tp2: order.tp2,
            reason: "下单已通过 80/20 组合风控校验".into(),
            applied: true,
            risk_note: eval.reason.clone(),
        });
    }

    pub fn record_blocked_order(&mut self, order: &OrderRequest, reason: &str) {
        let action = if order.kind == "stop" { "place_stop" } else { "place_limit" };
        self.steps.push(Step {
            time: now(),
            kind: "decision".into(),
            action: action.into(),
            side: order.side.clone(),
            entry: order.entry,
            sl: order.sl,
            tp1: order.tp1,
            tp2: order.tp2,
            reason: reason.to_string(),
            applied: false,
            risk_note: reason.to_string(),
        });
    }

    pub fn apply_plan(&mut self, cycle: String, upper: f64, lower: f64, reason: String, atr_mult: f64) {
        let half = (self.atr * atr_mult).max(self.price * 0.002);
        self.episode.cycle = cycle.clone();
        self.episode.step = self.episode.step.saturating_add(1);
        self.plan = Some(Plan {
            cycle,
            upper,
            lower,
            upper_band: [upper - half, upper + half],
            lower_band: [lower - half, lower + half],
            reason,
            skip: 0,
        });
        self.phase = "waiting".into();
    }

    pub fn change_pct(&self) -> f64 {
        if self.previous_price > 0.0 && self.price > 0.0 {
            ((self.price / self.previous_price - 1.0) * 100.0 * 100.0).round() / 100.0
        } else {
            0.0
        }
    }

    pub fn summary(&self, active: bool) -> serde_json::Value {
        serde_json::json!({
            "id": self.spec.id, "active": active, "source": self.spec.source,
            "symbol": self.spec.symbol, "interval": self.spec.interval,
            "high_interval": self.high_interval,
            "price": if self.price > 0.0 { Some(self.price) } else { None },
            "change_pct": if self.price > 0.0 { Some(self.change_pct()) } else { None },
            "booting": self.booting, "error": self.error, "paused": self.paused,
            "busy": self.busy, "task": self.task, "phase": self.phase,
            "position": self.position, "pending": self.pending,
            "last_action": self.last_action, "updated_at": self.updated_at,
        })
    }

    pub fn detail(&self) -> serde_json::Value {
        let tf_sec = feeds::interval_seconds(&self.spec.interval);
        let countdown = tf_sec - (now().rem_euclid(tf_sec));
        serde_json::json!({
            "ok": true, "id": self.spec.id, "source": self.spec.source,
            "symbol": self.spec.symbol, "interval": self.spec.interval,
            "high_interval": self.high_interval, "tf_sec": tf_sec,
            "price": if self.price > 0.0 { Some(self.price) } else { None },
            "change_pct": if self.price > 0.0 { Some(self.change_pct()) } else { None },
            "atr": if self.atr > 0.0 { Some(self.atr) } else { None },
            "countdown": countdown,
            "booting": self.booting, "error": self.error, "paused": self.paused,
            "busy": self.busy, "task": self.task, "phase": self.phase,
            "episode": self.episode, "plan": self.plan,
            "position": self.position, "pending": self.pending,
            "steps": self.steps, "stream_log": self.stream_log, "stream_cur": self.stream_cur,
        })
    }

    pub fn bars_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ok": true, "id": self.spec.id, "symbol": self.spec.symbol,
            "interval": self.spec.interval, "high_interval": self.high_interval,
            "bars": self.bars, "forming": self.forming, "high_bars": self.high_bars,
        })
    }

    pub fn risk_positions(&self) -> Vec<RiskPosition> {
        let mut out = Vec::new();
        let bucket = crate::risk::bucket_for(&self.spec.source).to_string();
        if let Some(pos) = &self.position {
            let scale = if pos.half_closed { 0.5 } else { 1.0 };
            let notional = pos.notional_usd.unwrap_or(pos.entry * pos.units) * scale;
            let stop_pct = (pos.entry - pos.sl).abs() / pos.entry.max(f64::EPSILON);
            out.push(RiskPosition {
                market_id: self.spec.id.clone(),
                source: self.spec.source.clone(),
                bucket: bucket.clone(),
                symbol: self.spec.symbol.clone(),
                interval: self.spec.interval.clone(),
                status: "持仓".into(),
                side: pos.side.clone(),
                entry: pos.entry,
                sl: pos.sl,
                units: pos.units,
                half_closed: pos.half_closed,
                notional_usd: notional,
                risk_usd: notional * stop_pct,
            });
        }
        if let Some(pend) = &self.pending {
            let is_reverse = self.position.as_ref().is_some_and(|p| p.side != pend.side);
            if !is_reverse {
                let notional = pend.notional_usd.unwrap_or(pend.entry * pend.qty.unwrap_or(1.0));
                let stop_pct = (pend.entry - pend.sl).abs() / pend.entry.max(f64::EPSILON);
                out.push(RiskPosition {
                    market_id: self.spec.id.clone(),
                    source: self.spec.source.clone(),
                    bucket,
                    symbol: self.spec.symbol.clone(),
                    interval: self.spec.interval.clone(),
                    status: if self.position.is_some() { "加仓挂单".into() } else { "开仓挂单".into() },
                    side: pend.side.clone(),
                    entry: pend.entry,
                    sl: pend.sl,
                    units: pend.qty.unwrap_or(1.0),
                    half_closed: false,
                    notional_usd: notional,
                    risk_usd: notional * stop_pct,
                });
            }
        }
        out
    }
}

pub async fn run_market(state: Arc<tokio::sync::RwLock<MarketState>>, client: reqwest::Client) {
    loop {
        let spec = { state.read().await.spec.clone() };
        let snapshot = feeds::fetch(&spec, &client).await;
        {
            let mut market = state.write().await;
            market.apply_snapshot(snapshot);
        }
        let sleep_sec = if spec.source == "us_stocks" { 10 } else { 5 };
        tokio::time::sleep(std::time::Duration::from_secs(sleep_sec)).await;
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
fn now_millis() -> i64 {
    now() * 1_000
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tp1_half_closes_and_keeps_original_stop_to_tp2() {
        let mut market = MarketState::new(MarketSpec {
            id: "m1".into(), source: "us_stocks".into(), symbol: "AAPL".into(), interval: "15m".into(), active: true,
        });
        market.price = 104.5;
        market.position = Some(Position {
            side: "buy".into(), entry: 100.0, sl: 98.0, tp1: 104.0, tp2: 108.0,
            units: 10.0, half_closed: false, unrealized_r: 0.0, notional_usd: Some(1000.0), locked_r: Some(0.0),
        });
        market.settle_position();
        let pos = market.position.as_ref().expect("half still open");
        assert!(pos.half_closed);
        assert_eq!(pos.sl, 98.0); // 保持原止损扛到 TP2，不移保本！
        market.price = 108.5;
        let closed = market.settle_position();
        assert!(closed.is_some());
        assert!(market.position.is_none());
    }
}
