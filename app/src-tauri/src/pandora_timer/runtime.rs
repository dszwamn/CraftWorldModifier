//! Read the active world's registered Pandora behaviours. The generator owns
//! the next countdown. Each existing chest already owns a separate event list.
use super::{inspect, read_u32, valid_chest};
use ctw_game::valid_runtime_pointer;
use ctw_memory::{LiveProcess, MemorySource, STEAM_27501645, STEAM_27594712};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const GAME_OBJECTS: u32 = 0xe90548;
const GENERATOR: u32 = 0xc74724;
const CHEST: u32 = 0xc74594;
const WORLD_CHANGED: &str = "潘多拉所在世界已变化，请刷新";
type Result<T> = std::result::Result<T, String>;

pub(crate) fn immediate(build: Option<u32>) -> bool {
    matches!(build, Some(STEAM_27501645 | STEAM_27594712))
}
pub(crate) fn tables(base: u32, build: Option<u32>) -> Result<(u32, u32)> {
    let (generator, chest) = match build {
        Some(STEAM_27594712) => (GENERATOR, CHEST),
        Some(STEAM_27501645) => (0xc73708, 0xc73578),
        Some(_) => return Err("此版本未匹配潘多拉生成器，请检查当前游戏版本".into()),
        None => (
            crate::PANDORA_SPAWNER_VTABLE_RVA,
            crate::PANDORA_CHEST_VTABLE_RVA,
        ),
    };
    Ok((
        base.checked_add(generator).ok_or("生成器地址无效")?,
        base.checked_add(chest).ok_or("盒子地址无效")?,
    ))
}

fn word(p: &impl MemorySource, a: u32) -> Result<u32> {
    read_u32(p, a).ok_or_else(|| "对象信息不可读，请刷新".into())
}
fn pointer(p: &impl MemorySource, a: u32) -> Result<u32> {
    let v = word(p, a)?;
    if valid_runtime_pointer(v as i32) && v % 4 == 0 {
        Ok(v)
    } else {
        Err("对象登记无效，请刷新".into())
    }
}
fn members(p: &impl MemorySource, addr: u32, limit: usize) -> Result<Vec<u32>> {
    let header = p.read(addr, 12).map_err(|e| e.to_string())?;
    let decode = |i| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
    let (start, end, capacity) = (decode(0), decode(4), decode(8));
    if start == 0 && end == 0 && capacity == 0 {
        return Ok(Vec::new());
    }
    if !valid_runtime_pointer(start as i32)
        || !valid_runtime_pointer(capacity as i32)
        || start > end
        || end > capacity
        || (start | end | capacity) & 3 != 0
        || (end - start) as usize / 4 > limit
    {
        return Err("游戏对象列表边界无效".into());
    }
    if start == end {
        return Ok(Vec::new());
    }
    let raw = p
        .read(start, (end - start) as usize)
        .map_err(|e| e.to_string())?;
    if p.read(addr, 12).map_err(|e| e.to_string())? != header {
        return Err("游戏对象正在变化，请刷新".into());
    }
    raw.chunks_exact(4)
        .map(|v| {
            let ptr = u32::from_le_bytes(v.try_into().unwrap());
            if valid_runtime_pointer(ptr as i32) && ptr % 4 == 0 {
                Ok(ptr)
            } else {
                Err("游戏对象尚未就绪".into())
            }
        })
        .collect()
}

