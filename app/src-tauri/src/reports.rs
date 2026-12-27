//! User-requested reports. The output directory and filename are never
//! supplied by the renderer. Publish only a complete file, without replacing a previous one.
use serde_json::{json, Value};
#[cfg(test)]
use std::collections::BTreeSet;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;

pub(super) fn publish_json(root: &Path, prefix: &str, document: &Value) -> Result<PathBuf> {
    publish(root, prefix, "json", |file| {
        serde_json::to_writer_pretty(file, document).map_err(|e| e.to_string())
    })
}

pub(super) fn publish_compact_json(
    root: &Path,
    prefix: &str,
    document: &impl serde::Serialize,
) -> Result<PathBuf> {
    publish(root, prefix, "json", |file| {
        serde_json::to_writer(file, document).map_err(|e| e.to_string())
    })
}

fn publish(
    root: &Path,
    prefix: &str,
    extension: &str,
    write: impl FnOnce(&mut fs::File) -> Result<()>,
) -> Result<PathBuf> {
    prepare_dir(root)?;
    let temp = prepare_file(root, write)?;
    let path = root.join(format!(
        "{prefix}-{}.{extension}",
        super::save_snapshots::unique_id()
    ));
    temp.persist_noclobber(&path)
        .map_err(|e| format!("导出失败：{e}"))?;
    Ok(path)
}

fn prepare_dir(root: &Path) -> Result<()> {
    fs::create_dir_all(root).map_err(|e| format!("创建导出目录失败：{e}"))?;
    super::save_snapshots::plain(root, true)
}

fn prepare_file(
    root: &Path,
    write: impl FnOnce(&mut fs::File) -> Result<()>,
) -> Result<tempfile::NamedTempFile> {
    let mut temp = tempfile::Builder::new()
        .prefix("ctw-report-")
        .tempfile_in(root)
        .map_err(|e| e.to_string())?;
    write(temp.as_file_mut())?;
    temp.flush().map_err(|e| e.to_string())?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    Ok(temp)
}

// Both files refer to the same sample. Prepare both before exposing either,
// never replace existing reports, and roll back the new JSON when the sibling
// cannot be published. The stem is chosen by Rust, never by the frontend.
fn publish_preflight(root: &Path, stem: &str, report: &Value) -> Result<Value> {
    prepare_dir(root)?;
    let json_path = root.join(format!("{stem}.json"));
    let text_path = root.join(format!("{stem}.txt"));
    let data = prepare_file(root, |file| {
        serde_json::to_writer_pretty(file, report).map_err(|e| e.to_string())
    })?;
    let text = prepare_file(root, |file| {
        file.write_all(super::preflight_report_text(report).as_bytes())
            .map_err(|e| e.to_string())
    })?;
    data.persist_noclobber(&json_path)
        .map_err(|e| format!("无法导出预检 JSON · {e}"))?;
    if let Err(error) = text.persist_noclobber(&text_path) {
        fs::remove_file(&json_path).map_err(|cleanup| {
            format!(
                "预检文本导出失败 · {error}。无法撤回 {} · {cleanup}",
                json_path.display()
            )
        })?;
        return Err(format!("无法导出预检文本 · {error}"));
    }
    Ok(json!({"ok":true,"json_path":json_path,"text_path":text_path,"report":report}))
}

pub(super) fn export_preflight(report: &Value) -> Result<Value> {
    let pid = report["connection"]["pid"]
        .as_u64()
        .filter(|n| *n > 0)
        .map(|n| n.to_string())
        .unwrap_or_else(|| "offline".to_owned());
    let stamp = super::format_utc_iso(super::now_ms())
        .replace(['-', ':'], "")
        .replace('T', "_")
        .replace('Z', "");
    let stem = format!(
        "ctw_preflight_{stamp}_pid{pid}_{}",
        super::save_snapshots::unique_id()
    );
    publish_preflight(&output_dir("diagnostics")?, &stem, report)
}

#[cfg(test)]
pub(super) static TEST_REPORT_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub(super) fn output_dir(name: &str) -> Result<PathBuf> {
    #[cfg(test)]
    {
        TEST_REPORT_DIR
            .get()
            .map(|dir| dir.join(name))
            .ok_or("未配置隔离报告目录".into())
    }
    #[cfg(not(test))]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(exe.parent().ok_or("找不到应用目录")?.join(name))
    }
}

fn histogram(table: &serde_json::Map<String, Value>) -> Result<Value> {
    let mut counts = BTreeMap::<&str, usize>::new();
    for value in table.values() {
        let status = value.as_str().ok_or("状态缺失")?;
        if !matches!(
            status,
            "已接入" | "部分接入" | "待真机验证" | "原实现禁用" | "现场暂停"
        ) {
            return Err("未识别的状态".into());
        }
        *counts.entry(status).or_default() += 1;
    }
    Ok(json!(counts))
}

