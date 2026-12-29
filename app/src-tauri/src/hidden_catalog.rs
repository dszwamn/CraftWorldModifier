//! Join visibility, pack price and the current world's inventory only
//! after verifying the resource identity. A hidden row can have stock.
use ctw_game::Item;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Only numeric examples go into the UI. Do not expose addresses or arbitrary
/// bytes from rejected rows in a warning or a troubleshooting report.
pub(super) fn warning(scan: &ctw_game::InventoryRead) -> Option<String> {
    if scan.skipped() == 0 {
        return None;
    }
    let reasons = [
        ("编号不符", scan.invalid_index),
        ("名称不可识别", scan.invalid_name),
        ("同名冲突", scan.duplicate_name),
        ("数量不可读", scan.unreadable_quantity),
    ]
    .into_iter()
    .filter(|(_, n)| *n != 0)
    .map(|(why, n)| format!("{why} {n} 项"))
    .collect::<Vec<_>>()
    .join("、");
    let examples = scan
        .examples
        .iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join("、");
    Some(format!(
        "已读取 {} / {} 个资源槽，跳过 {} 项（{reasons}）。涉及编号 {examples}{}。跳过的物品不会被修改。加载模组或切换世界后请刷新。",
        scan.items.len(), scan.table.count, scan.skipped(),
        if scan.skipped() > scan.examples.len() { " 等" } else { "" }
    ))
}

pub(super) fn snapshot<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    image: Option<&str>,
    pid: u32,
    table: (u32, u32, u32),
    names: &HashMap<String, String>,
    with_inventory: bool,
) -> Result<Value, String> {
    let scan = game.read_inventory(image)?;
    let (begin, _, count) = table;
    if scan.table.start != begin || scan.table.count != count {
        return Err("读取期间本局资源目录发生变化，请刷新".into());
    }
    let mut rows = Vec::new();
    let mut unreadable = 0;
    for item in &scan.items {
        if item.shop_qty <= 0 {
            continue;
        }
        match game
            .peek_bytes(item.slot + game.reads.shop - 4, 1)
            .as_deref()
        {
            Some([0]) => {}
            Some([1]) => continue,
            _ => {
                unreadable += 1;
                continue;
            }
        }
        let id = &item.name_en;
        let name = names.get(&id.to_lowercase()).unwrap_or(id);
        rows.push(json!({"index":item.index,"id":id,"name":name,"shop_count":item.shop_qty}));
    }
    let mut view = json!({
        "ok":true,"total":count,"hidden_count":rows.len(),"pid":pid,"rows":rows,
        "skipped":scan.skipped(),"inventory_warning":warning(&scan),"unknown_visibility":unreadable,
        "note":"显示本局标记为隐藏且有每包数量的资源。标价不能证明商店当前有货。"
    });
    if with_inventory {
        enrich(&mut view, Ok(scan.items), begin, game.reads.resource_size);
    }
    Ok(view)
}

/// Joins two independently refreshed views without publishing more slot data.
/// Ignore stock changes, but invalidate the view on a replaced catalog.
pub(super) fn catalog_token(pid: u32, items: &[Item]) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(pid.to_le_bytes());
    let table = items.first()?.table;
    h.update(table.start.to_le_bytes());
    h.update(table.count.to_le_bytes());
    h.update(table.stride.to_le_bytes());
    let mut previous = -1;
    for item in items {
        if item.table != table
            || item.index <= previous
            || table.slot(item.index) != Some(item.slot)
            || item.name_en.is_empty()
        {
            return None;
        }
        previous = item.index;
        h.update(item.index.to_le_bytes());
        h.update(item.name_en.as_bytes());
        h.update([0u8]);
    }
    Some(format!("{:x}", h.finalize()))
}

