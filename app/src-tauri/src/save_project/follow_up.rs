//! Read a user-selected follow-up file as bytes, never as a path. Rebuild the
//! exact preview against its original source and compare semantic fields,
//! independent of table order, dictionary numbering or unrelated file bytes.
use super::{digest, save_map, save_table, Plan, Result, Review, Source};
#[cfg(test)]
use crate::SAVE_VERSION;
use crate::{item_display_names, read_config, read_u32_at, save_quests, save_tables, tech_catalog};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

mod boundary;

const MAX_FILE: usize = 64 * 1024 * 1024;
const MAX_HEADER: usize = super::MAX_PLAN + 32 * 1024;
const EMPTY: u16 = u16::MAX;
const INVENTORY: usize = 4;
const TECH: usize = 5;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(untagged)]
enum Origin {
    Slot(Source),
    Retained { retained: bool },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    source: Origin,
    plan: Plan,
    revision: String,
    sha256: String,
}

// State indexes are shared by the compact grid rows and the file viewer.
const MATCHED: usize = 0;
const ORIGINAL: usize = 1;
const DIFFERENT: usize = 2;
const MISSING: usize = 3;
const OUTSIDE: usize = 4;

fn outcome<T: PartialEq>(old: Option<T>, target: Option<T>, actual: Option<T>) -> Option<usize> {
    if old == target {
        return (actual != old).then_some(OUTSIDE);
    }
    Some(if actual.is_none() {
        MISSING
    } else if actual == target {
        MATCHED
    } else if actual == old {
        ORIGINAL
    } else {
        DIFFERENT
    })
}

type Entry = (i64, f32);
type Entries = BTreeMap<String, Entry>;
#[derive(Serialize, Debug)]
struct Record {
    kind: usize,
    status: usize,
    id: String,
    title: String,
    before: Option<Entry>,
    expected: Option<Entry>,
    actual: Option<Entry>,
}

#[derive(Serialize, Debug, Default)]
pub(crate) struct Report {
    ok: bool,
    read_only: bool,
    same_world_confirmed: bool,
    original_sha256: String,
    copy_sha256: String,
    sha256: String,
    revision: String,
    width: usize,
    height: usize,
    // Inventory, technology, front, inner, water and exploration are all
    // counted separately. Protected grotto rows do not add to the totals.
    counts: [[usize; 5]; 6],
    target_cells: usize,
    records: Vec<Record>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    basics: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    residents: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    roster: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    object_targets: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    boundary: Option<boundary::Audit>,
    // Independently verified retained sides, including those outside the
    // one-cell border. [side, position, original material, observed material]
    #[serde(skip_serializing_if = "Option::is_none")]
    grotto: Option<Vec<[u32; 4]>>,
    materials: Vec<String>,
    // [layer, status, cell, before, expected, actual]
    layers: Vec<[u32; 6]>,
    quests: Vec<serde_json::Value>,
    objects: serde_json::Value,
    fields: serde_json::Value,
    rooms: serde_json::Value,
}

fn records(bytes: &[u8], tech: bool) -> Result<Entries> {
    let mut out = BTreeMap::new();
    for row in save_table(bytes, tech)? {
        let key = row.id.to_ascii_lowercase();
        if !row.progress.is_finite() || out.insert(key, (row.value, row.progress)).is_some() {
            return Err(format!("条目标识重复或进度异常 · {}", row.id));
        }
    }
    Ok(out)
}

impl Report {
    fn table(
        &mut self,
        kind: usize,
        old: &Entries,
        target: &Entries,
        actual: &Entries,
    ) -> Result<()> {
        let names = item_display_names(&read_config());
        if !old.keys().eq(target.keys()) {
            return Err("副本条目标识与原文件不一致".into());
        }
        let ids = old.keys().chain(actual.keys()).collect::<BTreeSet<_>>();
        for id in ids {
            let before = old.get(id).copied();
            let expected = target.get(id).copied();
            let value = actual.get(id).copied();
            let Some(status) = outcome(before, expected, value) else {
                continue;
            };
            self.counts[kind][status] += 1;
            self.records.push(Record {
                kind,
                status,
                id: id.clone(),
                title: if kind == TECH {
                    tech_catalog::embedded_title(id).to_owned()
                } else {
                    names.get(id).unwrap_or(id).clone()
                },
                before,
                expected,
                actual: value,
            });
        }
        Ok(())
    }

