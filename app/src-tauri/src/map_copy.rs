//! Offline, non-destructive map copies. Inputs identify a known save file,
//! never a writable path. Export always creates a new independent folder.
use crate::copy_output::{finish, stage, verified_file};
#[cfg(test)]
use crate::save_map::stable_file;
use crate::save_snapshots::digest;
use crate::save_structures::layers::RoomSource;
use ctw_structure::grid_edit::{self, Draft, FillGroup, Groups, Stroke};
pub(super) mod template;
use serde_json::{json, Value};
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};
use template::PlacementSource;

type Result<T> = std::result::Result<T, String>;
const FORMAT: &str = "ctw-map-copy/1";

pub(super) use crate::save_map::Selected as Source;

fn prepared(
    bytes: Vec<u8>,
    file: &str,
    hash: &str,
    steps: &[Stroke],
    groups: &Groups,
    placements: &[PlacementSource],
) -> Result<(Draft, Value, Vec<Value>)> {
    let secondary =
        bytes.get(4..8) == Some(&ctw_structure::save_map::SECONDARY_VERSION.to_le_bytes()[..]);
    let quests = secondary.then(|| ctw_structure::quest_log::parse(&bytes));
    let (mut draft, verified) = template::origins::replay(bytes, steps, groups, placements)?;
    if let (Some(original), Some(copy)) = (quests, draft.copy.as_ref()) {
        match original {
            Ok(original) if ctw_structure::quest_log::parse(copy).as_ref() == Ok(&original) => {}
            _ => {
                draft.blocked = Some("第二世界的任务记录无法完整复核，仅支持草稿");
                draft.copy = None;
            }
        }
    }
    let mut document = json!({
        "format":FORMAT, "file":file,"source_sha256":hash,
        "steps":steps,"cells":draft.changes.total,
        "front":draft.changes.front,"inner":draft.changes.inner,
        "water":draft.changes.water,"explored":draft.changes.explored,
        "candidate_sha256":draft.copy.as_deref().map(digest),
        "blocked":draft.blocked
    });
    // Grouping is presentation metadata, not evidence of room ownership.
    // It is covered by the review digest and validated by prepare_batches.
    if groups.clear_segments > 0 {
        document["clear_segments"] = json!(groups.clear_segments);
    }
    if !groups.fills.is_empty() {
        document["fill_groups"] = json!(groups.fills);
    }
    if !placements.is_empty() {
        document["placement_sources"] = json!(placements);
    }
    // Older nonempty projects retain their exact JSON representation.
    if draft.copy.is_some() && !draft.changes.missing_ids.is_empty() {
        document["retained_unused_ids"] = json!(&draft.changes.missing_ids);
    }
    Ok((draft, document, verified))
}

pub(crate) fn room_draft(
    bytes: &[u8],
    file: &str,
    hash: &str,
    steps: &[Stroke],
) -> Result<(Draft, Value)> {
    let (draft, doc, _) = prepared(
        bytes.to_vec(),
        file,
        hash,
        steps,
        &Groups::clearing(steps.len()),
        &[],
    )?;
    Ok((draft, doc))
}

pub(crate) struct Review {
    pub(crate) draft: Draft,
    document: Value,
    revision: String,
    room: Option<Value>,
    placements: Vec<Value>,
}
impl Review {
    pub(crate) fn run(
        roots: &[PathBuf],
        source: &Source,
        steps: &[Stroke],
        groups: &Groups,
    ) -> Result<Self> {
        Self::run_with_sources(roots, source, steps, groups, None, &[])
    }

    fn run_with_sources(
        roots: &[PathBuf],
        source: &Source,
        steps: &[Stroke],
        groups: &Groups,
        origin: Option<&RoomSource>,
        placements: &[PlacementSource],
    ) -> Result<Self> {
        let raw = source.read(roots)?;
        let room = origin
            .map(|o| o.check(&raw, steps, groups.clear_segments))
            .transpose()?;
        let (draft, document, verified) =
            prepared(raw, &source.file, &source.sha256, steps, groups, placements)?;
        let mut review = Self {
            draft,
            document,
            revision: String::new(),
            room: None,
            placements: verified,
        };
        if let (Some(origin), Some(verified)) = (origin, room) {
            review.bind_room(source, origin, verified)?;
        } else {
            review.sign(source)?;
        }
        Ok(review)
    }

    fn sign(&mut self, source: &Source) -> Result<()> {
        // Only the revision binds the absolute path, never the portable draft.
        let signature = serde_json::to_vec(&(source, &self.document, &self.draft.changes))
            .map_err(|e| e.to_string())?;
        self.revision = digest(&signature);
        Ok(())
    }

    pub(crate) fn bind_room(
        &mut self,
        source: &Source,
        origin: &RoomSource,
        verified: Value,
    ) -> Result<()> {
        self.document["room_source"] = json!(origin);
        self.room = Some(verified);
        self.sign(source)
    }

    pub(crate) fn preview(&self) -> Value {
        let mut data = json!({"ok":true,"revision":self.revision,"project":self.document,
            "changes":self.draft.changes,"read_only":true,"objects":self.draft.objects});
        if let Some(room) = &self.room {
            data["verified_room"] = room.clone();
        }
        if !self.placements.is_empty() {
            data["verified_placements"] = json!(self.placements);
        }
        data
    }
}

