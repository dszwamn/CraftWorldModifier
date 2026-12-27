//! A hold starts only after three decreasing readings of the same generator.
//! No extrapolation from wall time. A reset invalidates the entire hold.
use super::{inspect, track::MAX, write_paused};
use crate::world_session::World;
use ctw_memory::{LiveProcess, MemorySource};
use serde_json::Value;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sample {
    generator: u32,
    serial: Option<u32>,
    pub(crate) seconds: f32,
}

impl Sample {
    fn parse(raw: &Value, pid: u32) -> Result<Self> {
        if raw["ok"] != true || raw["pid"] != pid || !super::measurement(raw) {
            return Err("未识别唯一的潘多拉生成器，已停止".into());
        }
        if raw["chest_count"] != 0 || raw["chest_exists"] != false {
            return Err("已有潘多拉盒子或盒子状态未知，已停止".into());
        }
        let generator = raw["spawner"]
            .as_str()
            .and_then(|v| v.strip_prefix("0x"))
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .filter(|v| ctw_game::valid_runtime_pointer(*v as i32) && v % 4 == 0)
            .ok_or("生成器标识无效")?;
        let seconds = raw["countdown_seconds"]
            .as_f64()
            .filter(|v| (0.1..=MAX).contains(v))
            .ok_or("倒计时已过期或读数无效")? as f32;
        if raw["can_set_timer"] == false {
            return Err("当前不是可锁定的倒计时阶段".into());
        }
        let serial = raw["generator_serial"]
            .as_u64()
            .and_then(|s| u32::try_from(s).ok());
        if raw["build"] == ctw_memory::STEAM_27594712
            && serial.is_none_or(|v| v == 0 || v == u32::MAX)
        {
            return Err("缺少生成器编号".into());
        }
        Ok(Self {
            generator,
            serial,
            seconds,
        })
    }
    pub(crate) fn read(world: &World, p: &mut LiveProcess) -> Result<Self> {
        world.check(p)?;
        let raw = crate::read_pandora_status(p);
        world.check(p)?;
        Self::parse(&raw, world.pid)
    }
    fn follows(&self, previous: Self) -> Result<()> {
        if previous.generator != self.generator || previous.serial != self.serial {
            return Err("潘多拉生成器已切换".into());
        }
        if self.seconds > previous.seconds {
            return Err("倒计时回升，已停止".into());
        }
        Ok(())
    }
}

pub(crate) fn prepare(mut read: impl FnMut() -> Result<Sample>) -> Result<Sample> {
    let mut prev = read()?;
    for _ in 1..3 {
        let now = read()?;
        now.follows(prev)?;
        if now.seconds >= prev.seconds {
            return Err("需要无盒且连续递减的三个读数，请在计时恢复后重试".into());
        }
        if now.seconds <= prev.seconds - now.seconds {
            return Err("倒计时即将归零，未启用锁定".into());
        }
        prev = now;
    }
    Ok(prev)
}

// A slow scan must not result in acting on a generator which reset before
// the existing checked timer operation acquired the game pause.
fn apply<M: MemorySource>(memory: &mut M, table: u32, hold: Sample, sample: Sample) -> Result<()> {
    sample.follows(hold)?;
    let seconds = inspect(memory, hold.generator, table).ok_or("生成器已失效")?;
    if seconds < 0.1 || seconds > sample.seconds {
        return Err("计时已结束或重置，未继续锁定".into());
    }
    if seconds == hold.seconds {
        return Ok(());
    }
    write_paused(memory, hold.generator, table, hold.seconds)
        .map(|_| ())
        .map_err(|e| e.message)
}