/// The countdown can elapse while a confirmation dialog is open. A new
/// generator or a restarted countdown must not inherit that confirmation.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Countdown {
    pub generator: u32,
    pub seconds: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    pub address: u32,
    pub table: u32,
    pub seconds: f32,
    pub generator_serial: u32,
    pub searching: bool,
    pub chests: Vec<Chest>,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(crate) struct Chest {
    pub serial: u32,
    pub col: u32,
    pub row: u32,
    pub opening: bool,
}
impl Frame {
    pub(crate) fn phase(&self) -> &'static str {
        if !self.chests.is_empty() {
            "chest"
        } else if self.searching || self.seconds == 0. {
            "spawning"
        } else if self.seconds < 0. {
            "inactive"
        } else {
            "countdown"
        }
    }
    pub(crate) fn countdown(&self) -> Result<()> {
        match self.phase() {
            "countdown" => Ok(()),
            "chest" => Err("地图已有潘多拉盒子，打开后可设置下一轮。现有盒子不会改变".into()),
            "spawning" => Err("潘多拉正在生成盒子，请稍后刷新".into()),
            _ => Err("当前没有可设置的潘多拉倒计时".into()),
        }
    }
    pub(crate) fn check_selection(&self, expected: Option<Countdown>) -> Result<()> {
        self.countdown()?;
        let Some(expected) = expected else {
            return Err("尚未确认目标倒计时，请刷新潘多拉状态".into());
        };
        if expected.generator != self.generator_serial
            || !expected.seconds.is_finite()
            || expected.seconds <= 0.
            || self.seconds > expected.seconds
        {
            return Err("生成器或本轮倒计时已变化，未设置预设".into());
        }
        Ok(())
    }
    pub(crate) fn confirm_countdown(&self, current: &Self) -> Result<()> {
        self.countdown()?;
        current.countdown()?;
        if self.generator_serial != current.generator_serial
            || self.address != current.address
            || self.table != current.table
            || current.seconds > self.seconds
        {
            return Err("潘多拉生成器或倒计时已切换，未提交，请刷新".into());
        }
        Ok(())
    }
    pub(crate) fn status(&self, pid: u32, world: &str) -> Value {
        json!({"ok":true,"read_only":false,"executed":false,"build":STEAM_27594712,"pid":pid,"world_session":world,
          "state":"已读取","verification":"已核对本局登记","phase":self.phase(),"countdown_seconds":self.seconds,
          "spawner":format!("0x{:X}",self.address),"generator_serial":self.generator_serial,
          "chest_count":self.chests.len(),"chest_exists":!self.chests.is_empty(),"chests":self.chests,
          "can_set_next":self.countdown().is_ok(),"can_set_timer":self.countdown().is_ok(),
          "restart_required":false,"event_candidates":[]})
    }
}

fn registered(
    p: &impl MemorySource,
    base: u32,
    world: u32,
    width: u32,
    height: u32,
    cell: u32,
) -> Result<Frame> {
    if !valid_runtime_pointer(world as i32)
        || !(1..=1024).contains(&cell)
        || !(1..=1000).contains(&width)
        || !(1..=1000).contains(&height)
    {
        return Err("地图尺寸尚未确认".into());
    }
    let (table, chest) = tables(base, Some(STEAM_27594712))?;
    let slot = base.checked_add(GAME_OBJECTS).ok_or(WORLD_CHANGED)?;
    let manager = pointer(p, slot)?;
    let entries = members(p, manager + 0x18, 100_000)?;
    let mut generator = None;
    let mut chests = Vec::new();
    let mut unique = BTreeSet::new();
    for &obj in &entries {
        if word(p, obj + 0x6c)? != world {
            continue;
        }
        for component in members(p, obj + 0x80, 1024)? {
            let ty = word(p, component)?;
            if ty != table && ty != chest {
                continue;
            }
            let transform = pointer(p, obj + 0x28)?;
            let serial = word(p, transform + 0x7c)?;
            if serial == 0
                || serial == u32::MAX
                || !unique.insert(serial)
                || pointer(p, component + 0x10)? != obj
                || pointer(p, component + 0x14)? != transform
                || pointer(p, transform + 4)? != obj
                || p.read(obj + 0x78, 6).ok().as_deref() != Some(&[1, 1, 0, 0, 1, 1])
                || p.read(component + 0x40, 3).ok().as_deref() != Some(&[1, 1, 0])
                || p.read(component + 0x1d, 1).ok().as_deref() != Some(&[1])
                || p.read(obj + 0xa6, 2).ok().as_deref() != Some(&[0, 0])
            {
                return Err("潘多拉对象未完成登记或正在离开，请稍后刷新".into());
            }
            if ty == table {
                if generator.is_some() {
                    return Err("本局潘多拉生成器不唯一，未操作".into());
                }
                let seconds = inspect(p, component, table).ok_or("潘多拉计时无效")?;
                let searching = p.read(component + 0x144, 1).map_err(|e| e.to_string())?[0] != 0;
                generator = Some((component, serial, seconds, searching));
            } else {
                let flags = p.read(component + 0x170, 2).map_err(|e| e.to_string())?;
                if !valid_chest(p, component, chest) || flags[0] != 0 || flags[1] > 1 {
                    return Err("潘多拉盒子状态正在变化，未改动预设".into());
                }
                let x = f32::from_bits(word(p, obj + 0x38)?);
                let y = f32::from_bits(word(p, obj + 0x3c)?);
                if !(0.0..(cell * width) as f32).contains(&x)
                    || !(0.0..(cell * height) as f32).contains(&y)
                {
                    return Err("潘多拉盒子坐标不在当前地图".into());
                }
                chests.push(Chest {
                    serial,
                    col: x as u32 / cell,
                    row: y as u32 / cell,
                    opening: flags[1] != 0,
                });
            }
        }
    }
    if pointer(p, slot)? != manager || members(p, manager + 0x18, 100_000)? != entries {
        return Err(WORLD_CHANGED.into());
    }
    let (address, generator_serial, seconds, searching) =
        generator.ok_or("当前地图没有登记潘多拉生成器")?;
    Ok(Frame {
        address,
        table,
        seconds,
        generator_serial,
        searching,
        chests,
    })
}

