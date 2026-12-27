//! Read one explicitly selected slot without trusting a path from the webview.
//! A directory is a point-in-time observation, never evidence of a game load.
use super::*;
use std::collections::BTreeMap;

const BUSY: &str = "对照目录在读取时发生变化，请等保存或同步结束后重试";
const SELECT: &str = "请选择直接包含 info 或 gameN.sav 的单个槽位目录";

#[derive(PartialEq, Eq)]
struct Observation {
    files: BTreeMap<String, Entry>,
    other: BTreeSet<String>,
    world: Option<Vec<u8>>,
}

impl Observation {
    fn matches(&self, meta: &Manifest, step: usize) -> Result<bool> {
        if self.files.len() != meta.files.len() || !self.other.is_empty() {
            return Ok(false);
        }
        for original in &meta.files {
            let Some(seen) = self.files.get(&original.name.to_ascii_lowercase()) else {
                return Ok(false);
            };
            let (sha256, size) = if meta.layout.is_none() && original.name == meta.file {
                meta.expected(step)?
            } else {
                (original.sha256.as_str(), original.size)
            };
            if seen.name != original.name || seen.size != size || seen.sha256 != sha256 {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn observe(folder: &Path, target: &str) -> Result<Observation> {
    plain(folder, true)?;
    let mut files = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut other = BTreeSet::new();
    let mut world = None;
    let mut left = MAX_PAIR;
    for item in fs::read_dir(folder).map_err(io)? {
        let entry = item.map_err(io)?;
        let name = entry.file_name().into_string().map_err(|_| SELECT)?;
        let key = name.to_ascii_lowercase();
        if name.len() > 1024 || names.len() >= MAX_COUNT || !names.insert(key.clone()) {
            return Err("槽位文件名异常、重复或超过 512 项".into());
        }
        plain(&entry.path(), false).map_err(|_| "请选择单个槽位，目录中不能有子目录或链接")?;
        if !is_save_file(&name) {
            // Never read arbitrary content. Its presence still precludes
            // calling the directory an exact match.
            other.insert(name);
            continue;
        }
        let raw = copy_output::read_limited(folder, Path::new(&name), MAX_FILE.min(left))?;
        left -= raw.len();
        files.insert(key, Entry::new(&name, &raw));
        if name.eq_ignore_ascii_case(target) {
            world = Some(raw);
        }
    }
    if files.is_empty() {
        return Err(SELECT.into());
    }
    Ok(Observation {
        files,
        other,
        world,
    })
}

fn compare(
    root: &Path,
    id: &str,
    stamp: &str,
    folder: &Path,
    after_read: impl FnOnce(),
) -> Result<Value> {
    let trial = storage::open(root, id)?;
    trial.check_stamp(stamp)?;
    let meta = &trial.meta;
    let snapshot = observe(folder, &meta.file)?;
    after_read();
    // The original review still has to be reproducible when the external
    // world is absent, truncated or belongs to a different map. Do not turn
    // errors in the local trial into a successful external comparison.
    let (detail, reason) = match snapshot.world.as_deref() {
        Some(raw) if raw.len() >= 8 => match trial.inspect_with(stamp, Some(raw)) {
            Ok(review) => (Some(review), None),
            Err(error) => {
                trial.inspect(stamp)?;
                (None, Some(error))
            }
        },
        raw => {
            trial.inspect(stamp)?;
            let why = if raw.is_some() {
                "文件过短"
            } else {
                "文件缺失"
            };
            (None, Some(format!("{} {why}，无法逐项对照", meta.file)))
        }
    };
    if observe(folder, &meta.file).map_err(|_| BUSY)? != snapshot {
        return Err(BUSY.into());
    }
    let goal = if meta.layout.is_some() {
        None
    } else {
        Some(snapshot.matches(
            meta,
            if trial.cursor.step == 0 {
                meta.steps.len()
            } else {
                trial.cursor.step
            },
        )?)
    };
    let backup = snapshot.matches(meta, 0)?;
    let working = snapshot.matches(meta, trial.cursor.step)?;
    Ok(json!({
        "ok":true,"read_only":true,"isolated":true,"loaded_in_game":false,
        "id":id,"stamp":stamp,"step":trial.cursor.step,"file":meta.file,
        "matches_backup":backup,"matches_working":working,"matches_goal":goal,
        "folder":folder,"files":snapshot.files.into_values().collect::<Vec<_>>(),
        "other":snapshot.other,"detail":detail,"reason":reason
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_empty_or_nested_directories_and_never_reads_unknown_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        let scan = || observe(path, "game2.sav");
        assert!(scan().is_err());
        fs::write(path.join("Game2.SAV"), b"selected").unwrap();
        fs::File::create(path.join("notes.tmp"))
            .unwrap()
            .set_len((MAX_FILE + 1) as u64)
            .unwrap();
        let result = scan().unwrap();
        assert_eq!(result.world.as_deref(), Some(&b"selected"[..]));
        assert_eq!(result.other, BTreeSet::from(["notes.tmp".to_string()]));
        assert_eq!(result.files.len(), 1);
        fs::File::create(path.join("game3.sav"))
            .unwrap()
            .set_len((MAX_FILE + 1) as u64)
            .unwrap();
        assert!(scan().err().unwrap().contains("过大"));
        fs::remove_file(path.join("game3.sav")).unwrap();
        fs::create_dir(path.join("slot1")).unwrap();
        assert!(scan().err().unwrap().contains("子目录"));
    }

    #[test]
    fn configured_secondary_directory_tracks_goal_rollback_and_concurrent_save() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        use super::super::tests::{mixed, run, sample};
        use crate::save_snapshots::fixture_files;
        let _scope = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let temp = tempfile::tempdir().unwrap();
        let path = sample(&roots, true);
        let folder = path.parent().unwrap();
        let before = fixture_files(folder).unwrap();
        let (source, plan, review) = mixed(&path);
        let root = temp.path().join(ROOT);
        let start = create(
            Origin::Draft {
                source,
                plan,
                revision: review.revision,
            },
            &roots,
            &root,
            vec![],
        )
        .unwrap();
        let id = start["id"].as_str().unwrap();
        let selected = temp.path().join("测试存档");
        fs::create_dir(&selected).unwrap();
        let reset = || {
            for (name, bytes) in &before {
                fs::write(selected.join(name), bytes).unwrap();
            }
        };
        reset();
        let world = selected.join("game2.sav");
        let inspect =
            |v: &Value| compare(&root, id, v["stamp"].as_str().unwrap(), &selected, || {});
        let original = inspect(&start).unwrap();
        assert_eq!(original["matches_backup"], true);
        assert_eq!(original["matches_working"], true);
        assert_eq!(original["matches_goal"], false);
        fs::write(&world, &review.bytes).unwrap();
        let proposed = inspect(&start).unwrap();
        assert_eq!(proposed["matches_goal"], true);
        assert_eq!(proposed["matches_working"], false);
        assert_eq!(proposed["detail"]["report"]["sha256"], start["copy_sha256"]);
        let step = run(&root, &start, storage::Action::Next);
        assert!(inspect(&start).is_err());
        let work = Path::new(step["working"].as_str().unwrap());
        fs::copy(work.join("game2.sav"), &world).unwrap();
        let partial = inspect(&step).unwrap();
        assert_eq!(partial["matches_working"], true);
        assert_eq!(partial["matches_goal"], true);
        assert_eq!(partial["matches_backup"], false);
        assert_eq!(partial["detail"]["report"]["copy_sha256"], step["sha256"]);
        fs::write(selected.join("game1.sav"), b"different primary world").unwrap();
        fs::remove_file(selected.join("info.bak")).unwrap();
        fs::write(selected.join("game99.sav"), b"new world").unwrap();
        fs::write(selected.join("annotations.txt"), b"unrelated").unwrap();
        let drift = inspect(&step).unwrap();
        assert_eq!(drift["matches_working"], false);
        assert_eq!(drift["matches_goal"], false);
        assert_eq!(drift["other"], json!(["annotations.txt"]));
        assert_eq!(drift["detail"], partial["detail"]);
        assert!(compare(
            &root,
            id,
            step["stamp"].as_str().unwrap(),
            &selected,
            || {
                fs::write(selected.join("info"), b"new metadata").unwrap();
            }
        )
        .unwrap_err()
        .contains("变化"));
        let mut wrong = review.bytes.clone();
        wrong[4] ^= 1;
        fs::write(&world, wrong).unwrap();
        let foreign = inspect(&step).unwrap();
        assert!(foreign["reason"].as_str().unwrap().contains("世界"));
        assert!(foreign["detail"].is_null());
        fs::remove_file(&world).unwrap();
        assert!(inspect(&step).unwrap()["reason"]
            .as_str()
            .unwrap()
            .contains("缺失"));
        fs::write(&world, b"x").unwrap();
        assert!(inspect(&step).unwrap()["reason"]
            .as_str()
            .unwrap()
            .contains("过短"));
        fs::remove_file(selected.join("game99.sav")).unwrap();
        fs::remove_file(selected.join("annotations.txt")).unwrap();
        reset();
        let restored = inspect(&step).unwrap();
        assert_eq!(restored["matches_backup"], true);
        assert_eq!(restored["matches_working"], false);
        assert_eq!(storage::open(&root, id).unwrap().report().unwrap(), step);
        assert!(
            fixture_files(folder).unwrap() == before && fixture_files(&selected).unwrap() == before
        );
        println!("secondary directory: {} files, complete proposal, first step, other world, missing/extra, unstable, foreign, rollback", before.len());
    }
}

#[cfg(windows)]
fn pick(owner: usize) -> Result<Option<PathBuf>> {
    // The test executable never enters the interactive directory picker.
    #[cfg(test)]
    {
        let _ = owner;
        let dir = crate::reports::output_dir("observed_slot")?;
        Ok(dir.is_dir().then_some(dir))
    }
    #[cfg(not(test))]
    {
        let initial = crate::save_roots().into_iter().find(|p| p.is_dir());
        crate::folder_picker::choose_with_title(
            owner,
            initial.as_deref(),
            "选择要对照的单个槽位目录（包含 info 和世界文件）",
        )
        .map_err(|e| format!("无法选择槽位目录 · {e}"))
    }
}

#[tauri::command]
pub(crate) async fn compare_session_directory(
    window: tauri::Window,
    id: String,
    stamp: String,
) -> Result<Value> {
    #[cfg(windows)]
    {
        if !id_ok(&id) || !hash(&stamp) {
            return Err(BAD.into());
        }
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
        tauri::async_runtime::spawn_blocking(move || {
            let Some(folder) = pick(owner)? else {
                return Ok(json!({"ok":false,"read_only":true,"cancelled":true}));
            };
            compare(
                &crate::reports::output_dir(ROOT)?,
                &id,
                &stamp,
                &folder,
                || {},
            )
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = (window, id, stamp);
        Err("此平台尚不支持目录选择".into())
    }
}
