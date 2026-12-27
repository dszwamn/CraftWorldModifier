use serde_json::Value;

const MAX_ROOM_CELLS: usize = 10_000_000;
const MAX_ROOM_RECORDS: usize = 50_000;

fn validate_match_inputs(tiles_len: usize, width: usize, records_len: usize) -> Result<(), String> {
    if width == 0 {
        return Err("房间匹配地图宽度不能为 0".into());
    }
    if tiles_len == 0 || tiles_len % width != 0 {
        return Err("房间匹配地图单元数量与宽度不一致".into());
    }
    if tiles_len > MAX_ROOM_CELLS {
        return Err("房间匹配地图尺寸超出安全范围".into());
    }
    if records_len > MAX_ROOM_RECORDS {
        return Err("房间记录数量超出安全范围".into());
    }
    Ok(())
}

pub(super) fn match_templates(
    structures: &mut [Value],
    records: &[Value],
    tiles: &[(u16, u16)],
    width: usize,
    process: &ctw_memory::LiveProcess,
    reference: &super::save_map::Reference,
) -> Result<usize, String> {
    if !structures.iter().any(super::room_templates::relevant) {
        return Ok(0);
    }
    validate_match_inputs(tiles.len(), width, records.len())?;
    let image = process.image_path().ok_or("游戏目录不可用")?;
    let levels = std::path::Path::new(&image)
        .parent()
        .ok_or("游戏目录不可用")?
        .join("Levels");
    let resources: Vec<_> = reference
        .names
        .iter()
        .map(|(&id, name)| (id, name.as_str()))
        .collect();
    let eligible: Vec<_> = records
        .iter()
        .filter(|r| reference.names.is_empty() || reference.agrees(&r["candidate_bounds"], width))
        .cloned()
        .collect();
    let catalog = super::get_structure_catalog();
    super::room_templates::refine(
        structures,
        &eligible,
        tiles,
        width,
        &levels,
        &resources,
        catalog["rows"].as_array().ok_or("内嵌结构目录缺失")?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_invalid_room_grid_before_template_access() {
        assert!(validate_match_inputs(10, 0, 1).is_err());
        assert!(validate_match_inputs(10, 3, 1).is_err());
        assert!(validate_match_inputs(MAX_ROOM_CELLS + 1, 1, 1).is_err());
        assert!(validate_match_inputs(10, 5, MAX_ROOM_RECORDS + 1).is_err());
        assert!(validate_match_inputs(10, 5, MAX_ROOM_RECORDS).is_ok());
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn match_new_room_inside_older_overlapping_registration() {
        use std::fs;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/research/portal-clean-room-20261026/reentry-20261026");
        let bytes = fs::read(root.join("portal.map.source.bin")).unwrap();
        let tpl = ctw_structure::template::decode(&bytes).unwrap();
        let resources: Vec<_> = tpl
            .names
            .iter()
            .map(|(&id, name)| (id, name.as_str()))
            .collect();
        let entry = json!({"file":"portal.map","width":tpl.grid.width,"height":tpl.grid.height,"bounds":tpl.grid.bounds,"template_version":tpl.grid.version,"size":bytes.len()});
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        let file = folder.join("portal.map");
        fs::write(&file, &bytes).unwrap();
        let mut tiles: Vec<_> = fs::read(root.join("map_tiles.bin"))
            .unwrap()
            .chunks_exact(32)
            .map(|cell| {
                (
                    u16::from_le_bytes([cell[0], cell[1]]),
                    u16::from_le_bytes([cell[2], cell[3]]),
                )
            })
            .collect();
        tiles[72 * 230 + 105] = (329, 329);
        let objects = vec![
            json!({"id":"portal","col":119,"row":74}),
            json!({"id":"prison_door","col":111,"row":74}),
            json!({"id":"tree","col":105,"row":72}),
        ];
        let entries: Vec<_> = fs::read(root.join("underroom_records.bin"))
            .unwrap()
            .chunks_exact(52)
            .enumerate()
            .skip(7)
            .map(|(i, bytes)| {
                let number =
                    |k: usize| f32::from_le_bytes(bytes[k..k + 4].try_into().unwrap()) as f64;
                let (c, r, w, h) = ctw_structure::span_bounds(
                    number(4),
                    number(8),
                    number(12),
                    number(16),
                    230,
                    100,
                )
                .unwrap();
                let bounds = json!({"col": c, "row": r, "width": w, "height": h});
                let mut record = json!({
                    "native_type":0, "record_index":i, "native_record_index":i,
                    "native_anchor_col":number(4), "native_anchor_row":number(8),
                    "candidate_bounds":bounds, "col":c, "row":r, "width":w, "height":h
                });
                let result = ctw_structure::estimate_native_occupancy(
                    &tiles, 230, 100, c as usize, r as usize, w as usize, h as usize,
                )
                .unwrap();
                record
                    .as_object_mut()
                    .unwrap()
                    .extend(result.as_object().unwrap().clone());
                record
            })
            .collect();
        let (mut regions, _) = ctw_structure::display_regions(&entries, &objects, &[]).unwrap();
        assert_eq!(regions.len(), 1);
        let refine = |rows: &mut [Value], records: &[Value]| {
            crate::room_templates::refine(
                rows,
                records,
                &tiles,
                230,
                folder,
                &resources,
                std::slice::from_ref(&entry),
            )
            .unwrap()
        };
        let mut unchanged = regions.clone();
        unchanged[0]["occupancy_state"] = json!("exact");
        assert_eq!(refine(&mut unchanged, &entries), 0);
        let mut duplicated = entries.clone();
        duplicated[0]["candidate_bounds"] = entries[1]["candidate_bounds"].clone();
        assert_eq!(refine(&mut regions, &duplicated), 0);
        assert!(!regions[0]["layer_candidates"]
            .as_array()
            .unwrap()
            .is_empty());
        assert_eq!(refine(&mut regions, &entries), 1);
        let hit = &regions[0];
        assert!(hit.get("layer_candidates").is_none());
        assert!(hit.get("object_candidate").is_none());
        assert_eq!(hit["template_match"]["record_index"], 8);
        assert_eq!(hit["occupied_cells"], 172);
        assert_eq!(
            hit["template_match"]["objects"].as_array().unwrap().len(),
            2
        );
        assert_eq!(hit["linked_objects"].as_array().unwrap().len(), 3);
        assert_eq!(ctw_structure::mask_cells(hit).len(), 172);
        assert!(!ctw_structure::mask_cells(hit).contains(&(105, 72)));
        // Exercise the desktop replay with the measured tile pair and the
        // two recorded room anchors. The tree and (105,72) are deliberately
        // unrelated additions, not part of the historical room.
        let prior =
            fs::read(root.join("../deletion-20261026/post_delete_recheck_map_tiles.bin")).unwrap();
        let cleared: Vec<_> = prior
            .chunks_exact(32)
            .map(|cell| {
                (
                    u16::from_le_bytes([cell[0], cell[1]]),
                    u16::from_le_bytes([cell[2], cell[3]]),
                )
            })
            .collect();
        let materials = tiles
            .iter()
            .chain(&cleared)
            .flat_map(|&(a, b)| [a, b])
            .filter(|&n| n != u16::MAX)
            .map(|n| {
                (
                    n,
                    tpl.names
                        .get(&n)
                        .cloned()
                        .unwrap_or_else(|| format!("sample_{n}")),
                )
            })
            .collect();
        let before = ctw_structure::room_review::World {
            width: 230,
            height: 100,
            tiles: cleared,
            objects: Vec::new(),
            materials,
        };
        let after = ctw_structure::room_review::World {
            tiles: tiles.clone(),
            objects: serde_json::from_value(json!(objects)).unwrap(),
            ..before.clone()
        };
        let replay = crate::room_history::generation::replay_fixture(before, after, hit);
        assert_eq!(replay["archived"], true);
        let changes = &replay["changes"];
        assert_eq!(changes["added"], 267);
        assert_eq!(changes["added_objects"].as_array().unwrap().len(), 2);
        assert_eq!(changes["replay"]["remaining_layers"], 2);
        assert_eq!(changes["replay"]["remaining_objects"], 1);
        assert_eq!(changes["replay"]["roundtrip"], true);
        if std::env::var_os("CTW_UI_FIXTURES").is_some() {
            println!("CTW_GENERATION={replay}");
            println!("CTW_ROOM={hit}");
        }
        assert_eq!(hit["can_delete"], false);
        assert!(!ctw_structure::exact_mask(hit));
    }
}
