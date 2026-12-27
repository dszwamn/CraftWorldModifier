//! Round-trip a plan on a fresh copy. The caller supplies event IDs only.
//! The installed XML and the queue are inputs, never destinations.
use super::{copy, validate, Queue};
use crate::{pandora_file, save_snapshots::digest};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::Path};
type Result<T> = std::result::Result<T, String>;

pub(super) fn inspect_step(before: &str, after: &str, key: &str, changed: usize) -> Result<Value> {
    let input = roxmltree::Document::parse(before).map_err(|e| e.to_string())?;
    let output = roxmltree::Document::parse(after).map_err(|e| e.to_string())?;
    let rows = input
        .root_element()
        .children()
        .filter(|n| n.is_element())
        .collect::<Vec<_>>();
    let copy = output
        .root_element()
        .children()
        .filter(|n| n.is_element())
        .collect::<Vec<_>>();
    if rows.len() != copy.len() || changed == 0 || rows.len() < 2 {
        return Err("事件数量不一致或副本没有变化".into());
    }
    let mut counts = HashMap::<&str, usize>::new();
    let mut selected = None;
    let mut suppressed = 0;
    for (index, (source, target)) in rows.iter().zip(&copy).enumerate() {
        let id = source.tag_name().name();
        let n = counts.entry(id).or_default();
        *n += 1;
        let current = if *n == 1 {
            id.to_owned()
        } else {
            format!("{id}#{n}")
        };
        let chosen = current == key;
        let kept = |name: &str| {
            name != "weight" && !(chosen && matches!(name, "place" | "include" | "exclude"))
        };
        let expected = source
            .attributes()
            .filter(|a| kept(a.name()))
            .map(|a| (a.name(), a.value()));
        let actual = target
            .attributes()
            .filter(|a| kept(a.name()))
            .map(|a| (a.name(), a.value()));
        if source.tag_name() != target.tag_name()
            || target.attribute("weight") != Some(if chosen { "1" } else { "0" })
            || !expected.eq(actual)
            || !source
                .children()
                .map(|n| &before[n.range()])
                .eq(target.children().map(|n| &after[n.range()]))
        {
            return Err(format!("事件 {current} 的内容或权重与演练目标不符"));
        }
        let weight = source
            .attribute("weight")
            .ok_or("原始权重缺失")?
            .parse::<f64>()
            .map_err(|e| e.to_string())?;
        if chosen {
            if target.attribute("place") != Some("all")
                || target.has_attribute("include")
                || target.has_attribute("exclude")
            {
                return Err("选中事件的生成条件与预览不符".into());
            }
            selected = Some(
                json!({"key":key,"index":index,"weight":weight,"place":source.attribute("place"),
                "include":source.attribute("include"),"exclude":source.attribute("exclude"),
                "changed":changed,"copy_sha256":digest(after.as_bytes())}),
            );
        } else if weight > 0.0 {
            suppressed += 1;
        }
    }
    let mut result = selected.ok_or("事件标识不存在")?;
    result["suppressed"] = json!(suppressed);
    result["total"] = json!(rows.len());
    Ok(result)
}

fn check_recovery(file: &Path, journal: &Path, original: &[u8]) -> Result<()> {
    if !pandora_file::restore(journal)?
        || pandora_file::inspect(journal)? != ("ready", None)
        || fs::read(file).map_err(|e| e.to_string())? != original
    {
        return Err("演练副本未能完整恢复".into());
    }
    Ok(())
}

fn interruptions(file: &Path, journal: &Path, original: &[u8], key: &str) -> Result<()> {
    // Simulate the durable state after saving the journal but before replacement.
    pandora_file::apply(file, journal, key)?;
    fs::write(file, original).map_err(|e| e.to_string())?;
    if pandora_file::inspect(journal)? != ("prepared", None) {
        return Err("未识别写入前的中断状态".into());
    }
    check_recovery(file, journal, original)?;
    // A separate editor changes the temporary file. Restore must preserve both
    // that edit and the journal. Then return the known copy and finish recovery.
    pandora_file::apply(file, journal, key)?;
    let applied = fs::read(file).map_err(|e| e.to_string())?;
    let record = fs::read(journal).map_err(|e| e.to_string())?;
    let mut external = applied.clone();
    external.extend_from_slice(b"\n<!-- temporary external change -->");
    fs::write(file, &external).map_err(|e| e.to_string())?;
    if pandora_file::inspect(journal)? != ("conflict", None)
        || pandora_file::restore(journal).is_ok()
        || fs::read(file).map_err(|e| e.to_string())? != external
        || fs::read(journal).map_err(|e| e.to_string())? != record
    {
        return Err("未能保留冲突副本和恢复记录".into());
    }
    fs::write(file, applied).map_err(|e| e.to_string())?;
    check_recovery(file, journal, original)
}

