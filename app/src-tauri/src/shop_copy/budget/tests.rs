use super::*;
use crate::shop_copy::catalog;
use std::fs;

fn example() -> (tempfile::TempDir, String) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("data")).unwrap();
    fs::write(
        root.join("data/craft_resources.xml"),
        br#"<root>
       <resource name="metal" shop_count="4" shop_cost="11"/>
       <resource name="rock" shop_count="2" shop_cost="3"/>
       <resource name="ROCK" shop_count="1" shop_cost="8"/>
       <resource name="leaf" shop_count="1" shop_cost="2" properties="food, no_shop"/>
       <resource name="egg" shop_count="2"/>
       <resource name="cloth" shop_count="2" shop_cost="0"/>
       <resource name="wood" shop_count="10" shop_cost="75"/>
    </root>"#,
    )
    .unwrap();
    let rows = catalog(root).unwrap();
    let changes = rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .take(6)
        .map(|r| Change {
            file: r["file"].as_str().unwrap().into(),
            index: r["index"].as_u64().unwrap() as usize,
            id: r["id"].as_str().unwrap().into(),
            file_revision: r["file_revision"].as_str().unwrap().into(),
            before: serde_json::from_value(r["before"].clone()).unwrap(),
            after: Quote {
                price: Some(8),
                pack: Some(3),
            },
        })
        .collect();
    let doc = Preview::build(root, changes).unwrap().document;
    (temp, serde_json::to_string(&doc).unwrap())
}

fn line(id: &str, packs: u32, price: u32, pack: u32) -> CartLine {
    CartLine {
        id: id.into(),
        packs,
        price,
        pack,
    }
}

#[test]
fn each_uses_the_specific_source_and_shows_only_comparable_subtotals() {
    let (temp, doc) = example();
    let b = compare(temp.path(), &doc, Demand::Each { quantity: 7 }).unwrap();
    assert_eq!(b["mode"], "each");
    assert_eq!(b["excluded"], 3);
    assert_eq!(b["comparable"], 3);
    assert_eq!(b["complete"], false);
    assert_eq!(b["before"], 22 + 12 + 56);
    assert_eq!(b["after"], 24 * 3);
    assert_eq!(
        b["rows"][0]["before"],
        json!({"packs":2,"items":8,"cost":22})
    );
    assert_eq!(
        b["rows"][0]["after"],
        json!({"packs":3,"items":9,"cost":24})
    );
    for n in [1, 2] {
        assert_eq!(b["rows"][n]["duplicate"], true);
    }
    for (n, label) in [(3, "no_shop"), (4, "未填写"), (5, "为零")] {
        assert!(b["rows"][n]["reason"].as_str().unwrap().contains(label));
        assert!(b["rows"][n].get("after").is_none());
    }
}

#[test]
fn cart_requotes_the_original_quantity_and_refuses_ambiguous_entries() {
    let (temp, doc) = example();
    let demand = Demand::Cart {
        lines: vec![line("METAL", 3, 11, 4), line("wood", 1, 75, 10)],
    };
    let b = compare(temp.path(), &doc, demand).unwrap();
    assert_eq!(b["complete"], true);
    assert_eq!(b["rows"][0]["quantity"], 12);
    assert_eq!(b["rows"][0]["after"]["packs"], 4);
    assert_eq!(b["before"], 108);
    assert_eq!(b["after"], 107);
    let demand = Demand::Cart {
        lines: vec![
            line("Rock", 1, 3, 2),
            line("leaf", 1, 2, 1),
            line("gone", 3, 2, 1),
            line("metal", 3, 10, 4),
        ],
    };
    let b = compare(temp.path(), &doc, demand).unwrap();
    assert_eq!(b["complete"], false);
    assert_eq!(b["excluded"], 4);
    for (n, reason) in [
        "同名来源不唯一",
        "含 no_shop 标记",
        "未找到资源",
        "采购报价与原文件不同",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(b["rows"][n]["reason"], reason);
    }
}

