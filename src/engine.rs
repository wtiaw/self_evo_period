use std::{path::PathBuf, sync::Arc, time::{SystemTime, UNIX_EPOCH}};

use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::{
    config::{self, MarketSpec},
    feeds::{self, FeedSnapshot},
    indicators::{self, Bar},
    risk::{OrderEval, OrderRequest, RiskPosition},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub cycle: String,
    pub upper: f64,
    pub lower: f64,
    pub upper_band: [f64; 2],
    pub lower_band: [f64; 2],
    pub reason: String,
    pub skip: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Episode {
    pub id: String,
    pub cycle: String,
    pub step: usize,
    pub max_bars: usize,
    pub start_time: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StreamEvent {
    pub id: u64,
    pub t: i64,
    pub phase: String,
    pub reasoning: String,
    pub content: String,
    pub done: bool,
}

#[derive(Clone, Debug)]
pub enum TickEvent {
    Filled {
        source: String,
        symbol: String,
        side: String,
        notional_usd: f64,
        price: f64,
        reduce_only: bool,
    },
    Tp1Partial {
        source: String,
        symbol: String,
        close_side: String,
        half_notional_usd: f64,
        price: f64,
    },
    Closed {
        source: String,
        symbol: String,
        interval: String,
        close_side: String,
        remaining_notional_usd: f64,
        price: f64,
        outcome: String,
        final_r: f64,
        pnl: f64,
    },
}

#[derive(Clone, Debug)]
pub enum MarketSignal {
    BarClosed(String, i64),
    Tick(String, TickEvent),
    AutoOrder(String, OrderRequest),
    AutoCancel(String),
    AutoClose(String),
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct MarketCheckpoint {
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub position: Option<Position>,
    #[serde(default)]
    pub pending: Option<Pending>,
    #[serde(default)]
    pub last_action: String,
    #[serde(default)]
    pub last_ai_bar_time: i64,
    #[serde(default)]
    pub episode: Option<Episode>,
    #[serde(default)]
    pub plan: Option<Plan>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub stream_log: Vec<StreamEvent>,
    #[serde(default)]
    pub stream_cur: Option<StreamEvent>,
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
    pub last_ai_bar_time: i64,
    pub updated_at: i64,
    pub episode: Episode,
    pub plan: Option<Plan>,
    pub steps: Vec<Step>,
    pub stream_log: Vec<StreamEvent>,
    pub stream_cur: Option<StreamEvent>,
    pub stream_tx: broadcast::Sender<StreamEvent>,
    pub checkpoint_path: Option<PathBuf>,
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
            last_ai_bar_time: 0,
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
            checkpoint_path: None,
            spec,
        }
    }

    pub fn with_checkpoint(spec: MarketSpec, path: PathBuf) -> Self {
        let mut state = Self::new(spec);
        if let Ok(cp) = config::load_json::<MarketCheckpoint>(&path) {
            state.paused = cp.paused;
            if !cp.phase.is_empty() {
                state.phase = cp.phase;
            }
            state.position = cp.position;
            state.pending = cp.pending;
            if !cp.last_action.is_empty() {
                state.last_action = cp.last_action;
            }
            state.last_ai_bar_time = cp.last_ai_bar_time;
            if let Some(ep) = cp.episode {
                state.episode = ep;
            }
            state.plan = cp.plan;
            state.steps = cp.steps;
            state.stream_log = cp.stream_log;
            state.stream_cur = cp.stream_cur;
        }
        state.checkpoint_path = Some(path);
        state
    }

    pub fn save_checkpoint(&self) {
        let Some(path) = &self.checkpoint_path else { return };
        let steps_start = self.steps.len().saturating_sub(100);
        let log_start = self.stream_log.len().saturating_sub(20);
        let cp = MarketCheckpoint {
            paused: self.paused,
            phase: self.phase.clone(),
            position: self.position.clone(),
            pending: self.pending.clone(),
            last_action: self.last_action.clone(),
            last_ai_bar_time: self.last_ai_bar_time,
            episode: Some(self.episode.clone()),
            plan: self.plan.clone(),
            steps: self.steps[steps_start..].to_vec(),
            stream_log: self.stream_log[log_start..].to_vec(),
            stream_cur: self.stream_cur.clone(),
        };
        if let Err(err) = config::save_json(path, &cp) {
            eprintln!("save checkpoint {} failed: {err}", path.display());
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: FeedSnapshot) -> (Vec<TickEvent>, Option<i64>) {
        self.error = snapshot.error;
        let mut events = Vec::new();
        let mut new_closed_bar: Option<i64> = None;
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
            if let Some(ev) = self.try_fill_pending() {
                events.push(ev);
            }
            if let Some(ev) = self.settle_position() {
                events.push(ev);
            }
            if let Some(last_closed) = self.bars.last().map(|b| b.time) {
                if !self.paused && !self.busy && self.bars.len() >= 25 && last_closed > self.last_ai_bar_time {
                    self.last_ai_bar_time = last_closed;
                    self.save_checkpoint();
                    new_closed_bar = Some(last_closed);
                }
            }
        } else if self.bars.is_empty() {
            self.booting = false;
            self.updated_at = now_millis();
        }
        (events, new_closed_bar)
    }

    pub fn try_fill_pending(&mut self) -> Option<TickEvent> {
        let pend = self.pending.clone()?;
        if self.price <= 0.0 {
            return None;
        }
        let triggered = match (pend.kind.as_str(), pend.side.as_str()) {
            ("stop", "buy") => self.price >= pend.entry,
            ("stop", "sell") => self.price <= pend.entry,
            ("limit", "buy") => self.price <= pend.entry,
            ("limit", "sell") => self.price >= pend.entry,
            _ => false,
        };
        if !triggered {
            return None;
        }
        self.pending = None;
        // Reverse pending order closes existing opposite position cleanly.
        if let Some(pos) = self.position.clone() {
            if pos.side != pend.side {
                let scale = if pos.half_closed { 0.5 } else { 1.0 };
                let rem_notional = pos.notional_usd.unwrap_or(pos.entry * pos.units) * scale;
                let risk = (pos.entry - pos.sl).abs().max(f64::EPSILON);
                let long = pos.side == "buy";
                let leg_r = if long { (self.price - pos.entry) / risk } else { (pos.entry - self.price) / risk };
                let final_r = if pos.half_closed { pos.locked_r.unwrap_or(0.0) + 0.5 * leg_r } else { leg_r };
                let pnl = final_r * pos.notional_usd.unwrap_or(pos.entry * pos.units) * (risk / pos.entry.max(f64::EPSILON));
                self.steps.push(Step {
                    time: now(),
                    kind: "event".into(),
                    action: "close".into(),
                    side: pos.side.clone(),
                    entry: pos.entry,
                    sl: pos.sl,
                    tp1: pos.tp1,
                    tp2: pos.tp2,
                    reason: format!("反向挂单触价平仓 @ {:.2} ({:+.2}R)", self.price, final_r),
                    applied: true,
                    risk_note: String::new(),
                });
                self.position = None;
                self.last_action = "close".into();
                self.save_checkpoint();
                return Some(TickEvent::Closed {
                    source: self.spec.source.clone(),
                    symbol: self.spec.symbol.clone(),
                    interval: self.spec.interval.clone(),
                    close_side: if pos.side == "buy" { "sell".into() } else { "buy".into() },
                    remaining_notional_usd: rem_notional,
                    price: self.price,
                    outcome: "反向平仓".into(),
                    final_r,
                    pnl,
                });
            }
        }
        let notional = pend.notional_usd.unwrap_or(self.price * pend.qty.unwrap_or(1.0));
        self.position = Some(Position {
            side: pend.side.clone(),
            entry: self.price,
            sl: pend.sl,
            tp1: pend.tp1,
            tp2: pend.tp2,
            units: pend.qty.unwrap_or(1.0),
            half_closed: false,
            unrealized_r: 0.0,
            notional_usd: Some(notional),
            locked_r: Some(0.0),
        });
        self.last_action = "filled".into();
        self.steps.push(Step {
            time: now(),
            kind: "event".into(),
            action: "filled".into(),
            side: pend.side.clone(),
            entry: self.price,
            sl: pend.sl,
            tp1: pend.tp1,
            tp2: pend.tp2,
            reason: format!("挂单触发成交 @ {:.2}", self.price),
            applied: true,
            risk_note: format!("名义仓位 ${notional:.0}"),
        });
        self.save_checkpoint();
        Some(TickEvent::Filled {
            source: self.spec.source.clone(),
            symbol: self.spec.symbol.clone(),
            side: pend.side,
            notional_usd: notional,
            price: self.price,
            reduce_only: false,
        })
    }

    pub fn settle_position(&mut self) -> Option<TickEvent> {
        let Some(position) = self.position.as_mut() else { return None };
        let long = position.side == "buy";
        let risk = (position.entry - position.sl).abs().max(f64::EPSILON);
        let stop_hit = if long { self.price <= position.sl } else { self.price >= position.sl };
        let tp2_hit = if long { self.price >= position.tp2 } else { self.price <= position.tp2 };
        let tp1_hit = if long { self.price >= position.tp1 } else { self.price <= position.tp1 };

        if stop_hit {
            let locked = position.locked_r.unwrap_or(0.0);
            let final_r = if position.half_closed { locked - 0.5 } else { -1.0 };
            let full_notional = position.notional_usd.unwrap_or(position.entry * position.units);
            let rem_notional = if position.half_closed { full_notional * 0.5 } else { full_notional };
            let pnl = final_r * full_notional * (risk / position.entry.max(f64::EPSILON));
            let pos = self.position.take().unwrap();
            let close_side = if pos.side == "buy" { "sell".into() } else { "buy".into() };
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
            self.save_checkpoint();
            return Some(TickEvent::Closed {
                source: self.spec.source.clone(),
                symbol: self.spec.symbol.clone(),
                interval: self.spec.interval.clone(),
                close_side,
                remaining_notional_usd: rem_notional,
                price: self.price,
                outcome: "止损".into(),
                final_r,
                pnl,
            });
        }

        if tp2_hit {
            let tp2_r = (position.tp2 - position.entry).abs() / risk;
            let locked = position.locked_r.unwrap_or(0.0);
            let final_r = if position.half_closed { locked + 0.5 * tp2_r } else { tp2_r };
            let full_notional = position.notional_usd.unwrap_or(position.entry * position.units);
            let rem_notional = if position.half_closed { full_notional * 0.5 } else { full_notional };
            let pnl = final_r * full_notional * (risk / position.entry.max(f64::EPSILON));
            let pos = self.position.take().unwrap();
            let close_side = if pos.side == "buy" { "sell".into() } else { "buy".into() };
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
            self.save_checkpoint();
            return Some(TickEvent::Closed {
                source: self.spec.source.clone(),
                symbol: self.spec.symbol.clone(),
                interval: self.spec.interval.clone(),
                close_side,
                remaining_notional_usd: rem_notional,
                price: self.price,
                outcome: "止盈".into(),
                final_r,
                pnl,
            });
        }

        // 半仓出场规则：到 TP1 平一半，剩半仓保持原止损扛到 TP2（不移保本）。
        if tp1_hit && !position.half_closed {
            let tp1_r = (position.tp1 - position.entry).abs() / risk;
            let full_notional = position.notional_usd.unwrap_or(position.entry * position.units);
            let close_side = if position.side == "buy" { "sell".into() } else { "buy".into() };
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
            self.save_checkpoint();
            return Some(TickEvent::Tp1Partial {
                source: self.spec.source.clone(),
                symbol: self.spec.symbol.clone(),
                close_side,
                half_notional_usd: full_notional * 0.5,
                price: self.price,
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
        self.save_checkpoint();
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
        self.save_checkpoint();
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
        self.save_checkpoint();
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

pub async fn run_market(
    state: Arc<tokio::sync::RwLock<MarketState>>,
    client: reqwest::Client,
    signal_tx: tokio::sync::mpsc::UnboundedSender<MarketSignal>,
) {
    loop {
        let spec = { state.read().await.spec.clone() };
        let snapshot = feeds::fetch(&spec, &client).await;
        let (events, new_bar) = {
            let mut market = state.write().await;
            market.apply_snapshot(snapshot)
        };
        for ev in events {
            let _ = signal_tx.send(MarketSignal::Tick(spec.id.clone(), ev));
        }
        if let Some(bar_time) = new_bar {
            let _ = signal_tx.send(MarketSignal::BarClosed(spec.id.clone(), bar_time));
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

    #[test]
    fn checkpoint_persists_plan_and_stream_across_restarts() {
        let path = std::path::PathBuf::from(".trader_data/checkpoints/_test_cp.json");
        let _ = std::fs::remove_file(&path);
        let spec = MarketSpec {
            id: "m_cp".into(), source: "us_stocks".into(), symbol: "NVDA".into(), interval: "5m".into(), active: true,
        };
        {
            let mut m = MarketState::with_checkpoint(spec.clone(), path.clone());
            m.price = 136.0;
            m.atr = 1.0;
            m.apply_plan("震荡区间".into(), 138.0, 134.0, "区间整理".into(), 0.75);
            let ev = StreamEvent { id: 1, t: 1000, phase: "decide".into(), reasoning: String::new(), content: "{\"action\":\"hold\"}".into(), done: true };
            m.stream_cur = Some(ev.clone());
            m.stream_log.push(ev);
            m.save_checkpoint();
        }
        let cp_loaded = config::load_json::<MarketCheckpoint>(&path).expect("load checkpoint");
        assert_eq!(cp_loaded.stream_log.len(), 1);
        let restored = MarketState::with_checkpoint(spec, path.clone());
        assert_eq!(restored.plan.as_ref().map(|p| p.cycle.as_str()), Some("震荡区间"));
        assert_eq!(restored.stream_log.len(), 1);
        assert_eq!(restored.stream_cur.as_ref().map(|s| s.id), Some(1));
        let _ = std::fs::remove_file(path);
    }
}