    fn grid(&mut self, frames: [&(save_map::SaveMap, save_map::Environment); 3]) -> Result<()> {
        let (w, h) = (frames[0].0.width, frames[0].0.height);
        self.width = w;
        self.height = h;
        // Map indices are local to each save. Translate to one shared name
        // table before comparing, reserving zero for the empty layer.
        let mut keys = BTreeMap::new();
        self.materials.push(String::new());
        let mut dictionaries = Vec::new();
        for (map, env) in frames {
            if map.width != w
                || map.height != h
                || map.tiles.len() != w * h
                || env.explored.len() != w * h
                || env.water.len() != w * h
            {
                return Err("地图尺寸不一致，不能逐格对照".into());
            }
            if !env.known_codes() {
                return Err("有无法确认的水位记录，不能完整对照".into());
            }
            let mut lookup = BTreeMap::from([(EMPTY, 0u32)]);
            for (id, name) in &map.names {
                let label = name.to_ascii_lowercase();
                let shared = *keys.entry(label.clone()).or_insert_with(|| {
                    self.materials.push(label);
                    (self.materials.len() - 1) as u32
                });
                lookup.insert(*id, shared);
            }
            dictionaries.push(lookup);
        }
        let read = |which: usize, index: usize| -> Result<[u32; 4]> {
            let (map, env) = frames[which];
            let (front, inner) = map.tiles[index];
            let dict = &dictionaries[which];
            Ok([
                *dict.get(&front).ok_or("前景材质未登记")?,
                *dict.get(&inner).ok_or("内层材质未登记")?,
                env.water[index] as u32,
                env.explored[index] as u32,
            ])
        };
        for i in 0..w * h {
            let (a, b, c) = (read(0, i)?, read(1, i)?, read(2, i)?);
            self.target_cells += usize::from(a != b);
            for k in 0..4 {
                let Some(status) = outcome(Some(a[k]), Some(b[k]), Some(c[k])) else {
                    continue;
                };
                self.counts[k][status] += 1;
                self.layers
                    .push([k as u32, status as u32, i as u32, a[k], b[k], c[k]]);
            }
        }
        Ok(())
    }
}

pub(super) fn compare(original: &[u8], review: &Review, latest: &[u8]) -> Result<Report> {
    if read_u32_at(latest, 4) != read_u32_at(original, 4) {
        return Err("请选择与原档对应的同一世界文件".into());
    }
    let same_copy = latest == review.bytes;
    if !same_copy {
        save_tables::check(latest, None)?;
    }
    let mut result = Report {
        revision: review.revision.clone(),
        read_only: true,
        original_sha256: digest(original),
        copy_sha256: digest(&review.bytes),
        sha256: digest(latest),
        ..Report::default()
    };
    let first = save_map::decode_environment(original)?;
    let projected;
    let before_basics;
    let second = if let Some(objects) = &review.objects {
        objects.map.clone()
    } else {
        before_basics = review.basics.project(&review.bytes);
        projected = review.people.grid(original, &before_basics)?;
        save_map::decode_copy_environment(original, &projected)?
    };
    // A resized copy can still contain names with no remaining uses. Bind
    // its record readers to verified bytes while decoding the actual grid.
    let mut reference = None;
    let last = if same_copy {
        second.clone()
    } else {
        save_map::decode_environment(latest)
            .or_else(|_| save_map::decode_copy_environment(original, latest))
            .or_else(|error| {
                if review.bytes.len() == original.len() || latest.len() != review.bytes.len() {
                    return Err(error);
                }
                let (grid, base) = save_map::compare_resized_grid(original, &review.bytes, latest)?;
                reference = Some(base);
                Ok(grid)
            })
            .map_err(|e| format!("对照文件无法核对地图 · {e}"))?
    };
    let non_grid = reference.as_deref().unwrap_or(latest);
    result.basics = review.basics.compare(original, non_grid, same_copy)?;
    (result.residents, result.roster) = review.people.compare(original, non_grid, same_copy)?;
    result.grid([&first, &second, &last])?;
    result.grotto = boundary::grotto(
        &review.project,
        [&first.0, &second.0, &last.0],
        &result.materials,
    )?;
    for kind in [INVENTORY, TECH] {
        let tech = kind == TECH;
        result.table(
            kind,
            &records(original, tech)?,
            &records(&review.bytes, tech)?,
            &records(latest, tech)?,
        )?;
    }
    let quests = save_quests::compare_files(original, latest)
        .map_err(|e| format!("任务记录无法完整对照 · {e}"))?;
    result.quests = quests["changes"]
        .as_array()
        .ok_or("任务变化格式异常")?
        .clone();
    result.fields = crate::world_activity::fields::compare_files(original, non_grid);
    let levels = crate::local_data::file_root().map(|root| root.join("Levels"));
    let original_objects = ctw_structure::save_objects::decode(original).map(|v| v.1);
    let latest_objects = if same_copy {
        match &review.objects {
            Some(checked) => Ok(checked.remaining.clone()),
            None => original_objects.clone(),
        }
    } else {
        ctw_structure::save_objects::decode(non_grid)
            .map(|v| v.1)
            .or_else(|_| ctw_structure::save_objects::decode_derived(original, latest))
    };
    if let Some(checked) = &review.objects {
        result.object_targets =
            checked.outcomes(original_objects.as_ref().ok(), latest_objects.as_ref().ok());
    }
    match (original_objects, latest_objects) {
        (Ok(old), Ok(new)) => {
            result.objects = crate::save_structures::changes(&old, &new);
            result.rooms = levels
                .as_deref()
                .filter(|p| p.is_dir())
                .ok_or_else(|| "未找到本机 Levels 目录，无法核对结构模板".to_string())
                .and_then(|root| {
                    crate::save_structures::history::compare_observations(
                        (first.0, old),
                        (last.0, new),
                        root,
                    )
                })
                .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}));
        }
        (Err(e), _) | (_, Err(e)) => {
            result.objects = serde_json::json!({"ok":false,"error":e});
            result.rooms = result.objects.clone();
        }
    }
    result.boundary = boundary::audit(&review.project, review.verified_room.as_ref(), &result)?;
    result.ok = true;
    Ok(result)
}

