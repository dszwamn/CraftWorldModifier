use super::*;
use std::fs;

fn pick(row: &Value, value: &str, fixed: bool) -> Selection {
    let mut choice = row.clone();
    choice.as_object_mut().unwrap().remove("name");
    choice["value"] = json!(value);
    choice["fixed"] = json!(fixed);
    serde_json::from_value(choice).unwrap()
}

#[test]
fn exact_integer_rounding_inverse_intervals_and_limits() {
    for (field, before, factor, expected) in [
        (Field::Walk, "105", "1.5", "158"),
        (Field::Ladder, "80", "1.25", "100"),
        (Field::IdleHunger, "550", "2", "275"),
        (Field::WorkHunger, "350", "0.5", "700"),
        (Field::Respawn, "300", "1.5", "200"),
        (Field::Unarmed, "0.3", "1.5", "0.45"),
        (Field::Craft, "x5", "2", "x2.5"),
        (Field::Weapon, "x1.25", "1.2", "x1.5"),
        (Field::Build, "10", "0.5", "5"),
        (Field::Dig, "50", "0.25", "13"),
        (Field::ExplosionRadius, "2", "2", "4"),
        (Field::Capacity, "3", "1.5", "5"),
    ] {
        assert_eq!(
            field.project(before, factor, false).unwrap().as_deref(),
            Some(expected)
        );
    }
    assert_eq!(
        Field::Capacity.project("3", "16", true).unwrap().unwrap(),
        "16"
    );
    assert_eq!(Field::Build.project("1", "0.5", false).unwrap(), None);
    for value in ["0", "1e2", "NaN", "-1", "1000.01", "0.0001", "0.1234567"] {
        assert!(Field::Walk.project("105", value, false).is_err());
    }
    assert!(Field::Capacity.project("3", "257", true).is_err());
    assert!(Field::Capacity.project("3", "1.5", true).is_err());
    assert!(Field::Walk.project("105", "2", true).is_err());
    assert!(Field::Dig.project("500", "2", false).is_err());
    assert!(Field::Build.project("1", "0.1", false).is_err());
}

