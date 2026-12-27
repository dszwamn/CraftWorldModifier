//! 红门场景资料的本地只读目录。
//!
//! Each source is fingerprinted independently. The editor derives a separate
//! XML bundle from verified numeric attributes, never writing to the source.

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const MAX_XML_BYTES: u64 = 2 * 1024 * 1024;
const MAX_COMPONENTS: usize = 32;
const MAX_FIELDS: usize = 128;
const MAX_POPULATION_ENTRIES: usize = 512;
const MAX_RATIOS: usize = 256;
const DEFAULT_FILE: &str = "data/wave.xml";

pub(crate) mod copy;

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Serialize, Clone, PartialEq)]
pub(crate) struct WaveField {
    pub name: String,
    pub value: String,
    pub kind: String,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
pub(crate) struct MonsterEntry {
    pub monster: String,
    pub weight: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
pub(crate) struct PopulationGroup {
    pub group: String,
    pub entries: Vec<MonsterEntry>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
pub(crate) struct WaveComponent {
    pub name: String,
    pub file: String,
    pub sha256: String,
    pub fields: Vec<WaveField>,
    pub populations: Vec<PopulationGroup>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
pub(crate) struct WaveRatio {
    pub name: String,
    pub weight: f64,
    pub count: Option<u32>,
    pub level: Option<u32>,
    pub exclude_planets: Option<String>,
    pub necessarily: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
pub(crate) struct WaveCatalog {
    pub ok: bool,
    pub read_only: bool,
    pub game_root: String,
    pub source_sha256: String,
    pub ratios_sha256: Option<String>,
    pub editable: Vec<copy::Point>,
    pub components: Vec<WaveComponent>,
    pub ratios: Vec<WaveRatio>,
    pub warnings: Vec<String>,
}

fn digest(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn source_digest(files: &[(String, Vec<u8>)]) -> String {
    let mut sorted: Vec<_> = files.iter().collect();
    sorted.sort_by(|left, right| left.0.cmp(&right.0));
    let mut hasher = Sha256::new();
    for (name, bytes) in sorted {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update([0]);
        hasher.update(bytes);
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())
}

fn local_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 128
        || name.contains(['/', '\\', ':'])
        || name == "."
        || name == ".."
    {
        return Err("资料名称为空或包含非法路径字符".to_owned());
    }
    Ok(name)
}

fn source_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    crate::save_snapshots::plain(path, false)?;
    let meta = fs::symlink_metadata(path)
        .map_err(|error| format!("无法读取 {}：{error}", path.display()))?;
    if !meta.file_type().is_file() {
        return Err(format!("资料不是普通文件：{}", path.display()));
    }
    if meta.len() > limit {
        return Err(format!("资料过大：{}", path.display()));
    }
    let bytes = crate::copy_output::read_limited(
        path.parent().ok_or("来源目录无效")?,
        Path::new(path.file_name().ok_or("来源文件名无效")?),
        limit as usize,
    )?;
    if bytes.len() as u64 != meta.len() {
        return Err("读取期间文件大小发生变化，请重试".into());
    }
    Ok(bytes)
}

fn attribute_names(node: roxmltree::Node<'_, '_>, allowed: &[&str]) -> Result<()> {
    for attribute in node.attributes() {
        if !allowed.iter().any(|name| *name == attribute.name()) {
            return Err(format!(
                "{} 包含未支持的属性 {}",
                node.tag_name().name(),
                attribute.name()
            ));
        }
    }
    Ok(())
}

fn attribute<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Result<&'a str> {
    node.attribute(name)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{} 缺少属性 {}", node.tag_name().name(), name))
}

fn positive_float(node: roxmltree::Node<'_, '_>, name: &str) -> Result<f64> {
    let raw = attribute(node, name)?;
    let value = raw
        .parse::<f64>()
        .map_err(|_| format!("{} 的 {} 不是数字", node.tag_name().name(), name))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(format!("{} 的 {} 必须大于 0", node.tag_name().name(), name));
    }
    Ok(value)
}

fn positive_u32(node: roxmltree::Node<'_, '_>, name: &str) -> Result<u32> {
    let raw = attribute(node, name)?;
    let value = raw
        .parse::<u32>()
        .map_err(|_| format!("{} 的 {} 不是正整数", node.tag_name().name(), name))?;
    if value == 0 {
        return Err(format!("{} 的 {} 必须大于 0", node.tag_name().name(), name));
    }
    Ok(value)
}

fn parse_scalar(node: roxmltree::Node<'_, '_>) -> Result<WaveField> {
    attribute_names(node, &["value"])?;
    let name = local_name(node.tag_name().name())?.to_owned();
    let value = attribute(node, "value")?.to_owned();
    let kind = if value.parse::<i64>().is_ok() {
        "integer"
    } else if value.parse::<f64>().is_ok_and(|value| value.is_finite()) {
        "number"
    } else {
        "text"
    };
    Ok(WaveField {
        name,
        value,
        kind: kind.to_owned(),
    })
}

fn parse_population(node: roxmltree::Node<'_, '_>) -> Result<PopulationGroup> {
    let group = node.tag_name().name().to_owned();
    if !matches!(group.as_str(), "population" | "population_transport") {
        return Err(format!("不支持的红门种群组：{group}"));
    }
    if node
        .children()
        .any(|child| child.is_element() && child.tag_name().name() != "monster")
    {
        return Err(format!("{group} 包含未知子节点"));
    }
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    for monster in node.children().filter(|child| child.is_element()) {
        attribute_names(monster, &["value", "weight"])?;
        let name = local_name(attribute(monster, "value")?)?.to_ascii_lowercase();
        if !seen.insert(name.clone()) {
            return Err(format!("{group} 重复定义怪物 {name}"));
        }
        entries.push(MonsterEntry {
            monster: name,
            weight: positive_float(monster, "weight")?,
        });
        if entries.len() > MAX_POPULATION_ENTRIES {
            return Err(format!("{group} 条目过多"));
        }
    }
    if entries.is_empty() {
        return Err(format!("{group} 没有怪物条目"));
    }
    Ok(PopulationGroup { group, entries })
}

fn parse_component(name: &str, relative: String, bytes: &[u8]) -> Result<WaveComponent> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{relative} 不是 UTF-8 XML"))?;
    let document = roxmltree::Document::parse(text)
        .map_err(|error| format!("{relative} XML 解析失败：{error}"))?;
    let root = document.root_element();
    if root.tag_name().name() != "root" {
        return Err(format!("{relative} 根节点不是 root"));
    }
    let mut fields = Vec::new();
    let mut field_names = BTreeSet::new();
    let mut populations = Vec::new();
    let mut population_names = BTreeSet::new();
    for child in root.children().filter(|child| child.is_element()) {
        match child.tag_name().name() {
            "population" | "population_transport" => {
                let group = child.tag_name().name().to_owned();
                if !population_names.insert(group) {
                    return Err(format!("{relative} 重复定义种群组"));
                }
                populations.push(parse_population(child)?);
            }
            _ => {
                let field = parse_scalar(child)?;
                if !field_names.insert(field.name.clone()) {
                    return Err(format!("{relative} 重复定义字段 {}", field.name));
                }
                fields.push(field);
                if fields.len() > MAX_FIELDS {
                    return Err(format!("{relative} 字段过多"));
                }
            }
        }
    }
    Ok(WaveComponent {
        name: local_name(name)?.to_owned(),
        file: relative,
        sha256: digest(bytes),
        fields,
        populations,
    })
}

fn parse_ratios(relative: &str, bytes: &[u8]) -> Result<Vec<WaveRatio>> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{relative} 不是 UTF-8 XML"))?;
    let document = roxmltree::Document::parse(text)
        .map_err(|error| format!("{relative} XML 解析失败：{error}"))?;
    let root = document.root_element();
    if root.tag_name().name() != "root" {
        return Err(format!("{relative} 根节点不是 root"));
    }
    let ratio_nodes: Vec<_> = root
        .children()
        .filter(|node| node.is_element() && node.tag_name().name() == "ratios")
        .collect();
    let ratios_node = ratio_nodes
        .first()
        .copied()
        .ok_or_else(|| format!("{relative} 缺少 ratios 节点"))?;
    if ratio_nodes.len() != 1 {
        return Err(format!("{relative} 重复定义 ratios 节点"));
    }
    let mut names = BTreeSet::new();
    let mut ratios = Vec::new();
    for node in ratios_node.children().filter(|node| node.is_element()) {
        if node.tag_name().name() != "ratio" {
            return Err(format!("{relative} ratios 包含未知节点"));
        }
        attribute_names(
            node,
            &[
                "name",
                "weight",
                "count",
                "level",
                "exclude_planets",
                "necessarily",
            ],
        )?;
        let name = local_name(attribute(node, "name")?)?.to_ascii_lowercase();
        if !names.insert(name.clone()) {
            return Err(format!("{relative} 重复定义 ratio {name}"));
        }
        let necessarily = match node.attribute("necessarily") {
            None => false,
            Some(value) => match value.trim() {
                "true" => true,
                "false" => false,
                _ => return Err(format!("{relative} 的 necessarily 必须是 true 或 false")),
            },
        };
        let count = node
            .attribute("count")
            .map(|_| positive_u32(node, "count"))
            .transpose()?;
        let level = node
            .attribute("level")
            .map(|_| positive_u32(node, "level"))
            .transpose()?;
        let exclude_planets = node
            .attribute("exclude_planets")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned);
        ratios.push(WaveRatio {
            name,
            weight: positive_float(node, "weight")?,
            count,
            level,
            exclude_planets,
            necessarily,
        });
        if ratios.len() > MAX_RATIOS {
            return Err(format!("{relative} ratio 条目过多"));
        }
    }
    if ratios.is_empty() {
        return Err(format!("{relative} 没有 ratio 条目"));
    }
    Ok(ratios)
}

