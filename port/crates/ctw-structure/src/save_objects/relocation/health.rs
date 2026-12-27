//! Fixed-width health in the typed creature action. Bound the record using
//! the same transform and behaviour links as relocation. An unverifiable
//! action must stay visible as unknown and cannot be a copy target.
use super::{
    creatures,
    inhabitants::{creature, Entry},
    quest_log, residents, Cursor, Result,
};
use crate::{
    save_map,
    save_objects::{after_auxiliary_grid, world_records},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub entry: Entry,
    pub health: Option<(f32, f32)>,
    field: Option<usize>,
}

pub type Records = BTreeMap<u32, Record>;

// Two inner names include the length and trailing zero. The first one
// follows the action header. The last one precedes the transform. Require
// both tile witnesses and the independent transform to refer to one cell.
fn action(raw: &[u8], entry: &Entry) -> Option<(usize, f32, f32)> {
    let len = entry.id.len() + 5;
    let tag = raw.get(..len)?;
    if !entry.on_map
        || tag[4..len - 1] != *entry.id.as_bytes()
        || tag[len - 1] != 0
        || u32::from_le_bytes(tag[..4].try_into().ok()?) as usize != len - 4
    {
        return None;
    }
    let mut starts = raw
        .get(len..)?
        .windows(len)
        .enumerate()
        .filter_map(|(i, b)| (b == tag).then_some(i + len));
    let first = starts.next()?;
    let last = starts.next()?;
    if starts.next().is_some()
        || first < len + 18
        || raw.get(first - 18..first - 14)? != 0x7fffffffu32.to_le_bytes()
        || raw.get(first - 6..first)? != [0, 255, 255, 255, 255, 0]
        || raw.get(last + len..last + len + 2)? != [0, 0]
    {
        return None;
    }
    let start = first + len;
    let body = raw.get(start..last)?.get(..118)?;
    let word = |i: usize| u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
    let float = |i| f32::from_bits(word(i));
    let cell = |n: f32| (n / 60.).floor();
    if body[88] != 1
        || !matches!(word(101), 0 | 10)
        || body[109] > 1
        || cell(float(4)) != entry.col as f32
        || cell(float(8)) != entry.row as f32
        || word(110) != entry.col as u32
        || word(114) != entry.row as u32
    {
        return None;
    }
    let (hp, maximum) = (float(89), float(93));
    if !(0. < maximum && maximum <= 1_000_000. && (0.0..=maximum).contains(&hp)) {
        return None;
    }
    Some((start + 89, hp, maximum))
}

pub fn inspect(raw: &[u8]) -> Result<Records> {
    let (map, cells) = save_map::decode_located(raw)?;
    let (w, h) = (map.width, map.height);
    let (_, _, pos) = world_records(raw, after_auxiliary_grid(&map, cells)?, w, h)?;
    let recent = save_map::is_recent_magic(raw);
    let (_, pos, mut links) = residents::located(raw, pos, w, h, recent)?;
    let mut cursor = Cursor { data: raw, pos };
    let mut rows = Records::new();
    creatures::visit(&mut cursor, &mut links, |id, t, range| {
        let entry = creature(id, t, w, h)?;
        let found = action(&raw[range.clone()], &entry);
        let health = found.map(|(_, a, b)| (a, b));
        let field = found.map(|(i, _, _)| range.start + i);
        if rows
            .insert(
                t.serial,
                Record {
                    entry,
                    health,
                    field,
                },
            )
            .is_some()
        {
            return Err("存档生物序号重复，无法选择目标");
        }
        Ok(())
    })?;
    let (_, quests, _) = quest_log::located(raw)?;
    if cursor.pos > quests.start || quests.start - cursor.pos > 4 * 1024 * 1024 {
        return Err("生物表和任务表的边界无法核对");
    }
    Ok(rows)
}

