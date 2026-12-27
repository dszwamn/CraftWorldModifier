//! Replay a small, named subset of wave rules. A plan only identifies an
//! existing XML attribute. The reader always derives byte ranges anew.
use super::{
    digest, parse_component, parse_ratios, relative_component, Result, DEFAULT_FILE, MAX_XML_BYTES,
};
use crate::{save_snapshots::plain, xml_bundle::Part, xml_copy};
use roxmltree::Node;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    ops::Range,
    path::{Path, PathBuf},
};

pub(crate) const FORMAT: &str = "ctw-wave-copy/1";
const STALE: &str = "波次来源或字段已变化，请重新读取";
const INVALID: &str = "波次清单与重新核对的结果不一致";
const LIMIT: usize = 4096;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Point {
    file: String,
    file_revision: String,
    index: usize,
    id: String,
    field: String,
    before: String,
    integer: bool,
    #[serde(skip)]
    range: Range<usize>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    file: String,
    file_revision: String,
    index: usize,
    id: String,
    field: String,
    before: String,
    after: String,
}

fn number(text: &str, integer: bool) -> Option<f64> {
    let (whole, fraction) = match text.split_once('.') {
        Some((a, b)) if !integer && (1..=6).contains(&b.len()) => (a, b),
        Some(_) => return None,
        None => (text, ""),
    };
    if whole.is_empty()
        || whole.len() > 10
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let value = text.parse::<f64>().ok()?;
    (value > 0. && value <= u32::MAX as f64).then_some(value)
}

fn scalar(key: &str) -> Option<bool> {
    match key {
        "interval_days"
        | "start_level"
        | "start_population"
        | "spawns_max_count"
        | "spawn_interval"
        | "portals_per_anchor"
        | "portal_min_distance"
        | "portal_max_distance" => Some(true),
        "difficult_ratio" | "dwarf_home_weight" | "dwarf_post_weight" | "defend_portal_weight" => {
            Some(false)
        }
        _ => None,
    }
}

fn component(file: &str) -> Result<Option<&str>> {
    if file == DEFAULT_FILE {
        return Ok(None);
    }
    let name = file
        .strip_prefix("data/Components/")
        .and_then(|s| s.strip_suffix("/MonstersWaves.xml"))
        .ok_or(STALE)?;
    if super::local_name(name)? != name
        || name.ends_with('.')
        || name.contains('\0')
        || relative_component(name) != file
    {
        return Err(STALE.into());
    }
    Ok(Some(name))
}

pub(super) fn points(file: &str, bytes: &[u8]) -> Result<Vec<Point>> {
    let (bom, text) = xml_copy::view(bytes)?;
    let doc = roxmltree::Document::parse(&text).map_err(|e| e.to_string())?;
    let parent = doc.root_element();
    let revision = digest(bytes);
    let mut result = Vec::new();
    let mut add = |node: Node<'_, '_>, id: &str, field: &str, attr: &str, integer: bool| {
        let Some(value) = node.attribute_node(attr) else {
            return;
        };
        let range = value.range_value();
        let range = bom + range.start..bom + range.end;
        let before = value.value();
        if node.tag_name().namespace().is_some()
            || node.children().any(|c| c.is_element())
            || bytes.get(range.clone()) != Some(before.as_bytes())
            || number(before, integer).is_none()
        {
            return;
        }
        result.push(Point {
            file: file.into(),
            file_revision: revision.clone(),
            index: result.len(),
            id: id.into(),
            field: field.into(),
            before: before.into(),
            integer,
            range,
        });
    };
    if let Some(name) = component(file)? {
        parse_component(name, file.into(), bytes)?;
        for node in parent.children().filter(|n| n.is_element()) {
            let key = node.tag_name().name();
            if let Some(integer) = scalar(key) {
                add(node, name, key, "value", integer);
            } else if matches!(key, "population" | "population_transport") {
                for monster in node.children().filter(|n| n.is_element()) {
                    add(
                        monster,
                        super::attribute(monster, "value")?,
                        key,
                        "weight",
                        false,
                    );
                }
            }
        }
    } else {
        parse_ratios(file, bytes)?;
        for group in parent.children().filter(|n| n.has_tag_name("ratios")) {
            for node in group.children().filter(|n| n.has_tag_name("ratio")) {
                let id = super::attribute(node, "name")?;
                for attr in ["weight", "count", "level"] {
                    add(node, id, attr, attr, attr != "weight");
                }
            }
        }
    }
    Ok(result)
}

fn validate_pairs(next: &[Point], changes: &[Change]) -> Result<()> {
    for (lower, upper, title) in [
        (
            "start_population",
            "spawns_max_count",
            "起始数量不能超过波次数量上限",
        ),
        (
            "portal_min_distance",
            "portal_max_distance",
            "最小距离不能超过最大距离",
        ),
    ] {
        if !changes.iter().any(|c| c.field == lower || c.field == upper) {
            continue;
        }
        let value = |key: &str| {
            next.iter()
                .find(|p| p.field == key)
                .and_then(|p| p.before.parse::<u32>().ok())
        };
        if let (Some(lo), Some(hi)) = (value(lower), value(upper)) {
            if lo > hi {
                return Err(title.into());
            }
        }
    }
    Ok(())
}

