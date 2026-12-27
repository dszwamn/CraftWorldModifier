//! Local UTF-8 translation exchange. Preview and apply must see the same two inputs.
use super::{read_config_for_write, save_snapshots::digest, translation_file, write_config};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, io::Write, sync::Mutex};

type Names = BTreeMap<String, String>;
type Result<T> = std::result::Result<T, String>;
static LOCK: Mutex<()> = Mutex::new(());

fn pair(id: &str, title: &str) -> Result<(String, String)> {
    let key = id.trim().to_lowercase();
    let value = title.trim();
    if key.is_empty()
        || key.starts_with('#')
        || key.contains('=')
        || key.chars().any(char::is_control)
        || value.is_empty()
        || value.chars().any(char::is_control)
    {
        return Err("物品 ID 或名称为空，或含有不支持的字符".into());
    }
    Ok((key, value.to_owned()))
}
fn names(config: &Value) -> Result<Names> {
    if !config.is_object() {
        return Err("配置格式异常".into());
    }
    let mut out = Names::new();
    if let Some(raw) = config.get("custom_translations") {
        for (key, value) in raw.as_object().ok_or("译名配置格式异常")? {
            let (id, title) = pair(key, value.as_str().ok_or("配置中有无效译名")?)?;
            if out.insert(id, title).is_some() {
                return Err("配置中有重复的物品 ID，请先核对".into());
            }
        }
    }
    Ok(out)
}

pub(super) fn custom(config: &Value) -> Names {
    names(config).unwrap_or_default()
}

pub(super) fn save(id: &str, title: &str) -> Result<Value> {
    let _guard = LOCK.lock().map_err(|_| "译名配置锁异常")?;
    let mut config = read_config_for_write()?;
    let mut rows = names(&config)?;
    let (key, value) = pair(id, title)?;
    rows.insert(key.clone(), value.clone());
    config["custom_translations"] = json!(rows);
    write_config(&config)?;
    Ok(json!({"ok":true,"id":key,"name":value}))
}

fn parse(raw: &[u8]) -> Result<Names> {
    let text = std::str::from_utf8(raw).map_err(|_| "请使用 UTF-8 编码的译本")?;
    let mut out = Names::new();
    for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let n = i + 1;
        let (key, title) = line
            .split_once('=')
            .ok_or_else(|| format!("第 {n} 行缺少等号"))?;
        let (id, name) = pair(key, title).map_err(|e| format!("第 {n} 行：{e}"))?;
        if out.insert(id.clone(), name).is_some() {
            return Err(format!("第 {n} 行物品 ID 重复：{id}"));
        }
    }
    if out.is_empty() {
        return Err("文件里没有可用的 id=中文名 行".into());
    }
    Ok(out)
}

