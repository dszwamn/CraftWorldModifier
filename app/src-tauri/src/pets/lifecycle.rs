//! Live identities and retirement of ordinary pets in Steam 27594712.
//! A pet can disappear or be replaced at the same address while a dialog is open.
//! Never match it by coordinates, display order, HP or address alone.
use super::*;
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
use std::collections::BTreeSet;

const OBJECT_OFFSET: u32 = 0x4c;
const OBJECT_WORLD: u32 = 0x6c;
const OWNER: u32 = 4;
const SERIAL: u32 = 0x7c;
const DEATH_STARTED: u32 = 0x454;
const BLOCK_KILL: u32 = 0x4de;
const LIFE_TIME: u32 = 0x6b8;
const GAME_OBJECT_MANAGER: u32 = 0xe90548;
const EXPIRING: f32 = 0.01;
const PERMANENT: f32 = -1.0;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct PetId {
    pub address: u32,
    pub serial: u32,
    pub kind: String,
}
pub(super) type Roster = BTreeSet<PetId>;

pub(super) fn not_leaving(memory: &impl MemorySource, address: u32) -> bool {
    memory.read(address + DEATH_STARTED, 1).ok().as_deref() == Some(&[0])
}

fn valid_serial(value: u32) -> bool {
    value != 0 && value != u32::MAX
}
pub(super) fn serial_for(memory: &impl MemorySource, address: u32, world: u32) -> Option<u32> {
    let go = address.checked_add(OBJECT_OFFSET)?;
    let transform = read_u32(memory, address.checked_add(PET_TRANSFORM_OFFSET)?)?;
    if !valid_pointer(transform)
        || !valid_pointer(world)
        || read_u32(memory, go.checked_add(OBJECT_WORLD)?)? != world
        || read_u32(memory, transform.checked_add(OWNER)?)? != go
    {
        return None;
    }
    let serial = read_u32(memory, transform.checked_add(SERIAL)?)?;
    (valid_serial(serial) && read_u32(memory, address + PET_TRANSFORM_OFFSET)? == transform)
        .then_some(serial)
}

pub(super) fn match_session(
    owner: &PetSession,
    pid: Option<u32>,
    world: Option<&str>,
) -> Result<(), String> {
    if pid == Some(owner.pid)
        && world == Some(&owner.world_session)
        && valid_world_session(&owner.world_session)
    {
        Ok(())
    } else {
        Err("宠物列表来自其他世界，请刷新后重试".into())
    }
}
impl PetId {
    pub(super) fn from_inputs(
        address: u32,
        serial: Option<u32>,
        kind: Option<&str>,
    ) -> Result<Self, String> {
        let serial = serial
            .filter(|v| valid_serial(*v))
            .ok_or("无法确认宠物编号，请刷新列表")?;
        let kind = normalize_pet_type(kind.ok_or("缺少宠物类型，请刷新列表")?)?;
        Ok(Self {
            address: validate_pet_address(address)?,
            serial,
            kind,
        })
    }
    pub(super) fn from_result(row: &Value) -> Result<Self, String> {
        let address = row_runtime_address(row).ok_or("宠物地址缺失")?;
        Self::from_inputs(
            address,
            row["serial"].as_u64().and_then(|n| n.try_into().ok()),
            row["pet_type"].as_str(),
        )
    }
}

fn read_registries(p: &mut LiveProcess) -> Result<(HashSet<u32>, HashSet<u32>), String> {
    if p.read_only_build() != Some(STEAM_27594712) {
        return Err("当前版本未匹配活动宠物编号".into());
    }
    let layout = ctw_game::read_layout::ReadLayout::for_build(p.read_only_build());
    let creatures = manager_members(
        p,
        STEAM_27594712_MONSTERS_MANAGER_RVA,
        STEAM_27594712_MONSTERS_BEGIN,
        STEAM_27594712_MONSTERS_END,
    )?;
    let components = manager_members(p, layout.enemies, ENEMY_BEGIN, ENEMY_END)?;
    Ok((creatures, components))
}