fn apply(file: &str, raw: &[u8], items: &[Change]) -> Result<Vec<u8>> {
    let old = points(file, raw)?;
    let mut patches = Vec::with_capacity(items.len());
    let mut expected = old.iter().map(|p| p.before.as_str()).collect::<Vec<_>>();
    let mut previous = None;
    for item in items {
        let p = old.get(item.index).ok_or(STALE)?;
        if previous == Some(p.index)
            || p.id != item.id
            || p.field != item.field
            || p.before != item.before
            || p.file_revision != item.file_revision
            || p.file != item.file
        {
            return Err(STALE.into());
        }
        let value =
            number(&item.after, p.integer).ok_or("波次参数需要正数，整数字段不可填写小数")?;
        if number(&p.before, p.integer) == Some(value) {
            return Err("目标与当前值相同".into());
        }
        previous = Some(p.index);
        patches.push((p.range.clone(), item.after.clone()));
        expected[p.index] = &item.after;
    }
    let next = xml_copy::apply_checked(raw, patches)?;
    if next.len() as u64 > MAX_XML_BYTES {
        return Err("波次副本超过 2 MiB".into());
    }
    let checked = points(file, &next)?;
    if old.len() != checked.len()
        || old.iter().zip(&checked).any(|(a, b)| {
            a.id != b.id
                || a.field != b.field
                || a.integer != b.integer
                || expected[a.index] != b.before
        })
    {
        return Err(INVALID.into());
    }
    validate_pairs(&checked, items)?;
    Ok(next)
}

fn review(root: &Path, changes: Vec<Change>) -> Result<Part> {
    if !(1..=LIMIT).contains(&changes.len()) {
        return Err("请选择 1 至 4096 个波次参数".into());
    }
    let mut groups = BTreeMap::<String, Vec<Change>>::new();
    for c in changes {
        if c.file.len() > 256
            || c.field.len() > 64
            || c.id.len() > 128
            || c.before.len() > 20
            || c.after.len() > 20
            || c.file_revision.len() != 64
        {
            return Err(STALE.into());
        }
        component(&c.file)?;
        groups.entry(c.file.clone()).or_default().push(c);
    }
    if groups.len() > super::MAX_COMPONENTS + 1 {
        return Err(STALE.into());
    }
    let mut outputs = BTreeMap::new();
    let mut entries = vec![];
    let mut files = vec![];
    let mut seen = std::collections::BTreeSet::new();
    plain(&root.join("data"), true)?;
    for (file, mut items) in groups {
        if !seen.insert(file.to_lowercase()) {
            return Err(STALE.into());
        }
        if let Some(name) = component(&file)? {
            let parent = root.join("data/Components");
            plain(&parent, true)?;
            plain(&parent.join(name), true)?;
            // Use the directory's actual spelling, including on Windows.
            if !std::fs::read_dir(&parent)
                .map_err(|e| e.to_string())?
                .any(|e| e.is_ok_and(|e| e.file_name() == name))
            {
                return Err(STALE.into());
            }
        }
        items.sort_by_key(|c| c.index);
        let path = PathBuf::from(&file);
        let bytes = xml_copy::read(root, &path, MAX_XML_BYTES as usize)?;
        let result = apply(&file, &bytes, &items)?;
        files.push(json!({"file":file,"original":digest(&bytes),"copy":digest(&result),"fields":items.len(),"bytes":result.len()}));
        outputs.insert(path, result);
        entries.extend(items);
    }
    let project = json!({"format":FORMAT,"fields":entries.len(),"changes":entries,"files":files});
    let document = json!({"revision":digest(project.to_string().as_bytes()),"project":project});
    if document.to_string().len() > 2 * 1024 * 1024 {
        return Err("波次清单超过 2 MiB".into());
    }
    Ok(Part { document, outputs })
}

pub(crate) fn for_bundle(root: &Path, raw: &str) -> Result<Part> {
    let doc: Value = serde_json::from_str(raw).map_err(|_| INVALID)?;
    let changes = serde_json::from_value(doc["project"]["changes"].clone()).map_err(|_| INVALID)?;
    let result = review(root, changes)?;
    if doc != result.document {
        return Err(INVALID.into());
    }
    Ok(result)
}

