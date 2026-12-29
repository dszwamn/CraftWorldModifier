//! Single-player Craft The World, Steam 27594712. The original item is only
//! the projectile shell. Ask the built-in spell to generate the flight too.
//! Verify a new lava-golem projectile at two positions before counting it.
use super::{native_call, special_weather, valid_ptr, LocalWeather, Result, STALE};
use crate::mem::LiveProcess;
use std::{
    collections::HashSet,
    thread,
    time::{Duration, Instant},
};

const FIREBALL: &str = "primal_lava_golem_fireball";
const VT: u32 = 0xc65304;
const LIST_CHANGED: &str = "场景对象已更新，无法确认火球轨迹。";
const UNCONFIRMED: &str = "未能确认新火球向目标下落，已停止后续火雨。";
const WRONG_BUILD: &str = "本局火雨的施法数据不匹配，未触发火雨。";
const MANAGER: u32 = 0xe90548;
const MAX_OBJECTS: u32 = 100_000;
const HEIGHT: i32 = 8;
pub(super) const CAST_RVA: u32 = 0x26e150;
#[derive(Clone, Copy, Debug)]
pub(super) struct Flight {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub duration: f32,
}
impl Flight {
    fn new(col: i32, row: i32, w: i32, h: i32, cell: i32) -> Result<Self> {
        if !(1..=1000).contains(&w)
            || !(2..=1000).contains(&h)
            || !(0..w).contains(&col)
            || !(1..h).contains(&row)
            || !(1..=1024).contains(&cell)
        {
            return Err("请选择第 1 行及以下的火雨落点，顶部需要留出下落空间。".into());
        }
        let center = |i: i32| (i as f32 + 0.5) * cell as f32;
        // Same vertical path as the lava golem. Game coordinates are pixels.
        // A short path still gets enough flight time to see the trail.
        let from = [center(col), center((row - HEIGHT).max(0))];
        let to = [center(col), center(row)];
        Ok(Self {
            from,
            to,
            duration: ((to[1] - from[1]) / 450.).clamp(1.6, 2.4),
        })
    }
    fn matches(&self, s: Sample) -> bool {
        s.serial != 0
            && s.serial != u32::MAX
            && (s.to[0] - self.to[0]).abs() < 0.5
            && (s.to[1] - self.to[1]).abs() < 0.5
            && (s.x - self.from[0]).abs() < 1.
            && s.y >= self.from[1] - 1.
            && s.y <= self.to[1] + 0.5
            && s.remaining > 0.
            && s.remaining <= self.duration + 0.01
    }
    fn falling(&self, prior: Sample, next: Sample) -> bool {
        self.matches(prior)
            && self.matches(next)
            && prior.serial == next.serial
            && next.remaining < prior.remaining
            && next.y > prior.y + 0.01
    }
}
#[derive(Clone, Copy)]
struct Sample {
    serial: u32,
    x: f32,
    y: f32,
    to: [f32; 2],
    remaining: f32,
}
fn word(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}
fn scalar(b: &[u8], off: usize) -> f32 {
    f32::from_bits(word(b, off))
}
fn ptr(v: u32) -> bool {
    valid_ptr(v) && v % 4 == 0 && v < 0xfffff000
}

// Only inspect the current scene's registered game objects. Ignore recycled
// addresses and already present projectiles rather than claiming a false hit.
fn members(p: &LiveProcess) -> Result<(u32, Vec<u32>)> {
    let mgr = p.read_u32(p.base + MANAGER)?;
    if !ptr(mgr) {
        return Err(LIST_CHANGED.into());
    }
    let hdr = p.read_bytes(mgr + 0x18, 12)?;
    let (begin, end, cap) = (word(&hdr, 0), word(&hdr, 4), word(&hdr, 8));
    if ![begin, end, cap].into_iter().all(ptr)
        || end <= begin
        || end > cap
        || end - begin > MAX_OBJECTS * 4
    {
        return Err(LIST_CHANGED.into());
    }
    let buf = p.read_bytes(begin, (end - begin) as usize)?;
    if p.read_bytes(mgr + 0x18, 12)? != hdr || p.read_u32(p.base + MANAGER)? != mgr {
        return Err(LIST_CHANGED.into());
    }
    let list = buf.chunks_exact(4).map(|x| word(x, 0)).collect::<Vec<_>>();
    if list.iter().any(|v| !ptr(*v)) {
        return Err(LIST_CHANGED.into());
    }
    Ok((mgr, list))
}

