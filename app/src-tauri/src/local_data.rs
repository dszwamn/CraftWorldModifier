//! One source for file catalogs. Runtime operations continue to follow the game process.
use super::{read_config, read_config_for_write, write_config, GAME_EXE};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
mod steam;
pub(super) use steam::{build as steam_build, clients as steam_clients};

fn valid_root(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let root = if path.is_file() && path.file_name()?.eq_ignore_ascii_case(GAME_EXE) {
        path.parent()?
    } else {
        path
    };
    (root.join("data").is_dir() && root.join(GAME_EXE).is_file()).then(|| root.to_path_buf())
}

fn saved(config: &Value) -> Option<PathBuf> {
    valid_root(Path::new(config["game_directory"].as_str()?.trim()))
}

// Cache only the directory of an actual running installation. A separate
// replaceable file keeps automatic discovery out of user_data.json.
fn cache_path() -> Option<PathBuf> {
    Some(super::config_path()?.with_file_name("last_game_directory.txt"))
}

pub(super) fn remember_running(exe: &Path) {
    #[cfg(test)]
    if crate::reports::TEST_REPORT_DIR.get().is_none()
        && std::env::var_os("CTW_LOCAL_TEST_ROOT").is_none()
    {
        return;
    }
    let (Some(file), Some(root)) = (cache_path(), valid_root(exe)) else {
        return;
    };
    let (Some(parent), Some(name)) = (file.parent(), root.to_str()) else {
        return;
    };
    if fs::read_to_string(&file).is_ok_and(|s| s == name) {
        return;
    }
    // Failure to remember an installation must not prevent a live connection.
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    if let Ok(temp) = tempfile::NamedTempFile::new_in(parent) {
        use std::io::Write;
        if temp.as_file().write_all(name.as_bytes()).is_ok() {
            let _ = temp.persist(file);
        }
    }
}

fn automatic_offline(config: &Value) -> Option<(PathBuf, &'static str)> {
    if let Some(last) = cache_path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| valid_root(Path::new(&s)))
    {
        return Some((last, "上次运行的游戏目录"));
    }
    if let Some(dir) = saved(config) {
        return Some((dir, "已保存的游戏目录"));
    }
    steam::installed(&steam::clients()).map(|root| (root, "Steam 游戏库"))
}

// Legacy saved directories are offline fallbacks. Explicitly choosing a
// folder pins only the file viewer. Live catalogs always follow the process.
fn resolve(config: &Value, running: Option<&Path>, files: bool) -> Option<(PathBuf, &'static str)> {
    if files && config["game_directory_pinned"] == true {
        if let Some(dir) = saved(config) {
            return Some((dir, "已保存的游戏目录"));
        }
    }
    if let Some(exe) = running {
        return valid_root(exe).map(|path| (path, "当前游戏进程"));
    }
    automatic_offline(config)
}

fn running_exe() -> Option<PathBuf> {
    ctw_memory::LiveProcess::attach(GAME_EXE)
        .ok()?
        .image_path()
        .map(PathBuf::from)
}

pub(super) fn file_root() -> Option<PathBuf> {
    resolve(&read_config(), running_exe().as_deref(), true).map(|v| v.0)
}

pub(super) fn runtime_root() -> Option<PathBuf> {
    resolve(&read_config(), running_exe().as_deref(), false).map(|v| v.0)
}

