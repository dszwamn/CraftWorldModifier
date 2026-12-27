use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) fn rewrite(xml: &str, target: &str) -> Result<(String, usize), String> {
    rewrite_inner(xml, target, true, false)
}

fn rewrite_inner(
    xml: &str,
    target: &str,
    relax: bool,
    legacy_all: bool,
) -> Result<(String, usize), String> {
    let document = roxmltree::Document::parse(xml).map_err(|e| format!("潘多拉 XML 无效：{e}"))?;
    let mut counts = HashMap::<String, usize>::new();
    let mut changes = Vec::new();
    let mut found = false;
    for node in document
        .root_element()
        .children()
        .filter(|node| node.is_element())
    {
        if node.tag_name().namespace().is_some() {
            return Err("潘多拉事件包含不支持的命名空间".into());
        }
        let id = node.tag_name().name();
        let count = counts.entry(id.to_string()).or_default();
        *count += 1;
        let key = if *count == 1 {
            id.to_string()
        } else {
            format!("{id}#{count}")
        };
        let weight = node
            .attribute_node("weight")
            .ok_or_else(|| format!("事件 {key} 缺少权重"))?;
        let parsed: f64 = weight
            .value()
            .parse()
            .map_err(|_| format!("事件 {key} 权重无效"))?;
        if !parsed.is_finite() || parsed < 0.0 {
            return Err(format!("事件 {key} 权重无效"));
        }
        let selected = key == target || (legacy_all && target == id);
        found |= selected;
        changes.push((
            weight.range_value(),
            if selected { "1" } else { "0" }.to_string(),
        ));
        if selected && relax {
            for name in ["include", "exclude"] {
                if let Some(attr) = node.attribute_node(name) {
                    changes.push((attr.range(), String::new()));
                }
            }
            if let Some(place) = node.attribute_node("place") {
                changes.push((place.range_value(), "all".into()));
            } else {
                let pos = node.range().start + 1 + id.len();
                changes.push((pos..pos, " place=\"all\"".into()));
            }
        }
    }
    if !found {
        return Err(format!("没有找到潘多拉事件：{target}"));
    }
    changes.sort_by(|a, b| b.0.start.cmp(&a.0.start));
    let changed = changes
        .iter()
        .filter(|(range, value)| &xml[range.clone()] != value)
        .count();
    let mut output = xml.to_string();
    for (range, value) in changes {
        output.replace_range(range, &value);
    }
    roxmltree::Document::parse(&output).map_err(|e| format!("修改后的潘多拉 XML 无效：{e}"))?;
    Ok((output, changed))
}

fn write_replacement(
    path: &Path,
    expected: &[u8],
    replacement: &[u8],
    before_commit: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().ok_or("文件路径无父目录")?;
    let name = path.file_name().ok_or("文件名无效")?.to_string_lossy();
    let temporary = parent.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| format!("创建临时文件失败：{e}"))?;
    let result = (|| {
        file.write_all(replacement)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        // Snapshot validation belongs after the durable staging work. The game
        // may have generated a chest while we were waiting on the disk.
        before_commit()?;
        if fs::read(path).map_err(|e| e.to_string())? != expected {
            return Err("游戏文件已被其他程序修改，未覆盖".into());
        }
        fs::rename(&temporary, path).map_err(|e| e.to_string())?;
        if fs::read(path).map_err(|e| e.to_string())? != replacement {
            return Err("文件替换后回读不一致，请保留恢复记录".into());
        }
        Ok(())
    })();
    if temporary.exists() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub(crate) fn apply(path: &Path, journal: &Path, target: &str) -> Result<usize, String> {
    apply_checked(path, journal, target, || Ok(()))
}

pub(crate) fn apply_checked(
    path: &Path,
    journal: &Path,
    target: &str,
    verify: impl FnOnce() -> Result<(), String>,
) -> Result<usize, String> {
    let original = fs::read(path).map_err(|e| format!("读取潘多拉文件失败：{e}"))?;
    let text = std::str::from_utf8(&original).map_err(|_| "潘多拉文件不是有效 UTF-8，未修改")?;
    let (forced, changed) = rewrite(text, target)?;
    let state = serde_json::json!({
        "version": 1, "path": path.to_string_lossy(), "target_key": target,
        "original_hex": super::hex_encode(&original), "forced_hex": super::hex_encode(forced.as_bytes())
    });
    let parent = journal.parent().ok_or("恢复记录路径无父目录")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut backup = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(journal)
        .map_err(|e| format!("无法创建恢复记录（可能已有预设）：{e}"))?;
    let serialized = serde_json::to_vec(&state).map_err(|e| e.to_string())?;
    backup
        .write_all(&serialized)
        .and_then(|_| backup.sync_all())
        .map_err(|e| format!("保存恢复记录失败，未修改游戏文件：{e}"))?;
    drop(backup);
    if fs::read(journal).map_err(|e| e.to_string())? != serialized {
        return Err("恢复记录回读不一致，未修改游戏文件".into());
    }
    let mut expired = false;
    let result = write_replacement(path, &original, forced.as_bytes(), || {
        verify().inspect_err(|_| expired = true)
    });
    if let Err(error) = result {
        if expired
            && fs::read(journal).is_ok_and(|bytes| bytes == serialized)
            && fs::remove_file(journal).is_ok()
        {
            return Err(error);
        }
        return Err(format!("预设未确认：{error}。恢复记录已保留"));
    }
    Ok(changed)
}