// A partial scan must never be interpreted as a deficit. Count every live
// pet in the current world, including those under the fog of war.
pub(super) fn roster(p: &mut LiveProcess, owner: &PetSession) -> Result<Roster, String> {
    validate_restore_session(owner, &read_pet_session(p)?)?;
    let world = crate::map_dimensions(p, p.base)?.1;
    let layout = ctw_game::read_layout::ReadLayout::for_build(p.read_only_build());
    let (creatures, components) = read_registries(p)?;
    if creatures.is_empty() || components.is_empty() {
        return Err("世界生物列表还未加载完成".into());
    }
    let mut current = Roster::new();
    let mut ids = HashSet::new();
    for address in creatures {
        let table = read_u32(p, address).ok_or("生物列表正在变化，请稍后再试")?;
        let rva = table.wrapping_sub(p.base);
        if rva != layout.pet && rva != STEAM_27594712_IMP_PET_VTABLE_RVA {
            continue;
        }
        let Some(kind) = current_pet_identity(p, address, world) else {
            return Err("宠物类型或所属世界还未确认".into());
        };
        let (health, _) = verified_pet_health(p, address).ok_or("宠物生命值没有完整读取")?;
        let dying = p
            .read_bytes(address + DEATH_STARTED, 1)
            .map_err(|e| e.to_string())?[0]
            != 0;
        if health <= 0. || dying {
            continue;
        }
        if !components.contains(&(address + PET_COMPONENT_OFFSET)) {
            return Err("宠物的活动登记尚未稳定".into());
        }
        let serial = serial_for(p, address, world).ok_or("宠物位置登记尚未完成")?;
        if !ids.insert(serial) {
            return Err("出现重复宠物编号，已停止操作".into());
        }
        current.insert(PetId {
            address,
            serial,
            kind,
        });
    }
    validate_restore_session(owner, &read_pet_session(p)?)?;
    Ok(current)
}

pub(super) fn require_pet(
    p: &mut LiveProcess,
    owner: &PetSession,
    expected: &PetId,
) -> Result<(f32, f32), String> {
    if !roster(p, owner)?.contains(expected) {
        return Err("该宠物已离开或编号已变化，请刷新后重选".into());
    }
    verified_pet_health(p, expected.address).ok_or_else(|| "宠物生命值不可读".into())
}

pub(super) fn count_kind(pets: &Roster, kind: &str) -> u32 {
    pets.iter().filter(|pet| pet.kind == kind).count() as u32
}

fn write_expiry(memory: &mut impl MemorySource, address: u32) -> Result<(), String> {
    let timer = checked_address(address, LIFE_TIME, "宠物剩余时间")?;
    if read_f32(memory, timer) != Some(PERMANENT)
        || memory.read(address + DEATH_STARTED, 1).ok().as_deref() != Some(&[0])
        || memory.read(address + BLOCK_KILL, 1).ok().as_deref() != Some(&[0])
    {
        return Err("宠物已有离开动作或正在切换状态，未重复提交".into());
    }
    if memory.write(timer, &EXPIRING.to_le_bytes()).is_err()
        || read_f32(memory, timer) != Some(EXPIRING)
    {
        if read_f32(memory, timer) != Some(PERMANENT)
            && (memory.write(timer, &PERMANENT.to_le_bytes()).is_err()
                || read_f32(memory, timer) != Some(PERMANENT))
        {
            return Err("宠物离开请求状态未确认，请先刷新，勿重复移除".into());
        }
        return Err("未能提交移除，已恢复原来的存活时间".into());
    }
    Ok(())
}

fn original_still_registered(
    p: &mut LiveProcess,
    owner: &PetSession,
    pet: &PetId,
) -> Result<bool, String> {
    validate_restore_session(owner, &read_pet_session(p)?)?;
    let (creatures, components) = read_registries(p)?;
    if creatures.is_empty() || components.is_empty() {
        return Err("游戏正在切换世界，请重新核对".into());
    }
    let objects = manager_members(p, GAME_OBJECT_MANAGER, 0x18, 0x1c)?;
    if objects.is_empty() {
        return Err("本局对象列表尚未加载完成".into());
    }
    validate_restore_session(owner, &read_pet_session(p)?)?;
    if !creatures.contains(&pet.address)
        && !components.contains(&(pet.address + PET_COMPONENT_OFFSET))
        && !objects.contains(&(pet.address + OBJECT_OFFSET))
    {
        return Ok(false);
    }
    // Only a positively identified replacement counts as disappearance.
    let world = crate::map_dimensions(p, p.base)?.1;
    if creatures.contains(&pet.address)
        && components.contains(&(pet.address + PET_COMPONENT_OFFSET))
        && current_pet_identity(p, pet.address, world).is_some()
        && serial_for(p, pet.address, world).is_some_and(|serial| serial != pet.serial)
    {
        return Ok(false);
    }
    Ok(true)
}