pub(crate) fn review(root: Option<&Path>, queue: Option<&Path>, keys: &[String]) -> Result<Value> {
    validate(keys)?;
    let first = keys.first().ok_or("请先选择事件或加入队列")?;
    let check_queue = || -> Result<()> {
        if let Some(path) = queue {
            if Queue::read(path)? != keys {
                return Err("队列已有变化，请刷新后重试".into());
            }
        }
        Ok(())
    };
    check_queue()?;
    let original = copy::source(root)?;
    let xml = original.as_str();
    let source_sha256 = digest(xml.as_bytes());
    let dir = tempfile::Builder::new()
        .prefix("ctw-events-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let file = dir.path().join("pandora_events.xml");
    let journal = dir.path().join("journal.json");
    fs::write(&file, xml).map_err(|e| e.to_string())?;
    interruptions(&file, &journal, xml.as_bytes(), first)?;
    let mut steps = Vec::new();
    for key in keys {
        let changed = pandora_file::apply(&file, &journal, key)?;
        if pandora_file::inspect(&journal)? != ("active", Some(key.clone())) {
            return Err(format!("副本未能唯一识别事件 {key}"));
        }
        let current = fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let mut step = inspect_step(xml, &current, key, changed)?;
        check_recovery(&file, &journal, xml.as_bytes())?;
        if root.is_some() {
            step["document"] = copy::document(&source_sha256, &step, current.len())?;
        }
        steps.push(step);
    }
    dir.close().map_err(|e| format!("未能清理演练副本：{e}"))?;
    check_queue()?;
    if root.is_some() && copy::source(root)? != original {
        return Err("演练期间事件文件已更新，请重新核对".into());
    }
    Ok(
        json!({"ok":true,"read_only":true,"source":if root.is_some(){"installed"}else{"embedded"},
        "source_sha256":source_sha256,"bytes":original.len(),"steps":steps,"queued":queue.is_some(),
        "verified_rollback":true,"interruption_checked":true,"conflict_preserved":true}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn events() -> Vec<String> {
        crate::get_pandora_events()["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["key"].as_str().unwrap().to_owned())
            .collect()
    }
    #[test]
    fn full_catalog_and_repeated_queue_preserve_original_bytes_and_plan() {
        let temp = tempfile::tempdir().unwrap();
        let mut keys = events();
        let duplicate = keys.iter().find(|key| key.contains('#')).unwrap().clone();
        let first = duplicate.split('#').next().unwrap().to_owned();
        let seen = keys.len();
        keys.extend([first, duplicate.clone(), duplicate]);
        let queue = temp.path().join("queue.json");
        let plan = serde_json::to_vec(&json!({"version":1,"keys":keys})).unwrap();
        fs::write(&queue, &plan).unwrap();
        let root = std::env::var_os("CTW_STEAM_READ_BASELINE").map(std::path::PathBuf::from);
        let path = root.as_ref().map(|dir| dir.join("data/pandora_events.xml"));
        let original = path.as_deref().map(|p| fs::read(p).unwrap());
        let report = review(root.as_deref(), Some(&queue), &keys).unwrap();
        assert_eq!(report["queued"], true);
        assert_eq!(
            report["source"],
            if root.is_some() {
                "installed"
            } else {
                "embedded"
            }
        );
        assert_eq!(report["verified_rollback"], true);
        assert_eq!(report["interruption_checked"], true);
        assert_eq!(report["conflict_preserved"], true);
        let steps = report["steps"].as_array().unwrap();
        assert_eq!(steps.len(), keys.len());
        for (row, key) in steps.iter().zip(&keys) {
            assert_eq!(&row["key"], key);
            assert_eq!(row["total"], seen);
            assert!(row["changed"].as_u64().unwrap() > 0);
        }
        assert_ne!(steps[seen]["copy_sha256"], steps[seen + 1]["copy_sha256"]);
        assert_eq!(steps[seen + 1], steps[seen + 2]);
        assert_eq!(fs::read(queue).unwrap(), plan);
        assert_eq!(path.as_deref().map(|p| fs::read(p).unwrap()), original);
        eprintln!("event rehearsal: {seen} events, {} steps, {} bytes, {} filtered, rollback and interrupts verified",steps.len(),report["bytes"],steps[..seen].iter().filter(|r|!r["include"].is_null()||!r["exclude"].is_null()).count());
    }

    #[test]
    fn no_fallback_on_stale_catalog_or_queue_and_no_persistent_files() {
        let temp = tempfile::tempdir().unwrap();
        let queue = temp.path().join("missing.json");
        let sample = &events()[..1];
        assert!(review(None, Some(&queue), sample).is_err());
        assert!(review(None, None, &[]).is_err());
        assert!(review(None, None, &["unknown-event".into()]).is_err());
        assert!(review(None, None, &vec![sample[0].clone(); 101]).is_err());
        assert!(!queue.exists());
        assert!(review(Some(temp.path()), None, sample).is_err());
        let source = temp.path().join("data/pandora_events.xml");
        fs::create_dir(source.parent().unwrap()).unwrap();
        fs::write(&source, b"<root/>").unwrap();
        assert!(review(Some(temp.path()), None, sample).is_err());
        assert_eq!(fs::read(&source).unwrap(), b"<root/>");
        assert_eq!(fs::read_dir(source.parent().unwrap()).unwrap().count(), 1);
        let check = review(None, None, sample).unwrap();
        assert_eq!(check["source"], "embedded");
        assert_eq!(check["queued"], false);
        assert_eq!(check["steps"][0]["key"], sample[0]);
        assert!(check["steps"][0].get("document").is_none());
        assert!(
            crate::pandora_queue::rehearse_pandora_events(Some(sample[0].clone()), Some(vec![]))
                ["ok"]
                == false
        );
    }

    #[test]
    fn rejects_wrong_duplicate_changed_payload_or_extra_positive_weight() {
        let xml = r#"<root><a weight="2"><one/></a><a weight="2" place="air" include="winter"><two/></a></root>"#;
        let (after, n) = pandora_file::rewrite(xml, "a#2").unwrap();
        let step = inspect_step(xml, &after, "a#2", n).unwrap();
        assert_eq!(step["place"], "air");
        assert_eq!(step["include"], "winter");
        assert!(inspect_step(xml, &after, "a", n).is_err());
        assert!(inspect_step(xml, &after.replace("one", "three"), "a#2", n).is_err());
        assert!(inspect_step(xml, &after.replace("\"0\"", "\"1\""), "a#2", n).is_err());
    }
}
