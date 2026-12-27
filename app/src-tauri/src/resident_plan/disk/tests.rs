use super::*;

#[test]
fn webview_integral_zero_and_exact_saved_decimal_round_trip() {
    let v = f64::from(10.18f32);
    let encoded = serde_json::to_string(&v).unwrap();
    assert_eq!(
        serde_json::from_str::<f64>(&encoded).unwrap().to_bits(),
        v.to_bits()
    );
    let edits: Plan =
        serde_json::from_str(r#"{"skills":[["swordsman",0]],"equipment":[]}"#).unwrap();
    assert_eq!(edits.skills[0].1, Some(0.));
}

#[test]
#[ignore = "Requires a running read-only world and CTW_RESIDENT_REFERENCE pointing to a matching save"]
fn compare_reference_observations() {
    // A diagnostic only. Agreement between two observations is not an
    // identity link. Never transfer plans on the basis of matching names.
    let path = std::env::var("CTW_RESIDENT_REFERENCE").unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let saved = residents::decode(&bytes).unwrap();
    let live = crate::read_dwarves();
    let catalog = crate::get_dwarf_equipment_catalog();
    assert!(live.ok && live.skipped == 0 && catalog["read_only"] == true);
    let mut n = [0; 7];
    for row in &saved {
        let key = name(row);
        let same = |other: &&crate::DwarfRow| {
            other.native_name == key && (other.gender == "女") == row.female
        };
        let mut matches = live.dwarves.iter().filter(same);
        let Some(other) = matches.next() else {
            continue;
        };
        if matches.next().is_some()
            || saved
                .iter()
                .filter(|r| name(r) == key && r.female == row.female)
                .count()
                != 1
        {
            continue;
        }
        n[0] += 1;
        let skills = crate::read_dwarf_skills(other.address.clone());
        let gear = crate::read_dwarf_equipment(other.address.clone());
        let pack = crate::get_dwarf_backpack(other.index);
        for v in [&skills, &gear, &pack] {
            assert_eq!(v["ok"], true);
            assert_eq!(v["native_name"], key);
            assert_eq!(v["address"], other.address);
            assert_eq!(v["pid"], catalog["pid"]);
        }
        for sk in &row.skills {
            let current = skills["skills"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == sk.id);
            n[1] += usize::from(current.is_some());
            n[2] += usize::from(
                current.is_some_and(|s| s["value"].as_f64().map(|f| f as f32) == Some(sk.value)),
            );
            n[3] += 1;
        }
        for &(key, ref id) in &row.equipment {
            let slot = gear["slots"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["key"] == key)
                .unwrap();
            let index = slot["value"].as_i64().unwrap();
            let same = if index == -1 {
                id.is_empty()
            } else {
                catalog["by_index"][index.to_string()]["id"] == *id
            };
            n[4] += usize::from(same);
            n[5] += 1;
        }
        n[6] += usize::from(
            pack["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|i| i["name_en"].as_str())
                .eq(row.carried.iter().map(String::as_str)),
        );
    }
    eprintln!("saved {}, live {}, unique pairs, matching skill IDs, values, checked skills, matching gear, checked slots, matching cargo lists: {n:?}",saved.len(),live.count);
    assert!(n[0] > 0 && n[1] > 0 && n[2] > 0 && n[4] > 0);
}

pub(super) fn source(path: &Path, data: &[u8]) -> Source {
    let dir = path.parent().unwrap();
    serde_json::from_value(
        json!({"profile":dir.parent().unwrap(),"slot":dir.file_name().unwrap().to_str(),
        "file":path.file_name().unwrap().to_str(),"sha256":digest(data)}),
    )
    .unwrap()
}

#[test]
fn configured_saved_plans_and_single_person_copies() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let output = tempfile::tempdir().unwrap();
    let root = std::env::var_os("CTW_EQUIPMENT_ROOT").map(PathBuf::from);
    let classes = root
        .as_deref()
        .map(capacity::GearCatalog::load)
        .unwrap_or_default();
    let mut totals = [0; 10];
    for path in crate::save_map::paths(&roots) {
        let raw = std::fs::read(&path).unwrap();
        let source = source(&path, &raw);
        let shown = read_saved_residents(source.clone());
        assert_eq!(shown["ok"], true, "{}", shown["error"]);
        let list = shown["rows"].as_array().unwrap();
        let rows = residents::decode(&raw).unwrap();
        assert_eq!(list.len(), rows.len());
        totals[0] += 1;
        totals[1] += rows.len();
        let mut identities = BTreeSet::new();
        for (r, view) in rows.iter().zip(list) {
            let catalog = frame(&raw, r, &classes).unwrap();
            assert!(identities.insert(view["name_key"].as_str().unwrap()));
            assert_eq!(view["name"], name(r));
            assert_eq!(view["serial"], r.serial);
            assert_eq!(view["equipment"].as_array().unwrap().len(), 8);
            assert_eq!(view["carried"].as_array().unwrap().len(), r.carried.len());
            totals[2] += catalog.skills.len();
            totals[3] += catalog.slots.len();
            totals[4] += catalog.unresolved;
            totals[5] += r.carried.len();
            if !r.equipment.iter().all(|v| v.1.is_empty()) {
                let unknown = frame(&raw, r, &Default::default()).unwrap();
                assert_eq!(
                    unknown.unresolved,
                    r.equipment.iter().filter(|v| !v.1.is_empty()).count()
                );
            }
        }
        let Some(r) = rows
            .iter()
            .max_by_key(|r| r.skills.len())
            .filter(|r| !r.skills.is_empty())
        else {
            continue;
        };
        let read = Read::load(&roots, &source, r.serial, root.as_deref()).unwrap();
        let stamp = read.snapshot().unwrap()["stamp"]
            .as_str()
            .unwrap()
            .to_owned();
        let plan = Plan {
            skills: r
                .skills
                .iter()
                .map(|s| (s.id.clone(), Some(if s.value == 0. { 2. } else { 1.35 })))
                .collect(),
            equipment: vec![],
        };
        let report = review(&read.key, &stamp, None, &read.frame, plan.clone(), None).unwrap();
        assert_eq!(report["pid"], Value::Null);
        assert_eq!(report["executed"], false);
        assert_eq!(
            report["changes"].as_array().unwrap().len(),
            plan.skills.len()
        );
        let copy = copy::Candidate::build(&source, &read, &plan)
            .unwrap()
            .unwrap();
        let preview = copy.summary();
        let doc = preview["document"].clone();
        let text = serde_json::to_string_pretty(&doc).unwrap();
        let mut web = doc.clone();
        for row in web["changes"].as_array_mut().unwrap() {
            for key in ["before", "requested", "after"] {
                let n = row[key].as_f64().unwrap();
                if n.fract() == 0. {
                    row[key] = json!(n as i64);
                }
            }
        }
        assert_eq!(
            copy::Candidate::import(&source, &read, &web.to_string()).unwrap(),
            plan
        );
        assert_eq!(
            copy::Candidate::import(&source, &read, &text).unwrap(),
            plan
        );
        for field in [
            "serial",
            "source_sha256",
            "copy_sha256",
            "file",
            "changes",
            "format",
        ] {
            let mut bad = doc.clone();
            bad[field] = Value::Null;
            assert!(copy::Candidate::import(&source, &read, &bad.to_string()).is_err());
        }
        assert!(review(&read.key, "bad", None, &read.frame, plan.clone(), None).is_err());
        if let Some(other) = rows.iter().find(|s| s.serial != r.serial) {
            let another = Read::load(&roots, &source, other.serial, None).unwrap();
            assert!(copy::Candidate::import(&source, &another, &text).is_err());
        }
        let mut mixed = plan.clone();
        // A version 2 document still cannot contain a protected slot,
        // even when the other requested changes are representable.
        mixed.equipment.push(("axe".into(), None));
        let axe = read.frame.slots.iter().find(|s| s.key == "axe").unwrap();
        let guarded = copy::Candidate::build(&source, &read, &mixed);
        if axe.unavailable {
            assert!(guarded.err().unwrap().contains("未确认"));
        } else {
            assert!(guarded.unwrap().is_none());
        }
        mixed = plan.clone();
        mixed.skills[0].1 = None;
        let removed = copy::Candidate::build(&source, &read, &mixed)
            .unwrap()
            .unwrap();
        let removal_doc = removed.summary()["document"].clone();
        assert_eq!(removal_doc["format"], "ctw-resident-copy/3");
        assert_eq!(
            removal_doc["length_delta"],
            -(13 + mixed.skills[0].0.len() as i64)
        );
        assert_eq!(
            copy::Candidate::import(&source, &read, &removal_doc.to_string()).unwrap(),
            mixed
        );
        mixed.skills[0] = ("new".into(), Some(10.));
        assert!(copy::Candidate::build(&source, &read, &mixed)
            .unwrap()
            .is_none());
        if let Some((id, item)) = read
            .frame
            .items
            .iter()
            .find(|(_, item)| item.class == "helmet" && item.quantity.is_some())
        {
            let hat = read.frame.slots.iter().find(|s| s.key == "helmet").unwrap();
            if !hat.unavailable && hat.current.as_ref() != Some(id) {
                let mut swap = plan.clone();
                swap.equipment.push(("helmet".into(), Some(id.clone())));
                let report = review(&read.key, &stamp, None, &read.frame, swap, None).unwrap();
                assert!(report["rehearsal"]["stock"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["id"] == *id && s["available"] == item.quantity.unwrap()));
                totals[9] += 1;
            }
        }
        let export = copy.export(&roots, &source, output.path(), false).unwrap();
        let out = PathBuf::from(export["save_path"].as_str().unwrap());
        let folder = out.parent().unwrap();
        assert!(!copy.verify(folder, &source).unwrap());
        assert!(!folder.join("original").exists());
        let changed = std::fs::read(&out).unwrap();
        assert_eq!(changed.len(), raw.len());
        assert_eq!(digest(&changed), doc["copy_sha256"]);
        assert_eq!(digest(&raw), doc["source_sha256"]);
        let updated = residents::decode(&changed).unwrap();
        for (before, after) in rows.iter().zip(&updated) {
            if before.serial == r.serial {
                assert_eq!(after.skills.len(), plan.skills.len());
                for (s, (_, v)) in after.skills.iter().zip(&plan.skills) {
                    assert_eq!(s.value, v.unwrap() as f32);
                }
            } else {
                assert_eq!(before, after);
            }
        }
        assert!(raw == std::fs::read(&path).unwrap());
        totals[6] += 1;
        totals[7] += plan.skills.len();
        totals[8] += usize::from(source.file() == "game2.sav");
        std::fs::write(&out, &raw).unwrap();
        assert!(copy.verify(folder, &source).is_err());
        std::fs::write(&out, &changed).unwrap();
        std::fs::write(folder.join("resident-project.json"), b"{}").unwrap();
        assert!(copy.verify(folder, &source).is_err());
        // Only the isolated fixture is touched. Stale bytes invalidate all
        // operations, even if a different resident happens to have this ID.
        std::fs::write(&path, &changed).unwrap();
        assert_eq!(read_saved_residents(source.clone())["ok"], false);
        assert!(copy.export(&roots, &source, output.path(), true).is_err());
        std::fs::write(&path, &raw).unwrap();
    }
    eprintln!("saved files, residents, skills, slots, unavailable, cargo, exports, changed, secondary, equipment budgets: {totals:?}");
    assert!(totals[6] > 0);
}

mod gear;
mod skills;
