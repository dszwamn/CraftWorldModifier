//! User-selected local pin collections. A slot identifies a storage group,
//! not the world currently loaded by the game.
use serde_json::{json, Value};
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());

pub(super) fn slot_key(folder: &std::path::Path) -> String {
    let path = folder.to_string_lossy().replace('/', "\\").to_lowercase();
    format!(
        "world-slot-{}",
        super::save_snapshots::digest(path.as_bytes())
    )
}

fn validate(pins: &[Value]) -> Result<(), String> {
    for pin in pins {
        let valid_name = pin["name"].as_str().is_some_and(|s| {
            !s.trim().is_empty() && s.chars().count() <= 36 && !s.chars().any(char::is_control)
        });
        if !valid_name
            || !["row", "col"]
                .iter()
                .all(|k| pin[*k].as_u64().is_some_and(|n| n <= 999999))
        {
            return Err("标记格式异常，已保留原数据".into());
        }
    }
    Ok(())
}

fn load(config: &Value, key: &str) -> Result<Vec<Value>, String> {
    if !key.starts_with("world-") || key.len() <= 6 || key.len() > 128 || !config.is_object() {
        return Err("标记分组或配置格式异常".into());
    }
    let Some(groups) = config.get("map_pins") else {
        return Ok(vec![]);
    };
    let Some(group) = groups.as_object().ok_or("标记配置格式异常")?.get(key) else {
        return Ok(vec![]);
    };
    let rows = group.as_array().ok_or("标记列表格式异常")?;
    validate(rows)?;
    Ok(rows.clone())
}

fn replace(
    config: &mut Value,
    key: &str,
    expected: &[Value],
    pins: &[Value],
) -> Result<(), String> {
    if load(config, key)? != expected {
        return Err("标记已变化，请重新读取后再保存".into());
    }
    validate(pins)?;
    if config.get("map_pins").is_none() {
        config["map_pins"] = json!({})
    }
    config["map_pins"][key] = json!(pins);
    Ok(())
}

pub(super) fn read(key: &str) -> Result<Vec<Value>, String> {
    load(&super::read_config_for_write()?, key)
}

pub(super) fn save(key: &str, expected: &[Value], pins: &[Value]) -> Result<Vec<Value>, String> {
    let _guard = LOCK.lock().map_err(|_| "标记配置锁异常")?;
    let mut config = super::read_config_for_write()?;
    replace(&mut config, key, expected, pins)?;
    super::write_config(&config)?;
    let saved = read(key)?;
    if saved != pins {
        return Err("标记保存后核对失败，请重新读取".into());
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_slot_number_in_two_profiles_never_shares_pins() {
        let a = slot_key(std::path::Path::new("D:/One/saves/slot2"));
        let b = slot_key(std::path::Path::new("D:/Two/saves/slot2"));
        assert_eq!(a, slot_key(std::path::Path::new(r"d:\one\SAVES\slot2")));
        assert_ne!(a, b);
        let mut cfg = json!({"other":7});
        let pins = vec![json!({"name":"矿点","row":0,"col":0})];
        replace(&mut cfg, &a, &[], &pins).unwrap();
        assert_eq!(load(&cfg, &a).unwrap(), pins);
        assert!(load(&cfg, &b).unwrap().is_empty());
        assert!(replace(&mut cfg, &a, &[], &[]).is_err());
        replace(&mut cfg, &b, &[], &pins).unwrap();
        replace(&mut cfg, &a, &pins, &[]).unwrap();
        assert_eq!(load(&cfg, &b).unwrap(), pins);
        assert_eq!(cfg["other"], 7);
    }
    #[test]
    fn pin_commands_round_trip_only_in_sandbox() {
        // Child process isolates LOCALAPPDATA without mutating the parent test environment.
        if let Some(root) = std::env::var_os("CTW_PIN_TEST_TEMP") {
            let base = std::path::PathBuf::from(root);
            assert_eq!(std::fs::read(base.join("fixture")).unwrap(), b"pins-only");
            let path = crate::config_path().unwrap();
            assert!(path.starts_with(&base));
            assert!(!path.exists());
            crate::write_config(&json!({"other":42,"map_pins":{"world-b":[]}})).unwrap();
            let key = "world-a".to_string();
            let pins = vec![json!({"name":"矿点","col":5,"row":0})];
            let result = crate::save_map_pins(key.clone(), pins.clone(), vec![]);
            assert_eq!(result["ok"], true);
            assert_eq!(crate::get_map_pins(key.clone())["pins"], json!(pins));
            assert_eq!(
                crate::save_map_pins(key.clone(), vec![], vec![])["ok"],
                false
            );
            assert_eq!(crate::save_map_pins(key.clone(), vec![], pins)["ok"], true);
            assert_eq!(
                crate::read_config(),
                json!({"other":42,"map_pins":{"world-b":[],"world-a":[]}})
            );
            std::fs::write(&path, b"broken").unwrap();
            assert_eq!(crate::get_map_pins(key.clone())["ok"], false);
            assert_eq!(crate::save_map_pins(key, vec![], vec![])["ok"], false);
            assert_eq!(std::fs::read(&path).unwrap(), b"broken");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("fixture"), b"pins-only").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env("LOCALAPPDATA", dir.path())
            .env("CTW_PIN_TEST_TEMP", dir.path())
            .args([
                "--exact",
                "map_pins::tests::pin_commands_round_trip_only_in_sandbox",
            ])
            .status()
            .unwrap();
        assert!(status.success());
        assert!(std::fs::read_dir(dir.path()).unwrap().count() > 1);
    }

    #[test]
    fn malformed_or_partial_pin_lists_are_never_silently_rewritten() {
        let mut cfg = json!({"map_pins":{"world-a":[null]}});
        assert!(replace(&mut cfg, "world-a", &[], &[]).is_err());
        let pins = vec![
            json!({"name":"零","row":0,"col":0}),
            json!({"name":"x","row":-1,"col":1}),
        ];
        assert!(replace(&mut cfg, "world-b", &[], &pins).is_err());
        assert!(replace(&mut cfg, "", &[], &[]).is_err());
        assert_eq!(cfg, json!({"map_pins":{"world-a":[null]}}));
    }
}