pub(super) fn remove(
    p: &mut LiveProcess,
    owner: &PetSession,
    expected: &PetId,
) -> Result<Value, String> {
    let daytime = crate::locate_time_objects(p).0.ok_or("未读取到游戏时间")?;
    if !wait_pet_updates(p, daytime) {
        return Err("请先让游戏继续运行再移除宠物".into());
    }
    let before = {
        let _pause = p.suspend().map_err(|e| e.to_string())?;
        let before = roster(p, owner)?;
        if !before.contains(expected) {
            return Err("目标宠物已经变化，请刷新后重选".into());
        }
        if !manager_members(p, GAME_OBJECT_MANAGER, 0x18, 0x1c)?
            .contains(&(expected.address + OBJECT_OFFSET))
        {
            return Err("目标未在本局对象表登记".into());
        }
        // Creature::UpdateLifeTime uses -1 for unlimited life. Let the game do
        // its normal expiry, unregistering and cleanup on its next update.
        write_expiry(p, expected.address)?;
        before
    };
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut first_absent = None;
    let result = (|| -> Result<usize, String> {
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(65));
            if original_still_registered(p, owner, expected)? {
                first_absent = None;
                continue;
            }
            if let Some(frame) = pet_clock(p, daytime) {
                if first_absent.is_some_and(|prior| prior != frame) {
                    let after = roster(p, owner)?;
                    if !after.iter().any(|row| row.serial == expected.serial) {
                        return Ok(after.len());
                    }
                }
                first_absent = Some(frame);
            }
        }
        Err("游戏尚未完成移除，请稍后刷新，勿重复提交".into())
    })();
    let mut reply = json!({"ok":false,"removed":false,"submitted":true,"retry_safe":false,"state":"pending",
        "address":format!("0x{:X}",expected.address),"serial":expected.serial,"pet_type":expected.kind,
        "pid":owner.pid,"world_session":owner.world_session,"before_count":before.len()});
    match result {
        Ok(n) => {
            reply["ok"] = json!(true);
            reply["removed"] = json!(true);
            reply["state"] = json!("verified");
            reply["after_count"] = json!(n);
        }
        Err(error) => reply["error"] = json!(error),
    }
    Ok(reply)
}

pub(super) fn health_target(value: f64, maximum: f32) -> Result<f32, String> {
    let hp = value as f32;
    if !value.is_finite() || !hp.is_finite() || hp <= 0. || maximum <= 0. || !maximum.is_finite() {
        return Err("生命值需大于零。要移除请使用单只移除".into());
    }
    // Restore uses the displayed, rounded maximum. Restore the exact
    // underlying value in that case (for example HP 15.30000019).
    if rounded(maximum) == value {
        return Ok(maximum);
    }
    if hp > maximum {
        return Err(format!("当前生命值不能超过上限 {maximum:.2}"));
    }
    Ok(hp)
}