#[cfg(test)]
pub(super) fn recover_project(
    bytes: &[u8],
    file: &str,
    hash: &str,
    doc: &Value,
) -> Result<Vec<u8>> {
    recover_with_room(bytes, file, hash, doc).map(|(copy, _)| copy)
}

// Keep the freshly resolved room only for the current comparison. A portable
// map draft still carries just the template key and chosen side.
pub(super) fn recover_with_room(
    bytes: &[u8],
    file: &str,
    hash: &str,
    doc: &Value,
) -> Result<(Vec<u8>, Option<Value>)> {
    recover_with_placements(bytes, file, hash, doc).map(|(copy, room, _)| (copy, room))
}

fn recover_with_placements(
    bytes: &[u8],
    file: &str,
    hash: &str,
    doc: &Value,
) -> Result<(Vec<u8>, Option<Value>, Vec<Value>)> {
    let steps: Vec<Stroke> =
        serde_json::from_value(doc["steps"].clone()).map_err(|_| "地图草稿格式错误")?;
    let clear_segments = doc
        .get("clear_segments")
        .map(|value| {
            value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or("清空区段数量无效")
        })
        .transpose()?
        .unwrap_or(0);
    let fills = doc
        .get("fill_groups")
        .map(|value| {
            serde_json::from_value::<Vec<FillGroup>>(value.clone()).map_err(|_| "放置分组记录无效")
        })
        .transpose()?
        .unwrap_or_default();
    let groups = Groups {
        clear_segments,
        fills,
    };
    let placements = doc
        .get("placement_sources")
        .map(|v| {
            serde_json::from_value::<Vec<PlacementSource>>(v.clone())
                .map_err(|_| "模板来源格式无效")
        })
        .transpose()?
        .unwrap_or_default();
    let (draft, mut document, verified) =
        prepared(bytes.to_vec(), file, hash, &steps, &groups, &placements)?;
    let mut room = None;
    if let Some(origin) = doc.get("room_source") {
        let origin: RoomSource =
            serde_json::from_value(origin.clone()).map_err(|_| "房间来源格式无效")?;
        room = Some(origin.check(bytes, &steps, groups.clear_segments)?);
        document["room_source"] = json!(origin);
    }
    if *doc != document {
        return Err("地图草稿来源、操作或副本摘要不一致".into());
    }
    let copy = draft
        .copy
        .ok_or(draft.blocked.unwrap_or("该地图只能保留草稿"))?;
    Ok((copy, room, verified))
}

#[cfg(test)]
fn publish(
    roots: &[PathBuf],
    output: &Path,
    source: &Source,
    steps: &[Stroke],
    expected: &str,
    include_save: bool,
    groups: &Groups,
) -> Result<Value> {
    let mode = if include_save {
        Export::Copy
    } else {
        Export::Draft
    };
    publish_with_sources(
        roots,
        output,
        source,
        steps,
        expected,
        mode,
        groups,
        None,
        &[],
    )
}

#[derive(PartialEq, Eq)]
pub(crate) enum Export {
    Draft,
    Copy,
    Retained,
}

pub(crate) fn publish_with_sources(
    roots: &[PathBuf],
    output: &Path,
    source: &Source,
    steps: &[Stroke],
    expected: &str,
    mode: Export,
    groups: &Groups,
    origin: Option<&RoomSource>,
    placements: &[PlacementSource],
) -> Result<Value> {
    let review = Review::run_with_sources(roots, source, steps, groups, origin, placements)?;
    if review.revision != expected {
        return Err("当前步骤和上次预览不一致，请重新预览".into());
    }
    let bytes = if mode != Export::Draft {
        Some(
            review
                .draft
                .copy
                .as_deref()
                .ok_or(review.draft.blocked.unwrap_or("当前操作不允许生成副本"))?,
        )
    } else {
        None
    };
    let temp = stage(roots, output, ".map-")?;
    let project = if steps.len() > 128 {
        serde_json::to_vec(&review.document)
    } else {
        serde_json::to_vec_pretty(&review.document)
    }
    .map_err(|e| e.to_string())?;
    if project.len() > 2 * 1024 * 1024 {
        return Err("地图清单超过 2 MB".into());
    }
    let kind = crate::save_project::archive::Standalone::Map;
    verified_file(&temp.path().join(kind.manifest()), &project)?;
    if let Some(bytes) = bytes {
        verified_file(&temp.path().join(&source.file), bytes)?;
    }
    if mode == Export::Retained {
        kind.retain(temp.path(), &source.file, &source.read(roots)?)?;
    }
    // Re-read after staging so an autosave cannot be reported as the source
    // of a review generated before it. Temporary files are discarded on error.
    source.read(roots)?;
    let folder = finish(temp, output, "map")?;
    Ok(
        json!({"ok":true,"revision":review.revision,"read_only":true,"source_sha256":source.sha256,
        "project_path":folder.join(kind.manifest()),
        "original_path":(mode==Export::Retained).then(|| folder.join(crate::save_project::archive::BASE).join(&source.file)),
        "save_path":bytes.map(|_|folder.join(&source.file)),
        "copy_sha256":bytes.map(digest),"cells":review.draft.changes.total}),
    )
}

