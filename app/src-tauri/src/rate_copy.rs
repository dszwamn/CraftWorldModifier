//! File-based rule plans. Recompute every numeric result and every byte range
//! on review, export and archive replay. No addresses or XML from the UI.
use crate::{
    save_snapshots::digest,
    xml_bundle::Part,
    xml_copy::{self, reply, using_root},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;
mod xml;

type Result<T> = std::result::Result<T, String>;
pub(crate) const FORMAT: &str = "ctw-rate-copy/1";
const MAX_BYTES: usize = 48 * 1024 * 1024;
pub(crate) const MAX_ROWS: usize = 6000;
const UNIT: u128 = 1_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Worker,
    World,
    Block,
    Resource,
    Item,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum Field {
    Walk,
    Climb,
    Ladder,
    Capacity,
    Unarmed,
    IdleHunger,
    WorkHunger,
    Respawn,
    Build,
    Dig,
    Craft,
    Weapon,
    ExplosionRadius,
    ExplosionAttack,
}

fn decimal(input: &str) -> Option<u128> {
    let (whole, fraction) = input.split_once('.').unwrap_or((input, ""));
    if whole.is_empty()
        || whole.len() > 10
        || fraction.len() > 6
        || input.ends_with('.')
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|v| v.is_ascii_digit())
    {
        return None;
    }
    let sub = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u128>().ok()? * 10u128.pow(6 - fraction.len() as u32)
    };
    Some(whole.parse::<u128>().ok()? * UNIT + sub)
}

impl Field {
    fn fractional(self) -> bool {
        matches!(self, Self::Unarmed | Self::Craft | Self::Weapon)
    }
    fn prefix(self) -> &'static str {
        if matches!(self, Self::Craft | Self::Weapon) {
            "x"
        } else {
            ""
        }
    }
    fn inverse(self) -> bool {
        matches!(
            self,
            Self::IdleHunger | Self::WorkHunger | Self::Respawn | Self::Craft
        )
    }
    fn number(self, raw: &str) -> Option<u128> {
        let n = raw.strip_prefix(self.prefix())?;
        if !self.fractional() && n.contains('.') {
            return None;
        }
        let v = decimal(n)?;
        let max = match self {
            Self::Build | Self::Dig => 998, // Leave 0 and high/sentinel values untouched.
            Self::Capacity => 256,
            _ => 1_000_000,
        };
        (v > 0 && v <= max * UNIT).then_some(v)
    }
    fn project(self, original: &str, value: &str, fixed: bool) -> Result<Option<String>> {
        let before = self.number(original).ok_or("基础参数超出范围")?;
        let input = decimal(value).ok_or("请输入正数，最多 6 位小数")?;
        let (num, den) = if fixed {
            if self != Self::Capacity || input % UNIT != 0 || !(UNIT..=256 * UNIT).contains(&input)
            {
                return Err("只有基础容量可指定 1 到 256 的整数".into());
            }
            (input, 1)
        } else {
            if !(UNIT / 100..=1000 * UNIT).contains(&input) {
                return Err("倍率应为 0.01 至 1000".into());
            }
            if self.inverse() {
                (before * UNIT, input)
            } else {
                (before * input, UNIT)
            }
        };
        let precision = if self.fractional() { 1 } else { UNIT };
        let divisor = den * precision;
        let result = ((num + divisor / 2) / divisor) * precision;
        if result == before {
            return Ok(None);
        }
        let mut after = format!("{}{}", self.prefix(), result / UNIT);
        if result % UNIT != 0 {
            after.push_str(format!(".{:06}", result % UNIT).trim_end_matches('0'));
        }
        if self.number(&after) != Some(result) {
            return Err(match self {
                Self::Capacity => "结果超出 1 至 256 的容量范围",
                Self::Build | Self::Dig => "耗时取整后须在 1 至 998 之间",
                _ => "结果超出正数范围，请调整倍率",
            }
            .into());
        }
        Ok(Some(after))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    file: String,
    file_revision: String,
    index: usize,
    id: String,
    field: Field,
    before: String,
    value: String,
    fixed: bool,
}

fn paths(root: &Path) -> Result<BTreeMap<String, Kind>> {
    let mut result = BTreeMap::new();
    for (file, kind) in [
        ("data/creatures.xml", Kind::Worker),
        ("data/world.xml", Kind::World),
    ] {
        if root.join(file).is_file() {
            result.insert(file.to_string(), kind);
        }
    }
    for (prefix, kind) in [
        ("blocks", Kind::Block),
        ("craft_resources", Kind::Resource),
        ("items", Kind::Item),
    ] {
        for path in crate::equipment_resources::numbered_files(root, prefix) {
            let name = path
                .strip_prefix(root)
                .map_err(|_| "文件超出所选目录")?
                .to_str()
                .ok_or("文件名不可读")?
                .replace('\\', "/");
            if name.len() > 768 || result.insert(name.to_string(), kind).is_some() {
                return Err("倍率来源文件名过长或重复".into());
            }
        }
    }
    Ok(result)
}