/// Build only a new byte vector. The caller checks the permitted species
/// and operation. Never remove a serialized record or change its links.
pub fn copy(raw: &[u8], changes: &BTreeMap<u32, (f32, f32)>) -> Result<Vec<u8>> {
    if changes.is_empty() || changes.len() > 4096 {
        return Err("生物生命变更数量不在范围内");
    }
    let mut rows = inspect(raw)?;
    let mut out = raw.to_vec();
    for (&id, &(before, after)) in changes {
        let row = rows.get_mut(&id).ok_or("未找到所选存档生物")?;
        let at = row.field.ok_or("生物生命位置未确认")?;
        let (old, cap) = row.health.ok_or("生命或上限未确认")?;
        if old != before
            || old <= 0.
            || after == old
            || !(0.0..=cap).contains(&after)
            || raw[at..at + 4] != before.to_le_bytes()
        {
            return Err("生命原值已变化、目标无变化或超出上限");
        }
        out[at..at + 4].copy_from_slice(&after.to_le_bytes());
        row.health = Some((after, cap));
    }
    if inspect(&out)? != rows {
        return Err("重读后生物记录与预期不符");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::inhabitants;
    use super::*;
    #[test]
    fn action_must_have_unique_tags_and_both_cell_checks() {
        let entry = Entry {
            id: "imp_pet".into(),
            serial: 37,
            col: 4,
            row: 17,
            on_map: true,
        };
        let tag = b"\x08\0\0\0imp_pet\0";
        let mut raw = tag.to_vec();
        raw.extend(0x7fffffffu32.to_le_bytes());
        raw.extend([3; 8]);
        raw.extend([0, 255, 255, 255, 255, 0]);
        raw.extend(tag);
        let start = raw.len();
        raw.resize(start + 126, 0);
        raw.extend(tag);
        raw.extend([0; 6]);
        raw[start + 88] = 1;
        for (i, n) in [(4, 245.0f32), (8, 1025.), (89, 0.25), (93, 0.9)] {
            raw[start + i..start + i + 4].copy_from_slice(&n.to_le_bytes());
        }
        raw[start + 110] = 4;
        raw[start + 114] = 17;
        assert_eq!(action(&raw, &entry), Some((start + 89, 0.25, 0.9)));
        for index in [
            0,
            tag.len(),
            start - 1,
            start + 7,
            start + 88,
            start + 101,
            start + 110,
            start + 114,
            raw.len() - 6,
        ] {
            let mut invalid = raw.clone();
            invalid[index] ^= 1;
            assert!(action(&invalid, &entry).is_none(), "{index}");
        }
        for value in [-1., f32::NAN, f32::INFINITY, 1.] {
            let mut invalid = raw.clone();
            invalid[start + 89..start + 93].copy_from_slice(&value.to_le_bytes());
            assert!(action(&invalid, &entry).is_none());
        }
        let mut repeated = raw.clone();
        repeated.extend(tag);
        assert!(action(&repeated, &entry).is_none());
        for i in 0..raw.len() - 6 {
            assert!(action(&raw[..i], &entry).is_none());
        }
    }

    #[test]
    fn configured_health_copies_avoid_every_unselected_byte() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut counts = [0usize; 7];
        for path in paths.split('|').filter(|s| !s.is_empty()) {
            let raw = std::fs::read(path).unwrap();
            let census = inhabitants::inspect(&raw).unwrap();
            let rows = inspect(&raw).unwrap();
            assert_eq!(rows.len(), census.creatures);
            counts[0] += 1;
            counts[1] += rows.len();
            counts[2] += rows.values().filter(|r| r.health.is_some()).count();
            counts[3] += census.pets.len();
            let mut targets = BTreeMap::new();
            for p in &census.pets {
                let row = &rows[&p.serial];
                assert_eq!(&row.entry, p);
                eprintln!(
                    "{} #{} ({},{}) {:?}",
                    p.id, p.serial, p.col, p.row, row.health
                );
                if let Some((hp, cap)) = row.health.filter(|(hp, cap)| *hp > 0. && hp < cap) {
                    targets.insert(p.serial, (hp, cap));
                    counts[4] += 1;
                }
            }
            for row in rows
                .values()
                .filter(|r| matches!(r.entry.id.as_str(), "larva" | "rat" | "sheep" | "skeleton"))
            {
                if let Some((hp, _)) = row.health.filter(|(hp, _)| *hp > 0.) {
                    targets.insert(row.entry.serial, (hp, 0.));
                    counts[5] += 1;
                    if targets.len() >= 7 {
                        break;
                    }
                }
            }
            if targets.is_empty() {
                continue;
            }
            let bytes = copy(&raw, &targets).unwrap();
            let mut undo = bytes.clone();
            for (&id, &(hp, after)) in &targets {
                let at = rows[&id].field.unwrap();
                assert_eq!(bytes[at..at + 4], after.to_le_bytes());
                undo[at..at + 4].copy_from_slice(&hp.to_le_bytes());
            }
            assert_eq!(undo, raw);
            assert_eq!(inhabitants::inspect(&bytes).unwrap(), census);
            assert_eq!(
                quest_log::parse(&bytes).unwrap(),
                quest_log::parse(&raw).unwrap()
            );
            counts[6] += 1;
            if counts[6] == 1 {
                let (&serial, &(hp, _)) = targets.iter().next().unwrap();
                for change in [(hp, hp), (hp + 1., 0.), (hp, f32::NAN), (hp, f32::MAX)] {
                    assert!(copy(&raw, &BTreeMap::from([(serial, change)])).is_err());
                }
                assert!(copy(&raw, &BTreeMap::from([(0, (hp, 0.))])).is_err());
            }
        }
        eprintln!("files/records/verified/pets/healed/zeroed/copies {counts:?}");
        assert!(counts[0] > 0 && counts[2] > 0);
    }
}
