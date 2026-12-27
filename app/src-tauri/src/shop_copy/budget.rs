//! Compare whole packs for the same demand. The cart, if supplied, is a
//! quoted snapshot. No request to a running game is made here.
use super::{
    files, reply, using_root, Change, Preview, Quote, Result, Source, MAX_PACK, MAX_PRICE,
    MAX_SOURCE,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CartLine {
    id: String,
    packs: u32,
    price: u32,
    pack: u32,
}

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Demand {
    Each { quantity: u32 },
    Cart { lines: Vec<CartLine> },
}

#[derive(Serialize, Debug, PartialEq, Eq)]
struct Estimate {
    packs: u64,
    items: u64,
    cost: u64,
}

fn estimate(quote: Quote, wanted: u64) -> Result<Estimate> {
    let (Some(price), Some(pack)) = (quote.price, quote.pack) else {
        return Err("未填写售价或包量".into());
    };
    if price == 0 || pack == 0 {
        return Err("售价或包量为零".into());
    }
    let packs = wanted.div_ceil(u64::from(pack));
    // Match the procurement cart limit. 4096 * 9999 * 10^8 is also
    // below the largest exact integer in the desktop renderer.
    if packs > 9999 {
        return Err("所需包数超过 9,999".into());
    }
    Ok(Estimate {
        packs,
        items: packs * u64::from(pack),
        cost: packs * u64::from(price),
    })
}

struct Item<'a> {
    file: &'a str,
    index: usize,
    before: Quote,
    after: Quote,
    no_shop: bool,
}

fn compare(root: &Path, document: &str, demand: Demand) -> Result<Value> {
    match &demand {
        Demand::Each { quantity } if !(1..=MAX_PACK).contains(quantity) => {
            return Err("每项需求应为 1 至 1,000,000 件".into());
        }
        Demand::Cart { lines } => {
            if lines.is_empty() || lines.len() > 200 {
                return Err("请选择 1 至 200 条采购记录".into());
            }
            let mut seen = BTreeSet::new();
            for row in lines {
                if row.id.is_empty()
                    || row.id.len() > 512
                    || !row
                        .id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
                    || !seen.insert(row.id.to_ascii_lowercase())
                    || !(1..=9999).contains(&row.packs)
                    || !(1..=MAX_PRICE).contains(&row.price)
                    || !(1..=MAX_PACK).contains(&row.pack)
                {
                    return Err("采购记录缺项、重复或超出范围".into());
                }
            }
        }
        _ => {}
    }
    let preview = Preview::import(root, document)?;
    let changes = &preview.document.project.changes;
    let edits = changes
        .iter()
        .map(|v| ((v.file.as_str(), v.index), v))
        .collect::<BTreeMap<_, _>>();
    let paths = files(root)?;
    let mut remaining = MAX_SOURCE;
    let mut by_id = BTreeMap::<String, Vec<Item>>::new();
    let mut observed = Vec::with_capacity(paths.len());
    let mut matched = 0usize;
    for (file, path) in &paths {
        let source = Source::load(root, path.clone(), &mut remaining)?;
        observed.push((path, source.original.len(), source.hash.clone()));
        for (index, row) in source.entries.iter().enumerate() {
            let change = edits.get(&(file.as_str(), index)).copied();
            if let Some(c) = change {
                if c.file_revision != source.hash || c.id != row.id || c.before != row.quote {
                    return Err("资源已更新，请重新核对清单".into());
                }
                matched += 1;
            }
            let entries = by_id.entry(row.id.to_ascii_lowercase()).or_default();
            entries.push(Item {
                file,
                index,
                before: row.quote,
                after: change.map_or(row.quote, |v| v.after),
                no_shop: row.no_shop,
            });
        }
    }
    if matched != changes.len() || paths != files(root)? {
        return Err("资源目录已变化，请重新核对清单".into());
    }
    let mut result = vec![];
    let (mut old, mut new, mut excluded) = (0u64, 0u64, 0usize);
    let mut add =
        |id: &str, qty: u64, item: Option<&Item>, quoted: Option<Quote>, multiple: bool| {
            let calculate = || -> Result<(Estimate, Estimate)> {
                if multiple && quoted.is_some() {
                    return Err("同名来源不唯一".into());
                }
                let entry = item.ok_or("未找到资源")?;
                if entry.no_shop {
                    return Err("含 no_shop 标记".into());
                }
                if quoted.is_some_and(|s| s != entry.before) {
                    return Err("采购报价与原文件不同".into());
                }
                let a = estimate(entry.before, qty).map_err(|why| format!("原文件{why}"))?;
                let b = estimate(entry.after, qty).map_err(|why| format!("副本{why}"))?;
                Ok((a, b))
            };
            let mut line = json!({"id":id,"quantity":qty, "file":item.map(|s|s.file),
            "index":item.map(|s|s.index),"duplicate":multiple});
            match calculate() {
                Ok((a, b)) => {
                    old += a.cost;
                    new += b.cost;
                    line["before"] = json!(a);
                    line["after"] = json!(b);
                }
                Err(why) => {
                    excluded += 1;
                    line["reason"] = json!(why);
                }
            }
            result.push(line);
        };
    let mode = match demand {
        Demand::Each { quantity } => {
            for Change {
                file, index, id, ..
            } in changes
            {
                let matches = by_id
                    .get(&id.to_ascii_lowercase())
                    .ok_or("清单条目已不存在")?;
                let item = matches
                    .iter()
                    .find(|s| s.file == file && s.index == *index)
                    .ok_or("清单来源不符")?;
                add(id, quantity.into(), Some(item), None, matches.len() > 1);
            }
            "each"
        }
        Demand::Cart { lines } => {
            for row in lines {
                let matches = by_id
                    .get(&row.id.to_ascii_lowercase())
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let quote = Quote {
                    price: Some(row.price),
                    pack: Some(row.pack),
                };
                let qty = u64::from(row.packs) * u64::from(row.pack);
                add(
                    &row.id,
                    qty,
                    if matches.len() == 1 {
                        matches.first()
                    } else {
                        None
                    },
                    Some(quote),
                    matches.len() > 1,
                );
            }
            "cart"
        }
    };
    // An untouched XML can still introduce an ambiguous source for a cart
    // line. Recheck the entire catalog, not only the edited files.
    for (path, size, expected) in observed {
        if super::digest(&super::read(root, path, size)?) != expected {
            return Err("试算期间资源已更新，请重新核对清单".into());
        }
    }
    Ok(
        json!({"ok":true,"read_only":true,"revision":preview.document.revision,
        "mode":mode, "rows":result,"excluded":excluded,"comparable":result.len()-excluded,
        "before":old,"after":new,"complete":excluded==0}),
    )
}

#[tauri::command(async)]
pub(crate) fn compare_shop_copy_budget(document: String, demand: Demand) -> Value {
    reply(using_root(|root| compare(root, &document, demand)))
}

#[cfg(test)]
mod tests;