pub(crate) fn inspect(journal: &Path) -> Result<(&'static str, Option<String>), String> {
    let raw = match fs::read(journal) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(("ready", None)),
        Err(e) => return Err(format!("读取恢复记录失败：{e}")),
    };
    let state: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "恢复记录损坏，未覆盖游戏文件")?;
    if state["version"] != 1 {
        return Err("恢复记录版本不支持".into());
    }
    let path = state["path"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("恢复路径缺失")?;
    let original = super::hex_decode(state["original_hex"].as_str().ok_or("原始备份缺失")?)?;
    let forced = super::hex_decode(state["forced_hex"].as_str().ok_or("预设快照缺失")?)?;
    if original.is_empty() || forced.is_empty() {
        return Err("恢复记录不完整".into());
    }
    let current = fs::read(path).map_err(|e| format!("读取游戏文件失败：{e}"))?;
    if current == original {
        return Ok(("prepared", None));
    }
    if current != forced {
        return Ok(("conflict", None));
    }
    // Only label a preset when its key reproduces the exact active file.
    let key = state["target_key"].as_str().filter(|key| {
        std::str::from_utf8(&original)
            .ok()
            .and_then(|xml| rewrite(xml, key).ok())
            .is_some_and(|(xml, _)| xml.as_bytes() == forced)
    });
    Ok(("active", key.map(str::to_owned)))
}

pub(crate) fn restore(journal: &Path) -> Result<bool, String> {
    let raw = match fs::read(journal) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("读取恢复记录失败：{e}")),
    };
    let state: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "恢复记录损坏，未覆盖游戏文件")?;
    if state["version"] != 1 {
        return Err("恢复记录版本不支持，未覆盖游戏文件".into());
    }
    let path = state["path"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("恢复路径缺失")?;
    let original = super::hex_decode(state["original_hex"].as_str().ok_or("原始备份缺失")?)?;
    let forced = super::hex_decode(state["forced_hex"].as_str().ok_or("预设快照缺失")?)?;
    if original.is_empty() || forced.is_empty() {
        return Err("恢复记录不完整，未覆盖游戏文件".into());
    }
    let path = Path::new(path);
    let current = fs::read(path).map_err(|e| format!("读取游戏文件失败：{e}"))?;
    if current != original {
        if current != forced {
            return Err("游戏文件已被外部修改，未覆盖；恢复记录已保留".into());
        }
        write_replacement(path, &forced, &original, || Ok(()))?;
    }
    if fs::read(journal).map_err(|e| e.to_string())? != raw {
        return Err("恢复记录已发生变化，未清理".into());
    }
    fs::remove_file(journal).map_err(|e| format!("文件已恢复，但恢复记录未清理：{e}"))?;
    Ok(true)
}

