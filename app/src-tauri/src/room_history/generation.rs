//! A first observation does not require a registered room. The second one
//! uses a fresh, unique, matched outline. No session identifiers leave memory.
use super::{digest, read, reports, unique_id, Record, Result, World};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const WORLD_FORMAT: &str = "ctw-world-observation/1";
const PAIR_FORMAT: &str = "ctw-room-pair/1";
const LIMIT: usize = 24 * 1024 * 1024;

fn hash(value: impl Serialize) -> Result<String> {
    serde_json::to_vec(&value)
        .map(|bytes| digest(&bytes))
        .map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct WorldFile {
    format: String,
    captured_ms: u64,
    world: World,
    sha256: String,
}
impl WorldFile {
    fn new(world: World, captured_ms: u64) -> Result<Self> {
        world.validate()?;
        let sha256 = hash((WORLD_FORMAT, captured_ms, &world))?;
        Ok(Self {
            format: WORLD_FORMAT.into(),
            world,
            captured_ms,
            sha256,
        })
    }
    fn validate(&self) -> Result<()> {
        if self.format != WORLD_FORMAT
            || self.sha256 != hash((WORLD_FORMAT, self.captured_ms, &self.world))?
        {
            return Err("全图基准格式或摘要不匹配".into());
        }
        self.world.validate()?;
        Ok(())
    }
    fn parse(input: &str) -> Result<Self> {
        if input.len() > LIMIT {
            return Err("全图基准超过 24 MB".into());
        }
        if let Ok(earlier) = serde_json::from_str::<Self>(input) {
            earlier.validate()?;
            return Ok(earlier);
        }
        // Room observations also contain a complete earlier frame. Never
        // reuse their outline to identify the later room.
        let old = Record::parse(input).map_err(|_| "需要完整的全图基准或结构基准原文件")?;
        Self::new(old.baseline.world, old.captured_ms)
    }
    fn info(&self) -> Value {
        let w = &self.world;
        let layers = w
            .tiles
            .iter()
            .map(|&(a, b)| usize::from(a != u16::MAX) + usize::from(b != u16::MAX))
            .sum::<usize>();
        json!({"width":w.width,"height":w.height,"objects":w.objects.len(),"layers":layers,
            "captured_ms":self.captured_ms,"sha256":self.sha256})
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    format: String,
    before: WorldFile,
    after: Record,
    revision: String,
}

impl Pair {
    fn new(before: &WorldFile, after: Record) -> Result<Self> {
        Ok(Self {
            format: PAIR_FORMAT.into(),
            revision: hash((PAIR_FORMAT, &before.sha256, &after.sha256))?,
            before: before.clone(),
            after,
        })
    }
    fn validate(&self) -> Result<()> {
        self.before.validate()?;
        self.after.validate()?;
        if self.format != PAIR_FORMAT
            || hash((PAIR_FORMAT, &self.before.sha256, &self.after.sha256))? != self.revision
        {
            return Err("对照文件摘要不匹配".into());
        }
        let a = &self.before.world;
        let b = &self.after.baseline.world;
        if (a.width, a.height) != (b.width, b.height) {
            return Err("地图尺寸不同，无法逐格复核".into());
        }
        if self.before.captured_ms > self.after.captured_ms {
            return Err("基准晚于当前记录，请检查文件和系统时间".into());
        }
        Ok(())
    }
    fn parse(doc: &str) -> Result<Self> {
        if doc.len() > 2 * LIMIT {
            return Err("对照文件超过 48 MB".into());
        }
        let value: Self = serde_json::from_str(doc).map_err(|_| "不是可回放的生成对照文件")?;
        value.validate()?;
        Ok(value)
    }
    fn report(&self) -> Result<Value> {
        self.validate()?;
        let changes = self.after.baseline.compare_generation(&self.before.world)?;
        let limit = changes.distant_populated / 1000;
        let comparable = changes.distant_populated > 0 && changes.distant_count <= limit;
        Ok(
            json!({"ok":true,"read_only":true,"can_delete":false,"same_world_confirmed":false,
            "generation":true,"revision":self.revision,"info":self.after.info(),"before":self.before.info(),
            "comparable":comparable,"distant_limit":limit,"changes":changes}),
        )
    }
}

struct Capture {
    token: String,
    file: Arc<WorldFile>,
}
static LAST: Mutex<Option<Capture>> = Mutex::new(None);
static REVIEW: Mutex<Option<Arc<Pair>>> = Mutex::new(None);

fn remember(file: Arc<WorldFile>) -> Result<String> {
    let token = unique_id();
    *LAST.lock().map_err(|_| "基准缓存不可用")? = Some(Capture {
        token: token.clone(),
        file,
    });
    Ok(token)
}
fn previous(token: &str) -> Result<Arc<WorldFile>> {
    LAST.lock()
        .map_err(|_| "基准缓存不可用")?
        .as_ref()
        .filter(|c| c.token == token)
        .map(|c| c.file.clone())
        .ok_or("之前的全图基准已失效，请重新选择文件".into())
}
fn outcome(r: Result<Value>) -> Value {
    r.unwrap_or_else(|error| json!({"ok":false,"read_only":true,"can_delete":false,"error":error}))
}

fn publish_world(file: &WorldFile, root: &std::path::Path) -> Result<std::path::PathBuf> {
    let path = reports::publish_compact_json(root, "world-baseline", file)?;
    let saved = full_snapshot(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)?;
    if saved.sha256 != file.sha256 {
        return Err("全图文件回读与原始记录不符".into());
    }
    Ok(path)
}

/// A disk snapshot uses the save's timestamp, never the export time.
/// It cannot displace the last live snapshot selected on the map page.
pub(crate) fn publish_disk_world(
    world: World,
    modified_ms: u64,
    root: &std::path::Path,
) -> Result<Value> {
    let file = WorldFile::new(world, modified_ms)?;
    let path = publish_world(&file, root)?;
    Ok(
        json!({"ok":true,"read_only":true,"live":false,"can_delete":false,
        "info":file.info(),"path":path}),
    )
}

pub(crate) fn disk_pair(
    earlier: World,
    earlier_ms: u64,
    later: World,
    later_ms: u64,
    row: &Value,
    verify_source: impl FnOnce(&mut Value) -> Result<()>,
) -> Result<Value> {
    if earlier_ms == 0 || earlier_ms >= later_ms {
        return Err("需要文件时间早于当前存档的记录".into());
    }
    let before = WorldFile::new(earlier, earlier_ms)?;
    let after = Record::at(row, later, later_ms)?;
    let pair = Arc::new(Pair::new(&before, after)?);
    let mut result = pair.report()?;
    result["live"] = json!(false);
    result["archived"] = json!(false);
    // A failed disk comparison must not replace the last exportable pair.
    verify_source(&mut result)?;
    *REVIEW.lock().map_err(|_| "对照缓存不可用")? = Some(pair);
    Ok(result)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn export_world_baseline(pid: u32, signature: String) -> Value {
    outcome((|| {
        let (_, frame) = read()?;
        if pid != frame.pid || signature != frame.signature {
            return Err("地图已变化，请重新扫描".into());
        }
        let file = Arc::new(WorldFile::new(frame.world, crate::now_ms())?);
        let path = publish_world(&file, &reports::output_dir("room_reviews")?)?;
        let info = file.info();
        let token = remember(file)?;
        Ok(
            json!({"ok":true,"pid":pid,"signature":signature,"read_only":true,"can_delete":false,"info":info,
             "path":path,"token":token}),
        )
    })())
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn compare_room_generation(
    review_key: String,
    token: Option<String>,
    document: Option<String>,
) -> Value {
    outcome((|| {
        let before = match (&token, document) {
            (Some(id), None) => previous(id)?,
            (None, Some(text)) => Arc::new(WorldFile::parse(&text)?),
            _ => return Err("请选择一份更早的全图基准".into()),
        };
        let (scan, frame) = read()?;
        let row = super::selected(&scan, &review_key)?;
        let after = Record::from_frame(row, frame.world)?;
        let pair = Arc::new(Pair::new(&before, after)?);
        let mut out = pair.report()?;
        out["token"] = json!(match token {
            Some(t) => t,
            None => remember(before)?,
        });
        out["pid"] = json!(frame.pid);
        out["signature"] = json!(frame.signature);
        out["review_key"] = json!(review_key);
        out["archived"] = json!(false);
        *REVIEW.lock().map_err(|_| "对照已过期")? = Some(pair);
        Ok(out)
    })())
}

// This file is an immutable pair of observations. Reopening it recomputes
// all layer, neighbour and object differences, without a game connection.
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn export_room_generation(revision: String) -> Value {
    outcome((|| {
        let pair = REVIEW
            .lock()
            .map_err(|_| "对照缓存不可用")?
            .as_ref()
            .filter(|p| p.revision == revision)
            .cloned()
            .ok_or("对照已变化，请重新核对")?;
        let path = reports::publish_compact_json(
            &reports::output_dir("room_reviews")?,
            "room-pair",
            &*pair,
        )?;
        let saved = Pair::parse(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)?;
        if saved.revision != pair.revision || saved.report()? != pair.report()? {
            return Err("回放结果不同，未确认导出".into());
        }
        Ok(json!({"ok":true,"read_only":true,"can_delete":false,"revision":revision,"path":path}))
    })())
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn read_room_generation(document: String) -> Value {
    outcome((|| {
        let mut out = Pair::parse(&document)?.report()?;
        out["archived"] = json!(true);
        Ok(out)
    })())
}

/// Offline comparison only. Neither an open world nor the session's most
/// recent room can substitute for either of the two explicitly chosen files.
/// Validate a full-world capture independently of the current session.
fn full_snapshot(document: &str) -> Result<WorldFile> {
    if document.len() > LIMIT {
        return Err("后续全图记录超过 24 MB".into());
    }
    let now: WorldFile =
        serde_json::from_str(document).map_err(|_| "请选择后来保存的全图基准原文件")?;
    now.validate()?;
    Ok(now)
}

pub(crate) fn archived_world(document: &str) -> Result<(World, u64, String)> {
    let w = full_snapshot(document)?;
    Ok((w.world, w.captured_ms, w.sha256))
}

pub(crate) fn generated_objects(
    document: &str,
) -> Result<(World, u64, String, ctw_structure::object_plan::Projection)> {
    use ctw_structure::object_plan::{archive::rebuild, Action};
    let pair = Pair::parse(document)?;
    let base = pair.after.baseline;
    let delta = base.compare_generation(&pair.before.world)?;
    if delta.added_objects.is_empty() {
        return Err("这份对照没有从无到有且唯一的匹配对象".into());
    }
    let world = base.world;
    let plan = rebuild(
        world.width,
        world.height,
        &world.objects,
        base.outline.area,
        &delta.added_objects,
        Action::Remove,
    )?;
    Ok((world, pair.after.captured_ms, pair.revision, plan))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn review_room_follow_up(document: String, latest: String) -> Value {
    outcome((|| {
        let pair = Pair::parse(&document)?;
        let now = full_snapshot(&latest)?;
        if now.captured_ms <= pair.after.captured_ms {
            return Err("复查记录必须晚于生成对照中的第二次读数".into());
        }
        let base = &pair.after.baseline;
        let check = base.follow_up(&pair.before.world, &now.world)?;
        let distant_limit = check.distant_populated / 1000;
        Ok(json!({
            "ok":true,"read_only":true,"can_delete":false,"same_world_confirmed":false,
            "revision":pair.revision,"prior":pair.before.sha256,"observed":pair.after.sha256,
            "latest":now.info(),"area":base.outline.area,"check":check,
            "distant_limit":distant_limit,"comparable":check.distant_populated>0 && check.distant_cells<=distant_limit
        }))
    })())
}

/// Re-check the complete pair from the original file. Public display
/// summaries and a bounding box alone cannot generate any map operations.
pub(crate) fn copy_strokes(
    doc: &str,
    grid: &ctw_structure::save_map::SaveMap,
    env: &ctw_structure::save_map::Environment,
    scope: ctw_structure::grid_edit::generation::Scope,
) -> Result<(Vec<ctw_structure::grid_edit::Stroke>, Value)> {
    let pair = Pair::parse(doc)?;
    let baseline = &pair.after.baseline;
    let plan =
        ctw_structure::grid_edit::generation::plan(&pair.before.world, baseline, grid, env, scope)?;
    let evidence = json!({
        "revision":pair.revision,"label":baseline.label,"scope":scope,"area":baseline.outline.area,
        "width":grid.width,"height":grid.height,"added_front":plan.added_front,"added_inner":plan.added_inner,
        "unchanged":plan.unchanged,"replaced":plan.replaced,"other_layers":plan.other_layers,
        "anchors_kept":plan.anchors_kept,"objects_edited":0,"same_world_confirmed":false,
        "can_delete":false,"matched_cells":grid.tiles.len()
    });
    Ok((plan.steps, evidence))
}

#[cfg(test)]
pub(crate) fn sample_world(world: World, when: u64) -> String {
    serde_json::to_string(&WorldFile::new(world, when).unwrap()).unwrap()
}

#[cfg(test)]
pub(crate) fn sample_pair(before: World, after: World, row: &Value) -> String {
    let file = WorldFile::new(before, crate::now_ms()).unwrap();
    let pair = Pair::new(&file, Record::from_frame(row, after).unwrap()).unwrap();
    serde_json::to_string(&pair).unwrap()
}

#[cfg(test)]
pub(crate) fn sample_follow_up(document: &str) -> String {
    let pair = Pair::parse(document).unwrap();
    let mut recent = pair.before.world;
    recent.objects = pair.after.baseline.world.objects;
    let file = WorldFile::new(recent, pair.after.captured_ms + 1000).unwrap();
    serde_json::to_string(&file).unwrap()
}

#[cfg(test)]
pub(crate) fn replay_fixture(before: World, after: World, row: &Value) -> Value {
    let text = sample_pair(before, after, row);
    let pair = Pair::parse(&text).unwrap();
    let later = &pair.after.baseline.world;
    let grid = ctw_structure::save_map::SaveMap {
        width: later.width,
        height: later.height,
        names: later.materials.clone(),
        tiles: later.tiles.clone(),
    };
    let env = ctw_structure::save_map::Environment {
        water: vec![0; grid.tiles.len()],
        explored: vec![1; grid.tiles.len()],
    };
    let (steps, proof) = copy_strokes(
        &text,
        &grid,
        &env,
        ctw_structure::grid_edit::generation::Scope::Both,
    )
    .unwrap();
    let delta = ctw_structure::grid_edit::plan_grouped(&grid, &env, &steps, steps.len()).unwrap();
    let replay = read_room_generation(text.clone());
    assert_eq!(delta.front + delta.inner, replay["changes"]["added"]);
    assert_eq!(delta.front, proof["added_front"]);
    assert_eq!(delta.inner, proof["added_inner"]);
    assert_eq!(proof["objects_edited"], 0);
    assert!(delta.terrain.is_empty());
    let mut projected = grid.tiles.clone();
    for &(i, f, b) in &delta.cells {
        projected[i] = (f, b);
    }
    let extras = projected
        .iter()
        .zip(&pair.before.world.tiles)
        .map(|(a, b)| usize::from(a.0 != b.0) + usize::from(a.1 != b.1))
        .sum::<usize>();
    assert_eq!(extras, replay["changes"]["replay"]["remaining_layers"]);
    // A synthetic third sample keeps exactly one generated layer and one
    // matching object. Leave the two other layers and the tree intact.
    let mut now = later.clone();
    now.tiles = projected;
    let (i, _, _) = delta.cells[0];
    if now.tiles[i].0 != later.tiles[i].0 {
        now.tiles[i].0 = later.tiles[i].0;
    } else {
        now.tiles[i].1 = later.tiles[i].1;
    }
    let anchor = &pair.after.baseline.outline.objects[0];
    now.objects.retain(|a| a != anchor);
    let file = WorldFile::new(now, pair.after.captured_ms + 1000).unwrap();
    let latest = serde_json::to_string(&file).unwrap();
    let follow = review_room_follow_up(text.clone(), latest.clone());
    let objects =
        crate::object_review::archive::compare_object_archive(text.clone(), latest.clone());
    assert_eq!(objects["ok"], true, "{objects}");
    assert_eq!(objects["check"]["targets"], 2);
    assert_eq!(objects["check"]["matched"], 1);
    assert_eq!(objects["check"]["unchanged"], 1);
    assert_eq!(objects["check"]["protected_loss"], 0);
    assert_eq!(objects["check"]["protected_gain"], 0);
    assert_eq!(follow["ok"], true);
    let result = &follow["check"];
    assert_eq!(result["retained"], 1);
    assert_eq!(result["emptied"], 266);
    assert_eq!(result["present"], 1);
    assert_eq!(result["absent"], 1);
    for key in [
        "protected_layers",
        "protected_objects",
        "nearby_objects",
        "nearby_layers",
    ] {
        assert_eq!(result[key], json!([]));
    }
    if std::env::var_os("CTW_UI_FIXTURES").is_some() {
        println!("CTW_OBJECTS={objects}");
        println!("CTW_FOLLOW={follow}");
        println!("CTW_LATEST={latest}");
        println!("CTW_PAIR={text}");
    }
    eprintln!("room copy: {} cells, {} + {} layers, {} runs, {} unrelated layers retained, {} objects kept",delta.total,delta.front,delta.inner,steps.len(),extras,later.objects.len());
    replay
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_history::{selected, snapshot};
    use std::collections::BTreeMap;

    fn earlier() -> WorldFile {
        let frame = snapshot(
            4,
            4,
            &[(u16::MAX, u16::MAX); 16],
            &BTreeMap::new(),
            &[],
            "sig",
            12,
        )
        .unwrap();
        WorldFile::new(frame.world, 1).unwrap()
    }
    fn after() -> Record {
        let mut world = earlier().world;
        world.materials.insert(1, "stone".into());
        world.tiles[5] = (1, u16::MAX);
        let obj = json!({"id":"gate","col":1,"row":1});
        world.objects.push(super::super::anchor(&obj).unwrap());
        let row = json!({"template_match":{"file":"origin.map","bounds":{"col":1,"row":1,"width":1,"height":1},
            "expected":[[0,1,null]],"objects":[obj]}});
        Record::from_frame(&row, world).unwrap()
    }
    #[test]
    fn blank_world_without_dictionary_and_old_observations_can_be_used() {
        let first = earlier();
        let original = serde_json::to_string(&first).unwrap();
        let read = WorldFile::parse(&original).unwrap();
        assert_eq!(first.sha256, read.sha256);
        assert!(WorldFile::parse(&original.replace("65535", "0")).is_err());
        assert!(snapshot(1, 1, &[(0, 1)], &BTreeMap::new(), &[], "map", 1).is_none());
        let file = after();
        let old = WorldFile::parse(&serde_json::to_string(&file).unwrap()).unwrap();
        assert_eq!(old.world, file.baseline.world);
        let pair = Pair::new(&old, file).unwrap();
        assert!(generated_objects(&serde_json::to_string(&pair).unwrap()).is_err());
        let report = pair.report().unwrap();
        assert_eq!(report["changes"]["unchanged"], 1);
        assert_eq!(report["changes"]["added_objects"], json!([]));
    }

    #[test]
    fn follow_up_uses_chronological_verified_world_and_no_session_state() {
        let pair = Pair::new(&earlier(), after()).unwrap();
        let doc = serde_json::to_string(&pair).unwrap();
        let later = pair.after.captured_ms;
        let sample =
            |world, time| serde_json::to_string(&WorldFile::new(world, time).unwrap()).unwrap();
        let first = sample(earlier().world, later + 1);
        let report = review_room_follow_up(doc.clone(), first.clone());
        assert_eq!(report["ok"], true);
        assert_eq!(report["check"]["emptied"], 1);
        assert_eq!(report["check"]["absent"], 1);
        assert_eq!(report["same_world_confirmed"], false);
        assert_eq!(report["can_delete"], false);
        assert_eq!(report["comparable"], false);
        assert!(report.get("pid").is_none());
        assert_eq!(report, review_room_follow_up(doc.clone(), first.clone()));
        let no_change = review_room_follow_up(
            doc.clone(),
            sample(pair.after.baseline.world.clone(), later + 1),
        );
        assert_eq!(no_change["check"]["present"], 1);
        assert_eq!(no_change["check"]["retained"], 1);
        let mut wrong = earlier().world;
        wrong.width = 2;
        wrong.height = 8;
        for (a, b) in [
            (doc.clone(), sample(wrong, later + 2)),
            (doc.clone(), sample(earlier().world, later)),
            (doc.clone(), sample(earlier().world, later - 1)),
            (doc.clone(), doc.clone()),
            (doc.clone(), first.replace("65535", "1")),
            (doc.replace("origin.map", "broken.map"), first),
        ] {
            let bad = review_room_follow_up(a, b);
            assert_eq!(bad["ok"], false);
            assert!(bad.get("check").is_none());
        }
    }

    #[test]
    fn portable_replay_checks_both_observations_and_uses_no_live_state() {
        let pair = Pair::new(&earlier(), after()).unwrap();
        let doc = serde_json::to_string(&pair).unwrap();
        let replay = read_room_generation(doc.clone());
        assert_eq!(replay["archived"], true);
        assert_eq!(replay["comparable"], false);
        assert_eq!(replay["can_delete"], false);
        assert_eq!(replay["same_world_confirmed"], false);
        assert_eq!(replay["changes"]["added"], 1);
        assert_eq!(replay["changes"]["added_objects"][0]["id"], "gate");
        assert_eq!(replay["changes"]["replay"]["remaining_layers"], 0);
        assert_eq!(replay["changes"]["replay"]["remaining_objects"], 0);
        assert_eq!(replay["changes"]["replay"]["roundtrip"], true);
        for key in [
            "pid",
            "token",
            "signature",
            "instance_key",
            "review_key",
            "address",
            "path",
        ] {
            assert!(!doc.contains(&format!("\"{key}\"")));
            assert!(replay.get(key).is_none());
        }
        for broken in [
            doc.replace("65535", "0"),
            doc.replace("origin.map", "other.map"),
            doc.replace(&pair.revision, "wrong"),
            doc.replacen("{", "{\"can_delete\":true,", 1),
        ] {
            let bad = read_room_generation(broken);
            assert_eq!(bad["ok"], false);
            assert_eq!(bad["can_delete"], false);
        }
        assert_eq!(export_room_generation("missing".into())["ok"], false);
    }

    #[test]
    fn reject_wrong_map_temporal_order_ambiguous_selection_and_source() {
        let mut old = earlier().world;
        old.width = 2;
        old.height = 8;
        let different = WorldFile::new(old, 1).unwrap();
        assert!(Pair::new(&different, after()).unwrap().report().is_err());
        let future = WorldFile::new(earlier().world, u64::MAX).unwrap();
        assert!(Pair::new(&future, after()).unwrap().report().is_err());
        let k = "a".repeat(64);
        let row = json!({"review_key":k});
        assert!(selected(&json!({"structures":[row,row]}), &k).is_err());
        assert!(selected(&json!({"structures":[]}), &k).is_err());
        assert!(selected(&json!({"structures":[row]}), &k).is_ok());
        assert!(previous("stale").is_err());
        assert_eq!(
            compare_room_generation(k, Some("old".into()), Some("file".into()))["ok"],
            false
        );
    }
}
