//! The spell name is a standalone property, not necessarily the item ID.
//! Preserve the XML spelling ("healt"), non-spell properties and the exact
//! item occurrence. Never add a field absent from an individual variant.
use super::{Change, Result};
use crate::{
    xml_copy::{apply_checked, view},
    MAGIC_DEFS,
};
use roxmltree::Document;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct Field {
    name: &'static str,
    label: &'static str,
    kind: &'static str,
    default: f64,
    value: Option<String>,
    reason: Option<&'static str>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct Record {
    pub index: usize,
    pub item: String,
    pub spell: &'static str,
    pub title: &'static str,
    pub fields: Vec<Field>,
}
pub(super) struct Sheet {
    pub rows: Vec<Record>,
    offsets: BTreeMap<(usize, &'static str), Range<usize>>,
}

fn number(raw: &str, kind: &str) -> Option<f64> {
    if raw.is_empty() || raw.len() > 32 {
        return None;
    }
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    let decimal = |s: &str| !s.is_empty() && s.bytes().all(|v| v.is_ascii_digit());
    if kind == "int" {
        return decimal(digits)
            .then(|| raw.parse::<i32>().ok())
            .flatten()
            .map(f64::from);
    }
    if kind != "float"
        || !digits
            .split_once('.')
            .map_or_else(|| decimal(digits), |(a, b)| decimal(a) && decimal(b))
    {
        return None;
    }
    let n = raw.parse::<f32>().ok()?;
    n.is_finite().then_some(f64::from(n))
}

pub(super) fn parse(bytes: &[u8]) -> Result<Sheet> {
    let (bom, text) = view(bytes)?;
    let doc = Document::parse(&text).map_err(|e| e.to_string())?;
    let mut offsets = BTreeMap::new();
    let mut rows = vec![];
    for (index, node) in doc
        .descendants()
        .filter(|n| n.has_tag_name("item") && n.tag_name().namespace().is_none())
        .enumerate()
    {
        let Some(attr) = node.attribute_node("properties") else {
            continue;
        };
        let props = attr.value();
        if !props.split(',').any(|s| s.trim() == "magic") {
            continue;
        }
        let mut types = MAGIC_DEFS
            .iter()
            .filter(|(id, _, _)| props.split(',').any(|s| s.trim() == *id));
        let Some(&(spell, title, defs)) = types.next() else {
            continue;
        };
        if types.next().is_some() || props.split(',').filter(|s| s.trim() == spell).count() != 1 {
            return Err("同一条物品记录有多个法术标识".into());
        }
        let item = node.attribute("name").unwrap_or("").trim();
        if item.is_empty()
            || item.len() > 512
            || !item
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        {
            return Err("法术物品名无效".into());
        }
        let range = attr.range_value();
        let literal = text.get(range.clone()) == Some(props);
        let mut fields = Vec::new();
        for &(name, label, kind, default) in defs {
            let mut cursor = 0;
            let mut hits = Vec::new();
            for raw in props.split(',') {
                if let Some((k, v)) = raw.split_once('=') {
                    if k.trim() == name {
                        let start = bom + range.start + cursor + k.len() + 1 + v.len()
                            - v.trim_start().len();
                        let v = v.trim();
                        hits.push((v, start..start + v.len()));
                    }
                }
                cursor += raw.len() + 1;
            }
            let mut value = None;
            let reason = match hits.as_slice() {
                [] => Some("未定义"),
                [(v, span)] => {
                    value = Some((*v).to_owned());
                    match number(v, kind) {
                        None => Some("格式未识别"),
                        Some(n) if n < 0.0 && kind == "int" => Some("保留特殊值"),
                        Some(_) if !literal || bytes.get(span.clone()) != Some(v.as_bytes()) => {
                            Some("非原始数字")
                        }
                        Some(_) => {
                            offsets.insert((index, name), span.clone());
                            None
                        }
                    }
                }
                _ => Some("同一字段重复"),
            };
            fields.push(Field {
                name,
                label,
                kind,
                default,
                value,
                reason,
            });
        }
        rows.push(Record {
            index,
            item: item.into(),
            spell,
            title,
            fields,
        });
    }
    Ok(Sheet { rows, offsets })
}

impl Sheet {
    pub(super) fn rewrite(&self, raw: &[u8], changes: &[&Change]) -> Result<Vec<u8>> {
        let mut expected = self.rows.clone();
        let mut seen = BTreeSet::new();
        let mut patches = Vec::new();
        for c in changes {
            if !seen.insert((c.index, c.field.as_str())) {
                return Err("清单重复指定同一法术字段".into());
            }
            let row = expected
                .iter_mut()
                .find(|r| r.index == c.index && r.spell == c.spell && r.item == c.item)
                .ok_or("法术物品身份或序号不符")?;
            let field = row
                .fields
                .iter_mut()
                .find(|f| f.name == c.field)
                .ok_or("该法术没有此参数")?;
            let span = self
                .offsets
                .get(&(row.index, field.name))
                .ok_or("不可编辑缺失、特殊或无法核对的字段")?;
            if field.value.as_deref() != Some(&c.before)
                || raw.get(span.clone()) != Some(c.before.as_bytes())
            {
                return Err("法术字段原值不符".into());
            }
            let next = number(&c.after, field.kind).ok_or("请按字段类型填写十进制数")?;
            if field.kind == "int" && next < 0.0 || Some(next) == number(&c.before, field.kind) {
                return Err("整数参数不可为负，且新值应与原值不同".into());
            }
            field.value = Some(c.after.clone());
            patches.push((span.clone(), c.after.clone()));
        }
        let updated = apply_checked(raw, patches)?;
        if parse(&updated)?.rows != expected {
            return Err("法术副本回读与预览不同".into());
        }
        Ok(updated)
    }
}