pub(crate) fn capture(p: &mut LiveProcess, expected: Option<&str>) -> Result<Frame> {
    if p.read_only_build() != Some(STEAM_27594712) {
        return Err("当前游戏版本未匹配登记列表".into());
    }
    let base = p.base;
    let dims = crate::map_dimensions(p, base)?;
    if expected.is_none_or(|t| t != crate::world_session::identity(p.pid, base, dims)) {
        return Err(WORLD_CHANGED.into());
    }
    let cell = word(p, dims.1 + 0x488)?;
    let frame = registered(p, base, dims.1, dims.2 as u32, dims.3 as u32, cell)?;
    if !crate::map_source_unchanged(p, base, dims) {
        return Err(WORLD_CHANGED.into());
    }
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;
    const BASE: u32 = 0x400000;
    const WORLD: u32 = 0x20000000;
    const MANAGER: u32 = 0x22000000;
    const OBJECTS: u32 = 0x23000000;
    const SPAWNER: u32 = 0x31000000;
    const BOX: u32 = 0x32000000;
    const SRC: u32 = 0x33000000;
    const CONTAINER: u32 = 0x34000000;
    fn words(values: &[u32]) -> Vec<u8> {
        values.iter().copied().flat_map(u32::to_le_bytes).collect()
    }
    fn memory(visible: bool) -> MockMemory {
        let mut mem = MockMemory::new();
        let count = if visible { 2 } else { 1 };
        mem.map(BASE + GAME_OBJECTS, words(&[MANAGER]));
        mem.map(
            MANAGER + 0x18,
            words(&[OBJECTS, OBJECTS + count * 4, OBJECTS + 8]),
        );
        mem.map(OBJECTS, words(&[SRC, CONTAINER]));
        for (obj, component, ty, id) in [
            (SRC, SPAWNER, GENERATOR, 12u32),
            (CONTAINER, BOX, CHEST, 13u32),
        ] {
            let transform = obj + 0x1000;
            let members = obj + 0x2000;
            mem.map(obj, vec![0; 0x100]);
            mem.map(component, vec![0; 0x190]);
            mem.map(transform, vec![0; 128]);
            mem.map(members, words(&[component]));
            for (a, x) in [
                (obj + 0x6c, WORLD),
                (obj + 0x28, transform),
                (obj + 0x38, 8370f32.to_bits()),
                (obj + 0x3c, 3090f32.to_bits()),
                (component, BASE + ty),
                (component + 0x10, obj),
                (component + 0x14, transform),
                (transform + 4, obj),
                (transform + 0x7c, id),
            ] {
                mem.write(a, &x.to_le_bytes()).unwrap();
            }
            mem.write(obj + 0x80, &words(&[members, members + 4, members + 4]))
                .unwrap();
            mem.write(obj + 0x78, &[1, 1, 0, 0, 1, 1]).unwrap();
            mem.write(component + 0x40, &[1, 1, 0]).unwrap();
            mem.write(component + 0x1d, &[1]).unwrap();
        }
        mem.write(SPAWNER + super::super::TIMER_OFFSET, &1800f32.to_le_bytes())
            .unwrap();
        let talk = 0x36000000;
        mem.write(BOX + 0x148, &words(&[talk])).unwrap();
        mem.write(
            BOX + 0x158,
            &words(&[super::super::CHEST_TALK.len() as u32, 31]),
        )
        .unwrap();
        mem.map(talk, b"pandora_chest_talk_\0".to_vec());
        mem
    }
    fn frame(m: &MockMemory) -> Result<Frame> {
        registered(m, BASE, WORLD, 230, 100, 60)
    }
    #[test]
    fn preset_selection_must_still_describe_a_running_countdown() {
        let now = frame(&memory(false)).unwrap();
        let mut request = Countdown {
            generator: now.generator_serial,
            seconds: now.seconds,
        };
        assert!(now.check_selection(None).is_err());
        assert!(now.check_selection(Some(request)).is_ok());
        request.seconds += 15.;
        assert!(now.check_selection(Some(request)).is_ok());
        assert!(frame(&memory(true))
            .unwrap()
            .check_selection(Some(request))
            .is_err());
        request.generator += 1;
        assert!(now.check_selection(Some(request)).is_err());
        request.generator -= 1;
        for n in [0., -1., now.seconds - 10., f32::NAN, f32::INFINITY] {
            request.seconds = n;
            assert!(now.check_selection(Some(request)).is_err());
        }
    }

    #[test]
    fn current_generator_and_chest_use_different_registrations() {
        let m = memory(true);
        let current = frame(&m).unwrap();
        assert_eq!(current.phase(), "chest");
        assert!(current.countdown().is_err());
        assert_eq!(
            current.chests,
            vec![Chest {
                serial: 13,
                col: 139,
                row: 51,
                opening: false
            }]
        );
        assert_eq!(current.generator_serial, 12);
        let mut m = memory(false);
        let previous = m.snapshot();
        let reads = frame(&m).unwrap();
        assert_eq!(reads.phase(), "countdown");
        reads.countdown().unwrap();
        let slot = super::super::TIMER_OFFSET;
        assert_eq!(reads.table, BASE + GENERATOR);
        let (before, after) =
            super::super::write_paused(&mut m, reads.address, reads.table, 41.5).unwrap();
        assert_eq!((before, after), (1800., 41.5));
        assert_eq!(frame(&m).unwrap().seconds, 41.5);
        super::super::write_paused(&mut m, reads.address, reads.table, before).unwrap();
        assert_eq!(previous, m.snapshot());
        m.write(SPAWNER + 0x144, &[1]).unwrap();
        assert!(frame(&m).unwrap().countdown().is_err());
        m.write(SPAWNER + 0x144, &[0]).unwrap();
        for n in [-1., 0.] {
            m.write(SPAWNER + slot, &f32::to_le_bytes(n)).unwrap();
            assert!(frame(&m).unwrap().countdown().is_err());
        }
    }
    #[test]
    fn stale_chest_and_duplicate_generator_are_not_an_empty_world() {
        for (address, value) in [
            (BOX + 0x10, SRC),
            (BOX + 0x14, SRC + 0x1000),
            (CONTAINER + 0x1000 + 0x7c, 12),
            (BOX + 0x158, 512),
            (SPAWNER, BASE + 0xc73708),
            (BOX, BASE + GENERATOR),
            (MANAGER + 0x1c, OBJECTS + 60),
            (SRC + 0x6c, WORLD + 8),
        ] {
            let mut m = memory(true);
            m.write(address, &value.to_le_bytes()).unwrap();
            assert!(frame(&m).is_err(), "0x{address:X}");
        }
    }
    #[test]
    fn countdown_hold_requires_serial_and_fresh_selection() {
        let f = frame(&memory(false)).unwrap();
        let mut raw = f.status(7, "world");
        assert!(super::super::measurement(&raw));
        assert_eq!(raw["can_set_next"], true);
        raw["executed"] = json!(true);
        assert!(!super::super::measurement(&raw));
        assert_eq!(
            tables(BASE, Some(STEAM_27501645)).unwrap(),
            (BASE + 0xc73708, BASE + 0xc73578)
        );
        assert!(immediate(Some(STEAM_27594712)));
        assert!(immediate(Some(STEAM_27501645)));
        assert!(!immediate(None));
        assert!(tables(BASE, Some(99999999)).is_err());
        assert!(tables(u32::MAX, Some(STEAM_27594712)).is_err());
    }
    #[test]
    #[ignore = "Use the installed XML only as input. Writes are confined to a new tempdir."]
    fn installed_events_round_trip_on_staged_copy() {
        use crate::pandora_file::{apply_checked, inspect, restore};
        use std::fs;
        let original_path =
            std::path::PathBuf::from(std::env::var_os("CTW_PANDORA_SAMPLE").unwrap());
        let original = fs::read(&original_path).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pandora_events.xml");
        fs::write(&path, &original).unwrap();
        let journal = dir.path().join("override.json");
        let old = frame(&memory(false)).unwrap();
        let new = frame(&memory(true)).unwrap();
        let result = apply_checked(&path, &journal, "treasure_found", || {
            old.confirm_countdown(&new)
        });
        assert!(result.unwrap_err().contains("已有潘多拉盒子"));
        assert!(!journal.exists());
        assert_eq!(fs::read(&path).unwrap(), original);
        for target in ["treasure_found", "miner_luck#2"] {
            let mut next = old.clone();
            next.seconds -= 0.05;
            apply_checked(&path, &journal, target, || old.confirm_countdown(&next)).unwrap();
            assert_eq!(
                inspect(&journal).unwrap(),
                ("active", Some(target.to_string()))
            );
            let patched = fs::read_to_string(&path).unwrap();
            let doc = roxmltree::Document::parse(&patched).unwrap();
            let mut keys = Vec::new();
            let mut counts = std::collections::BTreeMap::new();
            for n in doc.root_element().children().filter(|n| n.is_element()) {
                let key = n.tag_name().name();
                let index = counts.entry(key).or_insert(0);
                *index += 1;
                if n.attribute("weight") == Some("1") {
                    keys.push(if *index == 1 {
                        key.to_string()
                    } else {
                        format!("{key}#{index}")
                    });
                    assert_eq!(n.attribute("place"), Some("all"));
                    assert_eq!(n.attribute("include"), None);
                    assert_eq!(n.attribute("exclude"), None);
                } else {
                    assert_eq!(n.attribute("weight"), Some("0"));
                }
            }
            assert_eq!(keys, [target]);
            assert!(restore(&journal).unwrap());
            assert_eq!(fs::read(&path).unwrap(), original);
            assert_eq!(inspect(&journal).unwrap(), ("ready", None));
            eprintln!(
                "XML copy: {target} selected once, restored {} bytes",
                original.len()
            );
        }
        assert_eq!(fs::read(&original_path).unwrap(), original);
    }
    #[test]
    fn pending_preset_refuses_new_boxes_and_restarted_rounds() {
        let previous = frame(&memory(false)).unwrap();
        let mut now = previous.clone();
        now.seconds -= 5.0;
        previous.confirm_countdown(&now).unwrap();
        assert!(now.confirm_countdown(&previous).is_err());
        assert!(previous
            .confirm_countdown(&frame(&memory(true)).unwrap())
            .is_err());
        now.generator_serial += 1;
        assert!(previous.confirm_countdown(&now).is_err());
        now.generator_serial -= 1;
        now.address += 4;
        assert!(previous.confirm_countdown(&now).is_err());
    }
}