fn relative_component(name: &str) -> String {
    format!("data/Components/{name}/MonstersWaves.xml")
}

fn read_catalog(root: &Path) -> Result<WaveCatalog> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("游戏目录不可用：{error}"))?;
    let data = root.join("data");
    let components_dir = data.join("Components");
    if !data.is_dir() || !components_dir.is_dir() {
        return Err("游戏目录缺少 data/Components".to_owned());
    }
    crate::save_snapshots::plain(&data, true)?;
    crate::save_snapshots::plain(&components_dir, true)?;
    let mut files = Vec::<(String, Vec<u8>)>::new();
    let mut components = Vec::new();
    let mut directories = Vec::<(String, PathBuf)>::new();
    for entry in fs::read_dir(&components_dir).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let meta = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "组件目录包含链接，已拒绝：{}",
                entry.path().display()
            ));
        }
        if !meta.is_dir() {
            continue;
        }
        crate::save_snapshots::plain(&entry.path(), true)?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "组件名无法读取")?;
        if local_name(&name)? != name || name.ends_with('.') {
            return Err("组件名称含多余空白或末尾点号".into());
        }
        directories.push((name, entry.path()));
    }
    directories.sort_by(|left, right| {
        left.0
            .to_ascii_lowercase()
            .cmp(&right.0.to_ascii_lowercase())
    });
    if directories.len() > MAX_COMPONENTS {
        return Err("组件目录过多".to_owned());
    }
    if directories
        .windows(2)
        .any(|w| w[0].0.eq_ignore_ascii_case(&w[1].0))
    {
        return Err("组件目录名称重复".into());
    }
    for (name, directory) in directories {
        let mut matches = Vec::new();
        for entry in fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("MonstersWaves.xml")
            {
                matches.push(entry.path());
            }
        }
        if matches.len() > 1 {
            return Err(format!("组件 {name} 重复存在 MonstersWaves.xml"));
        }
        let Some(path) = matches.pop() else { continue };
        let relative = relative_component(&name);
        let bytes = source_file(&path, MAX_XML_BYTES)?;
        components.push(parse_component(&name, relative.clone(), &bytes)?);
        files.push((relative, bytes));
    }
    let ratios_path = data.join("wave.xml");
    let mut ratios_sha256 = None;
    let ratios = if ratios_path.try_exists().map_err(|e| e.to_string())? {
        let bytes = source_file(&ratios_path, MAX_XML_BYTES)?;
        ratios_sha256 = Some(digest(&bytes));
        let parsed = parse_ratios(DEFAULT_FILE, &bytes)?;
        files.push((DEFAULT_FILE.to_owned(), bytes));
        parsed
    } else {
        Vec::new()
    };
    let mut warnings = Vec::new();
    if components.is_empty() {
        warnings.push("没有找到 Components/*/MonstersWaves.xml".to_owned());
    }
    if ratios.is_empty() {
        warnings.push("没有找到 data/wave.xml 的默认权重".to_owned());
    }
    let mut editable = Vec::new();
    for (file, bytes) in &files {
        editable.extend(copy::points(file, bytes)?);
    }
    Ok(WaveCatalog {
        ok: true,
        read_only: true,
        game_root: root.display().to_string(),
        source_sha256: source_digest(&files),
        ratios_sha256,
        editable,
        components,
        ratios,
        warnings,
    })
}