#[derive(Default)]
struct Counts {
    resources: usize,
    recipes: usize,
    other: usize,
    languages: usize,
}
fn resources_file(name: &str, extension: &str) -> bool {
    let Some(stem) = name.strip_suffix(extension) else {
        return false;
    };
    stem == "craft_resources"
        || stem
            .strip_prefix("craft_resources_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}
impl Counts {
    fn count_data(&mut self, root: &Path) -> Result<(), String> {
        let dir = root.join("data");
        for entry in fs::read_dir(&dir).map_err(|e| format!("无法读取 {} · {e}", dir.display()))?
        {
            let path = entry.map_err(|e| e.to_string())?.path();
            if !path.is_file() {
                continue;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if resources_file(&name, ".xml") {
                self.resources += 1;
            } else if super::is_recipe_file_name(&name) {
                self.recipes += 1;
            } else if name.ends_with(".xml") {
                self.other += 1;
            }
        }
        Ok(())
    }
    fn count_languages(&mut self, root: &Path) -> Result<(), String> {
        let dir = root.join("lang");
        if !dir.try_exists().map_err(|e| e.to_string())? {
            return Ok(());
        }
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let p = entry.map_err(|e| e.to_string())?.path();
            let name = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if p.is_file() && resources_file(&name, ".csv") {
                self.languages += 1;
            }
        }
        Ok(())
    }
}

pub(super) fn summary(root: &Path) -> Result<Value, String> {
    let mut base = Counts::default();
    base.count_data(root)?;
    base.count_languages(root)?;
    let mut mods = Counts::default();
    let (mut dirs, mut files) = (0, 0);
    let folder = root.join("mods");
    if folder.try_exists().map_err(|e| e.to_string())? {
        for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
            let p = entry.map_err(|e| e.to_string())?.path();
            if !p.is_dir() {
                files += 1;
                continue;
            }
            dirs += 1;
            if p.join("data").is_dir() {
                mods.count_data(&p)?;
            }
            mods.count_languages(&p)?;
        }
    }
    let levels = root.join("Levels");
    let templates = if levels.is_dir() {
        fs::read_dir(levels)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
            .iter()
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|v| v.eq_ignore_ascii_case("map"))
                    && e.path().is_file()
            })
            .count()
    } else {
        0
    };
    Ok(json!({
        "resource_files":base.resources, "recipe_files":base.recipes, "other_xml_files":base.other,
        "mod_dirs":dirs,"mod_files":files,"resources":base.resources,"recipes":base.recipes,
        "mods":dirs,"mod_resources":mods.resources,"mod_recipes":mods.recipes,
        "mod_translations":mods.languages,"translations":base.languages,
        "tech_locale":root.join("lang/tech_locale.csv").is_file(),
        "tech_trees":super::tech_tree_files_in(root).len(),"structure_templates":templates
    }))
}

fn invalid() -> Value {
    json!({"ok":false,"needs_path":true,"error":"请选择包含 CraftWorld.exe 和 data 文件夹的游戏目录"})
}

fn differs(root: &Path, running: Option<&Path>) -> Option<bool> {
    running.map(|exe| !valid_root(exe).is_some_and(|dir| same_directory(root, &dir)))
}

pub(super) fn different_installation(root: &Path) -> Option<bool> {
    differs(root, running_exe().as_deref())
}

fn report(root: &Path, source: &str, running: Option<&Path>) -> Value {
    let files = match summary(root) {
        Ok(files) => files,
        Err(error) => return json!({"ok":false,"needs_path":true,"error":error}),
    };
    let different = differs(root, running);
    json!({"ok":true,"game_root":root,"source":source,"files":files,
        "build_id":steam::build(&root.join(GAME_EXE)),
        "different_installation":different,"message":"本地数据已同步"})
}

pub(super) fn same_directory(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(),b.canonicalize()),(Ok(x),Ok(y)) if x==y)
}

fn inspect(config: &Value, running: Option<&Path>) -> Value {
    match resolve(config, running, true) {
        Some((dir, source)) => {
            let mut data = report(&dir, source, running);
            let manual = config["game_directory"]
                .as_str()
                .is_some_and(|v| !v.is_empty());
            data["saved_missing"] = json!(manual && saved(config).is_none());
            data["manual_directory"] = json!(manual);
            data
        }
        None if running.is_some() => json!({"ok":false,"needs_path":true,
            "error":"当前游戏目录缺少 CraftWorld.exe 或 data 文件夹，请检查安装或手动选择文件目录"}),
        None => invalid(),
    }
}

pub(super) fn sync() -> Value {
    // Settings visits must not rewrite user configuration or replace an unplugged drive.
    inspect(&read_config(), running_exe().as_deref())
}

fn save_selected(selected: Option<&Path>, running: Option<&Path>) -> Value {
    let Some(selected) = selected else {
        return json!({"ok":false,"cancelled":true,"message":"已取消目录选择"});
    };
    let Some(root) = valid_root(selected) else {
        return invalid();
    };
    save_preference(report(&root, "手动选择", running), true)
}

pub(super) fn use_automatic() -> Value {
    let data = inspect(&json!({}), running_exe().as_deref());
    save_preference(data, false)
}