pub(super) fn run_batch(
    owner: &PetSession,
    kind: &str,
    requested: u32,
    before: &Roster,
    mut step: impl FnMut() -> Result<(Value, Roster), SpawnFailure>,
) -> Value {
    let mut rows = Vec::new();
    let mut seen = before.iter().map(|pet| pet.serial).collect::<HashSet<_>>();
    for _ in 0..requested {
        let next = step().and_then(|(row, active)| {
            let id = PetId::from_result(&row).map_err(SpawnFailure::submitted)?;
            if row["ok"] != true
                || row["pid"] != owner.pid
                || row["world_session"] != owner.world_session
                || id.kind != kind
                || !seen.insert(id.serial)
                || !active.contains(&id)
                || rows
                    .iter()
                    .any(|r| PetId::from_result(r).map_or(true, |old| !active.contains(&old)))
            {
                return Err(SpawnFailure::submitted(
                    "新增编号与活动名单不符，已停止后续生成",
                ));
            }
            Ok(row)
        });
        match next {
            Ok(row) => rows.push(row),
            Err(err) => {
                let n = rows.len();
                let mut failure = spawn_failure_json(err);
                if n > 0 {
                    let message = failure["error"].as_str().unwrap_or("游戏未确认后续请求");
                    failure["error"] = json!(format!(
                        "已确认 {n} / {requested} 只，已保留并停止后续生成。{message}"
                    ));
                    failure["state"] = json!("partial");
                    failure["submitted"] = json!(true);
                    failure["retry_safe"] = json!(false);
                }
                failure["pid"] = json!(owner.pid);
                failure["world_session"] = json!(owner.world_session);
                failure["generated"] = json!(n);
                failure["requested"] = json!(requested);
                failure["results"] = Value::Array(rows);
                return failure;
            }
        }
    }
    json!({"ok":true,"state":"verified","pid":owner.pid,"world_session":owner.world_session,
        "pet_type":kind,"requested":requested,"generated":rows.len(),
        "spawn_x":rows.first().map(|v|&v["spawn_x"]),"spawn_y":rows.first().map(|v|&v["spawn_y"]),
        "spawn_source":rows.first().map(|v|&v["spawn_source"]),"house_plan":null,"results":rows})
}

