//! Recompute archived selection plans from their complete list. A projected
//! count is not an observed action, nor does it establish ownership.
use super::{Action, Anchor, Projection, Result};
use crate::{room_history::generation, save_snapshots::digest, save_structures::plan as disk};
use ctw_structure::object_plan::archive::{compare_lists, rebuild, rebuild_counts};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const OLD: &str = "ctw-object-review/1";
const CURRENT: &str = "ctw-object-review/2";
const COUNTED: &str = "ctw-object-review/3";
const INDIVIDUAL: &str = "individual_copy_counts";
const COUNTS: &str = "anchor_counts";
const PAIR: &str = "ctw-room-pair/1";
const MAX_DOCUMENT: usize = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct Version {
    format: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    read_only: bool,
    executed: bool,
    scope: String,
    width: usize,
    height: usize,
    before: Vec<Anchor>,
    projection: Projection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    captured_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
}

impl File {
    fn hash(&self) -> Result<String> {
        let bytes = serde_json::to_vec(&(
            &self.format,
            self.read_only,
            self.executed,
            &self.scope,
            self.width,
            self.height,
            &self.before,
            &self.projection,
            self.captured_ms,
        ))
        .map_err(|e| e.to_string())?;
        Ok(digest(&bytes))
    }
    fn validate(&self) -> Result<()> {
        if !self.read_only || self.executed {
            return Err("需要普通锚点的只读方案清单".into());
        }
        match self.format.as_str() {
            OLD if self.captured_ms.is_none() && self.sha256.is_none() => {}
            CURRENT | COUNTED
                if self.captured_ms.is_some_and(|v| v > 0)
                    && self.sha256.as_ref() == Some(&self.hash()?) => {}
            _ => return Err("对象清单版本、记录时间或摘要不符".into()),
        }
        let p = &self.projection;
        let expected = match (self.format.as_str(), self.scope.as_str()) {
            (OLD | CURRENT, "visible_anchors") => rebuild(
                self.width,
                self.height,
                &self.before,
                p.area,
                &p.source,
                p.action,
            )?,
            (COUNTED, INDIVIDUAL | COUNTS) if self.before.is_sorted() => rebuild_counts(
                self.width,
                self.height,
                &self.before,
                p.area,
                &p.source,
                p.action,
                (self.scope == INDIVIDUAL).then_some(p.copies.as_slice()),
            )?,
            _ => return Err("对象清单的复核范围或顺序不符".into()),
        };
        if &expected != p {
            return Err("对象清单与原始列表重算结果不一致".into());
        }
        Ok(())
    }

    fn open(text: &str) -> Result<Self> {
        if text.len() > 48 * 1024 * 1024 {
            return Err("对象清单或生成对照过大".into());
        }
        let v: Version =
            serde_json::from_str(text).map_err(|_| "请选择对象清单或生成对照原文件")?;
        if v.format == disk::FORMAT {
            let p = disk::Plan::parse(text)?;
            if p.outside > 0 {
                return Err("原档含图外对象，可在存档对象页恢复勾选，无法进行全图比较".into());
            }
            return Ok(Self {
                format: disk::FORMAT.into(),
                read_only: true,
                executed: false,
                scope: "fixed_records".into(),
                width: p.width,
                height: p.height,
                before: p.before,
                projection: p.projection,
                captured_ms: Some(p.captured_ms),
                sha256: Some(p.sha256),
            });
        }
        if v.format == PAIR {
            let (world, time, sha256, projection) = generation::generated_objects(text)?;
            return Ok(Self {
                format: PAIR.into(),
                read_only: true,
                executed: false,
                scope: "visible_anchors".into(),
                width: world.width,
                height: world.height,
                before: world.objects,
                projection,
                captured_ms: Some(time),
                sha256: Some(sha256),
            });
        }
        if text.len() > MAX_DOCUMENT {
            return Err("对象清单超过 16 MB".into());
        }
        let doc: Self = serde_json::from_str(text).map_err(|_| "对象清单内容不完整或格式不符")?;
        doc.validate()?;
        Ok(doc)
    }
}