pub(super) fn enrich(data: &mut Value, items: Result<Vec<Item>, String>, base: u32, stride: u32) {
    let items = match items {
        Ok(items) => items,
        Err(e) => {
            data["inventory_error"] = json!(e);
            vec![]
        }
    };
    if let Some(pid) = data["pid"].as_u64().and_then(|id| u32::try_from(id).ok()) {
        if items.first().is_some_and(|item| {
            item.table.start == base
                && item.table.stride == stride
                && data["total"] == item.table.count
        }) {
            data["catalog_token"] = json!(catalog_token(pid, &items));
        }
    }
    let mut found = HashMap::new();
    for item in &items {
        // Never infer a unique quantity from a duplicated display ID.
        let id = item.name_en.to_ascii_lowercase();
        if found.insert(id.clone(), Some(item)).is_some() {
            found.insert(id, None);
        }
    }
    let mut counts = [0; 4];
    let Some(rows) = data["rows"].as_array_mut() else {
        return;
    };
    for row in rows {
        let item = row["id"]
            .as_str()
            .and_then(|id| found.get(&id.to_ascii_lowercase()))
            .copied()
            .flatten()
            .filter(|item| {
                item.index >= 0
                    && row["index"] == item.index
                    && row["id"] == item.name_en
                    && row["shop_count"] == item.shop_qty
                    && (item.index as u32)
                        .checked_mul(stride)
                        .and_then(|d| base.checked_add(d))
                        == Some(item.slot)
            });
        // read_items presents a negative quantity as zero. For a comparison
        // keep that distinct from an observed, confirmed empty inventory.
        let qty = item
            .filter(|it| (it.enc ^ it.dec) == it.qty && (0..=2_000_000_000).contains(&it.qty))
            .map(|it| it.qty);
        let price = item
            .filter(|it| {
                (1..=100_000_000).contains(&it.shop_price) && (1..=1_000_000).contains(&it.shop_qty)
            })
            .map(|it| it.shop_price);
        row["stock"] = json!(qty);
        row["price"] = json!(price);
        if let Some(item) = item.filter(|_| qty == Some(0)) {
            row["category"] = json!(crate::categorize_item(
                &item.name_en,
                row["name"].as_str().unwrap_or("")
            ));
        }
        counts[match qty {
            Some(0) => 1,
            Some(_) => 0,
            None => 2,
        }] += 1;
        counts[3] += usize::from(price.is_some());
    }
    data["inventory_summary"] =
        json!({"stocked":counts[0],"empty":counts[1],"unknown":counts[2],"priced":counts[3]});
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(i: i32, qty: i32) -> Item {
        Item {
            table: ctw_game::ItemTable {
                start: 100,
                count: 9,
                stride: 8,
            },
            index: i,
            slot: 100 + 8 * i as u32,
            name_en: format!("item_{i}"),
            qty,
            dec: 5,
            enc: 5 ^ qty,
            shop_qty: 2,
            shop_price: 9,
        }
    }
    fn data() -> Value {
        let rows: Vec<_> = (0..9)
            .map(|i| json!({"index":i,"id":format!("item_{i}"),"shop_count":2}))
            .collect();
        json!({"rows":rows})
    }
    #[test]
    fn temporary_visibility_follows_catalog_identity_not_stock() {
        let mut items = (0..9).map(|i| sample(i, i)).collect::<Vec<_>>();
        let mut view = data();
        view["pid"] = json!(42);
        view["total"] = json!(9);
        enrich(&mut view, Ok(items.clone()), 100, 8);
        let token = catalog_token(42, &items).unwrap();
        assert_eq!(view["catalog_token"], token);
        assert!(view["rows"][0]["category"].is_string());
        assert!(view["rows"][1]["category"].is_null());
        items[3].qty = 100;
        assert_eq!(catalog_token(42, &items).as_deref(), Some(token.as_str()));
        assert_ne!(catalog_token(43, &items).unwrap(), token);
        items[0].slot += 16;
        assert!(catalog_token(42, &items).is_none());
        items[0].slot -= 16;
        items[4].name_en = "other".into();
        assert_ne!(catalog_token(42, &items).unwrap(), token);
        items[4].index = 0;
        assert!(catalog_token(42, &items).is_none());
    }
    #[test]
    fn partial_reads_and_ambiguous_links_are_not_empty_stock() {
        let mut data = data();
        let mut items = (0..9).map(|i| sample(i, i)).collect::<Vec<_>>();
        items[2].shop_price = 0;
        items[3].slot += 8;
        items[4].index = 5;
        items[5].name_en = "ITEM_5".into();
        items[6].shop_qty = 3;
        items[7].qty = 0;
        items[7].enc = 5 ^ (-1);
        let mut duplicate = sample(8, 8);
        duplicate.name_en = "ITEM_8".into();
        items.push(duplicate);
        enrich(&mut data, Ok(items), 100, 8);
        let r = data["rows"].as_array().unwrap();
        assert_eq!(r[0]["stock"], 0);
        assert_eq!(r[1]["stock"], 1);
        assert_eq!(r[2]["stock"], 2);
        assert!(r[2]["price"].is_null());
        for i in 3..9 {
            assert!(r[i]["stock"].is_null());
        }
        assert_eq!(r[7]["price"], 9);
        assert_eq!(
            data["inventory_summary"],
            json!({"stocked":2,"empty":1,"unknown":6,"priced":3})
        );
    }
    #[test]
    fn inventory_failure_keeps_the_visibility_and_pack_list() {
        let mut data = data();
        enrich(&mut data, Err("not loaded".into()), 100, 8);
        assert_eq!(data["inventory_summary"]["unknown"], 9);
        assert_eq!(data["rows"][2]["id"], "item_2");
        assert_eq!(data["rows"][2]["shop_count"], 2);
        assert_eq!(data["inventory_error"], "not loaded");
    }
}