#[tauri::command(async)]
pub(crate) fn get_wave_catalog() -> Value {
    crate::xml_copy::reply(crate::xml_copy::using_root(|root| {
        serde_json::to_value(read_catalog(root)?).map_err(|error| error.to_string())
    }))
}

#[cfg(test)]
mod tests {
    use super::{read_catalog, source_digest};
    use std::{fs, path::Path};

    fn install(xml: &str, wave: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let components = dir.path().join("data/Components/PrimalCraft");
        fs::create_dir_all(&components).unwrap();
        fs::write(components.join("MonstersWaves.xml"), xml).unwrap();
        fs::write(dir.path().join("data/wave.xml"), wave).unwrap();
        dir
    }

    #[test]
    fn parses_components_populations_and_default_ratios() {
        let temp = install(
            r#"<root><spawns_max_count value="150"/><difficult_ratio value="0.15"/><portal_item value="hole"/><population><monster value="raptor" weight="10"/><monster value="bird" weight="2"/></population></root>"#,
            r#"<root><ratios><ratio name="skeleton" weight="15" necessarily="true"/><ratio name="gargoyley" weight="1.5" count="4" level="8"/></ratios></root>"#,
        );
        let result = read_catalog(temp.path()).unwrap();
        assert_eq!(result.components.len(), 1);
        assert_eq!(result.components[0].populations[0].entries.len(), 2);
        assert_eq!(result.components[0].fields[0].kind, "integer");
        assert!(result.ratios[0].necessarily);
        assert_eq!(result.ratios[1].count, Some(4));
        assert_eq!(result.ratios[1].level, Some(8));
        assert_eq!(result.source_sha256.len(), 64);
    }