pub(super) fn document(
    width: usize,
    height: usize,
    mut before: Vec<Anchor>,
    mut projection: Projection,
    individual: bool,
    time: u64,
) -> Result<Value> {
    let selected = projection.source.iter().collect::<BTreeSet<_>>();
    let ambiguous = selected.len() != projection.source.len()
        || projection.shared_cells.iter().any(|a| selected.contains(a));
    let (format, scope) = if individual || ambiguous {
        // Strip even scan order. Only source[i] and copies[i] are ordered pairs.
        before.sort_unstable();
        projection.shared_cells.sort_unstable();
        let retained = projection
            .expected
            .len()
            .checked_sub(projection.copies.len())
            .ok_or("对象方案缺少预期落点")?;
        projection.expected[..retained].sort_unstable();
        (COUNTED, if individual { INDIVIDUAL } else { COUNTS })
    } else {
        (CURRENT, "visible_anchors")
    };
    let mut value = File {
        format: format.into(),
        read_only: true,
        executed: false,
        scope: scope.into(),
        width,
        height,
        before,
        projection,
        captured_ms: Some(time),
        sha256: None,
    };
    value.sha256 = Some(value.hash()?);
    value.validate()?;
    let raw = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
    if raw.len() > MAX_DOCUMENT {
        return Err("对象清单超过 16 MB".into());
    }
    serde_json::from_slice(&raw).map_err(|e| e.to_string())
}

