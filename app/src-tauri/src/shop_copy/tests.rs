use super::*;

#[test]
fn shop_flags_accept_explicit_true_and_standalone_properties_only() {
    let rows = xml::rows(
        br#"<root>
        <resource name="a" properties="food,no_shop"/>
        <resource name="b" properties="no_shop=true, equip"/>
        <resource name="c" properties=" abc, NO_SHOP = TRUE "/>
        <resource name="d" properties="no_shop=1"/>
        <resource name="e" properties="no_shop=false"/>
        <resource name="f" properties="no_shop=0"/>
        <resource name="g" properties="not_no_shop,shop=no_shop"/>
        <resource name="h" properties="no_shop=true,no_shop"/>
    </root>"#,
    )
    .unwrap();
    assert_eq!(
        rows.iter().map(|r| r.no_shop).collect::<Vec<_>>(),
        [true, true, true, true, false, false, false, true]
    );
}

fn change(file: &str, s: &Source, index: usize) -> Change {
    let row = &s.entries[index];
    let before = row.quote;
    let after = Quote {
        price: Some((before.price.unwrap_or(0) + 1) % 13),
        pack: Some((before.pack.unwrap_or(0) + 1) % 9),
    };
    Change {
        file: file.into(),
        index,
        id: row.id.clone(),
        file_revision: s.hash.clone(),
        before,
        after,
    }
}

fn example(root: &Path) -> Vec<Change> {
    let data = root.join("data");
    let extra = root.join("mods/测试/data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&extra).unwrap();
    let file = "craft_resources.xml";
    let text = concat!(
        "\u{feff}<root>\r\n<!------ 商品 ------>\r\n",
        "<resource name='ore' shop_count = ' 04 ' shop_cost=\"3\" />\r\n",
        "<!-- <resource name='ore' shop_count='7' shop_cost='8'/> -->",
        "<![CDATA[<resource name='fake'/>]]>",
        "<resource name='ore' properties='food,no_shop'/>",
        "<resource name='gem' shop_cost='1' note='shop_cost=5'></resource></root>"
    );
    fs::write(data.join(file), text.as_bytes()).unwrap();
    fs::write(
        extra.join(file),
        b"<root><resource name='ore' shop_cost='0' shop_count='0'/></root>",
    )
    .unwrap();
    let mut list = vec![];
    let mut remaining = MAX_SOURCE;
    for (file, path) in files(root).unwrap() {
        let s = Source::load(root, path, &mut remaining).unwrap();
        list.extend((0..s.entries.len()).map(|i| change(&file, &s, i)));
    }
    list
}

#[test]
fn multiple_sources_and_duplicate_names_preserve_comment_cdata_bom_and_missing_fields() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut all = example(root);
    assert_eq!(all.len(), 4);
    assert_eq!(
        all[1].before,
        Quote {
            price: None,
            pack: None
        }
    );
    assert_eq!(
        all[3].before,
        Quote {
            price: Some(0),
            pack: Some(0)
        }
    );
    all[1].after.pack = None;
    all[2].after.price = all[2].before.price;
    let p = Preview::build(root, all.clone()).unwrap();
    let src = &p.outputs[0];
    let expected = std::str::from_utf8(&src.source.original)
        .unwrap()
        .replace(
            "shop_count = ' 04 ' shop_cost=\"3\"",
            "shop_count = ' 5 ' shop_cost=\"4\"",
        )
        .replace(
            "name='ore' properties",
            "name='ore' shop_cost=\"1\" properties",
        )
        .replace(
            "name='gem' shop_cost",
            "name='gem' shop_count=\"1\" shop_cost",
        );
    assert_eq!(src.updated, expected.as_bytes());
    assert_eq!(p.document.project.fields, 6);
    assert!(src.source.entries[1].no_shop);
    let only = Preview::build(root, vec![all[1].clone()]).unwrap();
    let unselected = std::str::from_utf8(&src.source.original).unwrap().replace(
        "name='ore' properties",
        "name='ore' shop_cost=\"1\" properties",
    );
    assert_eq!(only.outputs[0].updated, unselected.as_bytes());
    let raw = serde_json::to_string(&p.document).unwrap();
    assert_eq!(Preview::import(root, &raw).unwrap().document, p.document);
    assert!(Preview::import(root, &raw.replace("\"fields\":6", "\"fields\":4")).is_err());
}

