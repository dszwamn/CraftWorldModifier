//! One world snapshot for shop prices, pack sizes and inventory counts.
use crate::resource_catalog::ResourceMeta;
use ctw_game::Item;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

pub(super) struct Catalog {
    pub(super) world_session: Option<String>,
    pub(super) inventory_warning: Option<String>,
    pid: u32,
    prices: BTreeMap<String, Value>,
}

impl Catalog {
    pub(super) fn new(
        pid: u32,
        items: Vec<Item>,
        names: &HashMap<String, String>,
        categories: &HashMap<String, String>,
        metadata: &HashMap<String, ResourceMeta>,
    ) -> Self {
        let mut seen = std::collections::HashSet::new();
        let mut prices = BTreeMap::new();
        for item in items {
            let key = item.name_en.trim().to_lowercase();
            if key.is_empty() {
                continue;
            }
            // Duplicate slots cannot establish a single quantity or a reliable offer.
            if !seen.insert(key.clone()) {
                prices.remove(&key);
                continue;
            }
            if !(0..=100_000_000).contains(&item.shop_price)
                || !(0..=1_000_000).contains(&item.shop_qty)
            {
                continue;
            }
            let name = names.get(&key).unwrap_or(&item.name_en);
            let category = crate::resource_catalog::display_category(&key, name, categories, metadata);
            let (order, sequence) = metadata
                .get(&key)
                .map(|meta| (meta.order, meta.sequence))
                .unwrap_or((10_000_000, usize::MAX));
            prices.insert(
                key,
                json!({
                    "id":item.name_en,"name":name,"category":category,"index":item.index,
                    "price":item.shop_price,"pack":item.shop_qty,"stock":item.qty,
                    "_order":order,"_sequence":sequence
                }),
            );
        }
        Self {
            world_session: None,
            inventory_warning: None,
            pid,
            prices,
        }
    }

    pub(super) fn page(
        &self,
        query: Option<String>,
        category: Option<String>,
        page: Option<i32>,
        size: Option<i32>,
        all: bool,
    ) -> Value {
        let needle = query.as_deref().unwrap_or("").trim().to_lowercase();
        let category = category.as_deref().unwrap_or("").trim();
        let mut rows: Vec<_> = self
            .prices
            .iter()
            .filter(|(id, row)| {
                (needle.is_empty()
                    || id.contains(&needle)
                    || row["name"]
                        .as_str()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&needle))
                    && (category.is_empty() || row["category"] == category)
            })
            .map(|(_, row)| row)
            .collect();
        rows.sort_by(|left, right| {
            left["_order"]
                .as_i64()
                .unwrap_or(i64::MAX)
                .cmp(&right["_order"].as_i64().unwrap_or(i64::MAX))
                .then_with(|| {
                    left["_sequence"]
                        .as_u64()
                        .unwrap_or(u64::MAX)
                        .cmp(&right["_sequence"].as_u64().unwrap_or(u64::MAX))
                })
                .then_with(|| {
                    left["id"]
                        .as_str()
                        .unwrap_or("")
                        .cmp(right["id"].as_str().unwrap_or(""))
                })
        });
        let total = rows.len();
        let size = if all {
            total
        } else {
            size.unwrap_or(50).clamp(20, 160) as usize
        };
        let page = if all {
            0
        } else {
            page.unwrap_or(0).max(0) as usize
        };
        let start = page.saturating_mul(size).min(total);
        json!({"ok":true,"pid":self.pid,"world_session":self.world_session,"includes_unpriced":true,"total":total,"page":page,"page_size":size,
            "rows":&rows[start..start.saturating_add(size).min(total)],
            "inventory_warning":self.inventory_warning,
            "note":"售价或每包数量为零的商品也可重新设置。"})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(id: &str, qty: i32, price: i32) -> Item {
        Item {
            table: ctw_game::ItemTable {
                start: 0,
                count: 1,
                stride: 0x298,
            },
            index: 0,
            slot: 0,
            name_en: id.into(),
            qty,
            dec: 0,
            enc: 0,
            shop_qty: 4,
            shop_price: price,
        }
    }
    fn catalog(items: Vec<Item>) -> Catalog {
        Catalog::new(
            17,
            items,
            &HashMap::from([("ore".into(), "矿石".into())]),
            &HashMap::from([("ore".into(), "自选".into())]),
            &HashMap::new(),
        )
    }
    #[test]
    fn unpriced_items_remain_editable_without_reloading_inventory() {
        let mut free = item("Ore", 2, 0);
        free.shop_qty = 0;
        let data = catalog(vec![free, item("Stone", 4, 7)]);
        let page = data.page(None, None, None, None, true);
        assert_eq!(page["includes_unpriced"], true);
        assert_eq!(page["rows"][0]["price"], 0);
        assert_eq!(page["rows"][0]["pack"], 0);
        assert_eq!(page["rows"][0]["stock"], 2);
        assert_eq!(page["total"], 2);
    }
    #[test]
    fn invalid_or_ambiguous_item_names_do_not_target_other_rows() {
        let data = catalog(vec![
            item("Ore", 3, 11),
            item("ORE", 99, 18),
            item("ore", 0, 4),
            item("stone", 1, -1),
            item("wood", 2, 1),
        ]);
        let page = data.page(None, None, None, None, true);
        assert_eq!(page["total"], 1);
        assert_eq!(page["rows"][0]["id"], "wood");
    }
    #[test]
    fn catalog_full_search_filter_and_page_are_consistent() {
        let mut items: Vec<_> = (0..180).map(|n| item(&format!("a{n:03}"), 2, 9)).collect();
        items.push(item("Ore", 1, 10));
        let data = catalog(items);
        let first = data.page(None, None, None, None, false);
        assert_eq!(first["rows"].as_array().unwrap().len(), 50);
        let last = data.page(None, None, Some(3), None, false);
        let all = data.page(None, None, Some(2), None, true);
        assert_eq!(all["rows"].as_array().unwrap().len(), 181);
        assert_eq!(all["rows"][180], last["rows"][30]);
        assert_eq!(
            data.page(Some("矿".into()), Some("自选".into()), None, None, false)["total"],
            1
        );
        assert_eq!(
            data.page(Some("ORE".into()), None, None, None, true)["total"],
            1
        );
        assert_eq!(
            data.page(None, None, Some(i32::MAX), None, false)["rows"],
            json!([])
        );
    }
}