#[cfg(test)]
fn feature_document(catalog: &Value, status: &Value) -> Result<Value> {
    let features = catalog["features"].as_array().ok_or("功能清单不完整")?;
    let groups = status["features"].as_object().ok_or("缺少功能组状态")?;
    let methods = status["methods"].as_object().ok_or("缺少方法状态")?;
    let current = &status["current"];
    let capabilities = current["items"].as_object().ok_or("缺少本版功能说明")?;
    let mut modes = BTreeMap::<&str, usize>::new();
    let mut issues = BTreeMap::<&str, usize>::new();
    if features.is_empty()
        || features.len() != groups.len()
        || features.len() != capabilities.len()
        || current["build"].as_u64().unwrap_or(0) == 0
        || current["read_only"] != false
        || histogram(groups)? != status["counts"]
        || histogram(methods)? != status["method_counts"]
    {
        return Err("功能清单与验证统计不一致".into());
    }
    let notes = status["notes"].as_object().ok_or("缺少方法验证说明")?;
    if notes.keys().any(|k| !methods.contains_key(k))
        || methods.iter().any(|(k, status)| {
            status != "已接入"
                && !notes
                    .get(k)
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.trim().is_empty())
        })
    {
        return Err("方法与验证说明不匹配".into());
    }
    let mut group_ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut rows = Vec::new();
    for f in features {
        let id = f["id"].as_str().ok_or("功能编号缺失")?;
        if !group_ids.insert(id) || !groups.contains_key(id) {
            return Err("功能编号重复或状态缺失".into());
        }
        let entry = capabilities.get(id).ok_or("本版功能说明缺失")?;
        let mode = entry["mode"].as_str().ok_or("本版可用方式缺失")?;
        let why = entry["why"].as_str().ok_or("本版待验状态缺失")?;
        let has_text = |key: &str| entry[key].as_str().is_some_and(|s| !s.trim().is_empty());
        let valid = match why {
            "可沿用" | "原停用" => why == mode,
            "缺实现" | "缺入口" | "待适配" | "待实测" => {
                matches!(
                    mode,
                    "独立副本" | "本局操作" | "本地方案" | "样例演练" | "只读对照"
                ) && has_text("route")
            }
            _ => false,
        };
        if !valid || !["title", "now", "todo"].into_iter().all(has_text) {
            return Err(format!("{id} 本版功能说明不完整"));
        }
        *modes.entry(mode).or_default() += 1;
        *issues.entry(why).or_default() += 1;
        let mut items = Vec::new();
        for method in f["methods"].as_array().ok_or("方法列表缺失")? {
            let name = method.as_str().ok_or("方法名称缺失")?;
            let verified = methods.get(name).ok_or("方法验证状态缺失")?;
            names.insert(name);
            let mut row = json!({"method":name,"status":verified});
            if let Some(note) = status["notes"][name].as_str() {
                row["note"] = json!(note);
            }
            items.push(row);
        }
        rows.push(
            json!({"id":id,"title":f["title"],"group":f["group"],"status":groups[id],
            "methods":items,"current":entry}),
        );
    }
    if names.len() != methods.len() {
        return Err("验证清单中存在未使用的方法".into());
    }
    if json!(modes) != current["modes"] || json!(issues) != current["issues"] {
        return Err("本版功能统计与明细不一致".into());
    }
    Ok(
        json!({"format_version":1,"app_version":env!("CARGO_PKG_VERSION"),
        "scope":"status 和 methods 为跨版本验证记录。current 为目标版本的可用范围，实际连接另见诊断。",
        "target_build":current["build"],"read_only":current["read_only"],
        "modes":modes,"issues":issues,
        "exported_at_ms":super::now_ms(),"counts":status["counts"],"method_counts":status["method_counts"],
        "count":rows.len(),"method_count":names.len(),"features":rows}),
    )
}

#[cfg(test)]
fn export(root: &Path) -> Result<Value> {
    let catalog: Value = serde_json::from_str(super::FEATURES_JSON).map_err(|e| e.to_string())?;
    let doc = feature_document(&catalog, &super::get_port_status())?;
    let path = publish_json(root, "features", &doc)?;
    Ok(json!({"ok":true,"path":path,"count":doc["count"],"method_count":doc["method_count"]}))
}

