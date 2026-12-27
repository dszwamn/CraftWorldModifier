//! The only mutable slot here is a working copy under the application's
//! slot_sessions directory. The picker, live slot and native exports are
//! sources only. Browser requests never name an output path.
use super::{
    chosen, complete, copy_output, current, digest, is_save_file, json, plain, read_slot,
    valid_slot, Entry, Files, Path, PathBuf, Result, Source as SelectedSlot, Value, MAX_COUNT,
    MAX_FILE, MAX_PAIR, MAX_PLAN, STALE,
};
use crate::inventory_copy::Source;
use crate::save_project::archive::{added, AddedSources, Archive, Provenance};
use crate::save_project::{basics, Plan, Review};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io::Write};

pub(crate) mod directory;
mod layout;
pub(crate) mod placement;
mod storage;
use storage::{Cursor, Session};
#[cfg(test)]
mod tests;

const FORMAT: &str = "ctw-slot-session/1";
const ROOT: &str = "slot_sessions";
const BACKUP: &str = "backup";
const WORK: &str = "working";
const IMAGES: &str = "steps";
const META: &str = "session.json";
const STATE: &str = "state.json";
const LOCK: &str = "session.lock";
const LIMIT: usize = MAX_PLAN + 1024 * 1024;
const MAX_STEPS: usize = 5;
const MAX_SESSION: usize = 512 * 1024 * 1024;
const OLD: &str = "测试槽已变化，请重新打开核对";
const BAD: &str = "测试槽清单、计划或步骤摘要不一致";

fn io(e: std::io::Error) -> String {
    format!("测试槽文件操作失败 · {e}")
}
fn encode<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(|e| e.to_string())
}
fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn id_ok(id: &str) -> bool {
    id.strip_prefix("trial-").is_some_and(|v| {
        v.len() == 24
            && v.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    })
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    title: String,
    size: usize,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    earlier: Entry,
    manifest: Entry,
}

