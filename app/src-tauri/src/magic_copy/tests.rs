use super::*;

fn change(row: &Value, field: &str, after: impl Into<String>) -> Change {
    let entry = row["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == field)
        .unwrap();
    Change {
        file: row["file"].as_str().unwrap().into(),
        file_revision: row["file_revision"].as_str().unwrap().into(),
        index: row["index"].as_u64().unwrap() as usize,
        item: row["item"].as_str().unwrap().into(),
        spell: row["spell"].as_str().unwrap().into(),
        field: field.into(),
        before: entry["value"].as_str().unwrap_or("").into(),
        after: after.into(),
    }
}

const SAMPLE:&str=concat!(
    "\u{feff}<root>\r\n<!------ 法术 ------>\r\n",
    "<!-- <item name='fake' properties='magic,magic_fireball,healt=7'/> -->",
    "<![CDATA[<item name='fake' properties='magic,magic_fireball,healt=-1.8'/>]]>\r\n",
    "<item name='other' properties='magic_fireball,healt=-1.8'/>",
    "<item name='spell' properties='magic, magic_fireball, healt = -1.8 ,other=3,count=5,radius=02'/>",
    "<item name='spell' properties='magic,magic_fireball,healt=-1.8,count=4,count=5,radius=2e3'/>",
    "<item name='portal' properties='magic,magic_portal,time=-1,radius=1'/>",
    "<item name='escaped' properties='magic,magic_light,time=&#51;,radius=1'/>",
    "<item name='unknown' properties='magic,magic_new,time=75'/>",
    "</root>\r\n"
);

fn fixture(root: &Path) -> Value {
    fs::create_dir_all(root.join("data")).unwrap();
    fs::create_dir_all(root.join("mods/测试/data")).unwrap();
    fs::write(root.join("data/items.xml"), SAMPLE).unwrap();
    fs::write(root.join("data/items_test.xml"), "ignored").unwrap();
    fs::write(
        root.join("mods/测试/data/items_4.xml"),
        "<root><item name='spell' properties='magic,magic_fireball,healt=-1.8,count=2'/></root>",
    )
    .unwrap();
    catalog(root).unwrap()
}

#[test]
fn precise_ranges_preserve_alternate_items_spacing_comments_cdata_and_bom() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let cat = fixture(root);
    assert_eq!(cat["files"], 2);
    assert_eq!(cat["spells"], 3);
    assert_eq!(cat["entries"], 5);
    let r = &cat["rows"];
    assert_eq!(r[0]["index"], 1);
    assert_eq!(r[1]["item"], r[0]["item"]);
    let p = Preview::build(
        root,
        vec![
            change(&r[4], "count", "0"),
            change(&r[0], "radius", "13"),
            change(&r[0], "healt", "-20.25"),
        ],
    )
    .unwrap();
    let expected = SAMPLE
        .replace("healt = -1.8 ", "healt = -20.25 ")
        .replace("radius=02", "radius=13");
    assert_eq!(p.outputs[Path::new("data/items.xml")], expected.as_bytes());
    assert_eq!(
        p.outputs[Path::new("mods/测试/data/items_4.xml")],
        b"<root><item name='spell' properties='magic,magic_fireball,healt=-1.8,count=0'/></root>"
    );
    assert_eq!(p.summary()["entries"], 2);
    assert_eq!(p.summary()["fields"], 3);
    assert_eq!(p.summary()["files"], 2);
    assert_eq!(
        Preview::import(root, &p.document()).unwrap().project,
        p.project
    );
}

