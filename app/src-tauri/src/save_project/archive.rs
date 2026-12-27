//! Open an explicitly chosen export that includes its original world file.
//! Opening a directory requires no slot lookup. A separate, explicit action
//! can find byte-identical sources for an isolated whole-slot rehearsal.
//! Re-validate the directory on every comparison, including after selection.
use super::{digest, follow_up, Plan, Result, Review, Source, FORMAT, MAX_PLAN};
use crate::{
    copy_output, is_save_file, save_map::stable_file, save_snapshots::plain,
    save_structures::generation::added,
};
#[cfg(test)]
use crate::{read_u32_at, SAVE_VERSION};
use serde_json::{json, Value};
#[cfg(test)]
use std::fs;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

static OPENED: Mutex<Option<(String, PathBuf)>> = Mutex::new(None);
pub(super) const MANIFEST: &str = "save-project.json";
pub(crate) const BASE: &str = "original";

pub(crate) mod slot;
mod standalone;
pub(crate) use standalone::Kind as Standalone;

#[derive(Clone)]
struct AddedSources {
    earlier: Vec<u8>,
    manifest: Vec<u8>,
}

enum Provenance {
    Project,
    Added(AddedSources),
    Standalone(Standalone, Vec<u8>),
}

struct Archive {
    folder: PathBuf,
    original: Vec<u8>,
    review: Review,
    provenance: Provenance,
    whole: Option<slot::Record>,
}
impl Archive {
    fn read(folder: &Path) -> Result<Self> {
        plain(folder, true)?;
        if folder
            .join(slot::MANIFEST)
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            return slot::open(folder);
        }
        Self::read_single(folder)
    }
    fn read_single(folder: &Path) -> Result<Self> {
        plain(folder, true)?;
        if folder
            .join(added::MANIFEST)
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            return Self::read_added(folder);
        }
        for kind in Standalone::ALL {
            if folder
                .join(kind.manifest())
                .try_exists()
                .map_err(|e| e.to_string())?
            {
                return kind.open(folder);
            }
        }
        let path = folder.join(MANIFEST);
        plain(&path, false)?;
        if path.metadata().map_err(|err| err.to_string())?.len() > MAX_PLAN as u64 {
            return Err("整合清单超过 8 MB".into());
        }
        let bytes = stable_file(&path)
            .filter(|b| b.len() <= MAX_PLAN)
            .ok_or("无法稳定读取整合清单")?;
        let doc: Value = serde_json::from_slice(&bytes).map_err(|_| "整合清单格式无效")?;
        let name = doc["file"]
            .as_str()
            .filter(|s| s.to_ascii_lowercase().ends_with(".sav") && is_save_file(s))
            .ok_or("整合清单没有有效的世界文件名")?;
        if doc["format"] != FORMAT {
            return Err("请选择包含 save-project.json 的整合副本目录".into());
        }
        let original_dir = folder.join(BASE);
        if !original_dir.try_exists().map_err(|e| e.to_string())? {
            return Err("未找到 original 目录。如果原槽位内容未变，可从原槽位导入清单并勾选保留原档后重新导出".into());
        }
        plain(&original_dir, true)?;
        let original_path = original_dir.join(name);
        let target = folder.join(name);
        plain(&original_path, false)?;
        plain(&target, false)?;
        let original = stable_file(&original_path).ok_or("无法稳定读取保留的原档")?;
        let hash = digest(&original);
        if doc["source_sha256"] != hash {
            return Err("保留原档的版本或摘要与清单不符".into());
        }
        crate::save_tables::check(&original, Some(name))?;
        // The synthetic source is used only for deterministic reconstruction.
        // Its empty slot/profile cannot resolve to a real source.
        let source = Source::retained(name, &hash);
        let plan: Plan =
            serde_json::from_value(doc["plan"].clone()).map_err(|_| "整合步骤格式无效")?;
        let review = Review::build(&source, &original, plan)?;
        if review.project != doc {
            return Err("方案、计数或副本摘要与独立重算不符".into());
        }
        let this = Self {
            folder: folder.to_owned(),
            original,
            review,
            provenance: Provenance::Project,
            whole: None,
        };
        this.recheck()?;
        Ok(this)
    }
    fn read_added(folder: &Path) -> Result<Self> {
        let manifest = copy_output::read_limited(folder, Path::new(added::MANIFEST), MAX_PLAN)?;
        let doc: Value = serde_json::from_slice(&manifest).map_err(|_| "新增内容清单格式无效")?;
        let name = doc["file"]
            .as_str()
            .filter(|s| s.to_ascii_lowercase().ends_with(".sav") && is_save_file(s))
            .ok_or("新增内容清单的世界文件名无效")?;
        if doc["format"] != "ctw-added-room/1" {
            return Err("不支持的新增内容清单版本".into());
        }
        if !folder.join(BASE).is_dir() || !folder.join(added::EARLIER).is_dir() {
            return Err("缺少两份来源存档。导出回退副本时勾选“保留两份来源”后可独立复核".into());
        }
        check_added_tree(folder, name)?;
        let original =
            stable_file(&folder.join(BASE).join(name)).ok_or("无法稳定读取保留的原档")?;
        let earlier = stable_file(&folder.join(added::EARLIER).join(name))
            .ok_or("无法稳定读取保留的较早存档")?;
        let review = Self::added_review(name, &doc, &original, &earlier)?;
        let this = Self {
            folder: folder.to_owned(),
            original,
            review,
            provenance: Provenance::Added(AddedSources { earlier, manifest }),
            whole: None,
        };
        this.recheck()?;
        Ok(this)
    }
    fn added_review(name: &str, doc: &Value, original: &[u8], earlier: &[u8]) -> Result<Review> {
        if doc["file"] != name || doc["format"] != "ctw-added-room/1" {
            return Err("新增内容清单与世界文件不符".into());
        }
        let levels = crate::local_data::file_root()
            .ok_or("未找到本机模板目录")?
            .join("Levels");
        let proof = added::rebuild(doc, original, earlier, &levels)?;
        let source = Source::retained(name, &digest(original));
        let plan = Plan {
            map: proof.map,
            objects: proof.objects,
            ..Plan::default()
        };
        // The comparison code independently rebuilds the grid and object table.
        // A generic project must never be accepted in place of the two observations.
        let mut review = Review::build(&source, original, plan)?;
        if review.bytes != proof.bytes {
            return Err("整合方案与新增内容回退得到的文件不同".into());
        }
        review.project["added_room"] = proof.origin;
        review.revision =
            digest(format!("added-room/1:{}:{}", proof.revision, review.revision).as_bytes());
        Ok(review)
    }
    fn recheck(&self) -> Result<()> {
        if let Some(record) = &self.whole {
            return record.recheck(&self.folder);
        }
        let name = self.review.project["file"]
            .as_str()
            .ok_or("世界文件名无效")?;
        plain(&self.folder, true)?;
        plain(&self.folder.join(BASE), true)?;
        for (path, expected) in [
            (self.folder.join(BASE).join(name), &self.original),
            (self.folder.join(name), &self.review.bytes),
        ] {
            plain(&path, false)?;
            if stable_file(&path).as_ref() != Some(expected) {
                return Err("原档或导出副本与重算结果不一致，请检查文件".into());
            }
        }
        if let Provenance::Standalone(kind, manifest) = &self.provenance {
            return kind.recheck(&self.folder, name, manifest);
        }
        if let Provenance::Added(sources) = &self.provenance {
            check_added_tree(&self.folder, name)?;
            if stable_file(&self.folder.join(added::EARLIER).join(name)).as_ref()
                != Some(&sources.earlier)
                || copy_output::read_limited(&self.folder, Path::new(added::MANIFEST), MAX_PLAN)?
                    != sources.manifest
            {
                return Err("较早存档或新增内容清单发生变化，请重新打开".into());
            }
            return Ok(());
        }
        let manifest = self.folder.join(MANIFEST);
        plain(&manifest, false)?;
        let data = stable_file(&manifest)
            .filter(|b| b.len() <= MAX_PLAN)
            .ok_or("整合清单已变化")?;
        if serde_json::from_slice::<Value>(&data).ok().as_ref() != Some(&self.review.project) {
            return Err("整合清单已变化，请重新选择副本".into());
        }
        Ok(())
    }
    fn compare(&self, latest: Option<&[u8]>) -> Result<follow_up::Report> {
        let report = follow_up::compare(
            &self.original,
            &self.review,
            latest.unwrap_or(&self.review.bytes),
        )?;
        self.recheck()?;
        Ok(report)
    }
}