#[test]
fn copy_rejects_wrong_names_paths_stale_revisions_and_invalid_values() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("source");
    let all = example(&root);
    let x = all[0].clone();
    assert!(Preview::build(&root, vec![x.clone(), x.clone()]).is_err());
    for v in [
        Change {
            index: 99,
            ..x.clone()
        },
        Change {
            id: "other".into(),
            ..x.clone()
        },
        Change {
            file: "../other.xml".into(),
            ..x.clone()
        },
        Change {
            file_revision: "a".repeat(64),
            ..x.clone()
        },
        Change {
            after: x.before,
            ..x.clone()
        },
        Change {
            before: x.after,
            ..x.clone()
        },
        Change {
            after: Quote {
                price: None,
                pack: Some(1),
            },
            ..x.clone()
        },
        Change {
            after: Quote {
                price: Some(MAX_PRICE + 1),
                pack: None,
            },
            ..x.clone()
        },
        Change {
            after: Quote {
                price: Some(1),
                pack: Some(MAX_PACK + 1),
            },
            ..x.clone()
        },
    ] {
        assert!(Preview::build(&root, vec![v]).is_err())
    }
    for bad in [
        "<root><resource name='a' shop_count='-1'/></root>",
        "<resource name='a' shop_cost='NaN'/>",
        "<resource name='a' shop_count='1' shop_count='2'/>",
        "<bad><resource name='a'/>",
        "<root><!-- text</root>",
    ] {
        assert!(xml::rows(bad.as_bytes()).is_err(), "{bad}");
    }
    let p = Preview::build(&root, all.clone()).unwrap();
    let dest = tmp.path().join("out");
    let rev = &p.document.revision;
    assert!(p.publish(&root, rev, &root.join("out"), vec![]).is_err());
    assert!(p.publish(&root, "wrong", &dest, vec![]).is_err());
    assert!(!dest.exists());
    let out = p.publish(&root, rev, &dest, vec![]).unwrap();
    let folder = Path::new(out["folder"].as_str().unwrap());
    assert!(verify(&root, folder, rev).is_ok());
    assert!(verify(&root, folder, "older").is_err());
    let extra = folder.join("extra");
    fs::create_dir(&extra).unwrap();
    assert!(verify(&root, folder, rev).is_err());
    fs::remove_dir(&extra).unwrap();
    for item in &p.outputs {
        let path = folder.join(&item.source.relative);
        fs::remove_file(&path).unwrap();
        assert!(verify(&root, folder, rev).is_err());
        let mut tampered = item.updated.clone();
        tampered[0] ^= 1;
        fs::write(&path, tampered).unwrap();
        assert!(verify(&root, folder, rev).is_err());
        fs::write(&path, &item.updated).unwrap();
        assert!(verify(&root, folder, rev).is_ok());
    }
    fs::write(root.join(&x.file), b"<root/>").unwrap();
    assert!(Preview::build(&root, all).is_err());
    assert!(p.publish(&root, rev, &dest, vec![]).is_err());
    assert!(verify(&root, folder, rev).is_err());
    assert_eq!(fs::read_dir(dest).unwrap().count(), 1);
}