impl Evidence {
    fn paths(&self) -> [PathBuf; 2] {
        [
            Path::new(added::EARLIER).join(&self.earlier.name),
            PathBuf::from(added::MANIFEST),
        ]
    }
    fn load(&self, dir: &Path) -> Result<AddedSources> {
        let [old, doc] = self.paths();
        let read = |path: &Path, entry: &Entry| {
            let data = copy_output::read_limited(dir, path, entry.size)?;
            if data.len() != entry.size || digest(&data) != entry.sha256 {
                return Err("结构对照的较早存档或清单已变化，请重新核对两份来源".to_owned());
            }
            Ok(data)
        };
        Ok(AddedSources {
            earlier: read(&old, &self.earlier)?,
            manifest: read(&doc, &self.manifest)?,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    created_ms: u64,
    nonce: String,
    slot: String,
    file: String,
    files: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layout: Option<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<Evidence>,
    steps: Vec<Step>,
    project: Value,
}

// Build every prefix against the same original. Never use an address from
// an earlier layout on a world whose residents or records have changed size.
fn prefixes(plan: Plan) -> Vec<(String, Plan)> {
    let mut out = Vec::new();
    let mut p = Plan::default();
    if !plan.technology.is_empty() {
        p.technology = plan.technology;
        out.push((format!("科技 · {} 项", p.technology.len()), p.clone()));
    }
    if let Some(doc) = plan.inventory {
        let title = format!("库存 · {} 项", doc["changed"]);
        p.inventory = Some(doc);
        out.push((title, p.clone()));
    }
    if !plan.residents.is_empty() {
        p.residents = plan.residents;
        out.push((
            format!("技能装备与收支 · {} 人", p.residents.len()),
            p.clone(),
        ));
    }
    if plan.map.is_some() || plan.objects.is_some() {
        let mut parts = Vec::new();
        if let Some(grid) = &plan.map {
            parts.push(format!("地图 {} 格", grid["cells"]));
        }
        if let Some(obj) = &plan.objects {
            let count = obj["selected"].as_array().map_or(0, Vec::len);
            parts.push(format!("取出对象 {} 条", count));
        }
        p.map = plan.map;
        p.objects = plan.objects;
        out.push((parts.join(" · "), p.clone()));
    }
    if !plan.basics.is_empty() {
        p.basics = plan.basics;
        out.push((format!("基础与成长 · {} 项", p.basics.len()), p));
    }
    out
}

impl Manifest {
    fn base(&self) -> Result<&Entry> {
        if let Some(e) = &self.layout {
            return Ok(e);
        }
        self.original()
    }
    fn original(&self) -> Result<&Entry> {
        self.files
            .iter()
            .find(|v| v.name == self.file)
            .ok_or_else(|| BAD.into())
    }
    fn expected(&self, step: usize) -> Result<(&str, usize)> {
        if step == 0 {
            let e = self.base()?;
            Ok((&e.sha256, e.size))
        } else {
            let e = self.steps.get(step - 1).ok_or(BAD)?;
            Ok((&e.sha256, e.size))
        }
    }
    fn plan(&self) -> Result<Plan> {
        serde_json::from_value(self.project["plan"].clone()).map_err(|_| BAD.into())
    }
    fn validate(&self) -> Result<()> {
        if self.format != FORMAT
            || self.created_ms == 0
            || !valid_slot(&self.slot)
            || !is_save_file(&self.file)
            || !self.file.to_ascii_lowercase().ends_with(".sav")
            || !(2..=MAX_COUNT).contains(&self.files.len())
            || !(1..=MAX_STEPS).contains(&self.steps.len())
            || self.project["source_sha256"] != self.original()?.sha256
            || self.project["file"] != self.file
            || self.project["copy_sha256"] != self.expected(self.steps.len())?.0
        {
            return Err(BAD.into());
        }
        let mut names = BTreeSet::new();
        let mut total = 0usize;
        for e in &self.files {
            if !is_save_file(&e.name)
                || !names.insert(e.name.to_ascii_lowercase())
                || !hash(&e.sha256)
                || e.size > MAX_FILE
                || (e.name.eq_ignore_ascii_case("info") && e.size == 0)
                || (e.name.to_ascii_lowercase().ends_with(".sav") && e.size < 8)
            {
                return Err(BAD.into());
            }
            total = total
                .checked_add(2 * e.size)
                .filter(|n| *n <= MAX_PAIR)
                .ok_or(BAD)?;
        }
        if !names.contains("info") || !names.contains("game1.sav") {
            return Err(BAD.into());
        }
        let groups = if let Some(e) = &self.layout {
            if e.name != layout::FILE
                || !hash(&e.sha256)
                || !(8..=MAX_FILE).contains(&e.size)
                || self.project["format"] != layout::FORMAT
                || !self.project["revision"].as_str().is_some_and(hash)
            {
                return Err(BAD.into());
            }
            total += 2 * e.size;
            vec![layout::Selection::read(&self.project)?.title()]
        } else {
            if self.project["format"] != crate::save_project::FORMAT {
                return Err(BAD.into());
            }
            prefixes(self.plan()?)
                .into_iter()
                .map(|(name, _)| name)
                .collect()
        };
        if groups.len() != self.steps.len() {
            return Err(BAD.into());
        }
        if let Some(pair) = &self.evidence {
            if self.layout.is_some()
                || self.steps.len() != 1
                || pair.earlier.name != self.file
                || pair.manifest.name != added::MANIFEST
                || !hash(&pair.earlier.sha256)
                || !hash(&pair.manifest.sha256)
                || !(8..=MAX_FILE).contains(&pair.earlier.size)
                || !(1..=MAX_PLAN).contains(&pair.manifest.size)
                || self.project["added_room"]["earlier_sha256"] != pair.earlier.sha256
            {
                return Err(BAD.into());
            }
            total += pair.earlier.size + pair.manifest.size;
        }
        let mut digests = BTreeSet::from([&self.base()?.sha256]);
        for (title, step) in groups.iter().zip(&self.steps) {
            if title != &step.title
                || !hash(&step.sha256)
                || !digests.insert(&step.sha256)
                || !(8..=MAX_FILE).contains(&step.size)
            {
                return Err(BAD.into());
            }
            total = total
                .checked_add(step.size)
                .filter(|n| *n <= MAX_SESSION)
                .ok_or("测试槽超过 512 MB")?;
        }
        Ok(())
    }
    fn overview(&self, id: &str) -> Value {
        let kind = self.layout.as_ref().map(|_| {
            let selection = &self.project["selection"];
            if selection.get("batch").is_some() {
                "batch"
            } else if selection.get("template").is_some() {
                "template"
            } else {
                "copy"
            }
        });
        json!({"id":id,"created_ms":self.created_ms,"slot":self.slot,"file":self.file,
            "layout_kind":kind,
            "layout":self.layout,"layout_revision":self.project["revision"],
            "paired":self.project.get("added_room").is_some(),"earlier":self.evidence.as_ref().map(|v| &v.earlier),
            "count":self.files.len(),"total":self.steps.len(),"source_sha256":self.project["source_sha256"],
            "copy_sha256":self.project["copy_sha256"]})
    }
}

struct Input {
    slot: String,
    files: Files,
    project: Value,
    candidate: Vec<u8>,
    // Only produced by Layout::build from the just-read world and the
    // preview revision. Applying or inspecting still replays from backup.
    layout_before: Option<Vec<u8>>,
    pair: Option<AddedSources>,
}

impl Input {
    fn stage(
        self,
        output: &Path,
        excluded: &[PathBuf],
        recheck: impl FnOnce(&Files) -> Result<()>,
    ) -> Result<Value> {
        let Self {
            slot,
            files,
            project,
            candidate,
            layout_before,
            pair,
        } = self;
        let name = project["file"].as_str().ok_or(BAD)?;
        if !valid_slot(&slot) || !is_save_file(name) || !name.to_ascii_lowercase().ends_with(".sav")
        {
            return Err(BAD.into());
        }
        complete(&files, name)?;
        let raw = &files[name];
        let source = Source::retained(name, &digest(raw));
        if project["source_sha256"] != source.sha256()
            || project["copy_sha256"] != digest(&candidate)
            || files.values().map(Vec::len).sum::<usize>() > MAX_PAIR / 2
        {
            return Err(BAD.into());
        }
        let mut meta = Manifest {
            format: FORMAT.into(),
            nonce: crate::save_snapshots::unique_id(),
            created_ms: crate::now_ms(),
            slot,
            file: name.into(),
            files: files.iter().map(|(k, v)| Entry::new(k, v)).collect(),
            layout: None,
            evidence: pair.as_ref().map(|p| Evidence {
                earlier: Entry::new(name, &p.earlier),
                manifest: Entry::new(added::MANIFEST, &p.manifest),
            }),
            steps: Vec::new(),
            project,
        };
        if (meta.project["format"] == layout::FORMAT) != layout_before.is_some() {
            return Err(BAD.into());
        }
        let groups = if let Some(before) = &layout_before {
            meta.layout = Some(Entry::new(layout::FILE, before));
            vec![(
                layout::Selection::read(&meta.project)?.title(),
                Plan::default(),
            )]
        } else {
            let plan = meta.plan()?;
            basics::check_cycle(&plan.basics)?;
            prefixes(plan)
        };
        let stage = copy_output::stage(excluded, output, ".trial-")?;
        let dir = stage.path();
        if meta.project.get("added_room").is_some() != pair.is_some() {
            return Err(BAD.into());
        }
        if let Some(ref p) = pair {
            fs::create_dir(dir.join(added::EARLIER)).map_err(io)?;
            copy_output::verified_file(&dir.join(added::EARLIER).join(&meta.file), &p.earlier)?;
            copy_output::verified_file(&dir.join(added::MANIFEST), &p.manifest)?;
        }
        for side in [BACKUP, WORK] {
            let folder = dir.join(side).join(&meta.slot);
            fs::create_dir_all(&folder).map_err(io)?;
            for (file, bytes) in &files {
                copy_output::verified_file(&folder.join(file), bytes)?;
            }
            if let Some(before) = &layout_before {
                copy_output::verified_file(&dir.join(side).join(layout::FILE), before)?;
            }
        }
        let images = dir.join(IMAGES);
        fs::create_dir(&images).map_err(io)?;
        let mut used = (files.values().map(Vec::len).sum::<usize>()
            + meta.layout.as_ref().map_or(0, |e| e.size))
            * 2
            + pair
                .as_ref()
                .map_or(0, |p| p.earlier.len() + p.manifest.len());
        for (index, (title, partial)) in groups.iter().enumerate() {
            let bytes = if layout_before.is_some() {
                &candidate
            } else {
                &Review::build(&source, raw, partial.clone())?.bytes
            };
            if index + 1 == groups.len() && bytes != &candidate {
                return Err(BAD.into());
            }
            used = used
                .checked_add(bytes.len())
                .filter(|n| *n <= MAX_SESSION)
                .ok_or("测试槽超过 512 MB")?;
            meta.steps.push(Step {
                title: title.clone(),
                size: bytes.len(),
                sha256: digest(bytes),
            });
            copy_output::verified_file(&images.join(storage::image(index + 1)), bytes)?;
        }
        meta.validate()?;
        let bytes = encode(&meta)?;
        if bytes.len() > LIMIT {
            return Err("测试槽清单过大".into());
        }
        let key = digest(&bytes);
        let id = format!("trial-{}", &key[..24]);
        let dest = output.join(&id);
        copy_output::verified_file(&dir.join(META), &bytes)?;
        copy_output::verified_file(&dir.join(LOCK), b"ctw-slot-session/1")?;
        copy_output::verified_file(&dir.join(STATE), &encode(&Cursor::start(&key)?)?)?;
        {
            let opened = Session::load(dir, &id)?;
            if opened.cursor.step != 0 || opened.cursor.pending.is_some() {
                return Err(BAD.into());
            }
            for i in 1..=opened.meta.steps.len() {
                opened.bytes(i)?;
            }
        }
        recheck(&files)?;
        if dest.try_exists().map_err(io)? {
            return Err("测试槽名称冲突，请重试".into());
        }
        fs::rename(dir, &dest).map_err(io)?;
        let _ = stage.keep();
        Session::load(&dest, &id)?.report()
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Origin {
    Draft {
        source: Source,
        plan: Plan,
        revision: String,
    },
    Resident {
        source: Source,
        serial: u32,
        stamp: String,
        plan: crate::resident_plan::Plan,
        revision: String,
        copy_revision: String,
    },
    Removal {
        source: crate::save_map::Selected,
        serials: Vec<u32>,
        revision: String,
    },
    Layout {
        source: crate::save_map::Selected,
        selection: layout::Selection,
        revision: String,
    },
    Retained {
        revision: String,
        profile: String,
        slot: String,
        stamp: String,
    },
    Whole {
        revision: String,
    },
}
fn create(
    origin: Origin,
    roots: &[PathBuf],
    output: &Path,
    mut excluded: Vec<PathBuf>,
) -> Result<Value> {
    excluded.extend_from_slice(roots);
    let direct = |source: Source, plan: Plan, ticket: Ticket| -> Result<Value> {
        let raw = source.read(roots)?;
        let review = Review::build(&source, &raw, plan)?;
        match ticket {
            Ticket::Draft(revision) if review.revision == revision => (),
            Ticket::Standalone(bytes) if review.bytes == bytes => (),
            _ => return Err(STALE.into()),
        }
        let file = source.path(roots)?;
        let dir = file.parent().ok_or(STALE)?;
        let slot = dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| valid_slot(n))
            .ok_or(STALE)?;
        let size = review.bytes.len();
        let read = || read_slot(dir, source.file(), &raw, size);
        let files = read()?;
        Input {
            slot: slot.into(),
            files,
            project: review.project,
            candidate: review.bytes,
            layout_before: None,
            pair: None,
        }
        .stage(output, &excluded, |original| {
            if &read()? != original || source.read(roots)? != raw {
                return Err(STALE.into());
            }
            Ok(())
        })
    };
    enum Ticket {
        Draft(String),
        Standalone(Vec<u8>),
    }
    let revision = match origin {
        Origin::Draft {
            source,
            plan,
            revision,
        } => return direct(source, plan, Ticket::Draft(revision)),
        Origin::Resident {
            source,
            serial,
            stamp,
            plan,
            revision,
            copy_revision,
        } => {
            let (doc, bytes) = crate::resident_plan::disk::copy::for_session(
                &source,
                serial,
                &stamp,
                plan,
                &revision,
                &copy_revision,
            )?;
            let plan = Plan {
                residents: vec![doc],
                ..Plan::default()
            };
            return direct(source, plan, Ticket::Standalone(bytes));
        }
        Origin::Removal {
            source,
            serials,
            revision,
        } => {
            let (doc, bytes) = crate::save_structures::plan::copy::for_session(
                roots, &source, &serials, &revision,
            )?;
            let plan = Plan {
                objects: Some(doc),
                ..Plan::default()
            };
            return direct(Source::selected(&source), plan, Ticket::Standalone(bytes));
        }
        Origin::Layout {
            source,
            selection,
            revision,
        } => {
            let raw = source.read(roots)?;
            let dir = source.path(roots)?;
            let folder = dir.parent().ok_or(STALE)?;
            let layout = layout::Layout::build(&raw, &source.file, selection, &revision)?;
            let read = || read_slot(folder, &source.file, &raw, raw.len());
            return Input {
                slot: source.slot.clone(),
                files: read()?,
                project: layout.doc,
                candidate: layout.after,
                layout_before: Some(layout.before),
                pair: None,
            }
            .stage(output, &excluded, |original| {
                if &read()? != original || source.read(roots)? != raw {
                    return Err(STALE.into());
                }
                Ok(())
            });
        }
        Origin::Retained { ref revision, .. } | Origin::Whole { ref revision } => revision.clone(),
    };
    let archive = current(&revision)?;
    excluded.push(archive.folder.clone());
    let (slot, files, source) = match origin {
        Origin::Retained {
            profile,
            slot,
            stamp,
            ..
        } => {
            let root = roots
                .iter()
                .find(|r| r.to_str() == Some(profile.as_str()))
                .ok_or(STALE)?;
            let source = SelectedSlot::load(root, &slot, &archive)?;
            if source.stamp != stamp {
                return Err(STALE.into());
            }
            (slot, source.files, Some(source.folder))
        }
        Origin::Whole { .. } => {
            let record = archive.whole.as_ref().ok_or(STALE)?;
            (
                record.slot.clone(),
                record.read(&archive.folder)?.files,
                None,
            )
        }
        _ => unreachable!(),
    };
    Input {
        slot,
        files,
        project: archive.review.project.clone(),
        candidate: archive.review.bytes.clone(),
        layout_before: None,
        pair: match &archive.provenance {
            Provenance::Added(pair) => Some(pair.clone()),
            _ => None,
        },
    }
    .stage(output, &excluded, |original| {
        if let Some(dir) = source {
            let file = archive.review.project["file"].as_str().ok_or(STALE)?;
            if &read_slot(&dir, file, &archive.original, archive.review.bytes.len())? != original {
                return Err(STALE.into());
            }
        }
        archive.recheck()?;
        if chosen(&revision)? != archive.folder {
            return Err(STALE.into());
        }
        Ok(())
    })
}

fn excluded() -> Vec<PathBuf> {
    let mut paths = crate::save_backup_root().into_iter().collect::<Vec<_>>();
    paths.extend(crate::local_data::file_root());
    paths
}

#[tauri::command(async)]
pub(crate) fn create_slot_session(origin: Origin) -> Result<Value> {
    create(
        origin,
        &crate::save_roots(),
        &crate::reports::output_dir(ROOT)?,
        excluded(),
    )
}

#[tauri::command(async)]
pub(crate) fn list_slot_sessions() -> Result<Value> {
    storage::list(&crate::reports::output_dir(ROOT)?)
}

#[tauri::command(async)]
pub(crate) fn open_slot_session(id: String) -> Result<Value> {
    storage::open(&crate::reports::output_dir(ROOT)?, &id)?.report()
}

#[tauri::command(async)]
pub(crate) fn inspect_slot_session(id: String, stamp: String) -> Result<Value> {
    storage::open(&crate::reports::output_dir(ROOT)?, &id)?.inspect(&stamp)
}

#[tauri::command(async)]
pub(crate) fn export_slot_session(id: String, stamp: String) -> Result<Value> {
    let root = crate::reports::output_dir(ROOT)?;
    let mut excluded = excluded();
    excluded.extend(crate::save_roots());
    storage::allowed(&root, &excluded)?;
    let slot = storage::open(&root, &id)?;
    excluded.push(root);
    slot.export(
        &stamp,
        &crate::reports::output_dir("save_projects")?,
        &excluded,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Comparison {
    id: String,
    stamp: String,
    sha256: String,
}

// No path or externally supplied plan. Rebuild the selected prefix from the
// verified backup, even if the original installation has since disappeared.
fn compare_file(root: &Path, packet: &[u8]) -> Result<Value> {
    let (request, file) =
        crate::save_project::follow_up::unpack_file(packet, 512, |h: &Comparison| &h.sha256)?;
    if !id_ok(&request.id) || !hash(&request.stamp) {
        return Err(BAD.into());
    }
    let session = storage::open(root, &request.id)?;
    session.inspect_with(&request.stamp, Some(file))
}

#[tauri::command(async)]
pub(crate) fn compare_slot_session(request: tauri::ipc::Request<'_>) -> Result<Value> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => {
            compare_file(&crate::reports::output_dir(ROOT)?, bytes)
        }
        _ => Err("需要选择本机存档文件".into()),
    }
}

#[tauri::command(async)]
pub(crate) fn change_slot_session(
    id: String,
    stamp: String,
    action: storage::Action,
) -> Result<Value> {
    let root = crate::reports::output_dir(ROOT)?;
    let mut excluded = excluded();
    excluded.extend(crate::save_roots());
    storage::allowed(&root, &excluded)?;
    let mut session = storage::open(&root, &id)?;
    session.change(&stamp, action, |_| Ok(()))?;
    session.report()
}
