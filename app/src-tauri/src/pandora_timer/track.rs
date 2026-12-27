//! A detached countdown advances only by a drop between two observations.
//! No wall-clock extrapolation and no catching up through a zero crossing.
#[cfg(test)]
use serde::Serialize;
#[cfg(test)]
use serde_json::{json, Value};
pub(crate) const MAX: f64 = 604800.;
pub(crate) fn remaining(target: f64, before: f64, after: f64) -> f64 {
    let left = target - (before - after);
    // A decimal such as 1.1 - 1.0 can straddle the last bit of 0.1.
    if left <= f64::EPSILON * before.max(target) * 2.0 {
        0.
    } else {
        left
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Track {
    pub(crate) target: f64,
    first: f64,
    last: f64,
    pub(crate) drop: f64,
    pub(crate) advanced: f64,
    pub(crate) elapsed: f64,
    pub(crate) holds: usize,
    pub(crate) unchanged: usize,
}
#[cfg(test)]
impl Track {
    pub(crate) fn new(target: f64, first: f64) -> Result<Self, &'static str> {
        if !(0.1..=MAX).contains(&target) || !(0.0..=MAX).contains(&first) || first == 0. {
            return Err("起始读数或保持目标越界");
        }
        Ok(Self {
            target,
            first,
            last: first,
            drop: 0.,
            advanced: first,
            elapsed: 0.,
            holds: 0,
            unchanged: 0,
        })
    }
    pub(crate) fn advance(&mut self, seconds: f64) -> Result<(), &'static str> {
        if !(0.0..=MAX).contains(&seconds) {
            return Err("读数未确认");
        }
        if seconds == 0. {
            return Err("读数已到零");
        }
        if seconds > self.last {
            return Err("读数回升，可能已重新计时");
        }
        let next = remaining(self.target, self.last, seconds);
        if next == 0. {
            return Err("目标会在两次读数间归零");
        }
        self.drop = self.last - seconds;
        self.advanced = next;
        self.elapsed = self.first - seconds;
        if self.drop == 0. {
            self.unchanged += 1;
        } else {
            self.holds += 1;
        }
        self.last = seconds;
        Ok(())
    }
}

#[cfg(test)]
fn replay(target: f64, readings: &[f64]) -> Result<Value, &'static str> {
    if !(2..=96).contains(&readings.len()) || readings.iter().any(|v| !(-1.0..=MAX).contains(v)) {
        return Err("请输入 2 至 96 个连续读数，每项最多 604800 秒");
    }
    let mut state = Track::new(target, readings[0])?;
    let mut rows = vec![json!({"seconds":readings[0],"advanced":readings[0],"held":target})];
    let mut reason = None;
    for &n in &readings[1..] {
        if let Err(e) = state.advance(n) {
            let zero = n > 0. && n <= state.last && remaining(target, state.last, n) == 0.;
            rows.push(json!({"seconds":n,"advanced":zero.then_some(0.),"held":null}));
            reason = Some(e);
            break;
        }
        rows.push(json!({"seconds":n,"advanced":state.advanced,"held":target}));
    }
    Ok(
        json!({"ok":true,"read_only":true,"applied":false,"live":false,"lock_active":false,
        "track":state,"readings":readings.len(),"restore":rows.last().unwrap()["seconds"],"rows":rows,"reason":reason}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_replay_ends_at_first_discontinuity() {
        let trial = replay(3., &[100., 99.5, 99.5, 98., 97.]).unwrap();
        assert_eq!(trial["track"]["holds"], 3);
        assert_eq!(trial["track"]["unchanged"], 1);
        assert_eq!(trial["track"]["elapsed"], 3.);
        assert_eq!(trial["rows"][3]["advanced"], 1.5);
        assert_eq!(trial["restore"], 97.);
        assert_eq!(trial["lock_active"], false);
        assert!(trial["reason"].is_null());
        for n in [0., -1., 100., 96., 95.] {
            let replayed = replay(3., &[100., 99., n, 88.]).unwrap();
            assert_eq!(replayed["rows"].as_array().unwrap().len(), 3);
            assert_eq!(replayed["track"]["holds"], 1);
            assert_eq!(replayed["restore"], n);
            assert!(replayed["rows"][2]["held"].is_null());
            assert!(replayed["reason"].is_string());
        }
        assert!(replay(0.1, &[1., 0.9]).unwrap()["rows"][1]["held"].is_null());
        assert!(replay(0.1, &[1., 0.90001]).unwrap()["reason"].is_null());
        assert!(replay(0.1, &[MAX, MAX + 1.]).is_err());
        assert!(replay(0.1, &[1., f64::NAN]).is_err());
        assert!(replay(0.1, &[1.; 97]).is_err());
        assert!(replay(0., &[1., 0.]).is_err());
        assert!(replay(5., &[]).is_err());
    }
}