#[test]
fn installed_price_files_rebuild_and_reverse_when_configured() {
    let Some(root) = std::env::var_os("CTW_EQUIPMENT_ROOT") else {
        return;
    };
    let root = Path::new(&root);
    let catalog = catalog(root).unwrap();
    let mut remaining = MAX_SOURCE;
    let mut all = vec![];
    let mut subset = vec![];
    let mut counts = [0usize; 5];
    for (file, path) in files(root).unwrap() {
        let source = Source::load(root, path, &mut remaining).unwrap();
        for (i, row) in source.entries.iter().enumerate() {
            counts[0] += 1;
            counts[1] += usize::from(row.no_shop);
            counts[2] += usize::from(row.quote.price.is_none());
            counts[3] += usize::from(row.quote.pack.is_none());
            counts[4] += usize::from(row.quote.price == Some(0) || row.quote.pack == Some(0));
            let entry = change(&file, &source, i);
            if i == 0 || i + 1 == source.entries.len() {
                subset.push(entry.clone())
            }
            all.push(entry);
        }
    }
    eprintln!("resource shop files={}, unique={}, duplicates={}, [total, no_shop, missing cost, missing pack, zero] = {counts:?}",catalog["files"],catalog["unique"],catalog["duplicates"]);
    assert_eq!(catalog["total"], all.len());
    assert!(all.len() >= 2300);
    let tmp = tempfile::tempdir().unwrap();
    for chosen in [subset, all] {
        let preview = Preview::build(root, chosen.clone()).unwrap();
        let rev = &preview.document.revision;
        let result = preview
            .publish(root, rev, &tmp.path().join("out"), vec![])
            .unwrap();
        let folder = Path::new(result["folder"].as_str().unwrap());
        let actual = verify(root, folder, rev).unwrap();
        assert_eq!(actual, preview.summary());
        assert_eq!(actual["entries"], chosen.len());
        for x in &preview.outputs {
            assert_eq!(
                fs::read(root.join(&x.source.relative)).unwrap(),
                x.source.original
            );
            let after = xml::rows(&fs::read(folder.join(&x.source.relative)).unwrap()).unwrap();
            let file = x.source.relative.to_str().unwrap().replace('\\', "/");
            let changed = chosen
                .iter()
                .filter(|c| c.file == file)
                .map(|c| (c.index, c.after))
                .collect::<BTreeMap<_, _>>();
            for (i, (r, new)) in x.source.entries.iter().zip(after).enumerate() {
                assert_eq!(r.id, new.id);
                assert_eq!(r.no_shop, new.no_shop);
                assert_eq!(new.quote, changed.get(&i).copied().unwrap_or(r.quote));
            }
        }
        eprintln!("shop XML verification {actual}");
    }
}

#[test]
#[ignore = "Read only. Compare local XML and a single observed shop, without applying changes"]
fn compare_current_catalog_with_disk() {
    let game = crate::procurement_snapshot()
        .unwrap()
        .page(None, None, None, None, true);
    let disk = catalog(&crate::local_data::file_root().unwrap()).unwrap();
    let mut definitions = BTreeMap::<String, Vec<&Value>>::new();
    for row in disk["rows"].as_array().unwrap() {
        definitions
            .entry(row["id"].as_str().unwrap().to_lowercase())
            .or_default()
            .push(row);
    }
    let mut result = [0usize; 6];
    for entry in game["rows"].as_array().unwrap() {
        let id = entry["id"].as_str().unwrap().to_lowercase();
        let Some(rows) = definitions.get(&id) else {
            result[0] += 1;
            continue;
        };
        let [row] = rows.as_slice() else {
            result[1] += 1;
            continue;
        };
        result[5] += usize::from(row["no_shop"] == true);
        let quote = &row["before"];
        if quote["price"].is_null() || quote["pack"].is_null() {
            result[2] += 1
        } else if quote["price"] == entry["price"] && quote["pack"] == entry["pack"] {
            result[3] += 1
        } else {
            result[4] += 1
        }
    }
    eprintln!("observed offers={} disk={} [missing id, multiple, incomplete, equal, different, unique no_shop] {result:?}",game["total"],disk["total"]);
    assert_eq!(game["total"], result[..5].iter().sum::<usize>());
    assert!(result[3] > 0);
}

#[test]
fn malformed_mod_does_not_hide_base_goods_or_admit_an_invalid_copy() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let base = root.join("data");
    let pack = root.join("mods/bad/data");
    fs::create_dir_all(&base).unwrap();
    fs::create_dir_all(&pack).unwrap();
    let ok = "<root><resource name='库:木材.1' shop_count='3' shop_cost='2'/></root>";
    let bad = "<root><resource name='wood' shop_count='NaN'/></root>";
    fs::write(base.join("craft_resources.xml"), ok).unwrap();
    fs::write(pack.join("craft_resources.xml"), bad).unwrap();
    let view = catalog(root).unwrap();
    assert_eq!(view["files"], 1);
    assert_eq!(view["total"], 1);
    assert_eq!(view["rows"][0]["id"], "库:木材.1");
    assert_eq!(
        view["skipped_files"][0],
        "mods/bad/data/craft_resources.xml"
    );
    assert!(Source::load(
        root,
        PathBuf::from("mods/bad/data/craft_resources.xml"),
        &mut 8192
    )
    .is_err());
    fs::remove_file(base.join("craft_resources.xml")).unwrap();
    assert!(catalog(root).is_err());
}