fn inspect(document: &str, latest: &str) -> Result<Value> {
    let saved = File::open(document)?;
    let (world, observed_ms, latest_sha256) = generation::archived_world(latest)?;
    if (saved.width, saved.height) != (world.width, world.height) {
        return Err("所选文件的地图尺寸不一致".into());
    }
    if observed_ms == 0 || saved.captured_ms.is_some_and(|t| t >= observed_ms) {
        return Err("后续全图必须晚于对象清单或生成记录".into());
    }
    let check = compare_lists(&saved.before, &saved.projection, &world.objects);
    // A later observation can only verify combined counts at each anchor.
    let targets = match saved.projection.action {
        Action::Copy { .. } => saved.projection.copies.len(),
        Action::Remove => saved
            .projection
            .source
            .iter()
            .collect::<BTreeSet<_>>()
            .len(),
    };
    if check.targets != targets
        || (!matches!(saved.format.as_str(), disk::FORMAT | COUNTED)
            && targets != saved.projection.source.len())
    {
        return Err("方案无法按目标位置逐项对照".into());
    }
    let p = &saved.projection;
    let action = match p.action {
        Action::Remove => "remove",
        Action::Copy { .. } => "copy",
    };
    Ok(
        json!({"ok":true,"read_only":true,"executed":false,"can_delete":false,"same_world_confirmed":false,
       "same_instances_confirmed":false,"can_apply":false,"scope":saved.scope,"format":saved.format,"sha256":saved.sha256,
       "captured_ms":saved.captured_ms,"latest_ms":observed_ms,"latest_sha256":latest_sha256,
       "area":p.area,"action":action,"width":world.width,"height":world.height,
       "before":saved.before.len(),"projected":p.expected.len(),"actual":world.objects.len(),
       "check":check}),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn compare_object_archive(document: String, latest: String) -> Value {
    inspect(&document, &latest).unwrap_or_else(|error| {
        json!({"ok":false,"read_only":true,
        "executed":false,"can_apply":false,"can_delete":false,"error":error})
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ctw_structure::{
        object_plan::{project_session, Area, CopyPoint},
        room_review::World,
    };
    fn a(name: &str, x: usize, y: usize) -> Anchor {
        Anchor {
            id: name.into(),
            col: x,
            row: y,
        }
    }
    fn sample(action: Action) -> Value {
        let before = vec![
            a("door", 1, 2),
            a("tree", 1, 2),
            a("door", 3, 3),
            a("stone", 7, 6),
        ];
        let area = Area {
            left: 1,
            top: 2,
            right: 3,
            bottom: 4,
        };
        let plan = rebuild(9, 8, &before, area, &before[0..1], action).unwrap();
        document(9, 8, before, plan, false, 100).unwrap()
    }
    fn snapshot(objects: Vec<Anchor>, time: u64) -> String {
        generation::sample_world(
            World {
                width: 9,
                height: 8,
                objects,
                materials: Default::default(),
                tiles: vec![(u16::MAX, u16::MAX); 72],
            },
            time,
        )
    }

    fn counted_sample(individual: bool) -> Value {
        let egg = a("dragon_egg", 1, 2);
        let before = vec![
            egg.clone(),
            a("tree", 1, 2),
            egg.clone(),
            a("scroll_chest", 3, 3),
            egg,
            a("stone", 7, 6),
        ];
        let area = Area {
            left: 1,
            top: 2,
            right: 3,
            bottom: 4,
        };
        let serials = [Some(71), None, Some(72), Some(93), Some(73), None];
        let points =
            [(93, 8, 7), (73, 0, 0), (71, 6, 4)].map(|(source_serial, col, row)| CopyPoint {
                source_serial,
                col,
                row,
            });
        let projection = if individual {
            project_session(
                (9, 8),
                &before,
                area,
                &[3, 4, 0],
                Action::Copy { left: 8, top: 7 },
                Some(&serials),
                Some(&points),
            )
        } else {
            project_session(
                (9, 8),
                &before,
                area,
                &[4, 0],
                Action::Remove,
                Some(&serials),
                None,
            )
        }
        .unwrap();
        let mut observed = projection.expected.clone();
        if individual {
            observed.remove(0);
            observed.remove(before.len()); // Missing second target after removing one origin.
            observed.push(projection.copies[2].clone());
        }
        observed.reverse();
        let latest = snapshot(observed, 250);
        let doc = document(9, 8, before, projection, individual, 100).unwrap();
        let result = inspect(&doc.to_string(), &latest).unwrap();
        json!({"document":doc, "latest":latest, "result":result})
    }

    #[test]
    fn counted_files_preserve_order_and_never_confirm_identity_or_allow_writes() {
        let data = counted_sample(true);
        let doc = &data["document"];
        assert_eq!(doc["format"], COUNTED);
        assert_eq!(doc["scope"], INDIVIDUAL);
        assert_eq!(
            doc["projection"]["copies"],
            json!([
                a("scroll_chest", 8, 7),
                a("dragon_egg", 0, 0),
                a("dragon_egg", 6, 4)
            ])
        );
        let result = &data["result"];
        assert!(result.get("key").is_none());
        for k in [
            "executed",
            "can_delete",
            "can_apply",
            "same_instances_confirmed",
            "same_world_confirmed",
        ] {
            assert_eq!(result[k], false);
        }
        let check = &result["check"];
        assert_eq!(check["targets"], 3);
        for k in ["matched", "unchanged", "repeated", "protected_loss"] {
            assert_eq!(check[k], 1, "{k}");
        }
        let remove = counted_sample(false);
        assert_eq!(remove["document"]["scope"], COUNTS);
        assert_eq!(remove["result"]["check"]["targets"], 1);
        assert_eq!(remove["result"]["check"]["matched"], 1);
        assert_eq!(remove["result"]["check"]["protected_loss"], 0);
    }

    #[test]
    fn counted_plans_reject_runtime_fields_and_recompute_even_with_a_fresh_digest() {
        let data = counted_sample(true);
        let doc = &data["document"];
        for field in [
            "address",
            "source_serial",
            "serial",
            "world_session",
            "key",
            "can_apply",
        ] {
            let mut altered = doc.clone();
            altered["projection"]["copies"][0][field] = json!(42);
            assert!(File::open(&altered.to_string()).is_err());
        }
        let mut changed = doc.clone();
        changed["projection"]["copies"][1]["col"] = json!(4);
        assert!(File::open(&changed.to_string()).is_err());
        for change in 0..10 {
            let mut f: File = serde_json::from_value(doc.clone()).unwrap();
            let p = &mut f.projection;
            match change {
                0 => p.source.swap(0, 1),
                1 => p.copies.swap(1, 2),
                2 => p.action = Action::Remove,
                3 => p.action = Action::Copy { left: 0, top: 0 },
                4 => p.expected.clear(),
                5 => p.shared_cells.clear(),
                6 => p.unselected_inside += 1,
                7 => f.scope = COUNTS.into(),
                8 => f.format = CURRENT.into(),
                _ => f.captured_ms = None,
            }
            f.sha256 = Some(f.hash().unwrap());
            assert!(f.validate().is_err(), "{change}");
        }
    }

    #[test]
    fn legacy_and_latest_projections_are_validated_before_use() {
        let mut file = sample(Action::Remove);
        let later = snapshot(
            vec![a("tree", 1, 2), a("door", 3, 3), a("stone", 7, 6)],
            180,
        );
        let full = inspect(&file.to_string(), &later).unwrap();
        assert_eq!(full["check"]["matched"], 1);
        assert_eq!(full["check"]["protected_loss"], 0);
        for key in [
            "executed",
            "can_delete",
            "same_world_confirmed",
            "same_instances_confirmed",
        ] {
            assert_eq!(full[key], false);
        }
        for bad in [
            "before",
            "executed",
            "sha256",
            "captured_ms",
            "format",
            "projection",
            "read_only",
            "scope",
        ] {
            let mut value = file.clone();
            value.as_object_mut().unwrap().remove(bad);
            assert!(inspect(&value.to_string(), &later).is_err(), "{bad}");
        }
        let mut changed = file.clone();
        changed["captured_ms"] = json!(90);
        assert!(inspect(&changed.to_string(), &later).is_err());
        let mut tampered = file.clone();
        tampered["projection"]["expected"] = json!([]);
        assert!(inspect(&tampered.to_string(), &later).is_err());
        let mut more = file.clone();
        more["unexpected"] = json!(true);
        assert!(inspect(&more.to_string(), &later).is_err());
        file["format"] = json!(OLD);
        file.as_object_mut().unwrap().remove("captured_ms");
        file.as_object_mut().unwrap().remove("sha256");
        let old = inspect(&file.to_string(), &later).unwrap();
        assert_eq!(old["check"], full["check"]);
        assert!(old["captured_ms"].is_null() && old["sha256"].is_null());
        for key in ["copies", "expected", "shared_cells", "source"] {
            let mut bad = file.clone();
            bad["projection"][key] = json!([a("door", 4, 4)]);
            assert!(inspect(&bad.to_string(), &later).is_err(), "{key}");
        }
    }

    #[test]
    fn same_name_different_position_or_timing_are_not_treated_as_confirmed() {
        let file = sample(Action::Copy { left: 8, top: 7 }).to_string();
        let later = snapshot(
            vec![
                a("door", 8, 7),
                a("door", 8, 7),
                a("tree", 1, 2),
                a("door", 3, 3),
                a("stone", 8, 6),
            ],
            200,
        );
        let out = inspect(&file, &later).unwrap();
        assert_eq!(out["check"]["matched"], 0);
        assert_eq!(out["check"]["repeated"], 1);
        assert_eq!(out["check"]["protected_loss"], 2);
        assert_eq!(out["check"]["protected_gain"], 1);
        assert!(inspect(&file, &snapshot(vec![], 100)).is_err());
        assert!(inspect(&file, &snapshot(vec![], 99)).is_err());
        let changed = later.replace("tree", "rock");
        assert!(inspect(&file, &changed).is_err());
        let different = generation::sample_world(
            World {
                width: 8,
                height: 9,
                materials: Default::default(),
                objects: vec![],
                tiles: vec![(u16::MAX, u16::MAX); 72],
            },
            300,
        );
        assert!(inspect(&file, &different).is_err());
    }

    pub(crate) fn sample_documents() -> Value {
        let remove = sample(Action::Remove);
        let copy = sample(Action::Copy { left: 8, top: 7 });
        let later = snapshot(
            vec![
                a("door", 1, 2),
                a("torch", 1, 2),
                a("door", 3, 3),
                a("door", 8, 7),
            ],
            250,
        );
        json!({"individual":counted_sample(true),"counted_remove":counted_sample(false),
              "disk":disk::tests::example(),"remove":remove,"copy":copy,"latest":later,"result":inspect(&remove.to_string(),&later).unwrap(),
              "copy_result":inspect(&copy.to_string(),&later).unwrap()})
    }

    #[test]
    fn full_plan_to_follow_up_examples() {
        let data = sample_documents();
        assert_eq!(data["result"]["check"]["unchanged"], 1);
        assert_eq!(data["copy_result"]["check"]["matched"], 1);
        if std::env::var_os("CTW_OBJECT_ARCHIVE_EXAMPLE").is_some() {
            println!("OBJECT_ARCHIVE_SAMPLE {}", data);
        }
    }
}