fn check_added_tree(folder: &Path, file: &str) -> Result<()> {
    let files = [
        PathBuf::from(file),
        Path::new(BASE).join(file),
        Path::new(added::EARLIER).join(file),
    ];
    copy_output::check_tree(folder, added::MANIFEST, &files)
}

#[cfg(test)]
pub(crate) fn rebuilt_copy(path: &Path) -> Result<Vec<u8>> {
    Ok(Archive::read(path)?.review.bytes)
}

fn remember(path: &Path) -> Result<Value> {
    use crate::save_snapshots::review::retained;
    if path
        .join(retained::MANIFEST)
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        let info = retained::open(path)?;
        let rev = info["revision"].as_str().ok_or("缺少槽位副本摘要")?;
        *OPENED.lock().map_err(|_| "副本记录不可用")? = Some((rev.to_owned(), path.to_owned()));
        return Ok(info);
    }
    let archive = Archive::read(path)?;
    let mut info = archive.review.info();
    if let Provenance::Standalone(kind, _) = &archive.provenance {
        info["manifest"] = json!(kind.manifest());
    }
    if let Some(record) = &archive.whole {
        info["whole_slot"] = record.info();
    }
    info["retained"] = json!(true);
    info["bytes"] = json!(archive.original.len());
    *OPENED.lock().map_err(|_| "副本记录不可用")? =
        Some((archive.review.revision, path.to_owned()));
    Ok(info)
}