pub(super) fn direct_batch(
    p: &mut LiveProcess,
    owner: &PetSession,
    kind: &str,
    count: u32,
    target: Option<PetCell>,
) -> Value {
    let before = match roster(p, owner) {
        Ok(rows) => rows,
        Err(error) => {
            return json!({"ok":false,"state":"stale","generated":0,"requested":count,"error":error})
        }
    };
    run_batch(owner, kind, count, &before, || {
        let row = spawn_one(p, kind, Some(owner), target)?;
        let active = roster(p, owner).map_err(SpawnFailure::submitted)?;
        Ok((row, active))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;
    const ACTOR: u32 = 0x8100_1000;
    const WORLD: u32 = 0x8300_0000;
    const TRANSFORM: u32 = 0x8400_0000;
    fn owner() -> PetSession {
        PetSession {
            pid: 7,
            base: 0x400000,
            world_session: "a".repeat(64),
        }
    }
    fn pet(serial: u32) -> PetId {
        PetId {
            address: ACTOR + serial * 0x1000,
            kind: "catowl_pet".into(),
            serial,
        }
    }
    fn row(id: &PetId) -> Value {
        json!({"ok":true,"pid":7,"world_session":"a".repeat(64),"pet_type":id.kind,
            "address":format!("0x{:X}",id.address),"serial":id.serial,
            "spawn_x":20,"spawn_y":18,"spawn_source":"world_main_gate"})
    }
    #[test]
    fn serial_needs_both_world_and_owner_and_changes_after_reuse() {
        let mut mem = MockMemory::new();
        let go = ACTOR + OBJECT_OFFSET;
        for (addr, value) in [
            (go + OBJECT_WORLD, WORLD),
            (ACTOR + PET_TRANSFORM_OFFSET, TRANSFORM),
            (TRANSFORM + OWNER, go),
            (TRANSFORM + SERIAL, 100),
        ] {
            mem.map(addr, value.to_le_bytes().to_vec());
        }
        assert_eq!(serial_for(&mem, ACTOR, WORLD), Some(100));
        assert_eq!(serial_for(&mem, ACTOR, WORLD + 4), None);
        for value in [0, 101, u32::MAX] {
            mem.write(TRANSFORM + SERIAL, &value.to_le_bytes()).unwrap();
            assert_eq!(
                serial_for(&mem, ACTOR, WORLD),
                (value == 101).then_some(value)
            );
        }
        mem.write(TRANSFORM + SERIAL, &100u32.to_le_bytes())
            .unwrap();
        mem.write(TRANSFORM + OWNER, &(go + 20).to_le_bytes())
            .unwrap();
        assert_eq!(serial_for(&mem, ACTOR, WORLD), None);
        assert!(match_session(&owner(), Some(7), Some(&"b".repeat(64))).is_err());
        assert!(match_session(&owner(), Some(7), None).is_err());
        assert!(match_session(&owner(), Some(7), Some(&"a".repeat(64))).is_ok());
        assert!(PetId::from_inputs(ACTOR, None, Some("catowl_pet")).is_err());
        assert!(PetId::from_inputs(ACTOR, Some(44), Some("worker")).is_err());
    }
    #[test]
    fn lifetime_is_the_only_field_changed_and_never_reissued() {
        let mut mem = MockMemory::new();
        let mut data = vec![0u8; 0x840];
        let offset = LIFE_TIME as usize;
        data[offset..offset + 4].copy_from_slice(&PERMANENT.to_le_bytes());
        mem.map(ACTOR, data.clone());
        for field in [DEATH_STARTED, BLOCK_KILL] {
            mem.write(ACTOR + field, &[1]).unwrap();
            let before = mem.snapshot();
            assert!(write_expiry(&mut mem, ACTOR).is_err());
            assert_eq!(before, mem.snapshot());
            mem.write(ACTOR + field, &[0]).unwrap();
        }
        write_expiry(&mut mem, ACTOR).unwrap();
        data[offset..offset + 4].copy_from_slice(&EXPIRING.to_le_bytes());
        assert_eq!(mem.read(ACTOR, data.len()).unwrap(), data);
        assert!(write_expiry(&mut mem, ACTOR).is_err());
        assert_eq!(mem.read(ACTOR, data.len()).unwrap(), data);
    }
    #[test]
    fn health_edit_cannot_double_as_removal_and_maximum_keeps_precision() {
        for bad in [0.0, -1.0, 16.0, f64::NAN, f64::INFINITY, 1e-288] {
            assert!(health_target(bad, 15.3).is_err());
        }
        assert_eq!(health_target(15.3, 15.3003).unwrap(), 15.3003);
        assert_eq!(health_target(12.0, 15.3).unwrap(), 12.0);
    }
    #[test]
    fn pair_keeps_unique_serials_and_stops_on_first_uncertainty() {
        let before = Roster::from([pet(1)]);
        let mut live = before.clone();
        let mut call = 0;
        let pair = run_batch(&owner(), "catowl_pet", 2, &before, || {
            call += 1;
            let new = pet(1 + call);
            live.insert(new.clone());
            Ok((row(&new), live.clone()))
        });
        assert_eq!(pair["ok"], true, "{pair}");
        assert_eq!(pair["generated"], 2);
        assert_ne!(pair["results"][0]["serial"], pair["results"][1]["serial"]);
        let mut call = 0;
        let partial = run_batch(&owner(), "catowl_pet", 6, &before, || {
            call += 1;
            if call == 1 {
                Ok((row(&pet(2)), live.clone()))
            } else {
                Err(SpawnFailure::submitted("unknown"))
            }
        });
        assert_eq!(call, 2);
        assert_eq!(partial["state"], "partial");
        assert_eq!(partial["generated"], 1);
        assert_eq!(partial["results"][0]["serial"], 2);
        assert_eq!(partial["retry_safe"], false);
        assert_eq!(partial["rolled_back"], false);
    }
    #[test]
    fn prior_duplicate_disappearing_or_cross_world_pets_cannot_confirm_a_batch() {
        let before = Roster::from([pet(1)]);
        let current = Roster::from([pet(1), pet(2)]);
        for input in [row(&pet(1)), row(&pet(3)), {
            let mut changed = row(&pet(2));
            changed["world_session"] = json!("b".repeat(64));
            changed
        }] {
            let fail = run_batch(&owner(), "catowl_pet", 2, &before, || {
                Ok((input.clone(), current.clone()))
            });
            assert_eq!(fail["ok"], false);
            assert_eq!(fail["generated"], 0);
            assert_eq!(fail["retry_safe"], false);
        }
        let dup = run_batch(&owner(), "catowl_pet", 2, &before, || {
            Ok((row(&pet(2)), current.clone()))
        });
        assert_eq!(dup["generated"], 1);
        assert_eq!(dup["ok"], false);
        let mut n = 1;
        let lost = run_batch(&owner(), "catowl_pet", 2, &before, || {
            n += 1;
            Ok((row(&pet(n)), Roster::from([pet(n)])))
        });
        assert_eq!(lost["ok"], false);
        assert_eq!(lost["generated"], 1);
    }
}