#[test]
fn ambiguous_missing_or_special_parameters_are_never_inserted_or_normalized() {
    let t = tempfile::tempdir().unwrap();
    let cat = fixture(t.path());
    let r = &cat["rows"];
    for (index, name, reason) in [
        (0, "use_mana", "未定义"),
        (1, "count", "同一字段重复"),
        (1, "radius", "格式未识别"),
        (2, "time", "保留特殊值"),
        (3, "time", "非原始数字"),
        (3, "radius", "非原始数字"),
    ] {
        let f = r[index]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == name)
            .unwrap();
        assert_eq!(f["reason"], reason);
        assert!(Preview::build(t.path(), vec![change(&r[index], name, "6")]).is_err());
    }
    for bad in [
        "<item properties='magic,magic_rain,use_mana=4'/>",
        "<item name='a' properties='magic,magic_portal,magic_light'/>",
        "<item name='a' properties='magic,magic_portal,magic_portal'/>",
        "<item name='a' properties='magic,magic_portal,time=1'/> <root/>",
    ] {
        assert!(xml::parse(bad.as_bytes()).is_err(), "{bad}");
    }
    assert!(xml::parse(&[0xff, 0xfe]).is_err());
}

#[test]
fn numeric_ranges_identity_and_revisions_checked_again_on_import() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let cat = fixture(root);
    let row = &cat["rows"][0];
    let c = change(row, "count", "15");
    for value in [
        "-1",
        "5",
        "05",
        "2147483648",
        "1e3",
        "3.5",
        "+4",
        " 3",
        "3 ",
        "",
        "１２",
    ] {
        assert!(
            Preview::build(root, vec![change(row, "count", value)]).is_err(),
            "{value}"
        );
    }
    for value in [
        "NaN",
        "-inf",
        "1e2",
        "-1.800000001",
        ".2",
        "3.",
        "++2",
        "--3",
        "1.2.3",
    ] {
        assert!(
            Preview::build(root, vec![change(row, "healt", value)]).is_err(),
            "{value}"
        );
    }
    for v in [
        Change {
            before: "05".into(),
            ..c.clone()
        },
        Change {
            item: "other".into(),
            ..c.clone()
        },
        Change {
            spell: "magic_light".into(),
            ..c.clone()
        },
        Change {
            field: "other".into(),
            ..c.clone()
        },
        Change {
            index: 99,
            ..c.clone()
        },
        Change {
            file: "../items.xml".into(),
            ..c.clone()
        },
        Change {
            file_revision: "f".repeat(64),
            ..c.clone()
        },
    ] {
        assert!(Preview::build(root, vec![v]).is_err());
    }
    assert!(Preview::build(root, vec![]).is_err());
    assert!(Preview::build(root, vec![c.clone(), c.clone()]).is_err());
    let p = Preview::build(root, vec![c]).unwrap();
    let text = String::from_utf8(p.document()).unwrap();
    for bad in [
        text.replace(FORMAT, "v0"),
        text.replace("\"15\"", "\"16\""),
        text.replace("\"fields\":1", "\"fields\":2"),
        text.replace("\"project\":", "\"extra\":0,\"project\":"),
    ] {
        assert_ne!(bad, text);
        assert!(Preview::import(root, bad.as_bytes()).is_err());
    }
    fs::write(root.join("data/items.xml"), format!("{SAMPLE} ")).unwrap();
    assert!(Preview::import(root, &p.document()).is_err());
    assert!(p.check(root).is_err());
}

#[test]
fn publication_is_independent_and_rejects_extra_missing_changed_or_stale_files() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("game");
    let cat = fixture(&root);
    let p = Preview::build(
        &root,
        vec![
            change(&cat["rows"][0], "healt", "-2.125"),
            change(&cat["rows"][4], "count", "7"),
        ],
    )
    .unwrap();
    let saved = t.path().join("saves");
    fs::create_dir(&saved).unwrap();
    for d in [&saved, &root] {
        assert!(p
            .publish(&root, &d.join("copy"), vec![saved.clone()])
            .is_err());
        assert!(!d.join("copy").exists());
    }
    let dest = t.path().join("out");
    let result = p.publish(&root, &dest, vec![saved]).unwrap();
    let dir = Path::new(result["folder"].as_str().unwrap());
    let check = || verify(&root, dir, &p.revision);
    assert!(check().is_ok());
    assert!(verify(&root, dir, "wrong").is_err());
    fs::create_dir(dir.join("extra")).unwrap();
    assert!(check().is_err());
    fs::remove_dir(dir.join("extra")).unwrap();
    let path = dir.join("data/items.xml");
    let actual = fs::read(&path).unwrap();
    fs::write(&path, vec![b' '; actual.len()]).unwrap();
    assert!(check().is_err());
    fs::remove_file(&path).unwrap();
    assert!(check().is_err());
    fs::write(path, actual).unwrap();
    assert!(check().is_ok());
    assert_eq!(
        fs::read(root.join("data/items.xml")).unwrap(),
        SAMPLE.as_bytes()
    );
    fs::write(root.join("data/items.xml"), format!("{SAMPLE}\n")).unwrap();
    assert!(check().is_err());
    assert!(p.publish(&root, &dest, vec![]).is_err());
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 1);
}