#[test]
fn mixed_sources_bind_correct_occurrences_comments_and_stale_values() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("data")).unwrap();
    let worker="\u{feff}<root>\r\n<!-- <creature name='worker'/> --><creature name='worker'><params><ai value='worker'/><walk_speed value='105'/><capacity value='3'/></params><monk><attack value='1'/></monk></creature><creature name='enemy'><params><walk_speed value='20'/></params></creature></root>";
    let world="<root><param name='RespawnWorkerTimeFreq' value='120'/><param name='RespawnWorkerTimeInterval' value='300'/></root>";
    let blocks="<root><block name='ore' build='0' extract='4'/><block name='ore' build='999' extract='8'/><block name='odd' build='&#51;' extract='-1'/></root>";
    for (name, xml) in [("world", world), ("creatures", worker), ("blocks", blocks)] {
        fs::write(root.join(format!("data/{name}.xml")), xml).unwrap();
    }
    let cat = catalog(root).unwrap();
    assert_eq!(cat["total"], 5);
    let choices = cat["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["id"] != "ore" || x["index"] == 1)
        .map(|x| pick(x, if x["field"] == "capacity" { "1" } else { "2" }, false))
        .collect::<Vec<_>>();
    let p = review(root, choices.clone()).unwrap();
    assert_eq!(p.unchanged.len(), 1);
    assert_eq!(
        p.part.document["project"]["changes"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    for (name, expected) in [
        ("creatures", worker.replace("105", "210")),
        ("world", world.replace("300", "150")),
        ("blocks", blocks.replace("='8'", "='16'")),
    ] {
        assert_eq!(
            p.part.outputs[Path::new(&format!("data/{name}.xml"))],
            expected.as_bytes()
        );
    }
    let raw = p.part.document.to_string();
    assert_eq!(for_bundle(root, &raw).unwrap().outputs, p.part.outputs);
    assert!(for_bundle(root, &raw.replace("210", "211")).is_err());
    assert!(review(root, vec![choices[0].clone(); 2]).is_err());
    let mut fake = choices[0].clone();
    fake.id = "other".to_string();
    assert!(review(root, vec![fake]).is_err());
    fs::write(root.join("data/world.xml"), format!("{world} ")).unwrap();
    assert!(review(root, choices).is_err());
    assert!(for_bundle(root, &raw).is_err());
    assert_eq!(
        fs::read(root.join("data/creatures.xml")).unwrap(),
        worker.as_bytes()
    );
}

#[test]
fn shared_numeric_properties_do_not_replace_shop_or_magic_changes() {
    let raw=b"<root><resource name='ore' properties='craft_time=x2,attack=x1.5,other=x8' shop_cost='10'/></root>";
    let mut rows = Vec::new();
    for point in xml::parse(Kind::Resource, raw).unwrap().into_values() {
        rows.push(Selection {
            file: "data/craft_resources.xml".into(),
            file_revision: digest(raw),
            id: "ore".into(),
            index: 0,
            field: point.field,
            before: point.before,
            fixed: false,
            value: "2".into(),
        });
    }
    let doc = json!({"project":{"changes":apply(Kind::Resource,raw,&rows).unwrap().changes}});
    let priced = String::from_utf8(raw.to_vec())
        .unwrap()
        .replace("cost='10'", "cost='0'");
    let merged = overlay(
        &doc,
        &rows[0].file,
        priced.as_bytes(),
        crate::shop_copy::FORMAT,
    )
    .unwrap();
    assert_eq!(
        merged,
        priced.replace("x2,attack=x1.5", "x1,attack=x3").as_bytes()
    );
    assert!(overlay(&doc, &rows[0].file, &merged, crate::shop_copy::FORMAT).is_err());
    assert!(xml::parse(
        Kind::Resource,
        b"<root><resource name='n' properties='attack=x1,attack=x2'/></root>"
    )
    .is_err());
    assert!(xml::parse(Kind::World,b"<root><param name='SatietyDecrement' value='500'/><param name='SatietyDecrement' value='600'/></root>").is_err());
}

#[test]
fn installed_rate_catalog_and_full_replay_when_configured() {
    let Some(dir) = std::env::var_os("CTW_STEAM_READ_BASELINE") else {
        return;
    };
    let root = Path::new(&dir);
    let catalog = catalog(root).unwrap();
    let rows = catalog["rows"].as_array().unwrap();
    let mut counts = BTreeMap::new();
    for row in rows {
        *counts
            .entry(row["field"].as_str().unwrap())
            .or_insert(0usize) += 1;
    }
    eprintln!(
        "rate sources: {} files, {} parameters, {:?}, warnings: {}",
        catalog["files"],
        rows.len(),
        counts,
        catalog["warnings"]
    );
    assert_eq!(counts.len(), 14);
    assert_eq!(counts["capacity"], 2);
    assert_eq!(counts["respawn"], 1);
    assert!(rows.len() <= MAX_ROWS);
    let choices = rows
        .iter()
        .map(|row| {
            pick(
                row,
                if matches!(row["field"].as_str(), Some("build" | "dig")) {
                    "0.5"
                } else {
                    "2"
                },
                false,
            )
        })
        .collect();
    let result = review(root, choices).unwrap();
    let raw = result.part.document.to_string();
    assert_eq!(for_bundle(root, &raw).unwrap().outputs, result.part.outputs);
    for f in result.part.document["project"]["files"].as_array().unwrap() {
        assert_eq!(
            digest(&fs::read(root.join(f["file"].as_str().unwrap())).unwrap()),
            f["original"]
        );
    }
    assert_eq!(
        result.part.document["project"]["fields"].as_u64().unwrap() as usize
            + result.unchanged.len(),
        rows.len()
    );
    eprintln!(
        "rate replay: {} fields, {} unchanged, {} XML, {} bytes in document",
        result.part.document["project"]["fields"],
        result.unchanged.len(),
        result.part.outputs.len(),
        raw.len()
    );
}