fn failed(error: String) -> Value {
    json!({"ok":false,"error":error})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn preview_save_map_copy(
    source: Source,
    steps: Vec<Stroke>,
    clear_segments: Option<usize>,
    fill_groups: Option<Vec<FillGroup>>,
    room_source: Option<RoomSource>,
    placement_sources: Option<Vec<PlacementSource>>,
) -> Value {
    Review::run_with_sources(
        &super::save_roots(),
        &source,
        &steps,
        &Groups {
            clear_segments: clear_segments.unwrap_or(0),
            fills: fill_groups.unwrap_or_default(),
        },
        room_source.as_ref(),
        placement_sources.as_deref().unwrap_or_default(),
    )
    .map(|r| r.preview())
    .unwrap_or_else(failed)
}

fn from_observation(
    roots: &[PathBuf],
    source: &Source,
    document: &str,
    scope: grid_edit::generation::Scope,
) -> Result<Value> {
    let original = source.read(roots)?;
    let (grid, env) = ctw_structure::save_map::decode_environment(&original)?;
    let (steps, evidence) =
        crate::room_history::generation::copy_strokes(document, &grid, &env, scope)?;
    let review = Review::run(roots, source, &steps, &Groups::clearing(steps.len()))?;
    if !review.draft.changes.terrain.is_empty() || review.draft.changes.total == 0 {
        return Err("对照预览存在无效的图层变化".into());
    }
    let mut data = review.preview();
    data["evidence"] = evidence;
    Ok(data)
}

/// Accept only a verified temporal observation, never a user-supplied
/// rectangle. This command cannot publish any file or affect the live game.
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn preview_generation_copy(
    source: Source,
    document: String,
    scope: grid_edit::generation::Scope,
) -> Value {
    from_observation(&super::save_roots(), &source, &document, scope).unwrap_or_else(failed)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn export_save_map_copy(
    source: Source,
    steps: Vec<Stroke>,
    revision: String,
    include_save: bool,
    keep_original: Option<bool>,
    clear_segments: Option<usize>,
    fill_groups: Option<Vec<FillGroup>>,
    room_source: Option<RoomSource>,
    placement_sources: Option<Vec<PlacementSource>>,
) -> Value {
    let mode = match (include_save, keep_original.unwrap_or(false)) {
        (false, true) => return failed("仅保存草稿时不能保留原档，请先选择导出副本".into()),
        (false, false) => Export::Draft,
        (true, false) => Export::Copy,
        (true, true) => Export::Retained,
    };
    super::reports::output_dir("map_copies")
        .and_then(|output| {
            publish_with_sources(
                &super::save_roots(),
                &output,
                &source,
                &steps,
                &revision,
                mode,
                &Groups {
                    clear_segments: clear_segments.unwrap_or(0),
                    fills: fill_groups.unwrap_or_default(),
                },
                room_source.as_ref(),
                placement_sources.as_deref().unwrap_or_default(),
            )
        })
        .unwrap_or_else(failed)
}

// Only the test's first observation is synthetic. Choose two diagonal
// positions surrounded by populated layers, including a bystander object.
#[cfg(test)]
pub(super) fn test_observation(
    grid: &ctw_structure::save_map::SaveMap,
) -> (String, ctw_structure::save_map::SaveMap) {
    use ctw_structure::{object_plan::Anchor, room_review::World};
    let w = grid.width;
    let i = (0..grid.tiles.len() - w - 1)
        .filter(|i| i % w + 1 < w)
        .filter(|&i| {
            [i, i + 1, i + w, i + w + 1].iter().all(|&n| {
                let (a, b) = grid.tiles[n];
                a != u16::MAX && b != u16::MAX
            })
        })
        .min_by_key(|&i| (i % w).abs_diff(w / 2) + (i / w).abs_diff(grid.height / 2))
        .expect("two by two occupied area");
    let j = i + w + 1;
    let (col, row) = (i % w, i / w);
    let gate = Anchor {
        id: "gate".into(),
        col,
        row,
    };
    let tree = Anchor {
        id: "tree".into(),
        col,
        row,
    };
    let current = World {
        width: w,
        height: grid.height,
        materials: grid.names.clone(),
        tiles: grid.tiles.clone(),
        objects: vec![tree, gate.clone()],
    };
    let mut before = current.clone();
    before.objects.pop();
    before.tiles[i].0 = u16::MAX;
    before.tiles[j].1 = u16::MAX;
    let mut expected = grid.clone();
    expected.tiles = before.tiles.clone();
    let template = json!({"template_match":{"file":"test-room.map",
        "bounds":{"col":col,"row":row,"width":2,"height":2},
        "expected":[[0,grid.tiles[i].0,grid.tiles[i].1],[3,grid.tiles[j].0,grid.tiles[j].1]],
        "objects":[gate]}});
    (
        crate::room_history::generation::sample_pair(before, current, &template),
        expected,
    )
}

#[cfg(test)]
mod guarded_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use ctw_structure::{
        grid_edit::{Filter, Layer},
        save_map::decode,
    };
    use std::collections::BTreeMap;

    fn fixture() -> Vec<u8> {
        let mut b = 0x276u32.to_le_bytes().to_vec();
        b.extend(1u32.to_le_bytes());
        b.extend([11; 17]);
        b.extend(1u32.to_le_bytes());
        b.extend(3u32.to_le_bytes());
        b.extend(5u32.to_le_bytes());
        b.extend(b"dirt\0");
        b.extend(0x7c95b338u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        for _ in 0..4 {
            b.extend([3, 0, 3, 0]);
            b.extend([0x6c; 18]);
        }
        b.extend([38; 10]);
        b
    }
    fn selected(profile: &Path, path: &Path) -> Source {
        let meta = path.metadata().unwrap();
        Source {
            profile: profile.to_str().unwrap().into(),
            slot: path
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .into(),
            file: path.file_name().unwrap().to_str().unwrap().into(),
            size: meta.len(),
            modified_ms: crate::file_modified_ms(&meta),
            sha256: digest(&fs::read(path).unwrap()),
        }
    }
    fn stroke() -> Stroke {
        Stroke {
            layer: Layer::Front,
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
            filter: Filter::Only(3),
            target: 65535,
        }
    }
    #[test]
    fn export_verifies_review_and_never_replaces_existing_copies_or_the_source() {
        let root = tempfile::tempdir().unwrap();
        let out = root.path().join("derived");
        let roots = [root.path().join("A"), root.path().join("B")];
        for profile in &roots {
            fs::create_dir_all(profile.join("slot2")).unwrap();
            fs::write(profile.join("slot2/game1.sav"), fixture()).unwrap();
        }
        let path = roots[1].join("slot2/game1.sav");
        let src = selected(&roots[1], &path);
        let brush = stroke();
        let preview = Review::run(&roots, &src, &[brush], &Groups::default()).unwrap();
        let expected = &preview.revision;
        assert_eq!(
            preview.preview()["changes"]["cells"],
            json!([[0, 65535, 3]])
        );
        let wrong = selected(&roots[0], &roots[0].join("slot2/game1.sav"));
        assert!(publish(
            &roots,
            &out,
            &wrong,
            &[brush],
            expected,
            true,
            &Groups::default()
        )
        .is_err());
        assert!(publish(
            &roots,
            &out,
            &src,
            &[Stroke {
                layer: Layer::Inner,
                ..brush
            }],
            expected,
            true,
            &Groups::default()
        )
        .is_err());
        assert!(!out.exists());
        assert!(publish(
            &roots,
            &roots[0],
            &src,
            &[brush],
            expected,
            true,
            &Groups::default()
        )
        .is_err());
        let nested = roots[0].join("slot2/map_copies");
        assert!(publish(
            &roots,
            &nested,
            &src,
            &[brush],
            expected,
            false,
            &Groups::default()
        )
        .is_err());
        assert!(!nested.exists());
        for bad in [
            "info",
            "game1.sav.bak",
            "../game1.sav",
            "game2.sav",
            "SLOT2/game1.sav",
        ] {
            assert!(Review::run(
                &roots,
                &Source {
                    file: bad.into(),
                    ..src.clone()
                },
                &[brush],
                &Groups::default()
            )
            .is_err());
        }
        let a = publish(
            &roots,
            &out,
            &src,
            &[brush],
            expected,
            true,
            &Groups::default(),
        )
        .unwrap();
        let b = publish(
            &roots,
            &out,
            &src,
            &[brush],
            expected,
            true,
            &Groups::default(),
        )
        .unwrap();
        let c = publish(
            &roots,
            &out,
            &src,
            &[brush],
            expected,
            false,
            &Groups::default(),
        )
        .unwrap();
        assert_ne!(a["save_path"], b["save_path"]);
        assert!(c["save_path"].is_null() && c["copy_sha256"].is_null());
        let project: Value =
            serde_json::from_slice(&fs::read(c["project_path"].as_str().unwrap()).unwrap())
                .unwrap();
        assert!(project.get("profile").is_none());
        assert_eq!(project, preview.document);
        let steps: Vec<Stroke> = serde_json::from_value(project["steps"].clone()).unwrap();
        assert_eq!(
            Review::run(&roots, &src, &steps, &Groups::default())
                .unwrap()
                .revision,
            *expected
        );
        for value in [a, b] {
            let bytes = fs::read(value["save_path"].as_str().unwrap()).unwrap();
            assert_eq!(digest(&bytes), project["candidate_sha256"]);
            assert_eq!(
                decode(&bytes).unwrap().tiles,
                [(65535, 3), (3, 3), (3, 3), (3, 3)]
            );
        }
        assert_eq!(fs::read(&path).unwrap(), fixture());
        let mut newer = fixture();
        newer[10] ^= 1;
        fs::write(&path, newer).unwrap();
        let changed = Source {
            modified_ms: crate::file_modified_ms(&path.metadata().unwrap()),
            ..src
        };
        assert!(changed.read(&roots).unwrap_err().contains("内容已变化"));
        assert!(publish(
            &roots,
            &out,
            &changed,
            &steps,
            expected,
            true,
            &Groups::default()
        )
        .is_err());
        assert_eq!(fs::read_dir(&out).unwrap().count(), 3);
    }
    #[test]
    fn full_clear_exports_only_a_source_bound_copy_and_no_op_remains_draft_only() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("data");
        let path = root.join("slot2/game1.sav");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, fixture()).unwrap();
        let out = dir.path().join("output");
        let src = selected(&root, &path);
        let roots = [root];
        let a = Stroke {
            bottom: 1,
            right: 1,
            ..stroke()
        };
        let b = Stroke {
            layer: Layer::Inner,
            ..a
        };
        let steps = [a, b];
        let preview = Review::run(&roots, &src, &steps, &Groups::default()).unwrap();
        assert_eq!(preview.document["retained_unused_ids"], json!([3]));
        let result = publish(
            &roots,
            &out,
            &src,
            &steps,
            &preview.revision,
            true,
            &Groups::default(),
        )
        .unwrap();
        let bytes = fs::read(result["save_path"].as_str().unwrap()).unwrap();
        let doc: Value =
            serde_json::from_slice(&fs::read(result["project_path"].as_str().unwrap()).unwrap())
                .unwrap();
        assert_eq!(
            bytes,
            recover_project(&fixture(), &src.file, &src.sha256, &doc).unwrap()
        );
        assert_eq!(bytes.len(), fixture().len());
        assert_eq!(
            ctw_structure::save_map::decode_copy_environment(&fixture(), &bytes)
                .unwrap()
                .0
                .tiles,
            [(65535, 65535); 4]
        );
        let mut wrong = doc;
        wrong["retained_unused_ids"] = json!([]);
        assert!(recover_project(&fixture(), &src.file, &src.sha256, &wrong).is_err());
        let steps = [Stroke { target: 3, ..a }];
        let preview = Review::run(&roots, &src, &steps, &Groups::default()).unwrap();
        assert!(preview.draft.copy.is_none());
        assert!(publish(
            &roots,
            &out,
            &src,
            &steps,
            &preview.revision,
            true,
            &Groups::default()
        )
        .is_err());
        let saved = publish(
            &roots,
            &out,
            &src,
            &steps,
            &preview.revision,
            false,
            &Groups::default(),
        )
        .unwrap();
        assert!(saved["save_path"].is_null());
        assert_eq!(fs::read(&path).unwrap(), fixture());
    }

    #[test]
    fn imported_room_pair_requires_matching_world_and_never_spills_into_adjacent_layers() {
        use crate::room_history::generation::sample_pair;
        use ctw_structure::grid_edit::generation::Scope;
        use ctw_structure::room_review::World;
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("data");
        let path = root.join("slot2/game1.sav");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, fixture()).unwrap();
        let source = selected(&root, &path);
        let roots = [root];
        let later = World {
            width: 2,
            height: 2,
            materials: [(10, "DIRT".into())].into(),
            tiles: vec![(10, 10); 4],
            objects: serde_json::from_value(json!([
                {"id":"gate","col":0,"row":0},{"id":"tree","col":0,"row":0}]))
            .unwrap(),
        };
        let mut earlier = later.clone();
        earlier.tiles[0].0 = 65535;
        earlier.tiles[3].1 = 65535;
        earlier.objects.remove(0);
        let row = json!({"template_match":{"file":"room.map","bounds":{"col":0,"row":0,"width":2,"height":2},
            "expected":[[0,10,10],[3,null,10]],"objects":[{"id":"gate","col":0,"row":0}]}});
        let doc = sample_pair(earlier.clone(), later.clone(), &row);
        for scope in [Scope::Front, Scope::Inner, Scope::Both] {
            let r = from_observation(&roots, &source, &doc, scope).unwrap();
            let n = if scope == Scope::Both { 2 } else { 1 };
            assert_eq!(r["project"]["clear_segments"], n);
            assert_eq!(r["evidence"]["unchanged"], 1);
            assert_eq!(r["evidence"]["can_delete"], false);
            assert_eq!(r["evidence"]["objects_edited"], 0);
            let copy =
                recover_project(&fixture(), &source.file, &source.sha256, &r["project"]).unwrap();
            assert_eq!(
                decode(&copy).unwrap().tiles,
                [
                    (if scope == Scope::Inner { 3 } else { 65535 }, 3),
                    (3, 3),
                    (3, 3),
                    (3, if scope == Scope::Front { 3 } else { 65535 })
                ]
            );
        }
        assert!(from_observation(
            &roots,
            &source,
            &doc.replace("room.map", "wrong.map"),
            Scope::Both
        )
        .is_err());
        let mut mismatch = later.clone();
        mismatch.tiles[1].0 = 65535;
        assert!(from_observation(
            &roots,
            &source,
            &sample_pair(earlier, mismatch, &row),
            Scope::Both
        )
        .is_err());
        assert!(from_observation(
            &roots,
            &source,
            &sample_pair(later.clone(), later, &row),
            Scope::Both
        )
        .is_err());
        assert_eq!(fs::read(&path).unwrap(), fixture());
    }

    #[test]
    fn dense_segments_are_bound_to_one_verified_group_and_exported_without_spill() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let path = crate::save_map::paths(&roots)
            .into_iter()
            .find(|p| p.file_name().is_some_and(|v| v == "game1.sav"))
            .unwrap();
        let src = selected(path.parent().unwrap().parent().unwrap(), &path);
        let raw = src.read(&roots).unwrap();
        let (mut expected, env) = ctw_structure::save_map::decode_environment(&raw).unwrap();
        let mut steps = Vec::new();
        let width = expected.width;
        for (i, (a, _)) in expected.tiles.iter_mut().enumerate() {
            if *a == u16::MAX || i % 2 != 0 {
                continue;
            }
            let (x, y) = (i % width, i / width);
            steps.push(Stroke {
                left: x,
                top: y,
                right: x,
                bottom: y,
                layer: Layer::Front,
                filter: Filter::Only(*a),
                target: u16::MAX,
            });
            *a = u16::MAX;
            if steps.len() == 4104 {
                break;
            }
        }
        let count = steps.len();
        assert!(count > 128);
        assert!(Review::run(&roots, &src, &steps, &Groups::default()).is_err());
        let review = Review::run(&roots, &src, &steps, &Groups::clearing(count)).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let out = temp.path().join("test");
        assert!(publish(
            &roots,
            &out,
            &src,
            &steps,
            &review.revision,
            true,
            &Groups::clearing(count - 1)
        )
        .is_err());
        assert!(!out.exists());
        let saved = publish(
            &roots,
            &out,
            &src,
            &steps,
            &review.revision,
            true,
            &Groups::clearing(count),
        )
        .unwrap();
        let file = fs::read(saved["project_path"].as_str().unwrap()).unwrap();
        let mut doc: Value = serde_json::from_slice(&file).unwrap();
        assert!(file.len() <= 2 * 1024 * 1024);
        let bytes = fs::read(saved["save_path"].as_str().unwrap()).unwrap();
        let (grid, overlay) =
            ctw_structure::save_map::decode_copy_environment(&raw, &bytes).unwrap();
        assert_eq!((grid, overlay), (expected, env));
        assert_eq!(
            recover_project(&raw, &src.file, &src.sha256, &doc).unwrap(),
            bytes
        );
        for invalid in [json!(count + 1), json!(-1), json!(0), Value::Null] {
            doc["clear_segments"] = invalid;
            assert!(recover_project(&raw, &src.file, &src.sha256, &doc).is_err());
        }
        assert_eq!(src.read(&roots).unwrap(), raw);
        eprintln!(
            "large map group: {count} sparse cells, {} bytes in project",
            file.len()
        );
    }

    #[test]
    fn copied_observation_checks_all_other_layers_when_configured() {
        use ctw_structure::grid_edit::generation::Scope;
        use ctw_structure::save_map::{decode_copy_environment, decode_environment};
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let mut worlds = 0;
        let mut cells = 0;
        for path in crate::save_map::paths(&roots) {
            let bytes = stable_file(&path).unwrap();
            if crate::read_u32_at(&bytes, 4) != Some(crate::SAVE_VERSION) {
                continue;
            }
            let (grid, env) = decode_environment(&bytes).unwrap();
            let (pair, expected) = test_observation(&grid);
            let src = selected(path.parent().unwrap().parent().unwrap(), &path);
            let result = from_observation(&roots, &src, &pair, Scope::Both).unwrap();
            let p = &result["project"];
            assert_eq!(p["cells"], 2);
            assert_eq!(result["evidence"]["unchanged"], 2);
            assert_eq!(result["evidence"]["anchors_kept"], 1);
            let out = recover_project(&bytes, &src.file, &src.sha256, p).unwrap();
            let (after, overlay) = decode_copy_environment(&bytes, &out).unwrap();
            assert_eq!(overlay, env);
            assert_eq!(after, expected);
            assert_eq!(out.len(), bytes.len());
            assert!((2..=4).contains(&bytes.iter().zip(&out).filter(|(a, b)| a != b).count()));
            assert_eq!(stable_file(&path).unwrap(), bytes);
            worlds += 1;
            cells += grid.tiles.len();
        }
        assert!(worlds > 0);
        eprintln!("paired maps: {worlds} real grids, {cells} cells, synthetic observations / 2 layers per grid");
    }

    #[test]
    fn all_v1_maps_clear_and_fill_without_moving_other_tables_when_configured() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        use ctw_structure::{quest_log, save_map};
        let (mut worlds, mut cells, mut records, mut names) = (0, 0, 0, 0);
        for path in crate::save_map::paths(&crate::save_roots()) {
            let original = stable_file(&path).unwrap();
            let (map, env) = save_map::decode_environment(&original).unwrap();
            let all = Stroke {
                right: map.width - 1,
                bottom: map.height - 1,
                filter: Filter::Any,
                ..stroke()
            };
            let back = Stroke {
                layer: Layer::Inner,
                ..all
            };
            if crate::read_u32_at(&original, 4) != Some(crate::SAVE_VERSION) {
                continue;
            }
            let quests = quest_log::parse(&original).unwrap();
            for id in [65535, *map.names.keys().next().unwrap()] {
                let plan = [Stroke { target: id, ..all }, Stroke { target: id, ..back }];
                let draft = grid_edit::prepare(original.clone(), &plan).unwrap();
                let copy = draft.copy.unwrap();
                let (after, over) = save_map::decode_copy_environment(&original, &copy).unwrap();
                assert_eq!(map.names, after.names);
                assert_eq!(over, env);
                assert_eq!(after.tiles, vec![(id, id); map.tiles.len()]);
                assert_eq!(
                    draft.changes.missing_ids.len(),
                    map.names.len() - usize::from(id != 65535)
                );
                assert_eq!(copy.len(), original.len());
                for tech in [true, false] {
                    let a = crate::save_table(&original, tech).unwrap();
                    let b = crate::save_table(&copy, tech).unwrap();
                    assert_eq!(a.len(), b.len());
                    for (x, y) in a.iter().zip(&b) {
                        assert_eq!(
                            (x.payload, &x.id, x.value, x.progress.to_bits()),
                            (y.payload, &y.id, y.value, y.progress.to_bits())
                        );
                    }
                }
                assert_eq!(quest_log::parse(&copy).unwrap(), quests);
            }
            assert_eq!(fs::read(&path).unwrap(), original);
            worlds += 1;
            cells += map.tiles.len();
            names += map.names.len();
            records += quests.records.len();
        }
        assert!(worlds > 0);
        eprintln!("whole-map copies: {worlds} worlds, {cells} cells each pass, {names} dictionary rows, {records} quests, fill and clear verified");
    }

    #[test]
    fn secondary_world_copies_from_distinct_current_and_backup_bytes_when_configured() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        use ctw_structure::{quest_log, save_map};
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("saves");
        let path = dir.join("slot3/game2.sav");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let roots = [dir.clone()];
        let mut distinct = std::collections::BTreeSet::new();
        let (mut files, mut tiles, mut records) = (0, 0, 0);
        for disk in crate::save_map::paths(&crate::save_roots()) {
            let main = stable_file(&disk).unwrap();
            if crate::read_u32_at(&main, 4) != Some(save_map::SECONDARY_VERSION) {
                continue;
            }
            for input in [disk.clone(), disk.with_extension("sav.bak")] {
                if !input.exists() {
                    continue;
                }
                let raw = stable_file(&input).unwrap();
                files += 1;
                if !distinct.insert(digest(&raw)) {
                    continue;
                }
                fs::write(&path, &raw).unwrap();
                let src = selected(&dir, &path);
                let (map, env) = save_map::decode_environment(&raw).unwrap();
                let log = quest_log::parse(&raw).unwrap();
                tiles += map.tiles.len();
                records += log.records.len();
                // Locate the region independently by matching the entire grid
                // of front/inner values, following every occurrence of w,h.
                let dims = [
                    (map.width as u32).to_le_bytes(),
                    (map.height as u32).to_le_bytes(),
                ]
                .concat();
                let found: Vec<_> = raw
                    .windows(dims.len())
                    .enumerate()
                    .filter(|(_, p)| *p == dims)
                    .map(|(i, _)| i + 8)
                    .filter(|&i| {
                        raw.get(i..i + map.tiles.len() * 22).is_some_and(|body| {
                            body.chunks_exact(22).zip(&map.tiles).all(|(c, (a, b))| {
                                c[..2] == a.to_le_bytes() && c[2..4] == b.to_le_bytes()
                            })
                        })
                    })
                    .collect();
                assert_eq!(found.len(), 1);
                let full = Stroke {
                    right: map.width - 1,
                    bottom: map.height - 1,
                    filter: Filter::Any,
                    ..stroke()
                };
                assert_eq!((full.left, full.top), (0, 0));
                for id in [65535, *map.names.keys().next().unwrap()] {
                    let steps = [
                        Stroke { target: id, ..full },
                        Stroke {
                            layer: Layer::Inner,
                            target: id,
                            ..full
                        },
                        Stroke {
                            layer: Layer::Water,
                            target: 131,
                            ..full
                        },
                        Stroke {
                            layer: Layer::Explored,
                            target: 1,
                            ..full
                        },
                    ];
                    let group = Groups::default();
                    let review = Review::run(&roots, &src, &steps, &group).unwrap();
                    assert!(review.draft.blocked.is_none(), "{:?}", review.draft.blocked);
                    let out = publish(
                        &roots,
                        &temp.path().join("exports"),
                        &src,
                        &steps,
                        &review.revision,
                        true,
                        &group,
                    )
                    .unwrap();
                    let mut expected = raw.clone();
                    for i in 0..map.tiles.len() {
                        let at = found[0] + i * 22;
                        expected[at..at + 2].copy_from_slice(&id.to_le_bytes());
                        expected[at + 2..at + 4].copy_from_slice(&id.to_le_bytes());
                        expected[at + 6] &= !2;
                        expected[at + 10] = 131;
                    }
                    let file = fs::read(out["save_path"].as_str().unwrap()).unwrap();
                    assert!(file == expected);
                    let manifest: Value = serde_json::from_slice(
                        &fs::read(out["project_path"].as_str().unwrap()).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(manifest["candidate_sha256"], digest(&expected));
                    assert_eq!(
                        manifest["retained_unused_ids"].as_array().unwrap().len(),
                        map.names.len() - usize::from(id != 65535)
                    );
                    assert!(
                        recover_project(&raw, "game2.sav", &src.sha256, &manifest).unwrap()
                            == expected
                    );
                    let (check, after) = save_map::decode_copy_environment(&raw, &file).unwrap();
                    assert_eq!(map.names, check.names);
                    assert!(check.tiles.iter().all(|t| *t == (id, id)));
                    assert_eq!(after.water, vec![131; env.water.len()]);
                    assert_eq!(after.explored, vec![1; env.explored.len()]);
                    assert_eq!(quest_log::parse(&file).unwrap(), log);
                }
                assert_eq!(stable_file(&input).unwrap(), raw);
                assert_eq!(fs::read(&path).unwrap(), raw);
            }
        }
        eprintln!("secondary world copies: {files} inputs including backups, {} distinct, {tiles} cells per pass, {records} quests; independent byte comparison, export and re-import",distinct.len());
    }

    #[test]
    fn installed_save_copies_when_requested() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let mut versions = BTreeMap::new();
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        for path in crate::save_map::paths(&roots) {
            let original = fs::read(&path).unwrap();
            let src = selected(path.parent().unwrap().parent().unwrap(), &path);
            let map = decode(&original).unwrap();
            let mut counts = BTreeMap::new();
            for &(a, b) in &map.tiles {
                *counts.entry(a).or_insert(0) += 1;
                *counts.entry(b).or_insert(0) += 1;
            }
            let i = map
                .tiles
                .iter()
                .position(|(a, _)| *a != 65535 && counts[a] > 1)
                .expect("需有重复前景材质的存档");
            let (x, y) = (i % map.width, i / map.width);
            let a = Stroke {
                left: x,
                right: x,
                top: y,
                bottom: y,
                filter: Filter::Only(map.tiles[i].0),
                ..stroke()
            };
            let review = Review::run(&roots, &src, &[a], &Groups::default()).unwrap();
            assert_eq!(review.draft.changes.cells, [(i, 65535, map.tiles[i].1)]);
            let version = u32::from_le_bytes(original[4..8].try_into().unwrap());
            assert!(review.draft.copy.is_some(), "{:?}", review.draft.blocked);
            let exported = publish(
                &roots,
                temp.path(),
                &src,
                &[a],
                &review.revision,
                true,
                &Groups::default(),
            )
            .unwrap();
            {
                let bytes = fs::read(exported["save_path"].as_str().unwrap()).unwrap();
                let mut expected = map.clone();
                expected.tiles[i].0 = 65535;
                assert_eq!(decode(&bytes).unwrap(), expected);
                assert_eq!(bytes.len(), original.len());
                assert!(
                    (1..=2).contains(&bytes.iter().zip(&original).filter(|(a, b)| a != b).count())
                );
                let reverse = Stroke {
                    filter: Filter::Only(65535),
                    target: map.tiles[i].0,
                    ..a
                };
                assert_eq!(
                    grid_edit::prepare(bytes, &[reverse]).unwrap().copy.as_ref(),
                    Some(&original)
                );
            }
            let (_, env) = ctw_structure::save_map::decode_environment(&original).unwrap();
            assert!(env.known_codes());
            let water = u16::from(env.water[i]);
            let fog = u16::from(env.explored[i]);
            let wet = Stroke {
                layer: Layer::Water,
                target: if water == 159 { 0 } else { 159 },
                filter: Filter::Only(water),
                ..a
            };
            let explore = Stroke {
                layer: Layer::Explored,
                target: 1 - fog,
                filter: Filter::Only(fog),
                ..a
            };
            let edited = Review::run(&roots, &src, &[wet, explore], &Groups::default()).unwrap();
            assert_eq!(edited.document["cells"], 1);
            assert_eq!(edited.document["water"], 1);
            assert_eq!(edited.document["explored"], 1);
            assert_eq!(edited.document["front"], 0);
            {
                let bytes = edited.draft.copy.unwrap();
                let (actual, after) = ctw_structure::save_map::decode_environment(&bytes).unwrap();
                assert_eq!(actual, map);
                assert_eq!(u16::from(after.water[i]), wet.target);
                assert_eq!(u16::from(after.explored[i]), explore.target);
                assert_eq!(
                    bytes.iter().zip(&original).filter(|(x, y)| x != y).count(),
                    2
                );
                let undo = [
                    Stroke {
                        target: water,
                        filter: Filter::Only(wet.target),
                        ..wet
                    },
                    Stroke {
                        target: fog,
                        filter: Filter::Only(explore.target),
                        ..explore
                    },
                ];
                assert_eq!(
                    grid_edit::prepare(bytes, &undo).unwrap().copy.as_ref(),
                    Some(&original)
                );
            }
            assert_eq!(fs::read(path).unwrap(), original);
            *versions.entry(version).or_insert(0) += 1;
        }
        assert!(!versions.is_empty());
        eprintln!("map copies in temp, byte-exact inverse by version: {versions:?}");
    }
}
