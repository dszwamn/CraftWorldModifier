//! Only these three effects from the supplied 0.4.0 weather package are allowed.
use super::{native_call, special_weather, valid_ptr, LocalWeather, Result, STALE};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Tornado,
    Fireball,
    Lightning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tornado {
    object: u32,
    transform: u32,
    serial: u32,
}

impl LocalWeather {
    /// Read-only availability check for a local installation. No factory calls.
    pub fn definitions(&self) -> (bool, bool) {
        let exists = |id| {
            self.check().is_ok() && special_weather::find_item_definition(&self.proc, id).is_ok()
        };
        (exists("tornado"), exists("primal_lava_golem_fireball"))
    }
    fn identity(&self, obj: u32) -> Option<Tornado> {
        let p = &self.proc;
        if !valid_ptr(obj) || p.read_u32(obj).ok()?.checked_sub(p.base) != Some(0xc8677c) {
            return None;
        }
        let transform = p.read_u32(obj + 0x28).ok()?;
        if !valid_ptr(transform) || p.read_u32(transform + 4).ok()? != obj {
            return None;
        }
        let serial = p.read_u32(transform + 0x7c).ok()?;
        if serial == 0 || serial == u32::MAX {
            return None;
        }
        Some(Tornado {
            object: obj,
            transform,
            serial,
        })
    }
    pub fn alive(&self, t: Tornado) -> Result<bool> {
        self.check()?;
        Ok(self.identity(t.object) == Some(t))
    }
    fn in_map(&self, col: i32, row: i32) -> bool {
        (0..self.binding.width).contains(&col) && (0..self.binding.height).contains(&row)
    }
    // Convert map cells to the placement helper's legacy 16-pixel units.
    // Only the transformation helper uses those units, not the factory.
    pub fn settle(&self, t: Tornado, col: i32, row: i32) -> Result<()> {
        if !self.in_map(col, row) {
            return Err("龙卷风起点超出地图。".into());
        }
        let _frame = self.proc.pause()?;
        if !self.alive(t)? {
            return Err("这股龙卷风已消失或编号变化。".into());
        }
        let unit = |x: i32| {
            ((x as f32 + 0.5) * self.binding.cell as f32 / crate::layout_consts::TILE_PX).round()
                as i32
        };
        special_weather::place_tornado_at_position(&self.proc, t.object, unit(col), unit(row))?;
        let x = self.proc.read_f32(t.transform + 0x1c)?;
        let y = self.proc.read_f32(t.transform + 0x20)?;
        let cell = self.binding.cell as f32;
        if !x.is_finite()
            || !y.is_finite()
            || (x / cell).floor() != col as f32
            || (y / cell).floor() != row as f32
        {
            return Err("龙卷风已创建，但无法核实放置位置，请查看游戏。".into());
        }
        Ok(())
    }
    pub fn event(&self, kind: Hazard, col: i32, row: i32) -> Result<Option<Tornado>> {
        self.check()?;
        if !self.in_map(col, row) {
            return Err("天气落点超出地图。".into());
        }
        match kind {
            Hazard::Lightning => {
                if super::read_climate_type(&self.proc)? == 0 {
                    return Err("寒冷气候下天空闪光未就绪。".into());
                }
                native_call::trigger_sky_flash(self)?;
            }
            Hazard::Tornado => {
                let obj = special_weather::spawn_tornado_at(&self.proc, col, row)?;
                self.check()?;
                let t = self
                    .identity(obj)
                    .ok_or("未核实新的龙卷风编号，请先查看游戏，勿重复生成。")?;
                self.settle(t, col, row)?;
                return Ok(Some(t));
            }
            Hazard::Fireball => self.cast_rain_ball(col, row)?,
        }
        self.check().map_err(|_| STALE.to_string())?;
        Ok(None)
    }
}