/// Share the same canonical worker definitions with the resident editor.
pub(crate) fn worker_capacities(root: &Path) -> Result<[Option<u16>; 2]> {
    let path = Path::new("data/creatures.xml");
    let mut limit = MAX_BYTES;
    let bytes = xml_copy::read(root, path, limit)?;
    limit -= bytes.len();
    let mut base = [None; 2];
    for row in xml::parse(Kind::Worker, &bytes)?.into_values() {
        if row.field == Field::Capacity {
            base[usize::from(row.id == "worker_female")] = row.before.parse().ok();
        }
    }
    for (file, relative) in xml_copy::files(root, "creatures")? {
        if file.eq_ignore_ascii_case("data/creatures.xml") {
            continue;
        }
        let bytes = xml_copy::read(root, &relative, limit)?;
        limit -= bytes.len();
        let (_, text) = xml_copy::view(&bytes)?;
        let doc = roxmltree::Document::parse(&text).map_err(|e| e.to_string())?;
        for node in doc
            .root_element()
            .children()
            .filter(|v| v.has_tag_name("creature"))
        {
            let index = match node.attribute("name").map(str::trim) {
                Some("worker") => 0,
                Some("worker_female") => 1,
                _ => continue,
            };
            if node.attribute("merge") != Some("partial")
                || node.descendants().any(|v| v.has_tag_name("capacity"))
            {
                base[index] = None;
            }
        }
    }
    Ok(base)
}

fn catalog(root: &Path) -> Result<Value> {
    let sources = paths(root)?;
    let mut left = MAX_BYTES;
    let mut rows = Vec::new();
    let mut warnings = Vec::new();
    let mut files = 0usize;
    let display_names = crate::item_display_names_in(Some(root), &crate::read_config());
    for (file, kind) in sources {
        let bytes = xml_copy::read(root, Path::new(&file), left)?;
        left -= bytes.len();
        let index = match xml::parse(kind, &bytes) {
            Ok(i) => i,
            Err(error) => {
                warnings.push(format!("{file} · {error}"));
                continue;
            }
        };
        if index.is_empty() {
            continue;
        }
        let revision = digest(&bytes);
        files += 1;
        for point in index.into_values() {
            let title = display_names
                .get(&point.id.to_ascii_lowercase())
                .map(String::as_str)
                .unwrap_or(&point.id);
            rows.push(
                json!({"file":file,"file_revision":revision,"index":point.index,"id":point.id,
                "name":title,"field":point.field,"before":point.before}),
            );
            if rows.len() > 60000 {
                return Err("倍率目录参数数量异常".into());
            }
        }
    }
    if rows.is_empty() {
        return Err(warnings
            .into_iter()
            .next()
            .unwrap_or_else(|| "未找到可用的倍率来源".to_string()));
    }
    Ok(
        json!({"ok":true,"read_only":true,"applied":false,"files":files,"total":rows.len(),
        "limit":MAX_ROWS,"rows":rows,"warnings":warnings}),
    )
}

struct Applied {
    bytes: Vec<u8>,
    changes: Vec<Value>,
    unchanged: Vec<Value>,
}

// The second pass also handles XML shared with a shop or magic project.
// Reparse after the first editor changed byte offsets and reject a second
// editor claiming a value that the first one already changed.
fn apply(kind: Kind, bytes: &[u8], choices: &[Selection]) -> Result<Applied> {
    let points = xml::parse(kind, bytes)?;
    let mut patches = Vec::new();
    let mut changes = Vec::new();
    let mut unchanged = Vec::new();
    let mut selected = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for c in choices {
        let key = (c.index, c.field);
        let point = points
            .get(&key)
            .ok_or_else(|| format!("{} 的参数已变化或不在可用范围", c.id))?;
        if !seen.insert(key) || point.id != c.id || point.before != c.before {
            return Err(format!(
                "{} 第 {} 条的同一参数已变更或重复选择",
                c.id,
                c.index + 1
            ));
        }
        let projected = c
            .field
            .project(&point.before, &c.value, c.fixed)
            .map_err(|error| format!("{} 第 {} 条 · {error}", c.id, c.index + 1))?;
        let Some(after) = projected else {
            unchanged.push(json!(c));
            continue;
        };
        let mut change = json!(c);
        change["after"] = json!(after);
        changes.push(change);
        patches.push((point.range.clone(), after.clone()));
        selected.insert(key, after);
    }
    let bytes = if patches.is_empty() {
        bytes.to_vec()
    } else {
        xml_copy::apply_checked(bytes, patches)?
    };
    let replay = xml::parse(kind, &bytes)?;
    if points.len() != replay.len()
        || points.iter().any(|(key, point)| {
            !replay.get(key).is_some_and(|p| {
                p.id == point.id && &p.before == selected.get(key).unwrap_or(&point.before)
            })
        })
    {
        return Err("倍率文件复读不符，未生成副本".into());
    }
    Ok(Applied {
        bytes,
        changes,
        unchanged,
    })
}

