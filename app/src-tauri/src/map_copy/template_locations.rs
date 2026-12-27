//! Object positions are a reference for a material-only placement, never
//! changes to an object table. Show skipped records separately, including
//! when none of the objects in the chosen layout can be placed.
use ctw_structure::{
    grid_edit::placement::{reference_markers, MarkerIssue, SkippedMarkers},
    object_plan::Area,
    save_objects::{Object, Observation},
    template::Template,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Debug)]
pub(super) struct Location {
    id: String,
    name: String,
    col: usize,
    row: usize,
    present: usize,
}

#[derive(Serialize, Debug)]
pub(super) struct Issue {
    name: String,
    #[serde(flatten)]
    point: MarkerIssue,
}

pub(super) fn project(
    template: &Template,
    bytes: &[u8],
    variant: Option<usize>,
    area: Area,
    source: &Observation,
) -> Option<(Vec<Location>, SkippedMarkers, Vec<Issue>)> {
    let width = area.right.checked_sub(area.left)?.checked_add(1)?;
    let height = area.bottom.checked_sub(area.top)?.checked_add(1)?;
    let refs = reference_markers(template, bytes, variant, width, height)?;
    let mut present = BTreeMap::<_, usize>::new();
    for object in &source.objects {
        if object.on_map && !object.moving() {
            *present
                .entry((object.col as usize, object.row as usize))
                .or_default() += 1;
        }
    }
    let locations = refs
        .markers
        .into_iter()
        .map(|m| {
            if Object::moving_type(&m.id) || m.col >= width || m.row >= height {
                return None;
            }
            let (col, row) = (area.left + m.col, area.top + m.row);
            Some(Location {
                name: crate::save_structures::title(&m.id),
                id: m.id,
                col,
                row,
                present: present.get(&(col, row)).copied().unwrap_or_default(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let issues = refs
        .issues
        .into_iter()
        .map(|point| Issue {
            name: crate::save_structures::title(&point.id),
            point,
        })
        .collect();
    Some((locations, refs.skipped, issues))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_structure::{grid_edit::placement, portal_room::PortalRoom};
    use std::path::Path;

    #[test]
    fn configured_locations_match_cropped_cells_and_numbered_portal_offsets() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = Path::new(&data).parent().unwrap().join("Levels");
        let source = Observation {
            objects: vec![],
            rooms: vec![],
        };
        let mut counts = [0usize; 10];
        let mut max = 0;
        for row in crate::get_structure_catalog()["rows"].as_array().unwrap() {
            let (tpl, bytes) = crate::room_templates::checked_file(&levels, row).unwrap();
            let table = tpl.objects(&bytes).unwrap();
            let shapes = placement::requirements(&tpl, &bytes).unwrap();
            let (left, top) = (13, 20);
            for (i, shape) in shapes.iter().enumerate() {
                let area = Area {
                    left,
                    top,
                    right: left + shape.width - 1,
                    bottom: top + shape.height - 1,
                };
                let n = (shapes.len() > 1).then_some(i + 1);
                let (found, skip, issues) = project(&tpl, &bytes, n, area, &source).unwrap();
                assert_eq!(skip.invalid, table.skipped);
                assert_eq!(issues.len(), skip.invalid + skip.outside + skip.duplicate);
                assert!(issues
                    .windows(2)
                    .all(|p| p[0].point.record < p[1].point.record));
                for item in &issues {
                    let p = &item.point;
                    assert!(
                        !item.name.is_empty()
                            && p.record > 0
                            && p.record <= table.markers.len() + table.skipped
                    );
                    if p.reason == "invalid" {
                        let invalid = table
                            .rejected
                            .iter()
                            .find(|r| r.record == p.record)
                            .unwrap();
                        assert_eq!(invalid.id, p.id);
                        assert_eq!(
                            p.pixels,
                            invalid.pixel_bits.map(|v| Some(f32::from_bits(v)))
                        );
                        assert!(p.relative.is_none());
                        continue;
                    }
                    let index = p.record
                        - 1
                        - table
                            .rejected
                            .iter()
                            .filter(|r| r.record < p.record)
                            .count();
                    let original = &table.markers[index];
                    assert_eq!(p.id, original.id);
                    assert_eq!(
                        p.pixels,
                        [original.col, original.row].map(|n| Some(n as f32 * 60. + 30.))
                    );
                    if let Some([x, y]) = p.relative {
                        assert_eq!(p.reason, "duplicate");
                        assert!(x < shape.width && y < shape.height);
                        assert!(issues.iter().any(|other| other.point.record != p.record
                            && other.point.id == p.id
                            && other.point.relative == p.relative));
                        assert!(!found
                            .iter()
                            .any(|r| r.id == p.id && r.col == left + x && r.row == top + y));
                    } else {
                        assert_eq!(p.reason, "outside");
                    }
                }
                assert_eq!(
                    found.len() + skip.unselected + skip.outside + skip.duplicate,
                    table.markers.len()
                );
                counts[5] += usize::from(skip.invalid + skip.duplicate + skip.outside > 0);
                counts[6] += skip.invalid;
                counts[7] += skip.outside;
                counts[8] += skip.duplicate;
                counts[9] += skip.unselected;
                if let Some(room) = PortalRoom::from_template(&tpl, &bytes) {
                    let markers = room.previews()[i]["markers"].as_array().unwrap().clone();
                    assert_eq!(found.len(), markers.len());
                    for (a, b) in found.iter().zip(markers) {
                        assert_eq!(b["id"], a.id);
                        assert_eq!(b["col"], a.col - left);
                        assert_eq!(b["row"], a.row - top);
                    }
                    counts[2] += 1;
                } else if table.segment_count != 0 {
                    let mut expected = match row["file"].as_str().unwrap() {
                        "portal_old.map" => vec![("portal", 10, 6)],
                        "portal_m.map" => {
                            let mut v = vec![("greate_portal", 8, 12)];
                            if i == 0 {
                                v.push(("prison_door", 23, 6));
                            }
                            v
                        }
                        "ww_portal_01.map" => {
                            let mut v = vec![
                                ("portal", 21, 11),
                                ("fishborn_statue_01", 26, 11),
                                ("fishborn_statue_01", 16, 11),
                            ];
                            if i >= 2 {
                                v.extend([("fishborn_statue_01", 7, 13), ("passage_f", 10, 14)]);
                            } else {
                                v.push(("passage_f", 8, 14));
                            }
                            if i % 2 == 1 {
                                v.push(("fishborn_statue_01", 35, 13));
                            }
                            v
                        }
                        other => panic!("unexpected manual sheet {other}"),
                    };
                    let mut actual = found
                        .iter()
                        .map(|m| (m.id.as_str(), m.col - left, m.row - top))
                        .collect::<Vec<_>>();
                    expected.sort();
                    actual.sort();
                    assert_eq!(actual, expected, "{} #{i}", row["file"]);
                    counts[4] += 1;
                } else {
                    assert_eq!(skip.unselected, 0);
                    let [l, t, r, b] = tpl.grid.bounds.map(|v| v as usize);
                    let visible: Vec<_> = table
                        .markers
                        .iter()
                        .filter(|m| {
                            (l..=r).contains(&m.col)
                                && (t..=b).contains(&m.row)
                                && table.markers.iter().filter(|other| other == m).count() == 1
                        })
                        .collect();
                    assert_eq!(visible.len(), found.len());
                    for (a, b) in found.iter().zip(visible) {
                        assert_eq!(a.id, b.id);
                        assert_eq!(a.col - left + l, b.col);
                        assert_eq!(a.row - top + t, b.row);
                    }
                    counts[usize::from(!table.markers.is_empty() || table.skipped > 0)] += 1;
                }
                counts[3] += found.len();
                max = max.max(found.len());
                assert!(found.iter().all(|m| m.present == 0
                    && !m.name.is_empty()
                    && (left..=area.right).contains(&m.col)
                    && (top..=area.bottom).contains(&m.row)));
                assert!(project(
                    &tpl,
                    &bytes,
                    n,
                    Area {
                        right: area.right + 1,
                        ..area
                    },
                    &source
                )
                .is_none());
            }
        }
        eprintln!("template locations [empty, fixed, numbered, positions, manual, partial, invalid, outside, duplicate, unselected] = {counts:?}, maximum {max}");
        assert_eq!(
            (counts[0], counts[1], counts[2], counts[4], counts[5]),
            (784, 578, 48, 23, 18)
        );
        assert_eq!(counts[0] + counts[1] + counts[2] + counts[4], 1433);
        assert_eq!(&counts[6..], &[11, 9, 18, 42]);
    }

    #[test]
    fn configured_portal_18_uses_assembled_columns_and_does_not_claim_existing_objects() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let bytes =
            std::fs::read(Path::new(&data).parent().unwrap().join("Levels/portal.map")).unwrap();
        let tpl = ctw_structure::template::decode(&bytes).unwrap();
        let area = Area {
            left: 104,
            top: 66,
            right: 126,
            bottom: 79,
        };
        let object = |id: &str, serial| Object {
            id: id.into(),
            col: 116,
            row: 74,
            on_map: true,
            serial,
            marker: 5,
        };
        let source = Observation {
            objects: vec![
                object("tree", 1),
                object("portal", 2),
                object("goblin_airship", 3),
            ],
            rooms: vec![],
        };
        let (mut found, skipped, issues) = project(&tpl, &bytes, Some(18), area, &source).unwrap();
        assert!(issues.is_empty());
        assert_eq!(skipped, SkippedMarkers::default());
        found.sort_by_key(|a| a.col);
        let values = found
            .iter()
            .map(|a| (a.id.as_str(), a.col, a.row, a.present))
            .collect::<Vec<_>>();
        assert_eq!(
            values,
            [("prison_door", 108, 74, 0), ("portal", 116, 74, 2)]
        );
        assert!(project(&tpl, &bytes, None, area, &source).is_none());
        assert!(project(&tpl, &bytes, Some(25), area, &source).is_none());
        let item = serde_json::to_value(&found[0]).unwrap();
        assert_eq!(item.as_object().unwrap().len(), 5);
        assert!(item.get("serial").is_none() && item.get("marker").is_none());
    }
}