#[test]
fn installed_spells_when_configured() {
    let Some(folder) = std::env::var_os("CTW_EQUIPMENT_ROOT") else {
        return;
    };
    let root = Path::new(&folder);
    let sources = || {
        xml_copy::files(root, "items")
            .unwrap()
            .into_iter()
            .map(|(file, path)| (file, digest(&fs::read(root.join(path)).unwrap())))
            .collect::<BTreeMap<_, _>>()
    };
    let before = sources();
    let cat = catalog(root).unwrap();
    let mut changes = Vec::new();
    let mut protected = vec![];
    let mut ids = BTreeSet::new();
    for row in cat["rows"].as_array().unwrap() {
        ids.insert(row["spell"].as_str().unwrap());
        for f in row["fields"].as_array().unwrap() {
            let name = f["name"].as_str().unwrap();
            if !f["reason"].is_null() {
                protected.push((
                    row["item"].as_str().unwrap(),
                    name,
                    &f["value"],
                    &f["reason"],
                ));
                continue;
            }
            let value = f["value"].as_str().unwrap();
            let next = if f["kind"] == "float" {
                if value == "-2.25" {
                    "-1.25".into()
                } else {
                    "-2.25".into()
                }
            } else {
                (value.parse::<i32>().unwrap() ^ 1).to_string()
            };
            changes.push(change(row, name, next));
        }
    }
    println!("items XML: {} files, {} spells, {} entries, {} total, {} editable, protected={protected:?}",
        cat["files"],cat["spells"],cat["entries"],cat["fields"],changes.len());
    assert_eq!(ids.len(), crate::MAGIC_DEFS.len());
    assert!(!changes.is_empty());
    let temp = tempfile::tempdir().unwrap();
    for selected in [vec![changes[0].clone()], changes] {
        let p = Preview::build(root, selected.clone()).unwrap();
        let imported = Preview::import(root, &p.document()).unwrap();
        let result = imported.publish(root, temp.path(), vec![]).unwrap();
        let folder = Path::new(result["folder"].as_str().unwrap());
        let verified = verify(root, folder, &p.revision).unwrap();
        assert_eq!(verified["fields"], selected.len());
        assert_eq!(verified["verified_rollback"], true);
        println!("spell XML verification {verified}");
        for (file, bytes) in p.outputs {
            let expected = fs::read(folder.join(&file)).unwrap();
            assert_eq!(bytes, expected);
            let rows = xml::parse(&expected).unwrap().rows;
            let rows = serde_json::to_value(rows).unwrap();
            for original in cat["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| Path::new(r["file"].as_str().unwrap()) == file)
            {
                let found = rows
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["index"] == original["index"])
                    .unwrap();
                assert_eq!(found["item"], original["item"]);
                for (old, new) in original["fields"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip(found["fields"].as_array().unwrap())
                {
                    let edit = selected.iter().find(|c| {
                        c.file == original["file"]
                            && c.index == original["index"]
                            && c.field == old["name"]
                    });
                    assert_eq!(
                        new["value"],
                        edit.map(|c| json!(c.after))
                            .unwrap_or_else(|| old["value"].clone())
                    );
                }
            }
        }
    }
    assert_eq!(before, sources());
}