struct Preview {
    part: Part,
    unchanged: Vec<Value>,
}

fn review(root: &Path, choices: Vec<Selection>) -> Result<Preview> {
    if choices.is_empty() || choices.len() > MAX_ROWS {
        return Err(format!("请选择 1 至 {MAX_ROWS} 条参数"));
    }
    let paths = paths(root)?;
    let mut groups = BTreeMap::<String, Vec<Selection>>::new();
    for c in choices {
        if !paths.contains_key(&c.file)
            || c.file_revision.len() != 64
            || c.value.len() > 20
            || c.id.len() > 512
            || c.before.len() > 32
        {
            return Err("倍率请求与本地目录不符".into());
        }
        groups.entry(c.file.clone()).or_default().push(c);
    }
    let mut remaining = MAX_BYTES;
    let mut outputs = BTreeMap::new();
    let mut files = Vec::new();
    let mut changes = Vec::new();
    let mut unchanged = Vec::new();
    for (file, mut items) in groups {
        items.sort_by_key(|c| (c.index, c.field));
        let path = PathBuf::from(&file);
        let original = xml_copy::read(root, &path, remaining)?;
        remaining -= original.len();
        let revision = digest(&original);
        if items.iter().any(|c| c.file_revision != revision) {
            return Err(format!("来源已更新，请重开倍率副本 · {file}"));
        }
        let result = apply(paths[&file], &original, &items).map_err(|e| format!("{file} · {e}"))?;
        unchanged.extend(result.unchanged);
        if result.changes.is_empty() {
            continue;
        }
        files.push(
            json!({"file":file,"original":revision,"copy":digest(&result.bytes),
            "fields":result.changes.len(),"bytes":result.bytes.len()}),
        );
        outputs.insert(path, result.bytes);
        changes.extend(result.changes);
    }
    if changes.is_empty() {
        return Err("所选参数取整后均与原值相同，请调整目标".into());
    }
    let project = json!({"format":FORMAT,"fields":changes.len(),"changes":changes,"files":files});
    let revision = digest(&serde_json::to_vec(&project).map_err(|e| e.to_string())?);
    let document = json!({"revision":revision,"project":project});
    if document.to_string().len() > 2 * 1024 * 1024 {
        return Err("倍率清单超过 2 MiB，请缩小范围".into());
    }
    Ok(Preview {
        part: Part { document, outputs },
        unchanged,
    })
}

fn selections(doc: &Value, only: Option<&str>) -> Result<Vec<Selection>> {
    let rows = doc["project"]["changes"]
        .as_array()
        .ok_or("倍率清单缺少变更")?;
    if rows.len() > MAX_ROWS {
        return Err("倍率清单项目过多".into());
    }
    rows.iter()
        .filter(|row| only.is_none_or(|file| row["file"] == file))
        .map(|row| {
            let mut raw = row.clone();
            raw.as_object_mut()
                .and_then(|o| o.remove("after"))
                .ok_or("缺少倍率结果")?;
            serde_json::from_value(raw).map_err(|_| "倍率变更字段无效".to_string())
        })
        .collect()
}

pub(crate) fn for_bundle(root: &Path, raw: &str) -> Result<Part> {
    let saved: Value = serde_json::from_str(raw).map_err(|_| "倍率清单格式无效")?;
    let result = review(root, selections(&saved, None)?)?;
    if saved != result.part.document || !result.unchanged.is_empty() {
        return Err("倍率或来源与当前核对结果不同".into());
    }
    Ok(result.part)
}

pub(crate) fn overlay(doc: &Value, file: &str, prior: &[u8], previous: &str) -> Result<Vec<u8>> {
    let kind = match previous {
        crate::shop_copy::FORMAT => Kind::Resource,
        crate::magic_copy::FORMAT => Kind::Item,
        _ => return Err("同一文件不支持合并这两类项目".into()),
    };
    let rows = selections(doc, Some(file))?;
    let data = apply(kind, prior, &rows)?;
    if rows.is_empty() || data.changes.len() != rows.len() {
        return Err("整合前后的倍率项目数量不一致".into());
    }
    Ok(data.bytes)
}

#[tauri::command(async)]
pub(crate) fn get_rate_copy_catalog() -> Value {
    reply(using_root(catalog))
}

#[tauri::command(async)]
pub(crate) fn preview_rate_copy(choices: Vec<Selection>) -> Value {
    reply(using_root(|root| {
        let checked = review(root, choices)?;
        Ok(
            json!({"ok":true,"read_only":true,"applied":false,"verified_rollback":true,
            "document":checked.part.document,"unchanged":checked.unchanged}),
        )
    }))
}