fn save_preference(mut data: Value, manual: bool) -> Value {
    if data["ok"] != true {
        return data;
    }
    let mut config = match read_config_for_write() {
        Ok(c) if c.is_object() => c,
        Ok(_) => return json!({"ok":false,"error":"配置格式异常，未更改目录"}),
        Err(error) => return json!({"ok":false,"error":error}),
    };
    let previous = config.clone();
    if manual {
        config["game_directory"] = data["game_root"].clone();
        config["game_directory_pinned"] = json!(true);
    } else if let Some(object) = config.as_object_mut() {
        object.remove("game_directory");
        object.remove("game_directory_pinned");
    }
    if previous != config {
        if let Err(error) = write_config(&config) {
            return json!({"ok":false,"error":format!("保存游戏目录失败 · {error}")});
        }
    }
    data["manual_directory"] = json!(manual);
    data
}

#[cfg(windows)]
pub(super) fn pick(owner: usize, initial: Option<PathBuf>) -> Value {
    let selection = super::folder_picker::choose(owner, initial.as_deref());
    match selection {
        Ok(Some(dir)) => save_selected(Some(&dir), running_exe().as_deref()),
        Ok(None) => save_selected(None, None),
        Err(e) => json!({"ok":false,"error":format!("无法选择游戏目录 · {e}")}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn install(temp: &Path, name: &str) -> PathBuf {
        let path = temp.join(name);
        for child in ["data", "lang", "Levels", "mods/测试/data", "mods/测试/lang"] {
            fs::create_dir_all(path.join(child)).unwrap();
        }
        fs::write(path.join(GAME_EXE), b"").unwrap();
        fs::write(path.join("data/recipes.xml"),
          format!(r#"<recipes><recipe name="{name}" produce="ladder-1" ingredients="wood-1"/></recipes>"#)).unwrap();
        fs::write(path.join("mods/测试/data/recipes_1.xml"), "<recipes/>").unwrap();
        fs::write(
            path.join("data/default_techtree.csv"),
            format!("|{name},ladder"),
        )
        .unwrap();
        fs::write(path.join("data/quests.xml"), "<quests/>").unwrap();
        fs::write(
            path.join("mods/测试/data/craft_resources_1.xml"),
            "<resources/>",
        )
        .unwrap();
        fs::write(
            path.join("mods/测试/lang/craft_resources_1.csv"),
            "key;title",
        )
        .unwrap();
        fs::write(path.join("lang/tech_locale.csv"), "key;russian;english").unwrap();
        fs::write(path.join("lang/craft_resources.csv"), "key;title").unwrap();
        fs::write(path.join("data/craft_resources.xml"), "<resources/>").unwrap();
        fs::write(path.join("data/recipes_backup.xml"), b"").unwrap();
        fs::create_dir_all(path.join("data/recipes_7.xml")).unwrap();
        fs::write(path.join("mods/mods.txt"), b"").unwrap();
        path
    }

    #[test]
    fn source_selection_and_counts() {
        let dir = tempfile::tempdir().unwrap();
        let a = install(dir.path(), "目录 A");
        let b = install(dir.path(), "目录 B");
        fs::write(a.join("Levels/custom.map"), b"").unwrap();
        assert_eq!(valid_root(&a.join(GAME_EXE)), Some(a.clone()));
        assert!(valid_root(&a.join("data")).is_none());
        assert!(valid_root(Path::new(".")).is_none());
        let config = json!({"game_directory":a, "game_directory_pinned":true});
        let data = inspect(&config, Some(&b.join(GAME_EXE)));
        assert_eq!(data["game_root"], json!(a));
        assert_eq!(data["different_installation"], true);
        let files = &data["files"];
        for key in [
            "translations",
            "mod_dirs",
            "mod_files",
            "mod_translations",
            "mod_resources",
            "mod_recipes",
            "resource_files",
            "recipe_files",
            "tech_trees",
            "structure_templates",
        ] {
            assert_eq!(files[key], 1, "{key}");
        }
        assert_eq!(files["other_xml_files"], 2);
        assert_eq!(files["tech_locale"], true);
        let missing = json!({"game_directory":dir.path().join("removed")});
        let result = inspect(&missing, Some(&b.join(GAME_EXE)));
        assert_eq!(result["game_root"], json!(b));
        assert_eq!(result["saved_missing"], true);
        assert_eq!(result["different_installation"], false);
    }

    #[test]
    fn running_overrides_stale_directory_and_survives_offline_restart() {
        isolated(
            "running_overrides_stale_directory_and_survives_offline_restart",
            |tmp| {
                let a = install(tmp, "旧目录");
                let b = install(tmp, "游戏库 B");
                let exe = b.join(GAME_EXE);
                write_config(&json!({"game_directory":a,"preserve":37})).unwrap();
                let path = crate::config_path().unwrap();
                let original = fs::read(&path).unwrap();
                let live = inspect(&read_config(), Some(&exe));
                assert_eq!(live["source"], "当前游戏进程");
                assert_eq!(live["game_root"], json!(b));
                remember_running(&exe);
                assert_eq!(fs::read(&path).unwrap(), original);
                let auto = inspect(&read_config(), None);
                assert_eq!(auto["source"], "上次运行的游戏目录");
                assert_eq!(auto["game_root"], json!(b));
                let manual = save_selected(Some(&a), Some(&exe));
                assert_eq!(manual["manual_directory"], true);
                assert_eq!(manual["different_installation"], true);
                assert_eq!(resolve(&read_config(), Some(&exe), true).unwrap().0, a);
                assert_eq!(resolve(&read_config(), Some(&exe), false).unwrap().0, b);
                let invalid = tmp.join("不存在").join(GAME_EXE);
                let fail = inspect(&json!({}), Some(&invalid));
                assert_eq!(save_preference(fail, false)["ok"], false);
                assert_eq!(saved(&read_config()), Some(a));
                let reset = save_preference(inspect(&json!({}), Some(&exe)), false);
                assert_eq!(reset["manual_directory"], false);
                assert_eq!(read_config(), json!({"preserve":37}));
                assert_eq!(resolve(&read_config(), None, true).unwrap().0, b);
            },
        );
    }

    #[test]
    #[ignore = "本机独立检查，需已安装 Steam 游戏和本地目录"]
    fn installed_catalogs_without_python() {
        let clients = steam::clients();
        let root = steam::installed(&clients).expect("Steam 库未找到游戏");
        let file = root.join(GAME_EXE);
        let build = steam::build(&file).expect("未读取到本库的构建号");
        let classes = crate::equipment_resources::load_classes(&root);
        let data = summary(&root).unwrap();
        assert!(!classes.is_empty());
        for key in [
            "resource_files",
            "recipe_files",
            "tech_trees",
            "structure_templates",
        ] {
            assert!(data[key].as_u64().unwrap() > 0, "{key}");
        }
        if let Some(exe) = running_exe() {
            assert!(same_directory(&root, exe.parent().unwrap()));
            assert_eq!(inspect(&json!({}), Some(&exe))["build_id"], build);
        }
        eprintln!(
            "Steam {build}, {} equipment classes, installed files {data}",
            classes.len()
        );
    }

    fn isolated(test: &str, run: impl FnOnce(&Path)) {
        let test = format!("local_data::tests::{test}");
        if let Some(root) = std::env::var_os("CTW_LOCAL_TEST_ROOT") {
            let root = PathBuf::from(root);
            assert_eq!(
                Some(root.clone().into_os_string()),
                std::env::var_os("LOCALAPPDATA")
            );
            assert_eq!(fs::read_to_string(root.join("guard")).unwrap(), test);
            assert!(crate::config_path().unwrap().starts_with(&root));
            run(&root);
            fs::write(root.join("passed"), b"ok").unwrap();
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("guard"), &test).unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .env("LOCALAPPDATA", temp.path())
            .env("CTW_LOCAL_TEST_ROOT", temp.path())
            .args(["--exact", &test, "--include-ignored", "--nocapture"])
            .status()
            .unwrap();
        assert!(status.success() && temp.path().join("passed").is_file());
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn selected_directory_drives_file_commands() {
        isolated("selected_directory_drives_file_commands", |temp| {
            let a = install(temp, "first");
            let b = install(temp, "second");
            let tpl=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/research/portal-clean-room-20261026/reentry-20261026/portal.map.source.bin");
            fs::copy(tpl, a.join("Levels/portal.map")).unwrap();
            write_config(&json!({"untouched":[1,2]})).unwrap();
            assert_eq!(save_selected(Some(&a.join(GAME_EXE)), Some(&b))["ok"], true);
            let path = crate::config_path().unwrap();
            let before = fs::read(&path).unwrap();
            assert_eq!(crate::sync_local_data()["game_root"], json!(a));
            assert_eq!(
                crate::get_structure_preview("portal.map".into())["ok"],
                true
            );
            assert_eq!(
                crate::get_tech_definitions()["trees"][0]["nodes"][0]["id"],
                "first"
            );
            let row = crate::get_recipe_editor_catalog()["recipes"][0].clone();
            assert_eq!(row["id"], "first", "{row}");
            assert_eq!(save_selected(None, None)["cancelled"], true);
            assert_eq!(save_selected(Some(&temp.join("bad")), None)["ok"], false);
            assert_eq!(fs::read(&path).unwrap(), before);
            assert_eq!(save_selected(Some(&b), None)["ok"], true);
            assert_eq!(read_config()["untouched"], json!([1, 2]));
            assert_eq!(file_root(), Some(b.clone()));
            assert_eq!(
                crate::get_recipe_editor_catalog()["recipes"][0]["id"],
                "second"
            );
            assert_eq!(
                crate::get_tech_definitions()["trees"][0]["nodes"][0]["id"],
                "second"
            );
            assert_eq!(
                crate::get_structure_preview("portal.map".into())["ok"],
                false
            );
            let diagnostics = crate::get_world_diagnostics();
            assert_eq!(diagnostics["tasks"]["game_root"], json!(b));
            assert_eq!(diagnostics["tasks"]["file_count"], 1);
            let old = row["key"].as_str().unwrap().to_owned();
            assert_eq!(
                crate::get_recipe_editor_recipe("first".into(), Some(old))["ok"],
                false
            );
            for broken in ["{", "[]"] {
                fs::write(&path, broken).unwrap();
                assert_eq!(save_selected(Some(&a), None)["ok"], false);
                assert_eq!(fs::read_to_string(&path).unwrap(), broken);
            }
        });
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Windows 原生目录选择，隔离配置，自动选择和取消"]
    fn native_dialog_roundtrip() {
        use crate::folder_picker::test_driver;
        isolated("native_dialog_roundtrip", |temp| {
            let a = install(temp, "中文 目录");
            write_config(&json!({"preserve":37})).unwrap();
            let config = crate::config_path().unwrap();
            let before = fs::read(&config).unwrap();
            test_driver::action(None);
            let cancel = pick(0, Some(a.clone()));
            assert_eq!(cancel["cancelled"], true, "{cancel}");
            test_driver::assert_clicked();
            assert_eq!(fs::read(&config).unwrap(), before);
            test_driver::action(Some(a.clone()));
            let result = pick(0, Some(a.clone()));
            assert_eq!(result["ok"], true, "{result}");
            test_driver::assert_clicked();
            assert_eq!(file_root(), Some(a));
            assert_eq!(read_config()["preserve"], 37);
            let b = temp.join("invalid");
            fs::create_dir(&b).unwrap();
            let before = fs::read(&config).unwrap();
            test_driver::action(Some(b.clone()));
            let bad = pick(0, Some(b));
            test_driver::assert_clicked();
            assert_eq!(bad["needs_path"], true, "{bad}");
            assert_eq!(fs::read(&config).unwrap(), before);
            if let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") {
                let game = PathBuf::from(data).parent().unwrap().to_path_buf();
                test_driver::action(Some(game.clone()));
                let actual = pick(0, Some(game.clone()));
                test_driver::assert_clicked();
                assert_eq!(actual["game_root"], json!(game));
                assert_eq!(actual["ok"], true, "{actual}");
                let check = crate::sync_local_data();
                assert_eq!(check["files"], actual["files"]);
                assert_eq!(check["game_root"], actual["game_root"]);
                let files = &actual["files"];
                let count = |k: &str| files[k].as_u64().unwrap();
                assert_eq!(
                    count("mod_recipes") + count("recipe_files"),
                    crate::recipe_files_in(&game).len() as u64
                );
                assert_eq!(read_config()["preserve"], 37);
                eprintln!("picker: installed {files}");
            }
            eprintln!("picker: cancel, Unicode, invalid, preserved configuration OK");
        });
    }
}
