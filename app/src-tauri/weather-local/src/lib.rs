//! Typed interface to the local weather-control 0.4.0 implementation.
//! No CLI parsing or caller-supplied game addresses reach the desktop IPC.
mod events;
mod flight;
#[allow(dead_code)]
mod layout_consts;
#[allow(dead_code)]
mod mem;
#[allow(dead_code)]
mod native_call;
#[allow(dead_code)]
mod special_weather;
#[allow(dead_code)]
mod weather;

pub use events::{Hazard, Tornado};
use weather::{read_climate_type, valid_ptr, verified_emitter_vtable, W_SLOT_RVA};
pub const BUILD: u32 = weather::EXPECTED_BUILD;
type Result<T> = std::result::Result<T, String>;
const STALE: &str = "地图、天气或地区已变化，已停止控制。";
const UNREADABLE: &str = "本局天气数据正在切换，请稍后刷新。";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Clear,
    Rain,
    Snow,
    Changing,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Reading {
    pub region: String,
    pub climate: i32,
    pub level: i32,
    pub kind: Kind,
    pub timer: f32,
    pub phase: f32,
    pub forced: i32,
}

// During a sustained storm the game can reset the natural timer every frame.
// The precipitation phase still counts down, including at a constant frame rate.
#[derive(Clone, Copy)]
struct WeatherClock {
    timer: f32,
    phase: f32,
    level: i32,
}
impl WeatherClock {
    fn changed_since(self, prior: Self) -> bool {
        [self, prior]
            .iter()
            .all(|v| v.timer.is_finite() && v.phase.is_finite() && (0..=3).contains(&v.level))
            && (self.timer != prior.timer
                || (self.level != 0 && prior.level != 0 && self.phase != prior.phase))
    }
}
impl Reading {
    pub fn advancing_since(&self, prior: &Self) -> bool {
        let time = |v: &Self| WeatherClock {
            timer: v.timer,
            phase: v.phase,
            level: v.level,
        };
        time(self).changed_since(time(prior))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Binding {
    world: u32,
    cells: u32,
    weather: u32,
    climate: u32,
    width: i32,
    height: i32,
    cell: i32,
}
impl Binding {
    fn read(p: &mem::LiveProcess) -> Result<Self> {
        let read = |rva: u32| p.read_u32(p.base.checked_add(rva).ok_or(STALE)?);
        let world = read(weather::WORLD_SLOT_RVA)?;
        let climate = read(weather::CLIMATE_PTR_RVA)?;
        let weather = read(W_SLOT_RVA)?;
        if ![climate, weather, world]
            .iter()
            .all(|&ptr| valid_ptr(ptr) && ptr % 4 == 0)
            || p.read_u32(weather)?.checked_sub(p.base) != Some(0xc8968c)
            || p.read_u32(weather + 8)?.checked_sub(p.base) != Some(0xc89694)
        {
            return Err(UNREADABLE.into());
        }
        let cells = p.read_u32(world + 0x468)?;
        let width = p.read_i32(world + 0x47c)?;
        let height = p.read_i32(world + 0x480)?;
        let cell = p.read_i32(world + 0x488)?;
        if !valid_ptr(cells)
            || !(1..=1000).contains(&width)
            || !(1..=1000).contains(&height)
            || !(1..=1024).contains(&cell)
        {
            return Err(UNREADABLE.into());
        }
        Ok(Self {
            world,
            cells,
            climate,
            weather,
            width,
            height,
            cell,
        })
    }
}

// No pointer or byte access exposed outside this crate.
pub struct LocalWeather {
    proc: mem::LiveProcess,
    binding: Binding,
}
impl LocalWeather {
    pub fn open(pid: u32, world: u32, cells: u32, expected: u32) -> Result<Self> {
        let proc = mem::LiveProcess::attach(pid)?;
        let binding = Binding::read(&proc)?;
        if (binding.world, binding.cells, binding.weather) != (world, cells, expected) {
            return Err(STALE.into());
        }
        Ok(Self { proc, binding })
    }
    fn check(&self) -> Result<()> {
        if self.binding != Binding::read(&self.proc)? {
            return Err(STALE.into());
        }
        Ok(())
    }
    fn emitters(&self) -> Result<Vec<(u32, Kind)>> {
        let p = &self.proc;
        let wp = self.binding.weather;
        if p.read_i32(wp + 0x14)? == 0 {
            return Ok(Vec::new());
        }
        let mut result = Vec::new();
        for q in weather::particle_ptrs(p, wp)? {
            let kind = match verified_emitter_vtable(p, q) {
                Some(0xc7a6ac) => Kind::Rain,
                Some(0xc7e8d8) => Kind::Snow,
                _ => continue,
            };
            if p.read_bytes(q + 0x48, 1)?.first() == Some(&1) {
                result.push((q, kind));
            }
        }
        Ok(result)
    }
    pub fn read(&self) -> Result<Reading> {
        self.check()?;
        let p = &self.proc;
        let wp = self.binding.weather;
        let climate = read_climate_type(p)?;
        let level = p.read_i32(wp + 0x14)?;
        let forced = p.read_i32(wp + 0x98)?;
        let timer = p.read_f32(wp + 0x0c)?;
        let phase = p.read_f32(wp + 0x10)?;
        if !(0..=2).contains(&climate)
            || !(0..=3).contains(&level)
            || !(0..=3).contains(&forced)
            || !timer.is_finite()
            || !phase.is_finite()
        {
            return Err(UNREADABLE.into());
        }
        let active = self.emitters()?;
        let kind = if level == 0 {
            Kind::Clear
        } else if !active.is_empty() && active.iter().all(|x| x.1 == active[0].1) {
            active[0].1
        } else {
            Kind::Changing
        };
        let region = weather::read_planet_name(p);
        self.check()?;
        Ok(Reading {
            region,
            climate,
            level,
            kind,
            forced,
            timer,
            phase,
        })
    }
    fn set_climate(&self, value: i32) -> Result<()> {
        if read_climate_type(&self.proc)? != value {
            weather::write_climate_type(&self.proc, value)?;
            if read_climate_type(&self.proc)? != value {
                return Err("地区气候未能读回。".into());
            }
        }
        Ok(())
    }
    pub fn climate(&self, value: i32) -> Result<()> {
        let _frame = self.proc.pause()?;
        self.check()?;
        self.set_climate(value)
    }
    fn level(&self, value: i32) -> Result<()> {
        if !(0..=3).contains(&value) {
            return Err(UNREADABLE.into());
        }
        let field = self.binding.weather + 0x98;
        if self.proc.read_i32(field)? != value {
            self.proc.write_i32(field, value)?;
            if self.proc.read_i32(field)? != value {
                return Err("天气强度未能读回。".into());
            }
        }
        Ok(())
    }
    // Keep a stale entry in the emitter pool untouched. Let the game retire
    // the particles and sound, including the transition between snow and rain.
    fn fade(&self) -> Result<()> {
        let p = &self.proc;
        let wp = self.binding.weather;
        if p.read_i32(wp + 0x14)? != 0 {
            let active = self.emitters()?;
            p.write_f32(wp + 0x10, 0.)?;
            for (e, _) in active {
                p.write_bytes(e + 0x49, &[1])?;
                p.write_f32(e + 0x5c, 0.001)?;
                p.write_f32(e + 0x4c, 0.001)?;
            }
        }
        Ok(())
    }
    pub fn sunny(&self, keep: bool) -> Result<()> {
        let _frame = self.proc.pause()?;
        self.check()?;
        let wp = self.binding.weather;
        self.level(0)?;
        if self.proc.read_i32(wp + 0x14)? != 0 {
            self.fade()?
        } else {
            let timer = self.proc.read_f32(wp + 0xc)?;
            if keep && timer < 500. {
                self.proc.write_f32(wp + 0xc, 600.)?
            }
            if !keep && !(20.0..=400.0).contains(&timer) {
                self.proc
                    .write_f32(wp + 0xc, weather::natural_next_timer())?
            }
        }
        Ok(())
    }
    // Band edges are in map cells, using the current world's real tile size.
    pub fn precipitate(&self, snow: bool, level: i32, band: Option<(f32, f32)>) -> Result<bool> {
        if !(1..=3).contains(&level) {
            return Err(UNREADABLE.into());
        }
        if let Some((a, b)) = band {
            if !a.is_finite() || !b.is_finite() || a < 0. || b > self.binding.width as f32 || a >= b
            {
                return Err("雨雪带超出地图。".into());
            }
        }
        let _frame = self.proc.pause()?;
        self.check()?;
        let p = &self.proc;
        let wp = self.binding.weather;
        let want = if snow { Kind::Snow } else { Kind::Rain };
        let active = self.emitters()?;
        let state = p.read_i32(wp + 0x14)?;
        if state != 0 && (state != level || active.iter().any(|q| q.1 != want)) {
            self.level(0)?;
            self.fade()?;
            return Ok(false);
        }
        self.set_climate(if snow { 0 } else { 1 })?;
        self.level(level)?;
        if state == 0 {
            p.write_f32(wp + 0x0c, 0.)?;
            return Ok(false);
        }
        if active.is_empty() {
            return Ok(false);
        }
        if let Some((left, right)) = band {
            let pixels = self.binding.cell as f32;
            for (pointer, _) in active {
                for (field, value) in [
                    (layout_consts::PRECIP_LEFT_X, left * pixels),
                    (layout_consts::PRECIP_RIGHT_X, right * pixels),
                ] {
                    if p.read_f32(pointer + field)? != value {
                        p.write_f32(pointer + field, value)?;
                        if p.read_f32(pointer + field)? != value {
                            return Err("局部范围未能读回。".into());
                        }
                    }
                }
            }
        }
        Ok(true)
    }
    // A one-shot trigger relinquishes the forced strength without cancelling
    // the current event. Held precipitation is faded on release.
    pub fn release(
        &self,
        original: &Reading,
        fade: bool,
        sunny: bool,
        controlled: bool,
    ) -> Result<()> {
        let _frame = self.proc.pause()?;
        self.check()?;
        let p = &self.proc;
        let wp = self.binding.weather;
        let climate = self.set_climate(original.climate);
        if controlled {
            self.level(original.forced)?;
            if fade {
                self.fade()?;
            }
            if p.read_i32(wp + 0x14)? == 0 && (sunny || p.read_f32(wp + 0x0c)? <= 0.) {
                let timer = if original.level == 0 && (1.0..=400.0).contains(&original.timer) {
                    original.timer
                } else {
                    weather::natural_next_timer()
                };
                p.write_f32(wp + 0xc, timer)?;
            }
        }
        climate
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    #[test]
    fn advancing_storm_with_frozen_natural_timer_is_not_a_pause() {
        let prior = WeatherClock {
            timer: 0.9833,
            phase: 10.0,
            level: 3,
        };
        assert!(!prior.changed_since(prior));
        assert!(WeatherClock {
            phase: 9.9833,
            ..prior
        }
        .changed_since(prior));
        let dry = WeatherClock { level: 0, ..prior };
        assert!(!WeatherClock {
            phase: 9.9833,
            ..dry
        }
        .changed_since(dry));
        assert!(WeatherClock { timer: 0.96, ..dry }.changed_since(dry));
        assert!(!WeatherClock {
            timer: f32::NAN,
            ..prior
        }
        .changed_since(prior));
        assert!(!WeatherClock {
            phase: f32::INFINITY,
            ..prior
        }
        .changed_since(prior));
        assert!(!WeatherClock {
            level: 22,
            phase: 9.98,
            ..prior
        }
        .changed_since(prior));
    }
}
