//! Work from the original UTF-8 bytes. The temporary parser view can mask
//! legacy decorative XML comments, but no normalization reaches the copy.
use super::{Change, Quote, Result};
use crate::xml_copy::{apply_checked, view};
use roxmltree::{Document, Node};
use std::{collections::BTreeSet, ops::Range};

#[derive(Debug, PartialEq, Eq, Clone)]
pub(super) struct Row {
    pub id: String,
    pub quote: Quote,
    pub no_shop: bool,
}

fn nodes<'a, 'b>(doc: &'a Document<'b>) -> impl Iterator<Item = Node<'a, 'b>> {
    doc.descendants()
        .filter(|n| n.has_tag_name("resource") && n.tag_name().namespace().is_none())
}
fn value(node: Node<'_, '_>, key: &str, max: u32) -> Result<Option<u32>> {
    let Some(raw) = node.attribute(key) else {
        return Ok(None);
    };
    let number = raw.trim();
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("{key} 不是非负整数"));
    }
    let n = number.parse::<u32>().map_err(|e| e.to_string())?;
    if n > max {
        return Err(format!("{key} 超出范围"));
    }
    Ok(Some(n))
}
pub(super) fn rows(bytes: &[u8]) -> Result<Vec<Row>> {
    let (_, text) = view(bytes)?;
    let doc = Document::parse(&text).map_err(|e| e.to_string())?;
    nodes(&doc)
        .map(|node| {
            let id = node.attribute("name").unwrap_or("").trim();
            if id.is_empty()
                || id.len() > 512
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            {
                return Err("无法确认资源标识".into());
            }
            let no_shop = node
                .attribute("properties")
                .unwrap_or("")
                .split(',')
                .any(|v| match v.trim().split_once('=') {
                    None => v.trim().eq_ignore_ascii_case("no_shop"),
                    Some((k, value)) => {
                        k.trim().eq_ignore_ascii_case("no_shop")
                            && (value.trim().eq_ignore_ascii_case("true") || value.trim() == "1")
                    }
                });
            Ok(Row {
                id: id.into(),
                no_shop,
                quote: Quote {
                    price: value(node, "shop_cost", super::MAX_PRICE)?,
                    pack: value(node, "shop_count", super::MAX_PACK)?,
                },
            })
        })
        .collect()
}

pub(super) fn rewrite(bytes: &[u8], entries: &[Row], changes: &[&Change]) -> Result<Vec<u8>> {
    let (offset, text) = view(bytes)?;
    let doc = Document::parse(&text).map_err(|e| e.to_string())?;
    let all = nodes(&doc).collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let mut expected = entries.to_vec();
    let mut patches = Vec::<(Range<usize>, String)>::new();
    for c in changes {
        if !seen.insert(c.index) {
            return Err("同一资源条目重复选择".into());
        }
        let n = *all.get(c.index).ok_or("资源序号已变化")?;
        let row = expected.get_mut(c.index).ok_or("资源序号无效")?;
        if row.id != c.id
            || row.quote != c.before
            || c.before == c.after
            || n.attribute("name").map(str::trim) != Some(c.id.as_str())
        {
            return Err("资源序号、名称或原值不匹配，或未产生变更".into());
        }
        let mut additions = String::new();
        for (key, before, after, limit) in [
            ("shop_cost", c.before.price, c.after.price, super::MAX_PRICE),
            ("shop_count", c.before.pack, c.after.pack, super::MAX_PACK),
        ] {
            if before == after {
                continue;
            }
            let new = after
                .filter(|&n| n <= limit)
                .ok_or("目标值无效或超出范围")?;
            if let Some(attribute) = n.attribute_node(key) {
                let range = attribute.range_value();
                if text.get(range.clone()) != Some(attribute.value())
                    || !attribute.value().trim().bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(format!("无法逐字节核对 {key} 的原始数字"));
                }
                let raw = attribute.value();
                let start = range.start + offset + raw.len() - raw.trim_start().len();
                patches.push((start..start + raw.trim().len(), new.to_string()));
            } else {
                additions.push_str(&format!(" {key}=\"{new}\""));
            }
        }
        if !additions.is_empty() {
            let at = n.attribute_node("name").ok_or("缺少资源名")?.range().end + offset;
            patches.push((at..at, additions));
        }
        row.quote = c.after;
    }
    let next = apply_checked(bytes, patches)?;
    if rows(&next)? != expected {
        return Err("重新读取副本后有条目不符".into());
    }
    Ok(next)
}
