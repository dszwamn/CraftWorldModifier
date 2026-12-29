//! Offline inventory/technology readers and independent copies. A secondary
//! world never becomes eligible for replacing a slot through this module.
use crate::{read_u32_at, save_table, SaveRecord, SAVE_MAGICS, SAVE_VERSION};
use ctw_structure::{quest_log, save_map::SECONDARY_VERSION, save_objects};
use std::{borrow::Cow, collections::BTreeSet, ops::Range};

type Result<T> = std::result::Result<T, String>;

pub(crate) fn secondary(data: &[u8]) -> bool {
    read_u32_at(data, 4) == Some(SECONDARY_VERSION)
}

pub(crate) fn inventory_start(rows: &[SaveRecord]) -> Result<usize> {
    Ok(table_span(rows, false)?.start)
}

fn table_span(rows: &[SaveRecord], technology: bool) -> Result<Range<usize>> {
    let first = rows.first().ok_or("表为空")?;
    // 4-byte count, 4-byte ID length, ID and its trailing NUL.
    let start = first
        .payload
        .checked_sub(first.id.len() + 9)
        .ok_or("表头不完整")?;
    let end = rows.last().unwrap().payload + if technology { 22 } else { 14 };
    let mut ids = BTreeSet::new();
    for r in rows {
        if !ids.insert(r.id.to_ascii_lowercase()) {
            return Err("第二世界表中存在重名条目".into());
        }
        if technology && !crate::save_project::coherent(r.value, r.progress) {
            return Err("第二世界科技状态与进度不一致".into());
        }
    }
    Ok(start..end)
}

/// The observed secondary layout is inventory, then map and objects, then
/// technology. Require all sections as independent witnesses. No fixed byte
/// offset, number of items, technology count or file digest is assumed.
pub(crate) fn check(data: &[u8], file: Option<&str>) -> Result<()> {
    let magic = read_u32_at(data, 0).unwrap_or_default();
    let version = read_u32_at(data, 4).unwrap_or_default();
    if version == SAVE_VERSION && SAVE_MAGICS.contains(&magic) {
        return Ok(());
    }
    if version != SECONDARY_VERSION || magic != 0x26d {
        return Err(format!(
            "存档魔数或版本不支持（magic=0x{magic:08X} version={version}）"
        ));
    }
    if file.is_some_and(|name| !name.eq_ignore_ascii_case("game2.sav")) {
        return Err("文件名与第二世界标记不符".into());
    }
    let world = save_objects::secondary_world_span(data)?;
    let inventory = table_span(&save_table(data, false)?, false)?;
    let tech = table_span(&save_table(data, true)?, true)?;
    if inventory.start < 8
        || inventory.end > world.start
        || tech.start < world.end
        || tech.end > data.len()
    {
        return Err("第二世界的库存、地图或科技边界不符".into());
    }
    quest_log::parse(data).map_err(|_| "第二世界任务记录无法完整核对")?;
    Ok(())
}

/// For a verified combined copy, isolate only the grid delta. The existing
/// grid-only validator must still reject any other byte outside that grid.
/// Only the exact fields checked by the table readers may be projected out.
/// Do not apply this to an arbitrary later save or to a standalone map edit.
pub(crate) fn grid_part<'a>(original: &[u8], reviewed: &'a [u8]) -> Result<Cow<'a, [u8]>> {
    if !secondary(original) {
        return Ok(Cow::Borrowed(reviewed));
    }
    if original.len() != reviewed.len() || original.get(..8) != reviewed.get(..8) {
        return Err("第二世界副本长度或版本不一致".into());
    }
    let mut grid = reviewed.to_vec();
    for technology in [false, true] {
        let original_rows = save_table(original, technology)?;
        let reviewed_rows = save_table(reviewed, technology)?;
        if original_rows.len() != reviewed_rows.len() {
            return Err("第二世界副本的记录数变化".into());
        }
        for (a, b) in original_rows.iter().zip(&reviewed_rows) {
            if a.payload != b.payload || a.id != b.id {
                return Err("第二世界副本的记录顺序或标识变化".into());
            }
            let length = if technology { 8 } else { 4 };
            let range = a.payload..a.payload + length;
            if technology && original[range.clone()] != reviewed[range.clone()] {
                let mut expected = original[range.clone()].to_vec();
                crate::save_project::transition(&mut expected, 0, a.value, b.value)?;
                if expected != reviewed[range.clone()] {
                    return Err("科技状态变更与实际进度不符".into());
                }
            }
            grid[range.clone()].copy_from_slice(&original[range]);
        }
    }
    Ok(Cow::Owned(grid))
}

#[cfg(test)]
mod mod_inventory_tests {
    use super::*;

    fn fixture(first: &str, money: &str) -> Vec<u8> {
        let mut raw = SAVE_MAGICS[0].to_le_bytes().to_vec();
        raw.extend(SAVE_VERSION.to_le_bytes());
        raw.extend(60u32.to_le_bytes());
        for i in 0..60i32 {
            let id = match i {
                0 => first.into(),
                1 => "stone".to_owned(),
                2 => "dirt".to_owned(),
                3 => "wood".to_owned(),
                4 => money.into(),
                10 => "工坊:夜灯.1".to_owned(),
                _ => format!("supply_{i}"),
            };
            raw.extend((id.len() as u32 + 1).to_le_bytes());
            raw.extend(id.as_bytes());
            raw.push(0);
            raw.extend(i.to_le_bytes());
            raw.extend([172; 10]);
        }
        raw
    }

    #[test]
    fn complete_mod_first_chain_preserves_utf8_offsets_and_rejects_false_candidates() {
        for first in ["sand", "模组:饰品"] {
            let bytes = fixture(first, "money");
            let rows = save_table(&bytes, false).unwrap();
            assert_eq!(rows.len(), 60);
            assert_eq!(rows[10].id, "工坊:夜灯.1");
            assert_eq!(inventory_start(&rows).unwrap(), 8);
            let offset = rows[10].payload;
            let mut copy = bytes.clone();
            copy[offset..offset + 4].copy_from_slice(&876i32.to_le_bytes());
            assert_eq!(save_table(&copy, false).unwrap()[10].value, 876);
            assert_eq!(save_table(&bytes, false).unwrap()[10].value, 10);
            assert!(save_table(&bytes[..bytes.len() - 1], false).is_err());
            let mut another = bytes;
            another.extend(fixture("test", "money"));
            assert!(save_table(&another, false).is_err());
        }
        assert!(save_table(&fixture("test", "not_money"), false).is_err());
    }
}