#[cfg(test)]
pub(super) fn export_port_summary() -> Value {
    let result = output_dir("reports").and_then(|dir| export(&dir));
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preflight_pair_preserves_existing_reports_and_reports_the_actual_build() {
        let dir = tempfile::tempdir().unwrap();
        let report = json!({"created_at":"now","connection":{"pid":27},
            "fingerprint":{"runtime_read_only":true,"build_id":"27313933"},
            "doctor":{"basics":{"gold":0,"level":14,"xp":0,"mana_current":201,"mana_max":201,"timer_seconds":0}},
            "runtime_capabilities_state":"4 / 4 项可读"});
        let root = dir.path();
        let output = publish_preflight(root, "one", &report).unwrap();
        let stored: Value =
            serde_json::from_slice(&fs::read(output["json_path"].as_str().unwrap()).unwrap())
                .unwrap();
        assert_eq!(stored, report);
        let text = fs::read_to_string(root.join("one.txt")).unwrap();
        for msg in [
            "27313933",
            "4 / 4 项可读",
            "金币 0",
            "法力 201 / 201",
            "波次倒计时 0 秒",
            "本局只读",
            "跨版本",
        ] {
            assert!(text.contains(msg), "{msg}");
        }
        assert!(publish_preflight(root, "one", &json!({})).is_err());
        assert_eq!(fs::read_to_string(root.join("one.txt")).unwrap(), text);
        fs::write(root.join("conflict.txt"), "preserve").unwrap();
        assert!(publish_preflight(root, "conflict", &report).is_err());
        assert!(!root.join("conflict.json").exists());
        assert_eq!(
            fs::read_to_string(root.join("conflict.txt")).unwrap(),
            "preserve"
        );
        assert_eq!(fs::read_dir(root).unwrap().count(), 3);
        let missing = super::super::preflight_report_text(&json!({"doctor":{"basics":{"gold":0}}}));
        assert!(
            missing.contains("金币 0")
                && missing.contains("法力 未读取")
                && !missing.contains("倒计时 0 秒")
        );
    }

    #[test]
    fn exported_features_and_methods_are_complete_and_share_the_page_status() {
        let dir = tempfile::tempdir().unwrap();
        let old = export(dir.path()).unwrap();
        let new = export(dir.path()).unwrap();
        assert_ne!(old["path"], new["path"]);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
        let bytes = fs::read(old["path"].as_str().unwrap()).unwrap();
        let data: Value = serde_json::from_slice(&bytes).unwrap();
        let status = super::super::get_port_status();
        assert_eq!(data["count"], 71);
        assert_eq!(data["method_count"], 206);
        assert_eq!(data["method_counts"], status["method_counts"]);
        assert_eq!(data["target_build"], 27501645);
        assert_eq!(data["read_only"], false);
        assert_eq!(data["modes"]["独立副本"], 37);
        assert_eq!(data["modes"]["本局操作"], 9);
        assert_eq!(data["issues"], status["current"]["issues"]);
        assert!(data["issues"].get("缺入口").is_none());
        assert_eq!(data["issues"]["待适配"], 25);
        assert_eq!(data["issues"]["缺实现"], 1);
        assert_eq!(data["issues"]["待实测"], 27);
        for id in ["F057", "F058", "F059"] {
            let structure = &status["current"]["items"][id];
            assert_eq!(structure["why"], "待实测");
            assert_eq!(structure["mode"], "本局操作");
        }
        assert!(!data.to_string().contains("source_sha256"));
        assert!(!data.to_string().contains("evidence"));
        for group in data["features"].as_array().unwrap() {
            assert_eq!(
                group["current"],
                status["current"]["items"][group["id"].as_str().unwrap()]
            );
            assert_eq!(
                group["status"],
                status["features"][group["id"].as_str().unwrap()]
            );
            for row in group["methods"].as_array().unwrap() {
                let key = row["method"].as_str().unwrap();
                assert_eq!(row["status"], status["methods"][key]);
                if row["status"] != "已接入" {
                    assert_eq!(row["note"], status["notes"][key]);
                    assert!(row["note"].as_str().is_some_and(|s| !s.trim().is_empty()));
                } else if let Some(note) = row.get("note") {
                    assert_eq!(note, &status["notes"][key]);
                    assert!(note.as_str().is_some_and(|s| !s.trim().is_empty()));
                }
            }
        }
        let parent = dir.path().join("file");
        fs::write(&parent, b"original").unwrap();
        assert!(export(&parent).is_err());
        assert_eq!(fs::read(parent).unwrap(), b"original");
    }

    #[test]
    fn divergent_catalog_is_not_exported() {
        let status = super::super::get_port_status();
        let mut catalog: Value = serde_json::from_str(super::super::FEATURES_JSON).unwrap();
        for path in [
            "/current/read_only",
            "/current/build",
            "/current/modes/独立副本",
            "/current/items/F067/route",
            "/current/items/F015/todo",
            "/current/items/F061/why",
        ] {
            let mut invalid = status.clone();
            *invalid.pointer_mut(path).unwrap() = Value::Null;
            assert!(feature_document(&catalog, &invalid).is_err(), "{path}");
        }
        let mut incomplete = status.clone();
        incomplete["notes"]["stage_update"] = Value::Null;
        assert!(feature_document(&catalog, &incomplete).is_err());
        incomplete = status.clone();
        incomplete["notes"]["unknown"] = json!("unverified");
        assert!(feature_document(&catalog, &incomplete).is_err());
        incomplete = status.clone();
        incomplete["method_counts"]["已接入"] = json!(0);
        assert!(feature_document(&catalog, &incomplete).is_err());
        catalog["features"][0]["methods"][0] = json!("missing");
        assert!(feature_document(&catalog, &status).is_err());
        catalog["features"][0]["id"] = catalog["features"][1]["id"].clone();
        assert!(feature_document(&catalog, &status).is_err());
    }
}