#[test]
fn refuse_changed_xml_invalid_or_oversized_requests() {
    let (temp, doc) = example();
    let root = temp.path();
    for quantity in [0, MAX_PACK + 1] {
        assert!(compare(root, &doc, Demand::Each { quantity }).is_err());
    }
    for lines in [
        vec![],
        vec![line("A", 1, 1, 1), line("a", 1, 2, 3)],
        vec![line("a", 10000, 1, 1)],
        vec![line("a", 0, 1, 1)],
        vec![line("a", 1, 0, 1)],
        vec![line("a", 1, 1, 0)],
        vec![line("a b", 1, 1, 1)],
        (0..201).map(|n| line(&format!("n{n}"), 1, 1, 1)).collect(),
    ] {
        assert!(compare(root, &doc, Demand::Cart { lines }).is_err());
    }
    let limit = Quote {
        price: Some(MAX_PRICE),
        pack: Some(MAX_PACK),
    };
    assert_eq!(
        estimate(limit, 9_999_000_000).unwrap(),
        Estimate {
            packs: 9999,
            items: 9_999_000_000,
            cost: 999_900_000_000
        }
    );
    assert!(estimate(limit, 9_999_000_001).is_err());
    let result = compare(root, &doc, Demand::Each { quantity: MAX_PACK }).unwrap();
    assert_eq!(result["comparable"], 0);
    fs::write(root.join("data/craft_resources.xml"), b"<changed/>").unwrap();
    assert!(compare(root, &doc, Demand::Each { quantity: 5 }).is_err());
}

#[test]
fn installed_catalog_budget_when_configured() {
    let Some(root) = std::env::var_os("CTW_EQUIPMENT_ROOT") else {
        return;
    };
    let root = Path::new(&root);
    let source = catalog(root).unwrap();
    let mut changes = Vec::new();
    let (mut total, mut after, mut excluded) = (0u64, 0u64, 0u64);
    let mut lines = Vec::new();
    let mut ids = BTreeMap::new();
    let rows = source["rows"].as_array().unwrap();
    for r in rows {
        *ids.entry(r["id"].as_str().unwrap().to_ascii_lowercase())
            .or_insert(0) += 1;
    }
    for r in rows {
        let id = r["id"].as_str().unwrap();
        let before: Quote = serde_json::from_value(r["before"].clone()).unwrap();
        let updated = Quote {
            price: Some(if before.price == Some(7) { 8 } else { 7 }),
            pack: Some(3),
        };
        changes.push(Change {
            file: r["file"].as_str().unwrap().into(),
            file_revision: r["file_revision"].as_str().unwrap().into(),
            id: id.into(),
            index: r["index"].as_u64().unwrap() as usize,
            before,
            after: updated,
        });
        match (before.price, before.pack) {
            (Some(price), Some(pack)) if price > 0 && pack > 0 && r["no_shop"] == false => {
                total += u64::from((17 + pack - 1) / pack) * u64::from(price);
                after += 6 * u64::from(updated.price.unwrap());
                if lines.len() < 200 && ids[&id.to_ascii_lowercase()] == 1 && pack <= 9999 {
                    lines.push(line(id, 3, price, pack));
                }
            }
            _ => excluded += 1,
        }
    }
    let doc = serde_json::to_string(&Preview::build(root, changes).unwrap().document).unwrap();
    let b = compare(root, &doc, Demand::Each { quantity: 17 }).unwrap();
    assert_eq!(b["before"], total);
    assert_eq!(b["after"], after);
    assert_eq!(b["excluded"], excluded);
    let n = lines.len();
    let subtotal: u64 = lines.iter().map(|l| u64::from(l.price) * 3).sum();
    let revised: u64 = lines
        .iter()
        .map(|l| u64::from(l.pack) * if l.price == 7 { 8 } else { 7 })
        .sum();
    let cart = compare(root, &doc, Demand::Cart { lines }).unwrap();
    assert_eq!(cart["before"], subtotal);
    assert_eq!(cart["after"], revised);
    assert_eq!(cart["complete"], true);
    assert_eq!(n, 200);
    eprintln!("budget sample: {} records, {} excluded, {} comparable, cost {} -> {}. Cart fixture: {n} entries, {subtotal} -> {revised}",rows.len(),excluded,b["comparable"],total,after);
}
