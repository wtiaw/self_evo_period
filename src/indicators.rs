use serde::{Deserialize, Serialize};
use chrono::{Datelike, Duration, TimeZone, Timelike, Utc};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bar {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ema20: Option<f64>,
}

impl Bar {
    pub fn new(time: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> Self {
        Self { time, open, high, low, close, volume, ema20: None }
    }
}

pub fn ema(values: &[f64], period: usize) -> Vec<f64> {
    if values.is_empty() || period == 0 { return Vec::new(); }
    let alpha = 2.0 / (period as f64 + 1.0);
    let mut result = Vec::with_capacity(values.len());
    let mut current = values[0];
    result.push(current);
    for value in &values[1..] {
        current = alpha * *value + (1.0 - alpha) * current;
        result.push(current);
    }
    result
}

pub fn atr(bars: &[Bar], period: usize) -> f64 {
    if bars.len() < 2 || period == 0 { return 0.0; }
    let mut ranges = Vec::with_capacity(bars.len() - 1);
    for pair in bars.windows(2) {
        let previous = pair[0].close;
        let bar = &pair[1];
        ranges.push((bar.high - bar.low).max((bar.high - previous).abs()).max((bar.low - previous).abs()));
    }
    let start = ranges.len().saturating_sub(period);
    ranges[start..].iter().sum::<f64>() / ranges[start..].len() as f64
}

pub fn with_ema(mut bars: Vec<Bar>, period: usize) -> Vec<Bar> {
    let values: Vec<f64> = bars.iter().map(|bar| bar.close).collect();
    let averages = ema(&values, period);
    for (bar, average) in bars.iter_mut().zip(averages) { bar.ema20 = Some(average); }
    bars
}

pub fn split_closed_forming(mut bars: Vec<Bar>, now: i64, interval_seconds: i64) -> (Vec<Bar>, Option<Bar>) {
    bars.sort_by_key(|bar| bar.time);
    let mut closed = Vec::with_capacity(bars.len());
    let mut forming = None;
    for bar in bars {
        if bar.time + interval_seconds <= now { closed.push(bar); } else { forming = Some(bar); }
    }
    (with_ema(closed, 20), forming)
}

pub fn filter_yahoo_stub(bars: impl IntoIterator<Item = Bar>) -> Vec<Bar> {
    bars.into_iter().filter(|bar| {
        let utc = Utc.timestamp_opt(bar.time, 0).single();
        let Some(utc) = utc else { return false };
        let date = utc.date_naive();
        let month = date.month();
        let first_march = date.with_month(3).and_then(|value| value.with_day(1));
        let first_november = date.with_month(11).and_then(|value| value.with_day(1));
        let dst_start = first_march.map(|value| value + Duration::days((7 - value.weekday().num_days_from_sunday()) as i64 % 7 + 7));
        let dst_end = first_november.map(|value| value + Duration::days((7 - value.weekday().num_days_from_sunday()) as i64 % 7));
        let dst = if month > 3 && month < 11 { true } else if month == 3 { dst_start.is_some_and(|value| date >= value) } else if month == 11 { dst_end.is_some_and(|value| date < value) } else { false };
        let local = utc + Duration::hours(if dst { -4 } else { -5 });
        let total_minutes = local.hour() * 60 + local.minute();
        total_minutes >= 9 * 60 + 30 && total_minutes < 16 * 60
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ema_and_atr_are_stable() {
        assert_eq!(ema(&[1.0, 2.0, 3.0], 2), vec![1.0, 1.6666666666666665, 2.5555555555555554]);
        let bars = vec![Bar::new(0, 10.0, 12.0, 9.0, 11.0, 1.0), Bar::new(60, 11.0, 13.0, 10.0, 12.0, 1.0)];
        assert_eq!(atr(&bars, 14), 3.0);
    }

    #[test]
    fn yahoo_filter_removes_closing_stub() {
        let day = Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).single().expect("date").timestamp();
        let bars = vec![Bar::new(day + 13 * 3600 + 29 * 60, 1.0, 1.0, 1.0, 1.0, 1.0), Bar::new(day + 13 * 3600 + 30 * 60, 1.0, 1.0, 1.0, 1.0, 1.0), Bar::new(day + 20 * 3600, 1.0, 1.0, 1.0, 1.0, 1.0)];
        assert_eq!(filter_yahoo_stub(bars).len(), 1);
    }

    #[test]
    fn forming_is_separate_from_closed() {
        let bars = vec![Bar::new(0, 1.0, 1.0, 1.0, 1.0, 1.0), Bar::new(60, 1.0, 1.0, 1.0, 1.0, 1.0)];
        let (closed, forming) = split_closed_forming(bars, 61, 60);
        assert_eq!(closed.len(), 1);
        assert_eq!(forming.map(|bar| bar.time), Some(60));
    }
}