#[cfg(test)]
pub(crate) fn remember_for_test(path: &Path) -> Result<Value> {
    remember(path)
}

pub(crate) fn chosen(revision: &str) -> Result<PathBuf> {
    OPENED
        .lock()
        .map_err(|_| "副本记录不可用")?
        .as_ref()
        .filter(|(id, _)| id == revision)
        .map(|(_, p)| p.clone())
        .ok_or("请重新选择原档副本目录".into())
}
fn current(revision: &str) -> Result<Archive> {
    let folder = chosen(revision)?;
    let loaded = Archive::read(&folder)?;
    if loaded.review.revision != revision {
        return Err("已选整合副本发生变化，请重新打开".into());
    }
    Ok(loaded)
}

pub(super) fn later(revision: &str, plan: &Plan, bytes: &[u8]) -> Result<follow_up::Report> {
    let archive = current(revision)?;
    let mut expected = archive.review.project["plan"].clone();
    let mut received = json!(plan);
    super::residents::web_numbers(&mut expected);
    super::residents::web_numbers(&mut received);
    if expected != received {
        return Err("对照方案与归档记录不符".into());
    }
    archive.compare(Some(bytes))
}

#[tauri::command(async)]
pub(crate) fn review_retained_changes(revision: String) -> Result<follow_up::Report> {
    current(&revision)?.compare(None)
}

#[tauri::command(async)]
pub(crate) fn review_retained_gate(revision: String) -> Result<Value> {
    let archive = current(&revision)?;
    if !matches!(
        archive.provenance,
        Provenance::Standalone(Standalone::Gate, _)
    ) {
        return Err("所选副本不是传送门部件副本".into());
    }
    let serial = archive.review.project["plan"]["gate"]["gate"]["serial"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or("传送门副本缺少记录序号")?;
    let before = ctw_structure::save_objects::gates::inspect(&archive.original)
        .map_err(str::to_owned)?
        .into_iter()
        .find(|gate| gate.serial == serial)
        .ok_or("原档中找不到传送门记录")?;
    let after = ctw_structure::save_objects::gates::inspect(&archive.review.bytes)
        .map_err(str::to_owned)?
        .into_iter()
        .find(|gate| gate.serial == serial)
        .ok_or("副本中找不到传送门记录")?;
    if before.id != after.id
        || before.col != after.col
        || before.row != after.row
        || before.parts.len() != 5
        || after.parts.len() != 5
        || !after.parts.iter().all(|part| part.present)
        || before.grouped == Some(true)
    {
        return Err("传送门五个部件或组合标记与清单不一致".into());
    }
    archive.recheck()?;
    Ok(json!({
        "ok":true,"read_only":true,"live":false,"revision":revision,
        "file":archive.review.project["file"],
        "original_sha256":digest(&archive.original),
        "copy_sha256":digest(&archive.review.bytes),
        "before":before,"after":after,
        "verified_rollback":true,"game_verified":false
    }))
}

#[tauri::command(async)]
pub(crate) fn rehearse_retained_project(revision: String) -> Result<Value> {
    let archive = current(&revision)?;
    if let Some(record) = &archive.whole {
        return record.replay(&archive);
    }
    let file = archive.review.project["file"]
        .as_str()
        .ok_or("缺少世界文件名")?;
    let report = crate::save_snapshots::review::rehearse_world(
        file,
        &archive.original,
        &archive.review.bytes,
        &revision,
    )?;
    archive.recheck()?;
    if chosen(&revision)? != archive.folder {
        return Err("复核目录已变化，请重新选择".into());
    }
    Ok(report)
}

#[cfg(windows)]
fn select(owner: usize) -> Result<Value> {
    *OPENED.lock().map_err(|_| "副本记录不可用")? = None;
    let initial = crate::reports::output_dir("save_projects")?;
    #[cfg(test)]
    if crate::reports::TEST_REPORT_DIR.get().is_some() {
        let added_folder = crate::reports::output_dir("added_room_copies")?;
        let inventory_folder = crate::reports::output_dir("inventory_copies")?;
        let map_folder = crate::reports::output_dir("map_copies")?;
        let resident_folder = crate::reports::output_dir("resident_copies")?;
        let object_folder = crate::reports::output_dir("object_copies")?;
        let mut folders = [
            &initial,
            &added_folder,
            &inventory_folder,
            &map_folder,
            &resident_folder,
            &object_folder,
        ]
        .into_iter()
        .filter(|p| p.is_dir())
        .map(fs::read_dir)
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|p| p.path()))
        .filter(|p| {
            p.join(BASE).is_dir()
                || p.join(crate::save_snapshots::review::retained::MANIFEST)
                    .is_file()
        });
        let first = folders.next().ok_or("没有带原档的测试副本")?;
        if folders.next().is_some() {
            return Err("选择测试副本失败".into());
        }
        return remember(&first);
    }
    let chosen = crate::folder_picker::choose_with_title(
        owner,
        Some(&initial),
        "选择已保留原档或来源的存档副本目录",
    )
    .map_err(|e| format!("选择目录失败 · {e}"))?;
    match chosen {
        Some(folder) => remember(&folder),
        None => Ok(json!({"ok":false,"read_only":true,"cancelled":true})),
    }
}