impl LocalWeather {
    fn flight_sample(&self, obj: u32, item: u32) -> Option<Sample> {
        let p = &self.proc;
        if !ptr(obj) || p.read_u32(obj).ok()?.checked_sub(p.base) != Some(VT) {
            return None;
        }
        let f = p.read_bytes(obj, 0x23c).ok()?;
        let transform = word(&f, 0x28);
        if word(&f, 0).checked_sub(p.base) != Some(VT)
            || !ptr(transform)
            || word(&f, 0x6c) != self.binding.world
            || word(&f, 0x164) != item
            || f[0xa6] != 0
            || f[0x224] != 0
        {
            return None;
        }
        let t = p.read_bytes(transform, 0x80).ok()?;
        if word(&t, 4) != obj || p.read_u32(obj + 0x28).ok()? != transform {
            return None;
        }
        Some(Sample {
            serial: word(&t, 0x7c),
            x: scalar(&t, 0x1c),
            y: scalar(&t, 0x20),
            to: [scalar(&f, 0x22c), scalar(&f, 0x230)],
            remaining: scalar(&f, 0x228),
        })
    }
    fn verify_flight_definition(&self) -> Result<u32> {
        self.check()?;
        let p = &self.proc;
        let spell = p.base.checked_add(CAST_RVA).ok_or(WRONG_BUILD)?;
        // Build-specific, relocation-independent pieces of the native spell.
        if p.read_bytes(spell, 6)? != [0x55, 0x8b, 0xec, 0x6a, 0xff, 0x68]
            || p.read_bytes(spell + 0x179, 8)? != [0xf3, 0x0f, 0x11, 0x83, 0x28, 2, 0, 0]
            || p.read_bytes(spell + 0x1b4, 10)?
                != [0xe8, 0x97, 0x42, 0x33, 0, 0x83, 0xc4, 4, 0xb0, 1]
        {
            return Err(WRONG_BUILD.into());
        }
        special_weather::find_item_definition(p, FIREBALL)
    }
    /// Read-only availability probe for the current scene.
    pub fn fire_rain_ready(&self) -> Result<usize> {
        let _ = self.verify_flight_definition()?;
        let (_, list) = members(&self.proc)?;
        self.check()?;
        Ok(list.len())
    }
    pub(super) fn cast_rain_ball(&self, col: i32, row: i32) -> Result<()> {
        let b = self.binding;
        let route = Flight::new(col, row, b.width, b.height, b.cell)?;
        let item = self.verify_flight_definition()?;
        let p = &self.proc;
        let (mgr, prior) = members(p)?;
        let prior = prior.into_iter().collect::<HashSet<_>>();
        self.check()?;
        native_call::cast_rain_ball(p, b.world, item, route)?;
        let started = Instant::now();
        let mut candidate = None;
        loop {
            self.check()?;
            match members(p) {
                Ok((live, entries)) => {
                    if live != mgr {
                        return Err(STALE.into());
                    }
                    if let Some((obj, before)) = candidate {
                        if !entries.contains(&obj) {
                            return Err(UNCONFIRMED.into());
                        }
                        let sample = self.flight_sample(obj, item).ok_or(UNCONFIRMED)?;
                        if route.falling(before, sample) {
                            return self.check();
                        }
                        if !route.matches(sample) || sample.serial != before.serial {
                            return Err(UNCONFIRMED.into());
                        }
                    } else {
                        for obj in entries.into_iter().filter(|v| !prior.contains(v)) {
                            if let Some(s) =
                                self.flight_sample(obj, item).filter(|s| route.matches(*s))
                            {
                                if candidate.is_some() {
                                    return Err("同一落点同时出现多个新火球，无法区分。".into());
                                }
                                candidate = Some((obj, s));
                            }
                        }
                    }
                }
                Err(e) if e == LIST_CHANGED => {}
                Err(e) => return Err(e),
            }
            if started.elapsed() >= Duration::from_millis(430) {
                return Err(UNCONFIRMED.into());
            }
            thread::sleep(Duration::from_millis(16));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flight_uses_world_units_and_never_starts_outside_the_map() {
        let f = Flight::new(150, 26, 230, 100, 60).unwrap();
        assert_eq!(f.from, [9030., 1110.]);
        assert_eq!(f.to, [9030., 1590.]);
        assert_eq!(f.duration, 1.6);
        for (col, row) in [(0, 1), (229, 99), (150, 4), (47, 8)] {
            let f = Flight::new(col, row, 230, 100, 60).unwrap();
            assert_eq!(f.from[0], f.to[0]);
            assert!(f.from[1] < f.to[1] && f.from[1] >= 30. && f.to[1] < 6000.);
        }
        for (x, y) in [(-1, 3), (1, -1), (230, 6), (229, 100), (40, 0)] {
            assert!(Flight::new(x, y, 230, 100, 60).is_err())
        }
    }
    #[test]
    fn a_spawn_receipt_or_a_falling_different_object_is_insufficient() {
        let f = Flight::new(10, 20, 230, 100, 60).unwrap();
        let a = Sample {
            serial: 2,
            x: f.from[0],
            y: f.from[1] + 2.,
            remaining: 1.55,
            to: f.to,
        };
        let b = Sample {
            remaining: 1.5,
            y: a.y + 8.,
            ..a
        };
        assert!(f.falling(a, b));
        for other in [
            a,
            Sample {
                remaining: 1.42,
                ..a
            },
            Sample { serial: 3, ..b },
            Sample { y: a.y - 1., ..b },
            Sample { remaining: 2., ..b },
            Sample { to: [0., 0.], ..b },
            Sample { x: a.x + 60., ..b },
            Sample { y: f32::NAN, ..b },
            Sample { remaining: 0., ..b },
        ] {
            assert!(!f.falling(a, other))
        }
    }
}
