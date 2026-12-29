//! UI edits must still describe the same world, complete roster and selected
//! row when the backend processes them. Never treat a reused index as a name.
use crate::{dwarf_review, world_session::World, DwarfRow, DwarfScan};
use ctw_game::Game;
use ctw_memory::{LiveProcess, MemorySource};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, String>;
static EDIT: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) mod warehouse;

#[derive(serde::Deserialize,Clone,Debug,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Owner {
    pid: u32,
    world_session: String,
    roster_key: String,
}

impl Owner {
    fn confirm(&self, pid: Option<u32>, world: Option<&str>, key: Option<&str>) -> Result<()> {
        if pid != Some(self.pid)
            || world != Some(self.world_session.as_str())
            || key != Some(self.roster_key.as_str())
            || self.roster_key.len() != 64
        {
            return Err("存档或居民名单已变化，请重新选择居民".into());
        }
        Ok(())
    }
    fn read(&self, p: &mut LiveProcess) -> Result<DwarfScan> {
        let scan = crate::read_dwarves_from(p);
        self.confirm(
            scan.pid,
            scan.world_session.as_deref(),
            scan.roster_key.as_deref(),
        )?;
        if !scan.ok
            || scan.skipped != 0
            || scan.dwarves.is_empty()
            || scan.count != scan.dwarves.len()
        {
            return Err("居民名单不完整，请刷新".into());
        }
        Ok(scan)
    }
    fn run(&self, f: impl FnOnce(&mut LiveProcess, &DwarfScan) -> Result<Value>) -> Value {
        let attempt = || -> Result<Value> {
            let _serial = EDIT.lock().map_err(|_| "居民操作暂不可用")?;
            let world = World::new(self.pid, self.world_session.clone())?;
            let mut p = world.open()?;
            let rows = self.read(&mut p)?;
            let mut receipt = f(&mut p, &rows)?;
            world
                .check(&mut p)
                .and_then(|_| self.read(&mut p).map(|_| ()))
                .map_err(|_| "操作后居民名单已变化，结果请重新核对")?;
            receipt["pid"] = json!(self.pid);
            receipt["world_session"] = json!(self.world_session);
            receipt["roster_key"] = json!(self.roster_key);
            Ok(receipt)
        };
        attempt().unwrap_or_else(|error| json!({"ok":false,"error":error}))
    }
}

fn resident<'a>(scan: &'a DwarfScan, address: &str) -> Result<&'a DwarfRow> {
    let value = crate::parse_address(address)?;
    scan.dwarves
        .iter()
        .find(|row| crate::parse_address(&row.address) == Ok(value))
        .ok_or_else(|| "所选居民已离开，请刷新".into())
}

pub(crate) fn personal_slots(
    owner: Owner,
    address: String,
    expected: Vec<crate::dwarf_spawn::SkillChoice>,
    skills: Vec<crate::dwarf_spawn::SkillChoice>,
    revision: String,
) -> Value {
    owner.run(|p, rows| {
        let expected = crate::skill_slots::canonical(&expected)?;
        let wanted = crate::skill_slots::canonical(&skills)?;
        let worker = crate::parse_address(&resident(rows, &address)?.address)?;
        crate::skill_slots::save(
            p,
            worker,
            &owner.world_session,
            &owner.roster_key,
            &expected,
            &wanted,
            &revision,
        )
    })
}

