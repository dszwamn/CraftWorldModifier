//! Keep all eight pairs of strings intact, including reserved companion values.
use super::{decode, BTreeSet, Resident, Result, RosterPatch, SLOT_KEYS};

impl Resident {
    pub fn reserved_slot(&self, key: &str) -> bool {
        SLOT_KEYS
            .iter()
            .position(|&k| k == key)
            .and_then(|i| self.companions.get(i))
            .is_none_or(|id| !id.is_empty())
    }

    pub(super) fn encode_gear(&self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        for ((_, current), companion) in self.equipment.iter().zip(&self.companions) {
            for id in [current, companion] {
                if id.len() > 127
                    || !id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
                {
                    return Err("装备标识无法按原格式保存");
                }
                bytes.extend((id.len() as u32 + 1).to_le_bytes());
                bytes.extend(id.as_bytes());
                bytes.push(0);
            }
        }
        Ok(bytes)
    }
}

pub(super) fn stage(row: &mut Resident, edits: &[(&str, &str, &str)]) -> Result<Vec<u8>> {
    if edits.is_empty() || edits.len() > SLOT_KEYS.len() {
        return Err("请选择 1 至 8 个装备槽");
    }
    let mut seen = BTreeSet::new();
    for &(key, before, after) in edits {
        if !seen.insert(key) || before == after || row.reserved_slot(key) {
            return Err("装备槽未知、重复、没有变化或存在需保留的附属值");
        }
        let (_, id) = row
            .equipment
            .iter_mut()
            .find(|(k, _)| *k == key)
            .ok_or("装备槽不存在")?;
        if id != before {
            return Err("原装备已变化，请重新读取");
        }
        *id = after.to_owned();
    }
    row.encode_gear()
}

/// The caller validates item classes and stock against the same file.
/// No companion value, carried item or other resident may change.
pub fn equipment_copy(data: &[u8], serial: u32, edits: &[(&str, &str, &str)]) -> Result<Vec<u8>> {
    let mut expected = decode(data)?;
    let selected = expected
        .iter_mut()
        .find(|r| r.serial == serial)
        .ok_or("存档居民不存在")?;
    selected.editable()?;
    let area = selected.equipment_span.clone();
    if data[area.clone()] != selected.encode_gear()? {
        return Err("原装备记录无法无损重建");
    }
    let replacement = stage(selected, edits)?;
    if replacement.len() != area.len() {
        return RosterPatch::between(data, &expected)?.apply(data);
    }
    let mut copy = data.to_vec();
    copy[area.clone()].copy_from_slice(&replacement);
    let mut checked = decode(&copy)?;
    if checked != expected {
        return Err("重读装备后居民、技能或装备明细不符");
    }
    let undo: Vec<_> = edits.iter().map(|&(k, a, b)| (k, b, a)).collect();
    let restored = checked
        .iter_mut()
        .find(|r| r.serial == serial)
        .ok_or("回退时居民不存在")?;
    let original = stage(restored, &undo)?;
    let mut reversed = copy.clone();
    reversed[area].copy_from_slice(&original);
    if reversed != data {
        return Err("装备回退后与原文件不一致");
    }
    Ok(copy)
}