pub(super) fn unpack_file<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    max_header: usize,
    sha256: fn(&T) -> &str,
) -> Result<(T, &[u8])> {
    let len = read_u32_at(bytes, 0).ok_or("对照请求缺少清单")? as usize;
    if !(1..=max_header.min(MAX_HEADER)).contains(&len)
        || bytes.len() < 4 + len
        || !(8..=MAX_FILE).contains(&(bytes.len() - 4 - len))
    {
        return Err("清单或对照文件大小异常".into());
    }
    let header: T = serde_json::from_slice(&bytes[4..4 + len]).map_err(|_| "对照清单格式不符")?;
    let latest = &bytes[4 + len..];
    if sha256(&header) != digest(latest) {
        return Err("对照文件摘要不符".into());
    }
    Ok((header, latest))
}

fn unpack(bytes: &[u8]) -> Result<(Header, &[u8])> {
    unpack_file(bytes, MAX_HEADER, |h: &Header| &h.sha256)
}

pub(super) fn run(roots: impl FnOnce() -> Vec<PathBuf>, data: &[u8]) -> Result<Report> {
    let (h, bytes) = unpack(data)?;
    let source = match h.source {
        Origin::Slot(source) => source,
        Origin::Retained { retained: true } => {
            return super::archive::later(&h.revision, &h.plan, bytes)
        }
        Origin::Retained { retained: false } => return Err("请明确选择对照来源".into()),
    };
    let roots = roots();
    let original = source.read(&roots)?;
    let review = Review::build(&source, &original, h.plan)?;
    if h.revision != review.revision {
        return Err("原档或方案已变化，请重新预览".into());
    }
    let report = compare(&original, &review, bytes)?;
    source.read(&roots)?;
    Ok(report)
}