pub(crate) fn skills(owner: Owner, address: String, skills: Vec<Value>) -> Value {
    owner.run(|p, rows| {
        let worker = resident(rows, &address)?;
        let value = crate::parse_address(&worker.address)?;
        if skills.is_empty() {
            return Err("请选择要调整的技能".into());
        }
        let mut changes = Vec::new();
        let mut ids = BTreeSet::new();
        for row in &skills {
            let id = row["id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("缺少技能编号")?;
            let target = row["value"]
                .as_f64()
                .filter(|v| (0.0..=100000.).contains(v))
                .ok_or("技能目标无效")?;
            let expected = row["expected"].as_f64().ok_or("没有读取到原技能值")?;
            if !ids.insert(id) {
                return Err("同一技能不能重复提交".into());
            }
            changes.push((id, target, expected));
        }
        let base = p.base;
        let mut game = Game::new(p, base);
        let mut written = Vec::new();
        let mut failures = Vec::new();
        for (id, target, expected) in changes {
            match game.write_personal_skill(value, id, target, Some(expected)) {
                Ok(after) => written.push(json!({"id":id,"value":after})),
                Err(error) => {
                    failures.push(json!({"id":id,"error":error}));
                    break;
                }
            }
        }
        Ok(
            json!({"ok":failures.is_empty(),"address":worker.address,"written":written,
          "failures":failures,"readback_ok":failures.is_empty()}),
        )
    })
}

fn equipment_changes(
    slots: &[(String, i32)],
    before: &[(String, i32)],
    catalog: &Value,
) -> Result<BTreeMap<String, i32>> {
    let expected: BTreeMap<_, _> = before.iter().cloned().collect();
    if before.len() != crate::EQUIPMENT_SLOT_META.len()
        || expected.len() != before.len()
        || crate::EQUIPMENT_SLOT_META
            .iter()
            .any(|(key, _, _, _)| !expected.contains_key(*key))
    {
        return Err("请先完整读取八个装备槽".into());
    }
    let mut changes = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (key, value) in slots {
        let old = expected.get(key).ok_or("装备槽无效")?;
        if !seen.insert(key) || *value < -1 {
            return Err("装备槽重复或编号无效".into());
        }
        if old != value {
            changes.insert(key.clone(), *value);
        }
    }
    if changes.is_empty() {
        return Err("装备没有变化".into());
    }
    crate::dwarf_training::validate_equipment(&changes, catalog)?;
    Ok(changes)
}

pub(crate) fn equipment(
    owner: Owner,
    address: String,
    slots: Vec<(String, i32)>,
    expected: Vec<(String, i32)>,
) -> Value {
    owner.run(|p, rows| {
        let worker = resident(rows, &address)?;
        let value = crate::parse_address(&worker.address)?;
        let catalog = if slots.iter().any(|(_, v)| *v >= 0) {
            let c = crate::equipment_catalog_for(p);
            if c["ok"] != true || c["read_only"] == true {
                return Err("无法确认装备目录，请刷新".into());
            }
            c
        } else {
            Value::Null
        };
        let changes = equipment_changes(&slots, &expected, &catalog)?;
        owner.read(p)?;
        let base = p.base;
        let mut game = Game::new(p, base);
        let actual = game.read_equipment_checked(value)?;
        if actual
            .iter()
            .any(|a| !expected.iter().any(|(k, v)| k == a.key && *v == a.value))
        {
            return Err("装备已变化，请重新打开装备编辑".into());
        }
        let pairs = changes
            .iter()
            .map(|(k, v)| (k.as_str(), *v))
            .collect::<Vec<_>>();
        let changed = game.write_equipment(value, &pairs)?;
        let after = game.read_equipment_checked(value)?;
        let mut target: BTreeMap<_, _> = expected.into_iter().collect();
        target.extend(changes);
        if after.len() != target.len()
            || after
                .iter()
                .any(|row| target.get(row.key) != Some(&row.value))
        {
            return Err("装备保存后读回不一致，请刷新居民".into());
        }
        Ok(
            json!({"ok":true,"address":worker.address,"changed":changed,"written":changed.len(),
          "readback_ok":true,"after":target}),
        )
    })
}

fn check_capacity(current: i32, used: usize, goal: i32, expected: Option<i32>) -> Result<()> {
    if !(1..=256).contains(&goal) {
        return Err("背包上限必须在 1 ～ 256 之间".into());
    }
    if expected.is_some_and(|n| n != current) {
        return Err("背包上限已变化，请重新读取".into());
    }
    if (goal as usize) < used {
        return Err(format!("目标上限不能小于已装的 {used} 件物品"));
    }
    Ok(())
}

pub(crate) fn packs(owner: Owner, target: i32, single: Option<(i32, String, i32)>) -> Value {
    owner.run(|p,rows|{
        let small=single.is_some();
        let chosen=if let Some((index,address,expected))=single {
            let worker=resident(rows,&address)?;
            if worker.index!=index{return Err("居民序号已变化，请重新选择".into());}
            vec![(worker,Some(expected))]
        }else{
            rows.dwarves.iter().map(|row|(row,None)).collect()
        };
        let mut subjects=Vec::new();
        for (worker,expected) in &chosen{
            subjects.push((crate::parse_address(&worker.address)?,*expected));
        }
        let base=p.base;
        let mut game=Game::new(p,base);
        let original=change_packs(&mut game,&subjects,target)?;
        let mut changed=Vec::new();
        let mut samples=Vec::new();
        for ((row,_),&before) in chosen.iter().zip(&original){
            if before!=target {samples.push(dwarf_review::Sample::capacity(row,before,target));}
            changed.push(json!({"index":row.index,"name":row.name,"before":before,"after":target}));
        }
        if !samples.is_empty(){
            crate::push_history_verifiable("backpack",
                if small{format!("背包上限 {}",chosen[0].0.name)}else{"批量背包上限".to_owned()},
                if small{original[0].to_string()}else{format!("{} 人",samples.len())},
                if small{target.to_string()}else{format!("设为 {target}")},None,None,
                dwarf_review::target(rows.pid,&samples).unwrap_or_default());
        }
        if small{
            return Ok(json!({"ok":true,"address":chosen[0].0.address,"idx":chosen[0].0.index,
                "count":1,"before":original[0],"after":target,"changed":original[0]!=target,"readback_ok":true}));
        }
        Ok(json!({"ok":true,"target":target,"count":chosen.len(),"changed":changed,"failed":[],"readback_ok":true}))
    })
}

fn change_packs<M: MemorySource>(
    game: &mut Game<'_, M>,
    subjects: &[(u32, Option<i32>)],
    target: i32,
) -> Result<Vec<i32>> {
    if subjects.is_empty() {
        return Err("没有可调整的居民".into());
    }
    let mut ids = BTreeSet::new();
    let mut originals = Vec::new();
    for &(addr, expected) in subjects {
        if !ids.insert(addr) {
            return Err("居民名单重复，未提交背包容量".into());
        }
        let (before, used) = crate::backpack_read::capacity_and_used(game, addr)?;
        check_capacity(before, used, target, expected)?;
        originals.push(before);
    }
    let mut changed = Vec::new();
    let attempt = (|| -> Result<()> {
        for (&(addr, _), &before) in subjects.iter().zip(&originals) {
            let (current, used) = crate::backpack_read::capacity_and_used(game, addr)?;
            check_capacity(current, used, target, Some(before))?;
            if before == target {
                continue;
            }
            let field = addr
                .checked_add(crate::BACKPACK_BASE_CAPACITY)
                .ok_or("背包位置不可读")?;
            changed.push((addr, field, before));
            game.write_i32(field, target)
                .map_err(|_| "背包上限写入失败")?;
            if game.peek_i32(field) != Some(target) {
                return Err("背包上限读回不符".into());
            }
        }
        Ok(())
    })();
    if let Err(problem) = attempt {
        let mut restored = true;
        for &(addr, field, before) in changed.iter().rev() {
            if game.peek_i32(field) == Some(before) {
                continue;
            }
            let unchanged = crate::backpack_read::capacity_and_used(game, addr)
                .is_ok_and(|(current, used)| current == target && used <= before as usize);
            if !unchanged
                || game.write_i32(field, before).is_err()
                || game.peek_i32(field) != Some(before)
            {
                restored = false;
            }
        }
        let state = if restored {
            "原容量已核对"
        } else {
            "部分原值未恢复，请刷新后核对"
        };
        return Err(format!("{problem}，{state}"));
    }
    Ok(originals)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_index_or_name_is_not_a_roster_identity() {
        let owner = Owner {
            pid: 42,
            world_session: "a".repeat(64),
            roster_key: "b".repeat(64),
        };
        assert!(owner
            .confirm(
                Some(42),
                Some(&owner.world_session),
                Some(&owner.roster_key)
            )
            .is_ok());
        for (pid, world, key) in [(42, "a", "c"), (42, "c", "b"), (45, "a", "b")] {
            assert!(owner
                .confirm(Some(pid), Some(&world.repeat(64)), Some(&key.repeat(64)))
                .is_err());
        }
    }
    #[test]
    fn equipment_only_changes_specified_slots_and_checks_the_class() {
        let catalog = json!({"by_index":{"42":{"class":"helmet"}}});
        let mut before = crate::EQUIPMENT_SLOT_META.map(|(key, _, _, _)| (key.to_string(), -1));
        before[3].1 = 41;
        let new = ("helmet".to_string(), 42);
        let changes =
            equipment_changes(&[new.clone(), ("armor".to_string(), 41)], &before, &catalog)
                .unwrap();
        assert_eq!(changes, BTreeMap::from([new.clone()]));
        for bad in [
            vec![new.clone(), new.clone()],
            vec![("armor".to_string(), 42)],
            vec![("oops".to_owned(), -1)],
            vec![("item_1".to_owned(), -2)],
        ] {
            assert!(equipment_changes(&bad, &before, &catalog).is_err());
        }
        assert!(equipment_changes(&[new], &before[..7], &catalog).is_err());
    }
    #[test]
    fn backpack_batch_preflights_every_resident_and_recovers_partial_writes() {
        use crate::{BACKPACK_BASE_CAPACITY as CAP, BACKPACK_BEGIN as BEGIN};
        struct Mock(ctw_memory::MockMemory, u32);
        impl MemorySource for Mock {
            fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
                self.0.read(addr, len)
            }
            fn write(&mut self, addr: u32, data: &[u8]) -> ctw_memory::Result<()> {
                self.0.write(addr, data)?;
                if self.1 == addr {
                    self.1 = 0;
                    return Err(ctw_memory::MemError::Io("中断".into()));
                }
                Ok(())
            }
        }
        const FIRST: u32 = 0x10000;
        const SECOND: u32 = 0x18000;
        let mut m = Mock(ctw_memory::MockMemory::new(), 0);
        m.0.map(FIRST + BEGIN, vec![0; 12]);
        m.0.map(FIRST + CAP, 8i32.to_le_bytes().to_vec());
        m.0.map(
            SECOND + BEGIN,
            [0x24000u32, 0x2400c, 0x24010]
                .iter()
                .flat_map(|n| n.to_le_bytes())
                .collect(),
        );
        m.0.map(SECOND + CAP, 12i32.to_le_bytes().to_vec());
        m.0.map(0x24000, vec![1; 12]);
        let old = m.0.snapshot();
        let targets = [(FIRST, Some(8)), (SECOND, Some(12))];
        for subjects in [
            [(FIRST, None), (FIRST, None)],
            [(FIRST, None), (SECOND, Some(13))],
        ] {
            assert!(change_packs(&mut Game::new(&mut m, 0), &subjects, 23).is_err());
            assert_eq!(m.0.snapshot(), old);
        }
        assert!(change_packs(&mut Game::new(&mut m, 0), &targets, 2).is_err());
        assert_eq!(m.0.snapshot(), old);
        m.1 = SECOND + CAP;
        assert!(change_packs(&mut Game::new(&mut m, 0), &targets, 18).is_err());
        assert_eq!(m.0.snapshot(), old);
        assert_eq!(
            change_packs(&mut Game::new(&mut m, 0), &targets, 18).unwrap(),
            vec![8, 12]
        );
        assert_eq!(m.0.read(SECOND + CAP, 4).unwrap(), 18i32.to_le_bytes());
        assert_eq!(m.0.read(FIRST + CAP, 4).unwrap(), 18i32.to_le_bytes());
        assert_eq!(m.0.read(0x24000, 12).unwrap(), vec![1; 12]);
    }
    #[test]
    fn backpack_targets_require_the_expected_capacity_and_enough_room() {
        assert!(check_capacity(8, 5, 5, Some(8)).is_ok());
        for (used, t, old) in [(6, 5, 8), (1, 25, 7), (0, 0, 8), (0, 257, 8)] {
            assert!(check_capacity(8, used, t, Some(old)).is_err());
        }
    }
}