pub(super) fn exchange(import: bool, expected: Option<String>) -> Result<Value> {
    let _guard = LOCK.lock().map_err(|_| "译名配置锁异常")?;
    let path = translation_file().ok_or("未找到本地配置目录")?;
    let mut config = read_config_for_write()?;
    let mut rows = names(&config)?;
    let prior = match fs::read(&path) {
        Ok(data) => Some(data),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("读取译本失败：{e}")),
    };
    let previous = prior.as_deref().map(digest);
    let revision =
        digest(&serde_json::to_vec(&(import, &path, &rows, &previous)).map_err(|e| e.to_string())?);
    if expected.as_ref().is_some_and(|v| *v != revision) {
        return Err("译本或个人设置已变化，请重新预览".into());
    }
    let mut report = json!({"ok":true,"preview":expected.is_none(),"path":path,"revision":revision,"count":rows.len(),"exists":prior.is_some()});
    if import {
        let Some(data) = prior else {
            return Err(format!("请将 UTF-8 译本放到 {}", path.display()));
        };
        let incoming = parse(&data)?;
        let mut changes = vec![];
        let mut added = 0;
        for (id, title) in &incoming {
            if rows.get(id) == Some(title) {
                continue;
            }
            if !rows.contains_key(id) {
                added += 1;
            }
            changes.push(json!({"id":id,"before":rows.get(id),"after":title}));
        }
        report["added"] = json!(added);
        report["replaced"] = json!(changes.len() - added);
        report["unchanged"] = json!(incoming.len() - changes.len());
        report["merged"] = json!(changes.len());
        report["changes"] = Value::Array(changes);
        rows.extend(incoming);
        report["total"] = json!(rows.len());
        if expected.is_some() && report["merged"] != 0 {
            config["custom_translations"] = json!(rows);
            write_config(&config)?;
            if names(&read_config_for_write()?)? != rows {
                return Err("导入后核对失败，请重新读取设置".into());
            }
        }
    } else {
        let body = rows
            .iter()
            .map(|(id, name)| format!("{id}={name}\n"))
            .collect::<String>();
        report["unchanged"] = json!(prior.as_deref() == Some(body.as_bytes()));
        if expected.is_some() {
            if rows.is_empty() {
                return Err("还没有自定义译名，未覆盖现有文件".into());
            }
            let dir = path.parent().ok_or("译本目录异常")?;
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
            tmp.write_all(body.as_bytes())
                .and_then(|_| tmp.as_file().sync_all())
                .map_err(|e| e.to_string())?;
            if let Some(original) = prior {
                if original == body.as_bytes() {
                    return Ok(report);
                }
                let backup =
                    path.with_extension(format!("{}.bak", super::save_snapshots::unique_id()));
                let mut f = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&backup)
                    .map_err(|e| e.to_string())?;
                f.write_all(&original)
                    .and_then(|_| f.sync_all())
                    .map_err(|e| e.to_string())?;
                drop(f);
                if fs::read(&backup).ok() != Some(original.clone())
                    || fs::read(&path).ok() != Some(original)
                {
                    return Err("备份或译本核对失败，未替换".into());
                }
                report["backup"] = json!(backup);
                tmp.persist(&path).map_err(|e| e.to_string())?;
            } else {
                tmp.persist_noclobber(&path).map_err(|e| e.to_string())?;
            }
            if fs::read(&path).map_err(|e| e.to_string())? != body.as_bytes() {
                return Err("导出后核对失败".into());
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_imports_are_not_silently_merged() {
        for data in [
            "# only\n",
            "bad",
            "A=one\na=two",
            "=empty",
            "x=",
            "foo=ok\nwrong",
        ] {
            assert!(parse(data.as_bytes()).is_err());
        }
        assert!(parse(&[255, 0]).is_err());
        assert!(names(&json!({"custom_translations":{"a":2}})).is_err());
        assert!(names(&json!({"custom_translations":{"a":"甲","A":"乙"}})).is_err());
        assert!(pair("a=b", "x").is_err());
        assert!(pair("a", "a\nb").is_err());
        assert_eq!(
            parse("\u{feff}# note\r\nWood = 木=材\r\n".as_bytes()).unwrap()["wood"],
            "木=材"
        );
    }

    #[test]
    fn isolated_exchange_round_trip() {
        if let Some(base) = std::env::var_os("CTW_TRANSLATION_TEMP") {
            let root = std::path::PathBuf::from(base);
            let path = translation_file().unwrap();
            assert!(
                path.starts_with(&root) && super::super::config_path().unwrap().starts_with(&root)
            );
            assert_eq!(fs::read(root.join("test")).unwrap(), b"translation");
            write_config(&json!({"other":42})).unwrap();
            let long = "长名称".repeat(20);
            save("wood", "木材").unwrap();
            save("BAR", &long).unwrap();
            let preview = exchange(false, None).unwrap();
            assert_eq!(preview["count"], 2);
            assert!(!path.exists());
            let rev = |v: &Value| Some(v["revision"].as_str().unwrap().to_owned());
            let exported = exchange(false, rev(&preview)).unwrap();
            assert_eq!(exported["preview"], false);
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                format!("bar={long}\nwood=木材\n")
            );
            let stale = exchange(true, None).unwrap();
            fs::write(&path, "Wood=木头\nstone=石头\n").unwrap();
            assert!(exchange(true, rev(&stale)).is_err());
            let preview = exchange(true, None).unwrap();
            assert_eq!(preview["added"], 1);
            assert_eq!(preview["replaced"], 1);
            assert_eq!(
                names(&read_config_for_write().unwrap()).unwrap()["wood"],
                "木材"
            );
            save("extra", "其它").unwrap();
            assert!(exchange(true, rev(&preview)).is_err());
            let applied = exchange(true, rev(&exchange(true, None).unwrap())).unwrap();
            assert_eq!(applied["total"], 4);
            let cfg = read_config_for_write().unwrap();
            assert_eq!(cfg["other"], 42);
            assert_eq!(cfg["custom_translations"]["wood"], "木头");
            assert_eq!(cfg["custom_translations"]["bar"], long);
            let backup = exchange(false, rev(&exchange(false, None).unwrap())).unwrap();
            assert_eq!(
                fs::read_to_string(backup["backup"].as_str().unwrap()).unwrap(),
                "Wood=木头\nstone=石头\n"
            );
            assert_eq!(exchange(true, None).unwrap()["unchanged"], 4);
            let prior = fs::read(&path).unwrap();
            write_config(&json!({})).unwrap();
            assert!(exchange(false, rev(&exchange(false, None).unwrap())).is_err());
            assert_eq!(fs::read(&path).unwrap(), prior);
            fs::write(root.join("passed"), b"ok").unwrap();
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("test"), b"translation").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env("LOCALAPPDATA", dir.path())
            .env("CTW_TRANSLATION_TEMP", dir.path())
            .args([
                "--exact",
                "translations::tests::isolated_exchange_round_trip",
            ])
            .status()
            .unwrap();
        assert!(status.success() && dir.path().join("passed").is_file());
    }
}