#[tauri::command(async)]
pub(crate) fn review_saved_project(request: tauri::ipc::Request<'_>) -> Result<Report> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => run(crate::save_roots, bytes),
        _ => Err("需要选择本机存档文件".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn changes_are_joined_by_id_with_progress_and_unrelated_fields_kept_apart() {
        let m = |pairs: &[(&str, i64, f32)]| -> Entries {
            pairs
                .iter()
                .map(|(k, n, p)| (k.to_string(), (*n, *p)))
                .collect()
        };
        let old = m(&[
            ("A", 0, 0.0),
            ("B", 1, 0.25),
            ("C", 1, 0.1),
            ("D", 2, 1.0),
            ("X", 0, 0.0),
            ("Y", 1, 0.0),
        ]);
        let target = m(&[
            ("A", 1, 0.0),
            ("B", 2, 1.0),
            ("C", 2, 1.0),
            ("D", 0, 0.0),
            ("X", 0, 0.0),
            ("Y", 1, 0.0),
        ]);
        let actual = m(&[
            ("Z", 0, 0.0),
            ("X", 1, 0.0),
            ("C", 1, 0.8),
            ("B", 1, 0.25),
            ("A", 1, 0.0),
        ]);
        let mut out = Report::default();
        out.table(TECH, &old, &target, &actual).unwrap();
        assert_eq!(out.counts[TECH], [1, 1, 1, 1, 3]);
        assert_eq!(out.records.len(), 7);
        assert_eq!(out.records[2].id, "C");
        assert_eq!(out.records[2].actual, Some((1, 0.8)));
        assert!(out.table(TECH, &old, &actual, &target).is_err());
    }

    #[test]
    fn grid_compares_names_and_counts_each_target_cell_only_once() {
        let frame = |f, g, water, explored| {
            (
                save_map::SaveMap {
                    width: 2,
                    height: 1,
                    names: BTreeMap::from([(f, "Dirt".into()), (g, "stone".into())]),
                    tiles: vec![(f, g), (g, EMPTY)],
                },
                save_map::Environment {
                    water: vec![water, 0],
                    explored: vec![explored, 0],
                },
            )
        };
        let old = frame(1, 2, 0, 0);
        let mut target = frame(2, 1, 128, 1);
        target.0.tiles[0] = (EMPTY, 2);
        let mut last = frame(9, 12, 129, 1);
        last.0.names.insert(9, "dirt".into());
        last.0.tiles[1].1 = 9;
        let mut out = Report::default();
        out.grid([&old, &target, &last]).unwrap();
        assert_eq!(out.target_cells, 1);
        assert_eq!(out.layers.len(), 5);
        assert_eq!(out.counts[0][ORIGINAL], 1);
        assert_eq!(out.counts[1][ORIGINAL], 1);
        assert_eq!(out.counts[1][OUTSIDE], 1);
        assert_eq!(out.counts[2][DIFFERENT], 1);
        assert_eq!(out.counts[3][MATCHED], 1);
        assert_eq!(out.materials, ["", "dirt", "stone"]);
        last.1.water[1] = 11;
        assert!(Report::default().grid([&old, &target, &last]).is_err());
        last.1.water[1] = 0;
        last.0.width = 1;
        assert!(Report::default().grid([&old, &target, &last]).is_err());
    }

    fn packet(source: &Source, plan: &Plan, rev: &str, body: &[u8]) -> Vec<u8> {
        let header = serde_json::to_vec(&json!({"source":source,"plan":plan,
                     "revision":rev,"sha256":digest(body)}))
        .unwrap();
        let mut data = (header.len() as u32).to_le_bytes().to_vec();
        data.extend(header);
        data.extend(body);
        data
    }

    #[test]
    fn no_paths_or_implicit_unverified_inputs() {
        let source: Source = serde_json::from_value(
            json!({"profile":"test","slot":"slot1","file":"game1.sav","sha256":"a".repeat(64)}),
        )
        .unwrap();
        let mut bytes = packet(&source, &Plan::default(), "v", &[1; 64]);
        assert_eq!(unpack(&bytes).unwrap().1.len(), 64);
        assert!(run(Vec::new, &bytes).is_err());
        for n in [0, 1, 2, 3, 4, 9, bytes.len() - 1] {
            assert!(unpack(&bytes[..n]).is_err());
        }
        *bytes.last_mut().unwrap() = 9;
        assert!(unpack(&bytes).is_err());
        bytes[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(unpack(&bytes).is_err());
    }

    #[test]
    fn recheck_fields_on_each_configured_world_without_resaving() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let mut worlds = 0;
        let mut cells = 0;
        for path in crate::save_map::paths(&roots) {
            let bytes = crate::save_map::stable_file(&path).unwrap();
            if read_u32_at(&bytes, 4) != Some(SAVE_VERSION) {
                continue;
            }
            let dir = path.parent().unwrap();
            let source: Source = serde_json::from_value(json!({
                "profile":dir.parent().unwrap(),"slot":dir.file_name().unwrap().to_str().unwrap(),
                "file":path.file_name().unwrap().to_str().unwrap(),"sha256":digest(&bytes)
            }))
            .unwrap();
            let inventory = save_table(&bytes, false).unwrap();
            let item = &inventory[0];
            let other = &inventory[1];
            let target = if item.value == 1 { 2 } else { 1 };
            let inv = crate::inventory_copy::preview_inventory_copy(
                source.clone(),
                serde_json::from_value(json!([{"id":item.id,"before":item.value,"after":target}]))
                    .unwrap(),
                None,
            );
            let tech = save_table(&bytes, true).unwrap();
            let node = &tech[0];
            let edit = super::super::Change {
                id: node.id.clone(),
                before: node.value,
                progress: node.progress,
                after: if node.value == 2 { 0 } else { 2 },
            };
            let plan = Plan {
                technology: vec![edit],
                inventory: Some(inv["project"].clone()),
                map: None,
                ..Plan::default()
            };
            let review = Review::build(&source, &bytes, plan.clone()).unwrap();
            let mut latest = review.bytes.clone();
            latest[other.payload..other.payload + 4]
                .copy_from_slice(&(if other.value == 0 { 1i32 } else { 0 }).to_le_bytes());
            let t = tech[0].payload;
            latest[t..t + 8].copy_from_slice(&bytes[t..t + 8]);
            let data = packet(&source, &plan, &review.revision, &latest);
            let report = run(|| roots.clone(), &data).unwrap();
            assert!(report.ok && report.read_only && !report.same_world_confirmed);
            assert_eq!(report.counts[INVENTORY], [1, 0, 0, 0, 1]);
            assert_eq!(report.counts[TECH], [0, 1, 0, 0, 0]);
            assert_eq!(report.sha256, digest(&latest));
            assert_ne!(report.sha256, report.copy_sha256);
            assert_ne!(report.sha256, report.original_sha256);
            assert!(report.layers.is_empty() && report.quests.is_empty());
            if report.rooms["ok"] == true {
                for room in report.rooms["rows"].as_array().unwrap() {
                    assert_eq!(room["total"], room["unchanged"]);
                    assert_eq!(room["layers"], json!([]));
                    assert_eq!(room["adjacent_total"], 0);
                    assert_eq!(room["before_index"], room["after_index"]);
                }
            } else {
                assert!(report.rooms["error"]
                    .as_str()
                    .unwrap()
                    .contains("地图外对象"));
            }
            assert_eq!(report.fields["ok"], true);
            assert_eq!(report.fields["before"], report.fields["after"]);
            assert_eq!(report.fields["changes"], json!([]));
            assert_eq!(report.objects["ok"], true);
            assert_eq!(report.objects["rows"], json!([]));
            assert_eq!(report.objects["rooms_changed"], false);
            assert_eq!(
                report.objects["before_count"],
                report.objects["after_count"]
            );
            if worlds == 0 {
                assert!(run(|| roots.clone(), &packet(&source, &plan, "stale", &latest)).is_err());
                let mut invalid = latest.clone();
                invalid[..8].fill(0);
                assert!(compare(&bytes, &review, &invalid).is_err());
                let exact = compare(&bytes, &review, &review.bytes).unwrap();
                assert_eq!(exact.sha256, exact.copy_sha256);
                assert_eq!(exact.counts[TECH][MATCHED], 1);
                let original = compare(&bytes, &review, &bytes).unwrap();
                assert_eq!(original.sha256, original.original_sha256);
                assert_eq!(original.counts[INVENTORY][ORIGINAL], 1);
                let mut changed = latest.clone();
                changed[item.payload..item.payload + 4]
                    .copy_from_slice(&((target + 5) as i32).to_le_bytes());
                let r = compare(&bytes, &review, &changed).unwrap();
                assert_eq!(r.counts[INVENTORY][DIFFERENT], 1);
            }
            worlds += 1;
            cells += report.width * report.height;
        }
        assert!(worlds > 0);
        eprintln!("saved project comparison: {worlds} original worlds, {cells} cells, in-memory later values");
    }
}
