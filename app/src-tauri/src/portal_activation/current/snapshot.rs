//! LevelPortal data for the current Steam layout. Only registered world
//! instances with a matching five-part dictionary can be used as targets.
use super::*;
use ctw_memory::MemorySource;
use std::collections::BTreeSet;

pub(super) const CLASS: u32 = 0xC680B8;
pub(super) const NEW_PART: u32 = 0x5281A0;
pub(super) const ALLOW_ALL: u32 = 0x527B40;
const UPDATE_PARTS: u32 = 0x529B20;
const MISMATCH: &str = "传送门部件、坐标或对象身份已变化，请刷新后重选";
pub(super) fn entry_points(p: &LiveProcess) -> Check<()> {
    if p.read_only_build() != Some(STEAM_27594712)
        || !ctw_memory::supports_steam_write(p.read_only_build())
    {
        return Err("当前游戏版本未匹配结构传送门".into());
    }
    // Check the actual component accesses, not just a shared prologue.
    for (offset, bytes) in [
        (NEW_PART, &[0x55, 0x8b, 0xec, 0x6a, 0xff][..]),
        (
            NEW_PART + 0x6d,
            &[
                0xc6, 0x87, 0xc0, 1, 0, 0, 1, 0x8b, 0x87, 0xc8, 1, 0, 0, 0x8b, 0xb7, 0xc4, 1, 0, 0,
            ],
        ),
        (NEW_PART + 0x194, &[0xc6, 0x44, 0x30, 0x1c, 1]),
        (NEW_PART + 0xa92, &[0xc2, 8, 0]),
        (
            ALLOW_ALL,
            &[
                0x56, 0x8b, 0xf1, 0x8b, 0x96, 0xc8, 1, 0, 0, 0x2b, 0x96, 0xc4, 1, 0, 0, 0xc1, 0xfa,
                5,
            ],
        ),
        (
            ALLOW_ALL + 0x29,
            &[
                0xc6, 0x44, 1, 0xfc, 1, 0x83, 0xea, 1, 0x75, 0xed, 0xc6, 0x86, 0xc0, 1, 0, 0, 1,
                0x8b, 0xce, 0x5e, 0xe9, 0x9e, 0x1f, 0, 0,
            ],
        ),
        (
            UPDATE_PARTS + 0x76,
            &[0x8b, 0x87, 0xc8, 1, 0, 0, 0x2b, 0x87, 0xc4, 1, 0, 0],
        ),
    ] {
        if p.read(p.base.checked_add(offset).ok_or(MISMATCH)?, bytes.len())
            .ok()
            .as_deref()
            != Some(bytes)
        {
            return Err("当前结构门的部件处理逻辑未匹配，未提交".into());
        }
    }
    crate::pets::check_item_update(p)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Identity {
    pub id: String,
    pub serial: u32,
    pub address: u32,
    pub col: u32,
    pub row: u32,
    pub pos: [u32; 2],
    pub start: u32,
    pub definition: u32,
    pub instance: u32,
    pub ids: Vec<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Gate {
    pub key: Identity,
    pub active: Option<bool>,
    pub parts: Vec<bool>,
    pub problem: Option<String>,
}
impl Gate {
    pub fn complete(&self) -> bool {
        self.active == Some(true) && self.parts == [true; 5] && self.problem.is_none()
    }
    pub fn ready(&self) -> bool {
        self.problem.is_none()
            && self.active.is_some()
            && self.key.ids.len() == 5
            && self.parts.len() == 5
            && !self.complete()
    }
    pub fn token(&self, owner: &World) -> Check<String> {
        let bytes = serde_json::to_vec(&(owner, self)).map_err(|e| e.to_string())?;
        Ok(crate::save_snapshots::digest(&bytes))
    }
    pub fn public(&self, owner: &World) -> Check<Value> {
        let k = &self.key;
        let name = if k.id == "primal_portal" {
            "原始主传送门"
        } else {
            "主传送门"
        };
        Ok(
            json!({"serial":k.serial,"id":k.id,"name":name,"col":k.col,"row":k.row,
          "parts":self.parts,"active":self.active,"token":self.token(owner)?,"ready":self.ready(),
          "note":self.problem.as_deref().unwrap_or(if self.complete(){"已激活，无需重复操作"}else{""})}),
        )
    }
}

fn word(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}
fn part_data(data: &[u8]) -> Check<(Vec<u32>, Vec<bool>)> {
    if data.len() != 5 * PART_SIZE as usize {
        return Err("部件表长度不符".into());
    }
    let mut ids = Vec::with_capacity(5);
    let mut flags = Vec::with_capacity(5);
    for r in data.chunks_exact(PART_SIZE as usize) {
        let id = word(r, 0x18);
        if ids.contains(&id) || r[0x1c] > 1 {
            return Err("部件重复或状态不明，请刷新".into());
        }
        ids.push(id);
        flags.push(r[0x1c] == 1);
    }
    Ok((ids, flags))
}
fn resources_match(id: &str, names: &[String]) -> bool {
    matches!(id, "portal" | "primal_portal")
        && names.len() == 5
        && names
            .iter()
            .enumerate()
            .all(|(i, name)| name.eq_ignore_ascii_case(&format!("{id}_block{}", i + 1)))
}
fn details(p: &mut LiveProcess, d: MapDimensions, gate: &mut Gate) -> Check<()> {
    let k = &mut gate.key;
    let base = p.base;
    if crate::world_objects::registered_serial(p, base, d.1, k.address)? != Some(k.serial) {
        return Err(MISMATCH.into());
    }
    crate::special_entities::check_room_member(p, k.address)?;
    let data = p.read(k.address, 0x1d0).map_err(|e| e.to_string())?;
    if data.len() != 0x1d0 || word(&data, 0) != base.checked_add(CLASS).ok_or(MISMATCH)? {
        return Err("目标不是当前版本的关卡传送门".into());
    }
    k.definition = word(&data, 0x164);
    k.instance = word(&data, 0x16c);
    if !valid(k.definition) || !valid(k.instance) {
        return Err("传送门还未完成初始化".into());
    }
    k.pos = [word(&data, WORLD_X as usize), word(&data, WORLD_Y as usize)];
    let [x, y] = k.pos.map(f32::from_bits);
    validate_portal_point(x, y, d.4, d.5)?;
    if crate::world_objects::anchor_cell(x, y, d.4 / d.2 as f32, d.5 / d.3 as f32, d.2, d.3)
        != Some((k.col as i32, k.row as i32))
    {
        return Err(MISMATCH.into());
    }
    let active = data[ACTIVE_FLAG as usize];
    if active > 1 {
        return Err("传送门激活状态异常".into());
    }
    k.start = word(&data, PARTS_BEGIN as usize);
    let end = word(&data, PARTS_END as usize);
    let capacity = word(&data, PARTS_END as usize + 4);
    validate_part_table(k.start, end)?;
    if capacity < end || !valid(capacity) || (capacity - k.start) % PART_SIZE != 0 {
        return Err("传送门部件容量无效".into());
    }
    let table = p
        .read(k.start, (end - k.start) as usize)
        .map_err(|e| e.to_string())?;
    let (ids, parts) = part_data(&table)?;
    let mut game = ctw_game::Game::new(p, base);
    let (begin, _, count) = crate::resolve_resource_table(&mut game)?;
    let names = ids
        .iter()
        .map(|&id| {
            if id >= count {
                return Err("部件编号超出当前资源表".to_string());
            }
            let slot = begin
                .checked_add(id.checked_mul(game.reads.resource_size).ok_or(MISMATCH)?)
                .ok_or(MISMATCH)?;
            Ok(game.resource_name(slot))
        })
        .collect::<Check<Vec<String>>>()?;
    if !resources_match(&k.id, &names) {
        return Err(format!(
            "五个部件与本局资源表不一致（{}）",
            names.join("、")
        ));
    }
    if read_u32(p, k.address + PARTS_BEGIN) != Some(k.start)
        || read_u32(p, k.address + PARTS_END) != Some(end)
        || read_u32(p, k.address + ACTIVE_FLAG).map(|v| v & 255) != Some(active as u32)
        || part_data(&p.read(k.start, table.len()).map_err(|e| e.to_string())?)?
            != (ids.clone(), parts.clone())
    {
        return Err(MISMATCH.into());
    }
    k.ids = ids;
    gate.parts = parts;
    gate.active = Some(active == 1);
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub owner: World,
    pub gates: Vec<Gate>,
}
impl Snapshot {
    pub fn read(p: &mut LiveProcess, owner: &World) -> Check<Self> {
        let d = owner.require(p)?;
        let scan = crate::world_objects::scan_from(p, d, Some(false), true)?;
        if scan["world_session"] != owner.world_session {
            return Err(CHANGED.into());
        }
        let empty = scan["ok"] == true
            && scan["pid"] == owner.pid
            && scan["signature"] == owner.signature
            && scan["transient_failures"] == 0
            && scan["unreadable_objects"] == 0
            && scan["count"] == 0
            && scan["entities"].as_array().is_some_and(Vec::is_empty);
        let list = if empty {
            &[][..]
        } else {
            crate::world_objects::complete_scan(&scan, owner.pid, &owner.signature)
                .ok_or("本局独立对象名单不完整，请刷新地图")?
        };
        let mut gates = vec![];
        let mut seen = BTreeSet::new();
        let entry_error = entry_points(p).err();
        for row in list {
            let id = row["id"].as_str().unwrap_or("").to_ascii_lowercase();
            if !matches!(id.as_str(), "portal" | "primal_portal") {
                continue;
            }
            let integer = |name: &str| {
                row[name]
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or(MISMATCH)
            };
            let serial = integer("serial")?;
            if row["registered"] != true || serial == 0 || !seen.insert(serial) {
                return Err("传送门未完成登记或编号重复，请等待游戏刷新".into());
            }
            let address = parse_portal_address(row["address"].as_str().ok_or(MISMATCH)?)?;
            let mut gate = Gate {
                key: Identity {
                    id,
                    serial,
                    address,
                    col: integer("col")?,
                    row: integer("row")?,
                    pos: [0; 2],
                    start: 0,
                    definition: 0,
                    instance: 0,
                    ids: vec![],
                },
                active: None,
                parts: vec![],
                problem: None,
            };
            gate.problem = details(p, d, &mut gate)
                .err()
                .or_else(|| entry_error.clone());
            gates.push(gate);
        }
        if owner.require(p)? != d {
            return Err(CHANGED.into());
        }
        gates.sort_by_key(|g| g.key.serial);
        Ok(Self {
            owner: owner.clone(),
            gates,
        })
    }
    pub fn find(&self, serial: u32) -> Check<&Gate> {
        self.gates
            .iter()
            .find(|g| g.key.serial == serial)
            .ok_or("所选传送门已不在本局，请重新选择".into())
    }
    pub fn select(&self, serial: u32, token: &str) -> Check<&Gate> {
        let selected = self.find(serial)?;
        if selected.token(&self.owner)? != token {
            return Err(MISMATCH.into());
        }
        if !selected.ready() {
            return Err(selected
                .problem
                .clone()
                .unwrap_or_else(|| "传送门已激活，无需重复操作".into()));
        }
        Ok(selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn five_named_parts_are_kind_specific_and_ordered() {
        for name in ["portal", "primal_portal"] {
            let mut parts = (1..=5)
                .map(|n| format!("{name}_block{n}"))
                .collect::<Vec<_>>();
            assert!(resources_match(name, &parts));
            assert!(!resources_match("mportal", &parts));
            assert!(!resources_match("portal", &parts[..4]));
            if name == "portal" {
                assert!(!resources_match("primal_portal", &parts));
            }
            parts.swap(1, 2);
            assert!(!resources_match(name, &parts));
        }
    }
    #[test]
    fn read_five_records_by_stride_validate_only_the_real_flag_byte() {
        let mut v = vec![255; 160];
        for (i, r) in v.chunks_exact_mut(32).enumerate() {
            r[0x18..0x1c].copy_from_slice(&(69 + i as u32).to_le_bytes());
            r[0x1c] = u8::from(i % 2 == 1);
        }
        let (ids, parts) = part_data(&v).unwrap();
        assert_eq!(ids, [69, 70, 71, 72, 73]);
        assert_eq!(parts, [false, true, false, true, false]);
        assert!(part_data(&v[..159]).is_err());
        v[0x1c] = 2;
        assert!(part_data(&v).is_err());
        v[0x1c] = 0;
        v[0x18] = 70;
        assert!(part_data(&v).is_err());
    }
}