pub(crate) fn restore_legacy(state: &serde_json::Value) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let path = state["path"]
        .as_str()
        .or_else(|| state["xml_path"].as_str())
        .filter(|s| !s.is_empty())
        .ok_or("旧版恢复路径缺失")?;
    let original = super::hex_decode(state["original_hex"].as_str().ok_or("旧版原始备份缺失")?)?;
    if original.is_empty() {
        return Err("旧版原始备份为空".into());
    }
    if let Some(hash) = state["original_sha256"].as_str() {
        if !hash.eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(&original))) {
            return Err("旧版原始备份校验失败，未覆盖游戏文件".into());
        }
    }
    let current = fs::read(path).map_err(|e| format!("读取游戏文件失败：{e}"))?;
    if current == original {
        return Ok(());
    }
    let matching_python = state["forced_sha256"]
        .as_str()
        .is_some_and(|hash| hash.eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(&current))));
    let matching_old_rust = state["path"].as_str().is_some()
        && state["target_key"].as_str().is_some_and(|target| {
            std::str::from_utf8(&original).ok().is_some_and(|text| {
                [false, true].into_iter().any(|legacy_all| {
                    rewrite_inner(text, target, false, legacy_all)
                        .is_ok_and(|(forced, _)| forced.as_bytes() == current)
                })
            })
        });
    if !matching_python && !matching_old_rust {
        return Err("游戏文件与旧版预设不一致，未覆盖；旧版备份已保留".into());
    }
    write_replacement(Path::new(path), &current, &original, || Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<?xml version=\"1.0\"?><root><a weight='2' include='winter' place='ground'><payload weight='7'/></a><a weight = \"3\" exclude='summer'/><b weight='4'/></root>";

    #[test]
    fn rewrite_uses_top_level_occurrence_and_relaxes_only_the_target() {
        let (result, _) = rewrite(XML, "a#2").unwrap();
        let doc = roxmltree::Document::parse(&result).unwrap();
        let rows: Vec<_> = doc
            .root_element()
            .children()
            .filter(|n| n.is_element())
            .collect();
        assert_eq!(
            rows.iter()
                .map(|n| n.attribute("weight").unwrap())
                .collect::<Vec<_>>(),
            ["0", "1", "0"]
        );
        assert_eq!(rows[0].attribute("include"), Some("winter"));
        assert_eq!(
            rows[0].first_element_child().unwrap().attribute("weight"),
            Some("7")
        );
        assert_eq!(rows[1].attribute("exclude"), None);
        assert_eq!(rows[1].attribute("place"), Some("all"));
        assert!(rewrite(XML, "a#3").is_err());
        assert!(rewrite("<root><a weight='1'></root>", "a").is_err());
    }

    #[test]
    fn late_validation_keeps_original_and_does_not_leave_a_pending_preset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pandora_events.xml");
        let journal = dir.path().join("journal.json");
        fs::write(&path, XML).unwrap();
        let failure = apply_checked(&path, &journal, "a", || {
            assert!(journal.exists());
            assert_eq!(fs::read(&path).unwrap(), XML.as_bytes());
            Err("box generated".to_string())
        });
        assert_eq!(failure.unwrap_err(), "box generated");
        assert_eq!(fs::read(&path).unwrap(), XML.as_bytes());
        assert_eq!(inspect(&journal).unwrap(), ("ready", None));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        apply_checked(&path, &journal, "a#2", || Ok(())).unwrap();
        assert_eq!(
            inspect(&journal).unwrap(),
            ("active", Some("a#2".to_owned()))
        );
        assert!(restore(&journal).unwrap());
        assert_eq!(fs::read(&path).unwrap(), XML.as_bytes());
    }

    #[test]
    fn journal_restores_exact_bytes_and_rejects_external_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pandora_events.xml");
        let journal = dir.path().join("backup.json");
        fs::write(&path, XML.as_bytes()).unwrap();
        assert_eq!(inspect(&journal).unwrap(), ("ready", None));
        apply(&path, &journal, "a").unwrap();
        assert!(journal.exists());
        assert_eq!(inspect(&journal).unwrap(), ("active", Some("a".into())));
        assert!(apply(&path, &journal, "b").is_err());
        let forced = fs::read(&path).unwrap();
        fs::write(&path, b"external edit").unwrap();
        assert_eq!(inspect(&journal).unwrap(), ("conflict", None));
        assert!(restore(&journal).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external edit");
        assert!(journal.exists());
        fs::write(&path, forced).unwrap();
        assert!(restore(&journal).unwrap());
        assert_eq!(fs::read(&path).unwrap(), XML.as_bytes());
        assert!(!journal.exists());
        assert!(!restore(&journal).unwrap());
    }

    #[test]
    fn restore_handles_interruption_before_file_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("events.xml");
        let journal = dir.path().join("backup.json");
        fs::write(&path, XML).unwrap();
        apply(&path, &journal, "a").unwrap();
        fs::write(&path, XML).unwrap();
        assert_eq!(inspect(&journal).unwrap(), ("prepared", None));
        assert!(restore(&journal).unwrap());
        assert_eq!(fs::read(&path).unwrap(), XML.as_bytes());
    }

    #[test]
    fn legacy_restore_checks_file_and_accepts_python_hash() {
        use sha2::{Digest, Sha256};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("events.xml");
        let forced = rewrite(XML, "a").unwrap().0;
        let state = serde_json::json!({"xml_path": path.to_string_lossy(),
            "original_hex": super::super::hex_encode(XML.as_bytes()),
            "forced_sha256": format!("{:x}", Sha256::digest(forced.as_bytes()))});
        fs::write(&path, b"other").unwrap();
        assert!(restore_legacy(&state).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"other");
        fs::write(&path, forced).unwrap();
        restore_legacy(&state).unwrap();
        assert_eq!(fs::read(&path).unwrap(), XML.as_bytes());
    }

    #[test]
    fn embedded_catalog_events_can_all_be_rewritten() {
        let xml = super::super::embedded_catalogs()["pandora_events"]
            .as_str()
            .unwrap();
        let events = super::super::get_pandora_events();
        for event in events["events"].as_array().unwrap() {
            let key = event["key"].as_str().unwrap();
            let result = rewrite(xml, key)
                .unwrap_or_else(|error| panic!("{key}: {error}"))
                .0;
            let parsed = roxmltree::Document::parse(&result).unwrap();
            let rows: Vec<_> = parsed
                .root_element()
                .children()
                .filter(|n| n.is_element())
                .collect();
            assert_eq!(
                rows.iter()
                    .filter(|row| row.attribute("weight") == Some("1"))
                    .count(),
                1,
                "{key}"
            );
            assert!(
                rows.iter()
                    .all(|row| matches!(row.attribute("weight"), Some("0" | "1"))),
                "{key}"
            );
        }
    }
}