    #[test]
    fn rejects_duplicate_fields_and_invalid_weights() {
        let duplicate = install(
            r#"<root><start_level value="4"/><start_level value="5"/></root>"#,
            r#"<root><ratios><ratio name="one" weight="1"/></ratios></root>"#,
        );
        assert!(read_catalog(duplicate.path())
            .unwrap_err()
            .contains("重复定义字段"));
        let bad_weight = install(
            r#"<root><start_level value="4"/></root>"#,
            r#"<root><ratios><ratio name="one" weight="0"/></ratios></root>"#,
        );
        assert!(read_catalog(bad_weight.path())
            .unwrap_err()
            .contains("必须大于 0"));
    }

    #[test]
    fn source_digest_is_order_independent() {
        let a = source_digest(&[("b".to_owned(), vec![2]), ("a".to_owned(), vec![1])]);
        let b = source_digest(&[("a".to_owned(), vec![1]), ("b".to_owned(), vec![2])]);
        assert_eq!(a, b);
    }

    #[test]
    fn installed_game_catalog_when_requested() {
        let Ok(root) = std::env::var("CTW_WAVE_CATALOG_ROOT") else {
            return;
        };
        let result = read_catalog(Path::new(&root)).unwrap();
        assert_eq!(result.components.len(), 4);
        assert_eq!(result.ratios.len(), 13);
        assert!(result
            .components
            .iter()
            .any(|row| row.name == "PrimalCraft"));
        assert!(result.components.iter().any(|row| row.name == "Wonderwood"));
        assert!(result.source_sha256.len() == 64);
    }
}