pub(crate) fn maintain(
    world: &World,
    p: &mut LiveProcess,
    hold: Sample,
    sample: Sample,
) -> Result<()> {
    sample.follows(hold)?;
    world.check(p)?;
    let (table, _) = super::runtime::tables(p.base, p.read_only_build())?;
    let _pause = p.suspend().map_err(|e| e.to_string())?;
    world.check(p)?;
    if p.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        let frame = super::runtime::capture(p, Some(&world.token))?;
        frame.countdown()?;
        if Some(frame.generator_serial) != hold.serial
            || frame.address != hold.generator
            || frame.seconds > sample.seconds
        {
            return Err("生成器或当前轮次已变化，已停止锁定".into());
        }
    }
    apply(p, table, hold, sample)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;
    use serde_json::json;
    const TABLE: u32 = 0x400000;
    const SOURCE: u32 = 0x100000;
    fn raw(seconds: f64) -> Value {
        json!({"ok":true,"pid":123,"read_only":true,"chest_exists":false,"chest_count":0,
            "spawner":"0x100000","countdown_seconds":seconds})
    }
    fn sample(seconds: f32) -> Sample {
        Sample {
            generator: SOURCE,
            serial: None,
            seconds,
        }
    }
    fn feed(rows: &[Value]) -> Result<Sample> {
        let mut seq = rows.iter();
        prepare(|| Sample::parse(seq.next().unwrap(), 123))
    }
    fn clock(seconds: f32) -> MockMemory {
        let mut m = MockMemory::new();
        m.map(SOURCE, TABLE.to_le_bytes().to_vec());
        m.map(
            SOURCE + super::super::TIMER_OFFSET,
            seconds.to_le_bytes().to_vec(),
        );
        m
    }
    #[test]
    fn requires_same_generator_and_three_falling_samples() {
        assert_eq!(feed(&[raw(30.), raw(29.), raw(28.)]), Ok(sample(28.)));
        for values in [
            [20., 20., 19.],
            [20., 19., 19.],
            [20., 19., 20.],
            [20., 18., 2.],
            [20., 19., 0.],
            [20., 19., -1.],
        ] {
            assert!(feed(&values.map(raw)).is_err());
        }
        for (k, v) in [
            ("spawner", json!("0x200000")),
            ("spawner", json!("0x1")),
            ("ok", json!(false)),
            ("pid", json!(456)),
            ("chest_exists", json!(true)),
            ("chest_count", json!(1)),
            ("chest_count", Value::Null),
            ("countdown_seconds", json!(604801)),
        ] {
            let mut bad = raw(18.);
            bad[k] = v;
            assert!(feed(&[raw(20.), raw(19.), bad]).is_err(), "{k}");
        }
    }
    #[test]
    fn existing_box_stops_before_second_read() {
        let mut row = raw(1800.);
        row["chest_exists"] = json!(true);
        row["chest_count"] = json!(1);
        assert!(feed(&[row]).unwrap_err().contains("盒子"));
    }
    #[test]
    fn repeated_hold_rechecks_the_timer_and_preserves_other_generators() {
        let hold = feed(&[raw(60.), raw(59.), raw(58.)]).unwrap();
        let mut memory = clock(57.);
        for new in [57., 56., 58.] {
            memory
                .write(SOURCE + super::super::TIMER_OFFSET, &f32::to_le_bytes(new))
                .unwrap();
            apply(&mut memory, TABLE, hold, sample(new)).unwrap();
            assert_eq!(inspect(&memory, SOURCE, TABLE), Some(58.));
        }
        for new in [0., -1., 57.5, 1800.] {
            let mut m = clock(new);
            assert!(apply(&mut m, TABLE, hold, sample(57.)).is_err());
            assert_eq!(inspect(&m, SOURCE, TABLE), Some(new));
        }
        let mut m = clock(56.);
        assert!(apply(
            &mut m,
            TABLE,
            hold,
            Sample {
                generator: SOURCE + 256,
                serial: None,
                seconds: 56.
            }
        )
        .is_err());
        assert!(apply(&mut m, TABLE, hold, sample(59.)).is_err());
        assert!(apply(&mut m, TABLE + 1, hold, sample(56.)).is_err());
        assert_eq!(inspect(&m, SOURCE, TABLE), Some(56.));
    }
}