#[tauri::command]
pub(crate) async fn open_retained_project(window: tauri::Window) -> Value {
    #[cfg(windows)]
    {
        let owner = match window.hwnd() {
            Ok(handle) => handle.0 as usize,
            Err(e) => return super::failure(e.to_string()),
        };
        tauri::async_runtime::spawn_blocking(move || select(owner))
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
            .unwrap_or_else(super::failure)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        super::failure("此平台尚未支持选择目录".into())
    }
}

#[cfg(test)]
#[path = "secondary_tests.rs"]
mod secondary_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_map::{paths, stable_file};
    use crate::save_project::{publish, Change};

    mod added_sources;
    mod standalone;

    // These flows intentionally emulate the one directory chosen in the UI.
    pub(super) static PICKER: Mutex<()> = Mutex::new(());

    fn packet(source: Value, info: &Value, body: &[u8]) -> Vec<u8> {
        let h = serde_json::to_vec(&json!({"source":source,"plan":info["project"]["plan"],
        "revision":info["revision"],"sha256":digest(body)}))
        .unwrap();
        let mut packet = (h.len() as u32).to_le_bytes().to_vec();
        packet.extend(h);
        packet.extend(body);
        packet
    }

    #[test]
    fn retained_file_names_and_missing_directories_are_checked_before_reading() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        assert!(Archive::read(folder).is_err());
        for file in [
            "../game1.sav",
            "game1.sav.bak",
            "info",
            "game.sav",
            "a/game1.sav",
            "game1.sav:other",
            "C:\\game1.sav",
            "game1.sav",
        ] {
            fs::write(
                folder.join(MANIFEST),
                json!({"format":FORMAT,"file":file}).to_string(),
            )
            .unwrap();
            let error = Archive::read(folder).err().unwrap();
            if file == "game1.sav" {
                assert!(error.contains("original"), "{error}");
            } else {
                assert!(error.contains("世界文件名"), "{error}");
            }
        }
        let f = fs::File::create(folder.join(MANIFEST)).unwrap();
        f.set_len(MAX_PLAN as u64 + 1).unwrap();
        assert!(Archive::read(folder).err().unwrap().contains("8 MB"));
        for from in [
            json!(null),
            json!({"retained":false}),
            json!({"retained":true,"path":"game1.sav"}),
        ] {
            assert!(follow_up::run(
                || panic!("must not read any saves"),
                &packet(
                    from,
                    &json!({"project":{"plan":Plan::default()},"revision":"x"}),
                    &[0; 8]
                )
            )
            .is_err());
        }
    }

    #[test]
    fn replays_after_rotation_and_rejects_changes_to_any_of_three_files_when_configured() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let raw = paths(&crate::save_roots())
            .into_iter()
            .filter_map(|p| stable_file(&p))
            .find(|v| read_u32_at(v, 4) == Some(SAVE_VERSION))
            .expect("primary sample");
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("saves");
        let slot = root.join("slot1");
        fs::create_dir_all(&slot).unwrap();
        let name = "game1.sav";
        let live = slot.join(name);
        fs::write(&live, &raw).unwrap();
        let source: Source = serde_json::from_value(
            json!({"profile":root,"slot":"slot1","file":name,"sha256":digest(&raw)}),
        )
        .unwrap();
        let roots = [root];
        let row = crate::save_table(&raw, true).unwrap().remove(0);
        let plan = Plan {
            technology: vec![Change {
                id: row.id,
                before: row.value,
                progress: row.progress,
                after: if row.value == 2 { 0 } else { 2 },
            }],
            ..Plan::default()
        };
        let reviewed = Review::run(&roots, &source, plan.clone()).unwrap();
        let out = dir.path().join("out");
        let exported = publish(
            &roots,
            &source,
            plan.clone(),
            &reviewed.revision,
            &out,
            true,
        )
        .unwrap();
        let folder = Path::new(exported["project_path"].as_str().unwrap())
            .parent()
            .unwrap();
        let base = folder.join(BASE).join(name);
        let target = folder.join(name);
        assert_eq!(json!(base), exported["original_path"]);
        assert_eq!(fs::read(&base).unwrap(), raw);
        assert_eq!(fs::read(&target).unwrap(), reviewed.bytes);
        assert_eq!(fs::read_dir(folder.join(BASE)).unwrap().count(), 1);
        // Rotate the synthetic slot, then remove it from discovery entirely.
        fs::write(&live, &reviewed.bytes).unwrap();
        assert!(Review::run(&roots, &source, plan.clone()).is_err());
        fs::rename(&slot, dir.path().join("rotated")).unwrap();
        let _picker = PICKER.lock().unwrap();
        let info = remember(folder).unwrap();
        let rev = info["revision"].as_str().unwrap();
        assert_ne!(rev, reviewed.revision);
        assert!(review_retained_changes(reviewed.revision.clone()).is_err());
        assert!(rehearse_retained_project(reviewed.revision.clone()).is_err());
        let restored = rehearse_retained_project(rev.into()).unwrap();
        assert_eq!(restored["file"], name);
        assert_eq!(restored["revision"], rev);
        assert_eq!(restored["rehearsal_only"], true);
        assert_eq!(restored["loaded_in_game"], false);
        assert_eq!(restored["applied"]["sha256"], digest(&reviewed.bytes));
        assert_eq!(restored["returned"]["sha256"], digest(&raw));
        assert_eq!(restored["returned"]["size"], raw.len());
        assert_eq!(fs::read_dir(folder).unwrap().count(), 3);
        assert_eq!(fs::read(&base).unwrap(), raw);
        assert_eq!(fs::read(&target).unwrap(), reviewed.bytes);
        assert_eq!(info["project"], reviewed.project);
        let report = serde_json::to_value(review_retained_changes(rev.into()).unwrap()).unwrap();
        assert_eq!(report["counts"][5], json!([1, 0, 0, 0, 0]));
        assert_eq!(report["sha256"], info["project"]["copy_sha256"]);
        assert_eq!(report["fields"]["ok"], true);
        assert_eq!(report["fields"]["changes"], json!([]));
        let data = packet(json!({"retained":true}), &info, &raw);
        let next = serde_json::to_value(
            follow_up::run(|| panic!("archive consulted original slots"), &data).unwrap(),
        )
        .unwrap();
        assert_eq!(next["counts"][5], json!([0, 1, 0, 0, 0]));
        assert!(later(rev, &Plan::default(), &raw).is_err());
        let mut modified = reviewed.project.clone();
        modified["changed_bytes"] = json!(0);
        for (path, bad) in [
            (base.clone(), reviewed.bytes.clone()),
            (target.clone(), raw.clone()),
            (
                folder.join(MANIFEST),
                serde_json::to_vec(&modified).unwrap(),
            ),
        ] {
            let good = fs::read(&path).unwrap();
            fs::write(&path, &bad).unwrap();
            assert!(review_retained_changes(rev.into()).is_err());
            assert!(rehearse_retained_project(rev.into()).is_err());
            assert!(later(rev, &plan, &raw).is_err());
            fs::write(&path, &good).unwrap();
        }
        fs::rename(folder.join(BASE), folder.join("missing")).unwrap();
        assert!(review_retained_changes(rev.into()).is_err());
        assert!(!slot.exists());
        assert_eq!(
            fs::read(dir.path().join("rotated").join(name)).unwrap(),
            reviewed.bytes
        );
        eprintln!("retained project: rotation, absent slot, three-way comparison, invalid revisions, changed files and missing original checked");
    }
}