#[tauri::command(async)]
pub(crate) fn preview_wave_copy(changes: Vec<Change>) -> Value {
    xml_copy::reply(xml_copy::using_root(|root| {
        let part = review(root, changes)?;
        Ok(
            json!({"ok":true,"read_only":true,"applied":false,"verified_rollback":true,"document":part.document}),
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    const SAMPLE:&str="\u{feff}<root>\r\n<!--保留波次注释--><interval_days value='3'/><spawns_max_count value='50'/><start_population value='12'/><portal_min_distance value='20'/><portal_max_distance value='50'/><start_sound_delay value='30'/><population><monster value='bat' weight='1.5'/></population><population_transport><monster value='bat' weight='10'/></population_transport></root>";
    const RATIOS:&str="<root><ratios><ratio name='bat' weight='10' count='4' level='2' exclude_planets='island' necessarily='true'/></ratios></root>";
    fn edit(p: &Point, value: &str) -> Change {
        Change {
            file: p.file.clone(),
            file_revision: p.file_revision.clone(),
            index: p.index,
            id: p.id.clone(),
            field: p.field.clone(),
            before: p.before.clone(),
            after: value.into(),
        }
    }
    #[test]
    fn preserves_bom_comments_attributes_and_group_identity() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let name = relative_component("Highland");
        fs::create_dir_all(root.join("data/Components/Highland")).unwrap();
        fs::write(root.join(&name), SAMPLE).unwrap();
        fs::write(root.join(DEFAULT_FILE), RATIOS).unwrap();
        let catalog = super::super::read_catalog(root).unwrap();
        assert_eq!(catalog.ratios_sha256, Some(digest(RATIOS.as_bytes())));
        let points = catalog.editable;
        assert_eq!(points.len(), 10);
        assert_eq!(points[6].field, "population_transport");
        let changes = vec![
            edit(&points[8], "9"),
            edit(&points[6], "0.25"),
            edit(&points[0], "18"),
        ];
        let result = review(root, changes.clone()).unwrap();
        let doc = result.document.to_string();
        assert_eq!(
            result.outputs[Path::new(&name)],
            SAMPLE
                .replace("value='3'", "value='18'")
                .replace("weight='10'", "weight='0.25'")
                .as_bytes()
        );
        assert_eq!(
            result.outputs[Path::new(DEFAULT_FILE)],
            RATIOS.replace("count='4'", "count='9'").as_bytes()
        );
        assert_eq!(result.outputs, for_bundle(root, &doc).unwrap().outputs);
        assert!(for_bundle(root, &doc.replace("\"after\":\"9\"", "\"after\":\"7\"")).is_err());
        assert_eq!(fs::read(root.join(&name)).unwrap(), SAMPLE.as_bytes());
        fs::write(
            root.join(DEFAULT_FILE),
            RATIOS.replace("island", "mountain"),
        )
        .unwrap();
        assert!(for_bundle(root, &doc).is_err());
        assert!(review(root, changes).is_err());
    }
    #[test]
    fn refuses_invalid_numbers_duplicate_targets_and_inconsistent_limits() {
        let name = relative_component("A");
        let raw = SAMPLE.as_bytes();
        let data = points(&name, raw).unwrap();
        let check = |list: Vec<Change>| apply(&name, raw, &list);
        for value in [
            "3",
            "-1",
            "0",
            "NaN",
            "1e2",
            "1.2",
            "4.0",
            " 4",
            "4294967296",
            "5'/>",
        ] {
            assert!(check(vec![edit(&data[0], value)]).is_err(), "{value}");
        }
        assert!(check(vec![edit(&data[5], "0.0000001")]).is_err());
        assert!(check(vec![edit(&data[1], "5")]).is_err());
        assert!(check(vec![edit(&data[3], "55")]).is_err());
        assert!(check(vec![edit(&data[1], "5"), edit(&data[2], "4")]).is_ok());
        assert!(check(vec![edit(&data[3], "55"), edit(&data[4], "60")]).is_ok());
        assert!(check(vec![edit(&data[2], "8"), edit(&data[2], "9")]).is_err());
        let mut changed = edit(&data[2], "8");
        changed.field = "start_sound_delay".into();
        assert!(check(vec![changed]).is_err());
        for bad in [
            "../wave.xml",
            "data/Components/../MonstersWaves.xml",
            "data/Components/A/B/MonstersWaves.xml",
            "data/Components/X:/MonstersWaves.xml",
            "data/other.xml",
        ] {
            assert!(component(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn installed_wave_points_when_requested() {
        let Ok(root) = std::env::var("CTW_WAVE_CATALOG_ROOT") else {
            return;
        };
        let root = Path::new(&root);
        let catalog = super::super::read_catalog(root).unwrap();
        let choices = catalog
            .editable
            .iter()
            .map(|p| {
                edit(
                    p,
                    &if p.integer {
                        (p.before.parse::<u32>().unwrap() + 1).to_string()
                    } else {
                        (p.before.parse::<f64>().unwrap() * 2.).to_string()
                    },
                )
            })
            .collect::<Vec<_>>();
        let preview = review(root, choices).unwrap();
        assert_eq!(preview.outputs.len(), 5);
        assert_eq!(
            preview.document["project"]["fields"],
            catalog.editable.len()
        );
        let text = preview.document.to_string();
        assert_eq!(preview.outputs, for_bundle(root, &text).unwrap().outputs);
        assert_eq!(super::super::read_catalog(root).unwrap(), catalog);
        println!(
            "wave XML {} fields · {} files · {} bytes, replay and sources verified",
            catalog.editable.len(),
            preview.outputs.len(),
            text.len()
        );
    }
}
