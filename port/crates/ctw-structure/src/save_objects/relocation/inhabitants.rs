//! A disk observation has no connection to a live world. Read creature
//! transforms and fixed records through their own tables, never inventory,
//! recipes, spell costs, or a raw search for item names.
use super::{creatures, quest_log, residents, Cursor, Result};
use crate::save_map;
use crate::save_objects::{after_auxiliary_grid, world_records};
use serde::Serialize;
use std::collections::BTreeSet;
mod pairing;
pub use pairing::Pair;

pub const PET_TYPES: &[&str] = &["basilisk_pet", "catowl_pet", "crip_catowl_pet", "imp_pet"];
pub const HOUSE_TYPES: &[&str] = &[
    "basilisk_pet_house",
    "cat_pet_house",
    "crip_cat_pet_house",
    "imp_pet_house",
    "primal_pet_house",
];
pub const MAGIC_DOORS: &[&str] = &["mportal", "mportal_s"];

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
pub struct Entry {
    pub id: String,
    pub serial: u32,
    pub col: i32,
    pub row: i32,
    pub on_map: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
pub struct Census {
    pub width: usize,
    pub height: usize,
    pub creatures: usize,
    pub objects: usize,
    pub pets: Vec<Entry>,
    pub houses: Vec<Entry>,
    pub links: Vec<Pair>,
    pub doors: Vec<Entry>,
}

pub(super) fn creature(id: &str, t: &super::Transform, w: usize, h: usize) -> Result<Entry> {
    let cell = |n: f32| -> Result<i32> {
        let pos = (n / 60.0).floor();
        if !(-1_000_000.0..=1_000_000.0).contains(&pos) {
            return Err("存档宠物的坐标超出可核对范围");
        }
        Ok(pos as i32)
    };
    let (col, row) = (cell(t.x)?, cell(t.y)?);
    Ok(Entry {
        id: id.into(),
        serial: t.serial,
        col,
        row,
        on_map: (0..w as i32).contains(&col) && (0..h as i32).contains(&row),
    })
}

/// Pair only reciprocal typed references in the same file. A missing pair
/// does not imply a vacant house, a new spawn or a particular population cap.
pub fn inspect(data: &[u8]) -> Result<Census> {
    let (map, cells) = save_map::decode_located(data)?;
    let (w, h) = (map.width, map.height);
    let (objects, table, pos) = world_records(data, after_auxiliary_grid(&map, cells)?, w, h)?;
    let recent = save_map::is_recent_magic(data);
    let (_, pos, mut links) = residents::located(data, pos, w, h, recent)?;
    let mut c = Cursor { data, pos };
    let mut serials = BTreeSet::new();
    let mut pets = Vec::new();
    let mut candidates = Vec::new();
    let count = creatures::visit(&mut c, &mut links, |id, t, range| {
        if !serials.insert(t.serial) {
            return Err("生物表内序号重复，无法区分同类记录");
        }
        if PET_TYPES.contains(&id) {
            if let Some(row) = pairing::pet(data, range, id, t.serial) {
                candidates.push(row);
            }
            pets.push(creature(id, t, w, h)?);
        }
        Ok(())
    })?;
    let (_, range, _) = quest_log::located(data)?;
    if c.pos > range.start || range.start - c.pos > 4 * 1024 * 1024 {
        return Err("生物表与任务表边界不符");
    }
    let mut houses = Vec::new();
    let mut markers = Vec::new();
    let mut doors = Vec::new();
    for (row, record) in objects.objects.iter().zip(&table.records) {
        let group = if HOUSE_TYPES.contains(&row.id.as_str()) {
            if let Some(pair) = pairing::house(data, row, record) {
                markers.push(pair);
            }
            &mut houses
        } else if MAGIC_DOORS.contains(&row.id.as_str()) {
            &mut doors
        } else {
            continue;
        };
        group.push(Entry {
            id: row.id.clone(),
            serial: row.serial,
            col: row.col,
            row: row.row,
            on_map: row.on_map,
        });
    }
    Ok(Census {
        width: w,
        height: h,
        creatures: count,
        objects: objects.objects.len(),
        pets,
        houses,
        links: pairing::match_pairs(data, candidates, markers),
        doors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_world_files_count_records_in_the_correct_table() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut totals = [0usize; 9];
        for (i, path) in paths.split('|').filter(|p| !p.is_empty()).enumerate() {
            let bytes = std::fs::read(path).unwrap();
            let report = inspect(&bytes).unwrap_or_else(|e| panic!("file {i}: {e}"));
            let (map, obs) = crate::save_objects::decode(&bytes).unwrap();
            assert_eq!((map.width, map.height), (report.width, report.height));
            assert_eq!(obs.objects.len(), report.objects);
            assert_eq!(
                obs.objects
                    .iter()
                    .filter(|r| HOUSE_TYPES.contains(&r.id.as_str()))
                    .count(),
                report.houses.len()
            );
            assert_eq!(
                obs.objects
                    .iter()
                    .filter(|r| MAGIC_DOORS.contains(&r.id.as_str()))
                    .count(),
                report.doors.len()
            );
            assert!(report
                .pets
                .iter()
                .all(|p| PET_TYPES.contains(&p.id.as_str())));
            assert!(report.pets.len() <= report.creatures);
            if !(report.pets.is_empty() && report.houses.is_empty() && report.doors.is_empty()) {
                eprintln!(
                    "world {i} pets {:?}, houses {:?}, doors {:?}",
                    report.pets, report.houses, report.doors
                );
            }
            let n = report.doors.iter().filter(|e| e.id == "mportal").count();
            for (v, k) in totals.iter_mut().zip([
                1,
                report.creatures,
                report.objects,
                report.pets.len(),
                report.houses.len(),
                n,
                report.doors.len() - n,
                usize::from(!report.pets.is_empty()),
                usize::from(!report.houses.is_empty()),
            ]) {
                *v += k;
            }
        }
        eprintln!("census files/creatures/objects/pets/houses/mportal/mportal_s/worlds_pets/worlds_houses {totals:?}");
        assert!(totals[0] > 0);
    }

    #[test]
    fn no_inventory_or_ordinary_structure_can_imply_a_pet_or_spell_door() {
        assert!(inspect(b"imp_pet\0imp_pet_house\0mportal\0").is_err());
        assert!(!PET_TYPES.contains(&"imp_pet_house"));
        assert!(!HOUSE_TYPES.contains(&"imp_pet"));
        assert!(!MAGIC_DOORS.contains(&"portal"));
        let t = super::super::Transform {
            flat: false,
            serial: 11,
            x: 119.75,
            y: 60.0,
        };
        let row = creature("imp_pet", &t, 2, 2).unwrap();
        assert_eq!((row.col, row.row, row.on_map), (1, 1, true));
        let row = creature("imp_pet", &super::super::Transform { y: -0.5, ..t }, 2, 2).unwrap();
        assert_eq!((row.col, row.row, row.on_map), (1, -1, false));
    }
}
