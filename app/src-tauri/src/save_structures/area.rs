//! The rectangle is a filter for an explicit list of disk records. It is
//! never a terrain stroke, an ownership claim or an instruction to remove.
use super::{in_area, save_objects, Area, Observation, Result};
use crate::save_map::Selected;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

const MAX: usize = 512;

fn classify(
    table: &Observation,
    width: usize,
    height: usize,
    area: Area,
    visible: &[u32],
) -> Result<(usize, Vec<(u32, &'static str)>)> {
    if area.left > area.right
        || area.top > area.bottom
        || area.right >= width
        || area.bottom >= height
    {
        return Err("框选坐标超出当前地图".into());
    }
    if visible.is_empty()
        || visible.len() > MAX
        || table.rooms.len() > 512
        || table.objects.len() > 20_000
    {
        return Err("请将范围或筛选结果缩小到 1 至 512 条记录".into());
    }
    let wanted = visible.iter().copied().collect::<BTreeSet<_>>();
    if wanted.len() != visible.len() {
        return Err("框选列表包含重复序号".into());
    }
    let mut cells = BTreeMap::new();
    for o in &table.objects {
        o.validate_position(width, height)?;
        if o.on_map {
            *cells.entry((o.col, o.row)).or_insert(0usize) += 1;
        }
    }
    let mut rows = Vec::new();
    let mut inside = 0;
    for o in &table.objects {
        if !o.on_map
            || !(area.left..=area.right).contains(&(o.col as usize))
            || !(area.top..=area.bottom).contains(&(o.row as usize))
        {
            continue;
        }
        inside += 1;
        if !wanted.contains(&o.serial) {
            continue;
        }
        if visible.get(rows.len()) != Some(&o.serial) {
            return Err("范围内对象与原档的顺序不一致".into());
        }
        // Always use the complete table, even if a search excluded the
        // other record at this position or the other room registration.
        let status = if o.moving() {
            "moving"
        } else if cells[&(o.col, o.row)] > 1 {
            "shared"
        } else if table
            .rooms
            .iter()
            .filter(|r| in_area(o, r.area))
            .nth(1)
            .is_some()
        {
            "overlap"
        } else {
            "ready"
        };
        rows.push((o.serial, status));
    }
    if rows.len() != visible.len() {
        return Err("有记录不在当前存档或所选范围内".into());
    }
    Ok((inside, rows))
}

fn inspect(roots: &[PathBuf], source: &Selected, area: Area, visible: &[u32]) -> Result<Value> {
    let raw = source.read(roots)?;
    let (map, table) = save_objects::decode(&raw)?;
    let (inside, mut rows) = classify(&table, map.width, map.height, area, visible)?;
    let eligible = rows
        .iter()
        .filter(|(_, status)| *status == "ready")
        .map(|v| v.0)
        .collect::<Vec<_>>();
    let held = if eligible.is_empty() {
        BTreeMap::new()
    } else {
        save_objects::removal_protection(&raw, &eligible)?
    };
    for (serial, status) in &mut rows {
        if held.contains_key(serial) {
            *status = "protected";
        }
    }
    if source.read(roots)? != raw {
        return Err("存档在框选核对时发生变化，请重新读取".into());
    }
    Ok(json!({
        "ok":true,"live":false,"read_only":true,"executed":false,
        "can_delete":false,"ownership_confirmed":false,
        "source_sha256":source.sha256,"captured_ms":source.modified_ms,
        "width":map.width,"height":map.height,"area":area,
        "inside":inside,"rows":rows,"protected":held
    }))
}

#[tauri::command(async)]
pub(crate) fn review_saved_object_area(
    source: Selected,
    area: Area,
    visible: Vec<u32>,
) -> Result<Value> {
    inspect(&crate::save_roots(), &source, area, &visible)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_structures::generation::added::tests::selected;
    use save_objects::{Object, Room};
    use std::fs;

    fn obj(serial: u32, id: &str, x: i32, y: i32) -> Object {
        Object {
            serial,
            id: id.into(),
            marker: 0,
            col: x,
            row: y,
            on_map: y >= 0,
        }
    }

    #[test]
    fn hidden_neighbours_and_overlaps_still_block_bulk_picks() {
        let area = Area {
            left: 1,
            top: 1,
            right: 4,
            bottom: 4,
        };
        let cell = Area {
            left: 3,
            top: 3,
            right: 3,
            bottom: 3,
        };
        let table = Observation {
            objects: vec![
                obj(9, "tower", 1, 1),
                obj(3, "a", 2, 2),
                obj(7, "b", 2, 2),
                obj(4, "gate", 3, 3),
                obj(8, "dwarf_ghost", 4, 4),
                obj(6, "frostling_camp", 2, -1),
                obj(2, "other", 0, 0),
            ],
            rooms: vec![
                Room { kind: 1, area },
                Room {
                    kind: 2,
                    area: cell,
                },
            ],
        };
        assert_eq!(
            classify(&table, 5, 5, area, &[9, 3, 4, 8]).unwrap(),
            (
                5,
                vec![(9, "ready"), (3, "shared"), (4, "overlap"), (8, "moving")]
            )
        );
        assert_eq!(
            classify(&table, 5, 5, cell, &[4]).unwrap(),
            (1, vec![(4, "overlap")])
        );
        for ids in [
            vec![],
            vec![9, 9],
            vec![3, 9],
            vec![2],
            vec![6],
            vec![u32::MAX],
            vec![8; 513],
        ] {
            assert!(classify(&table, 5, 5, area, &ids).is_err());
        }
        for bad in [
            Area { top: 5, ..area },
            Area {
                left: 4,
                right: 2,
                ..area
            },
            Area { bottom: 5, ..area },
            Area {
                right: usize::MAX,
                ..area
            },
        ] {
            assert!(classify(&table, 5, 5, bad, &[9]).is_err());
        }
    }

    #[test]
    fn configured_rectangles_select_only_unique_fixed_unprotected_records() {
        if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
            return;
        }
        let _scope = crate::test_saves::isolated();
        let roots = crate::test_saves::current().unwrap();
        let mut totals = [0usize; 7];
        for path in crate::save_map::paths(&roots) {
            let raw = fs::read(&path).unwrap();
            let source = selected(&path);
            let (grid, table) = save_objects::decode(&raw).unwrap();
            let area = Area {
                left: 0,
                top: 0,
                right: grid.width - 1,
                bottom: grid.height - 1,
            };
            let ids = table
                .objects
                .iter()
                .filter(|o| o.on_map)
                .map(|o| o.serial)
                .collect::<Vec<_>>();
            for chunk in ids.chunks(MAX) {
                let report = inspect(&roots, &source, area, chunk).unwrap();
                assert_eq!(report["inside"], ids.len());
                assert_eq!(report["can_delete"], false);
                assert_eq!(report["ownership_confirmed"], false);
                let mut picks = Vec::new();
                for (&id, row) in chunk.iter().zip(report["rows"].as_array().unwrap()) {
                    assert_eq!(row[0], id);
                    let o = table.objects.iter().find(|v| v.serial == id).unwrap();
                    let shared = table
                        .objects
                        .iter()
                        .filter(|v| (v.col, v.row) == (o.col, o.row))
                        .count()
                        > 1;
                    let overlap = table.rooms.iter().filter(|r| in_area(o, r.area)).count() > 1;
                    let key = match row[1].as_str().unwrap() {
                        "ready" => {
                            assert!(!shared && !overlap && o.anchor().is_some());
                            picks.push(id);
                            1
                        }
                        "shared" => {
                            assert!(shared);
                            2
                        }
                        "overlap" => {
                            assert!(overlap);
                            3
                        }
                        "protected" => {
                            assert!(report["protected"][id.to_string()].is_string());
                            4
                        }
                        "moving" => {
                            assert!(o.moving());
                            5
                        }
                        other => panic!("{other}"),
                    };
                    totals[key] += 1;
                }
                if !picks.is_empty() {
                    let (bytes, proof) = save_objects::remove_copy(&raw, &picks).unwrap();
                    let (after, rest) = save_objects::decode(&bytes).unwrap();
                    assert_eq!(proof.removed, picks.len());
                    assert!(grid == after);
                    assert_eq!(rest.rooms, table.rooms);
                    assert!(rest
                        .objects
                        .iter()
                        .eq(table.objects.iter().filter(|o| !picks.contains(&o.serial))));
                    totals[6] += grid.tiles.len();
                }
                if totals[0] == 0 {
                    let mut stale = source.clone();
                    stale.sha256 = "0".repeat(64);
                    assert!(inspect(&roots, &stale, area, chunk).is_err());
                }
            }
            totals[0] += 1;
            assert!(source.read(&roots).unwrap() == raw);
        }
        eprintln!("area files/eligible/shared/overlap/protected/moving/unchanged cells {totals:?}");
        assert!(totals[0] > 0 && totals[1] > 0 && totals[6] > 0);
    }
}
