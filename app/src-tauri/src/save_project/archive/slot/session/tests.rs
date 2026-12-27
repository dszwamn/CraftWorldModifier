use super::*;
use crate::{
    inventory_copy, map_copy, resident_plan::disk, save_map::paths, save_snapshots::fixture_files,
    save_structures::generation::added::tests::selected,
};
use ctw_structure::{quest_log, save_map, save_objects};
use storage::Action;

fn packet(state: &Value, file: &[u8]) -> Vec<u8> {
    let header =
        encode(&json!({"id":state["id"],"stamp":state["stamp"],"sha256":digest(file)})).unwrap();
    let mut body = (header.len() as u32).to_le_bytes().to_vec();
    body.extend(header);
    body.extend(file);
    body
}

pub(super) fn run(root: &Path, previous: &Value, op: Action) -> Value {
    let id = previous["id"].as_str().unwrap();
    let mut session = storage::open(root, id).unwrap();
    let stamp = previous["stamp"].as_str().unwrap();
    session.change(stamp, op, |_| Ok(())).unwrap();
    let after = session.report().unwrap();
    assert_ne!(after["stamp"], stamp);
    assert!(session.change(stamp, Action::Undo, |_| Ok(())).is_err());
    drop(session);
    assert_eq!(storage::open(root, id).unwrap().report().unwrap(), after);
    after
}

#[test]
fn reject_paths_before_access_and_keep_related_steps_together() {
    for id in [
        "",
        "trial-0000",
        "../slot1",
        "trial-0123456789abcdef00000000/..",
        "trial-00000000000000000000000z",
    ] {
        assert!(!id_ok(id));
    }
    let mut plan = Plan::default();
    plan.map = Some(json!({"cells":7}));
    plan.objects = Some(json!({"selected":[1,2]}));
    let groups = prefixes(plan);
    assert_eq!(groups.len(), 1);
    assert!(groups[0].1.map.is_some() && groups[0].1.objects.is_some());
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("slot_sessions");
    let fake = json!({"id":"../slot1","stamp":"a".repeat(64)});
    assert!(compare_file(&root, &packet(&fake, &[1; 8])).is_err());
    assert!(serde_json::from_value::<Comparison>(json!({
        "id":"trial-0123456789abcdef01234567","stamp":"1".repeat(64),
        "sha256":"0".repeat(64),"path":"game1.sav"
    }))
    .is_err());
    assert_eq!(storage::list(&root).unwrap()["rows"], json!([]));
    assert!(!root.exists());
    fs::create_dir(&root).unwrap();
    assert!(storage::allowed(&root, &[temp.path().into()]).is_err());
    assert!(
        serde_json::from_value::<Origin>(json!({"kind":"whole","revision":"x","path":"bad"}))
            .is_err()
    );
}

pub(super) fn mixed(path: &Path) -> (Source, Plan, Review) {
    let selected = selected(path);
    let source = Source::selected(&selected);
    let raw = source.read(&crate::save_roots()).unwrap();
    let rows = crate::save_table(&raw, false).unwrap();
    let money = rows.iter().find(|r| r.id == "money").unwrap();
    let first = rows
        .iter()
        .find(|v| v.id != "money" && v.value < 999999)
        .unwrap();
    let c = inventory_copy::Change {
        id: first.id.clone(),
        before: first.value,
        after: first.value + 1,
    };
    let inv = inventory_copy::preview_inventory_copy(source.clone(), vec![c], None);
    assert_eq!(inv["ok"], true, "{inv}");
    let tech = crate::save_table(&raw, true).unwrap().remove(0);
    let (_, terrain) = save_map::decode_environment(&raw).unwrap();
    let map = map_copy::preview_save_map_copy(
        selected,
        serde_json::from_value(
            json!([{"layer":"explored","left":0,"right":0,"top":0,"bottom":0,
            "filter":"any","target":1-terrain.explored[0]}]),
        )
        .unwrap(),
        None,
        None,
        None,
        None,
    );
    assert_eq!(map["ok"], true, "{map}");
    let people = save_objects::residents::decode(&raw).unwrap();
    let person = people.iter().find(|r| !r.skills.is_empty()).unwrap();
    let skill = &person.skills[0];
    let info = disk::read_saved_resident_plan(source.clone(), person.serial);
    let unprotected = person
        .equipment
        .iter()
        .find(|(k, v)| !v.is_empty() && !person.reserved_slot(k));
    let gear = unprotected
        .map(|(k, _)| json!([[k, null]]))
        .unwrap_or_else(|| json!([]));
    let input = serde_json::from_value(
        json!({"skills":[[skill.id,if skill.value>=3.{1.}else{5.}]],"equipment":gear}),
    )
    .unwrap();
    let edit = disk::preview_saved_resident_plan(
        source.clone(),
        person.serial,
        info["stamp"].as_str().unwrap().into(),
        Some(input),
        None,
    );
    let resident = edit["copy"]["document"].clone();
    assert!(resident.is_object(), "{edit}");
    let plan = Plan {
        technology: vec![crate::save_project::Change {
            id: tech.id,
            before: tech.value,
            progress: tech.progress,
            after: if tech.value == 2 { 0 } else { 2 },
        }],
        basics: serde_json::from_value(
            json!([{"field":"gold","serial":0,"before":money.value,"after":money.value+10}]),
        )
        .unwrap(),
        map: Some(map["project"].clone()),
        inventory: Some(inv["project"].clone()),
        residents: vec![resident],
        objects: Some(crate::save_structures::plan::sample_removal(&raw).unwrap()),
        gate: None,
    };
    let review = Review::run(&crate::save_roots(), &source, plan.clone()).unwrap();
    assert_ne!(raw.len(), review.bytes.len());
    (source, plan, review)
}

pub(super) fn sample(roots: &[PathBuf], second: bool) -> PathBuf {
    paths(roots)
        .into_iter()
        .find(|p| {
            if (p.file_name().unwrap() == "game2.sav") != second {
                return false;
            }
            let raw = fs::read(p).unwrap();
            save_objects::residents::decode(&raw)
                .unwrap()
                .iter()
                .any(|r| !r.skills.is_empty())
        })
        .unwrap()
}

#[test]
fn configured_export_after_undo_seals_only_the_current_prefix_without_original() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let temp = tempfile::tempdir().unwrap();
    let sessions = temp.path().join(ROOT);
    let output = temp.path().join("save_projects");
    let path = sample(&roots, true);
    let (source, plan, review) = mixed(&path);
    let dir = path.parent().unwrap();
    let before = fixture_files(dir).unwrap();
    let start = create(
        Origin::Draft {
            source: source.clone(),
            plan: plan.clone(),
            revision: review.revision,
        },
        &roots,
        &sessions,
        vec![],
    )
    .unwrap();
    let id = start["id"].as_str().unwrap();
    let open = || storage::open(&sessions, id).unwrap();
    let excluded = [sessions.clone()];
    let export = |v: &Value| open().export(v["stamp"].as_str().unwrap(), &output, &excluded);
    assert!(export(&start).unwrap_err().contains("至少一步"));
    let rotated = temp.path().join("rotated");
    fs::rename(dir, &rotated).unwrap();
    let last = run(&sessions, &start, Action::Apply);
    let fourth = run(&sessions, &last, Action::Undo);
    let third = run(&sessions, &fourth, Action::Undo);
    assert!(export(&last).is_err());
    assert!(!output.exists());
    let stamp = third["stamp"].as_str().unwrap();
    assert!(open()
        .export(stamp, &sessions.join("bad"), &excluded)
        .is_err());
    assert!(!sessions.join("bad").exists());
    let work = Path::new(start["working"].as_str().unwrap());
    let contents = fixture_files(work).unwrap();
    let receipt = export(&third).unwrap();
    assert_eq!(receipt["step"], 3);
    assert_eq!(receipt["applied"]["sha256"], third["sha256"]);
    assert_eq!(receipt["returned"]["sha256"], start["sha256"]);
    assert_eq!(receipt["earlier"], Value::Null);
    assert_eq!(open().report().unwrap(), third);
    let saved = PathBuf::from(receipt["path"].as_str().unwrap());
    let slot = start["slot"].as_str().unwrap();
    assert!(fixture_files(&saved.join("original").join(slot)).unwrap() == before);
    assert!(fixture_files(&saved.join("applied").join(slot)).unwrap() == contents);
    assert!(fixture_files(work).unwrap() == contents);
    let after = run(&sessions, &third, Action::Redo);
    assert_eq!(after["sha256"], fourth["sha256"]);
    run(&sessions, &after, Action::Restore);
    let archive = Archive::read(&saved).unwrap();
    let expected =
        Review::build(&source, &before[source.file()], prefixes(plan).remove(2).1).unwrap();
    assert_eq!(archive.review.project, expected.project);
    assert!(archive.review.bytes == expected.bytes);
    assert!(archive.review.project["plan"]["map"].is_null());
    assert!(archive.review.project["plan"].get("objects").is_none());
    assert_eq!(
        archive.review.project["plan"]["residents"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(fixture_files(&rotated).unwrap() == before && fixture_files(work).unwrap() == before);
    assert!(!dir.exists());
    fs::rename(rotated, dir).unwrap();
    eprintln!("step 3 of 5 after undo: {} files each side, technology, inventory and equipment retained, later map, removals and gold excluded",before.len());
}

#[test]
fn configured_dual_source_export_preserves_original_selection_and_earlier_world() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    use crate::save_project::archive::{remember, tests::PICKER};
    use added::tests::{example, export_retained};
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let levels = crate::local_data::file_root().unwrap().join("Levels");
    let temp = tempfile::tempdir().unwrap();
    let sessions = temp.path().join(ROOT);
    let output = temp.path().join("save_projects");
    for path in paths(&roots) {
        let world = selected(&path);
        let raw = fs::read(&path).unwrap();
        let Some(pair) = example(&world, &raw, &levels) else {
            continue;
        };
        let folder = export_retained(&roots, &levels, &pair, temp.path());
        let _guard = PICKER.lock().unwrap();
        let info = remember(&folder).unwrap();
        let revision = info["revision"].as_str().unwrap();
        let arc = current(revision).unwrap();
        let root = path.parent().unwrap().parent().unwrap();
        let selected = SelectedSlot::load(root, &world.slot, &arc).unwrap();
        let start = create(
            Origin::Retained {
                revision: revision.into(),
                profile: root.to_str().unwrap().into(),
                slot: world.slot.clone(),
                stamp: selected.stamp,
            },
            &roots,
            &sessions,
            vec![],
        )
        .unwrap();
        let id = start["id"].as_str().unwrap();
        assert_eq!(start["paired"], true);
        assert_eq!(start["earlier"]["sha256"], digest(&pair.prior));
        fs::rename(&folder, temp.path().join("rotated")).unwrap();
        let applied = run(&sessions, &start, Action::Apply);
        let session = storage::open(&sessions, id).unwrap();
        let stamp = applied["stamp"].as_str().unwrap();
        let report = session.inspect(stamp).unwrap();
        assert_eq!(report["preview"]["project"], info["project"]);
        assert_eq!(report["report"]["boundary"]["can_delete"], false);
        let receipt = session.export(stamp, &output, &[sessions.clone()]).unwrap();
        assert_eq!(receipt["earlier"], start["earlier"]);
        let saved = PathBuf::from(receipt["path"].as_str().unwrap());
        let sealed = Archive::read(&saved).unwrap();
        assert_eq!(sealed.review.project, info["project"]);
        assert_eq!(
            sealed.review.project["added_room"]["ownership_confirmed"],
            false
        );
        assert!(fs::read(saved.join("plan/earlier").join(&world.file)).unwrap() == pair.prior);
        assert_eq!(session.report().unwrap(), applied);
        let earlier = sessions.join(id).join(added::EARLIER).join(&world.file);
        let mut changed = pair.prior.clone();
        changed[8] ^= 1;
        fs::write(&earlier, changed).unwrap();
        assert!(session.export(stamp, &output, &[sessions.clone()]).is_err());
        assert_eq!(fs::read_dir(&output).unwrap().count(), 1);
        fs::write(&earlier, &pair.prior).unwrap();
        drop(session);
        run(&sessions, &applied, Action::Restore);
        assert!(fs::read(&path).unwrap() == raw);
        eprintln!("two-source room kept its earlier file, manifest and selection after the archive moved; rejected altered earlier bytes");
        return;
    }
    panic!("missing paired fixture");
}

#[test]
fn configured_multistep_sessions_preserve_all_companions_and_reload() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join(ROOT);
    for second in [false, true] {
        let path = sample(&roots, second);
        let folder = path.parent().unwrap();
        let before = fixture_files(folder).unwrap();
        let (source, plan, review) = mixed(&path);
        let draft = |revision: &str| Origin::Draft {
            source: source.clone(),
            plan: plan.clone(),
            revision: revision.into(),
        };
        assert!(create(draft(&"0".repeat(64)), &roots, &out, vec![]).is_err());
        assert!(create(
            draft(&review.revision),
            &roots,
            &folder.join("invalid"),
            vec![]
        )
        .is_err());
        assert!(!folder.join("invalid").exists());
        let start = create(draft(&review.revision), &roots, &out, vec![]).unwrap();
        let id = start["id"].as_str().unwrap();
        assert_eq!(start["total"], 5);
        assert_eq!(start["step"], 0);
        assert_eq!(start["through"], 0);
        assert_eq!(start["sha256"], source.sha256());
        assert_eq!(start["unchanged"], before.len() - 1);
        let work = Path::new(start["working"].as_str().unwrap());
        let backup = Path::new(start["backup"].as_str().unwrap());
        assert!(fixture_files(work).unwrap() == before && fixture_files(backup).unwrap() == before);
        let mut state = start.clone();
        let mut former = folder.to_owned();
        former.set_extension("rotated");
        fs::rename(folder, &former).unwrap();
        let session = storage::open(&out, id).unwrap();
        assert!(storage::open(&out, id).is_err());
        let preview = session.inspect(start["stamp"].as_str().unwrap()).unwrap();
        assert_eq!(preview["report"]["sha256"], source.sha256());
        assert_eq!(
            preview["report"]["copy_sha256"],
            review.project["copy_sha256"]
        );
        assert_eq!(preview["report"]["quests"], json!([]));
        assert!(session.inspect(&"0".repeat(64)).is_err());
        drop(session);
        let projected = compare_file(&out, &packet(&start, &review.bytes)).unwrap();
        assert_eq!(projected["report"]["sha256"], start["copy_sha256"]);
        assert_eq!(projected["report"]["same_world_confirmed"], false);
        assert_eq!(projected["step"], 0);
        assert_eq!(storage::open(&out, id).unwrap().report().unwrap(), start);
        for (j, (name, part)) in prefixes(plan.clone()).into_iter().enumerate() {
            state = run(&out, &state, Action::Next);
            assert_eq!(state["step"], j + 1);
            let raw = &before[source.file()];
            let proof = Review::build(&source, raw, part).unwrap();
            let now = fixture_files(work).unwrap();
            for (k, data) in &before {
                let expected = if k == source.file() {
                    &proof.bytes
                } else {
                    data
                };
                assert!(now[k] == *expected, "{name} · {k}");
            }
            assert_eq!(state["sha256"], proof.project["copy_sha256"]);
            if j == 0 {
                assert!(compare_file(&out, &packet(&start, raw)).is_err());
                let prefix = compare_file(&out, &packet(&state, raw)).unwrap();
                assert_eq!(prefix["report"]["copy_sha256"], state["sha256"]);
                assert_eq!(prefix["report"]["counts"][5][1], 1);
                assert!(prefix["report"].get("object_targets").is_none());
                assert_eq!(prefix["report"]["target_cells"], 0);
            }
        }
        assert!(fs::read(work.join(source.file())).unwrap() == review.bytes);
        let report = storage::open(&out, id)
            .unwrap()
            .inspect(state["stamp"].as_str().unwrap())
            .unwrap();
        assert_eq!(report["report"]["sha256"], state["sha256"]);
        assert_eq!(report["report"]["original_sha256"], source.sha256());
        assert_eq!(report["report"]["quests"], json!([]));
        assert_eq!(projected["report"], report["report"]);
        let original = compare_file(&out, &packet(&state, &before[source.file()])).unwrap();
        assert_eq!(original["report"], preview["report"]);
        assert_eq!(storage::open(&out, id).unwrap().report().unwrap(), state);
        // The only basic change in this fixture is gold. It belongs to the
        // inventory table and must not be counted a second time as a field.
        for (result, status) in [(&preview["report"], 1), (&report["report"], 0)] {
            assert!(result.get("basics").is_none());
            let gold: Vec<_> = result["records"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["kind"] == 4 && r["id"] == "money")
                .collect();
            assert_eq!(gold.len(), 1);
            let row = gold[0];
            assert_eq!(row["status"], status);
            assert_eq!(row["expected"][0], row["before"][0].as_i64().unwrap() + 10);
            assert_eq!(
                row["actual"],
                row[if status == 0 { "expected" } else { "before" }]
            );
        }
        for kind in ["object_targets", "residents"] {
            let items = report["report"][kind].as_array().unwrap();
            assert!(
                !items.is_empty() && items.iter().all(|r| r["status"] == 0),
                "{kind}"
            );
        }
        for kind in report["report"]["counts"].as_array().unwrap() {
            assert!(kind.as_array().unwrap()[1..].iter().all(|n| *n == 0));
        }
        let src = &before[source.file()];
        assert_eq!(
            quest_log::parse(src).unwrap(),
            quest_log::parse(&review.bytes).unwrap()
        );
        let (_, a) = save_objects::decode(src).unwrap();
        let (_, b) = save_objects::decode(&review.bytes).unwrap();
        let removed =
            crate::save_structures::plan::removal_serials(src, plan.objects.as_ref().unwrap())
                .unwrap();
        assert_eq!(
            a.objects
                .iter()
                .filter(|o| !removed.contains(&o.serial))
                .collect::<Vec<_>>(),
            b.objects.iter().collect::<Vec<_>>()
        );
        let stock = review.project["resident_stock"].as_array().unwrap().len();
        let end = state.clone();
        state = run(&out, &state, Action::Undo);
        assert_eq!(state["step"], 4);
        state = run(&out, &state, Action::Undo);
        assert_eq!(state["step"], 3);
        assert_eq!(
            save_objects::decode(&fs::read(work.join(source.file())).unwrap())
                .unwrap()
                .1
                .objects,
            a.objects
        );
        state = run(&out, &state, Action::Undo);
        assert_eq!(state["step"], 2);
        assert_eq!(
            save_objects::residents::decode(&fs::read(work.join(source.file())).unwrap()).unwrap(),
            save_objects::residents::decode(src).unwrap()
        );
        state = run(&out, &state, Action::Redo);
        assert_eq!(state["step"], 3);
        state = run(&out, &state, Action::Apply);
        assert_eq!(state["sha256"], end["sha256"]);
        state = run(&out, &state, Action::Restore);
        assert_eq!(state["step"], 0);
        assert!(fixture_files(work).unwrap() == before && fixture_files(backup).unwrap() == before);
        assert!(fixture_files(&former).unwrap() == before);
        fs::rename(&former, folder).unwrap();
        eprintln!("session {} files {} + stock {}: 5 steps, {} removed objects, {} unselected, {} quests preserved, reverse/redo, full restore",source.file(),before.len(),stock,removed.len(),b.objects.len(),quest_log::parse(src).unwrap().records.len());
    }
    assert_eq!(
        storage::list(&out).unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn configured_apply_requires_complete_undo_chain_and_restore_does_not() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join(ROOT);
    let path = sample(&roots, false);
    let original = fixture_files(path.parent().unwrap()).unwrap();
    let (source, plan, review) = mixed(&path);
    let state = create(
        Origin::Draft {
            source,
            plan,
            revision: review.revision,
        },
        &roots,
        &output,
        vec![],
    )
    .unwrap();
    let id = state["id"].as_str().unwrap();
    let work = Path::new(state["working"].as_str().unwrap());
    let image = output.join(id).join(IMAGES).join(storage::image(3));
    let valid = fs::read(&image).unwrap();
    let mut corrupt = valid.clone();
    corrupt[0] ^= 1;
    fs::write(&image, &corrupt).unwrap();
    let mut slot = storage::open(&output, id).unwrap();
    let error = slot
        .change(state["stamp"].as_str().unwrap(), Action::Apply, |_| {
            panic!("started switch")
        })
        .unwrap_err();
    assert!(error.contains("第 3 步"), "{error}");
    assert_eq!(slot.report().unwrap(), state);
    assert!(fixture_files(work).unwrap() == original);
    drop(slot);
    fs::write(&image, &valid).unwrap();
    let applied = run(&output, &state, Action::Apply);
    assert_eq!(applied["step"], 5);
    fs::write(&image, &corrupt).unwrap();
    let restored = run(&output, &applied, Action::Restore);
    assert_eq!(restored["step"], 0);
    assert!(fixture_files(work).unwrap() == original);
    assert!(fixture_files(path.parent().unwrap()).unwrap() == original);
    eprintln!("corrupt step 3 blocked direct apply, cursor unchanged, backup restore independent");
}

#[test]
fn configured_batch_layout_keeps_repeat_origins_skips_and_stale_checks() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join(ROOT);
    for path in paths(&roots) {
        let source = selected(&path);
        let raw = fs::read(&path).unwrap();
        let (map, records) = save_objects::decode(&raw).unwrap();
        let catalog = crate::object_layout::catalog();
        let Some(o) = records.objects.iter().find(|o| {
            o.anchor().is_some()
                && catalog
                    .iter()
                    .any(|c| c["id"] == o.id && c["single"] == false)
        }) else {
            continue;
        };
        let x = map.width - 1;
        let Some(y) = (0..map.height - 1).find(|&y| {
            records
                .objects
                .iter()
                .all(|o| o.col != x as i32 || !(y as i32..=y as i32 + 1).contains(&o.row))
        }) else {
            continue;
        };
        let batch = json!({"id":o.id,"col":x,"row":y,"count":4,"spacing":1});
        let requested = crate::object_layout::plan_saved_objects(
            source.clone(),
            Some(serde_json::from_value(batch.clone()).unwrap()),
        );
        let proof = &requested["plan"];
        assert_eq!(proof["inserted"], 2, "{proof}");
        let origin = |input: &Value| {
            serde_json::from_value::<Origin>(json!({"kind":"layout","source":source,
                 "selection":{"batch":input},"revision":proof["layout_revision"]}))
            .unwrap()
        };
        let mut changed = batch.clone();
        changed["count"] = json!(3);
        assert!(create(origin(&changed), &roots, &out, vec![]).is_err());
        assert!(!out.exists());
        let state = create(origin(&batch), &roots, &out, vec![]).unwrap();
        let file = Path::new(state["layout_path"].as_str().unwrap());
        let original = fs::read(file).unwrap();
        let applied = run(&out, &state, Action::Next);
        let saved: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        assert_eq!(saved["copied_from"].as_array().unwrap().len(), 2);
        assert_eq!(saved["copied_from"][0], saved["copied_from"][1]);
        assert_eq!(applied["layout_kind"], "batch");
        let compared = compare_file(&out, &packet(&applied, &raw)).unwrap();
        let report = &compared["layout"];
        assert_eq!(report["skipped"].as_array().unwrap().len(), 2);
        assert_eq!(report["rows"][1]["to"], json!([x, y + 1]));
        assert_eq!(report["rows"][0]["position"]["serial"], o.serial);
        assert_eq!(report["rows"][1]["position"]["serial"], o.serial);
        assert_eq!(compared["observation"]["check"]["unchanged"], 2);
        assert_eq!(compared["observation"]["check"]["protected_loss"], 0);
        let undone = run(&out, &applied, Action::Undo);
        assert!(fs::read(file).unwrap() == original);
        let redone = run(&out, &undone, Action::Redo);
        assert_eq!(redone["sha256"], applied["sha256"]);
        assert!(
            fs::read(Path::new(state["working"].as_str().unwrap()).join(&source.file)).unwrap()
                == raw
        );
        eprintln!(
            "{} batch, 2 points from one origin, 2 out of bounds, compare, undo and redo verified",
            o.id
        );
        return;
    }
    panic!("missing repeatable example")
}

#[test]
fn configured_template_layout_checks_last_group_and_protects_original_world() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    use ctw_structure::grid_edit::{generation::Scope, placement::Request};
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join(ROOT);
    for path in paths(&roots) {
        let source = selected(&path);
        let raw = fs::read(&path).unwrap();
        let (_, table) = save_objects::decode(&raw).unwrap();
        if !table
            .objects
            .iter()
            .any(|o| o.id == "portal" && o.anchor().is_some())
        {
            continue;
        }
        for (name, variant) in [
            ("portal_old.map", Some(8)),
            ("portal.map", Some(18)),
            ("temple1.map", None),
        ] {
            let request = Request {
                left: 0,
                top: 0,
                nearest: true,
                scope: Scope::Inner,
                variant,
            };
            let v = crate::map_copy::template::preview_template_copy(
                source.clone(),
                vec![],
                None,
                None,
                None,
                None,
                name.into(),
                request,
            );
            let proof = &v["placement"]["object_trial"];
            if proof["verified"] != true {
                continue;
            }
            let project = &v["project"];
            let mut changed = project.clone();
            changed["placement_sources"][0]["template_sha256"] = json!("f".repeat(64));
            let origin = |doc: &Value| {
                serde_json::from_value::<Origin>(json!({"kind":"layout","source":source,
                "selection":{"template":doc},"revision":proof["layout_revision"]}))
                .unwrap()
            };
            assert!(create(origin(&changed), &roots, &out, vec![]).is_err());
            assert!(!out.exists());
            let state = create(origin(project), &roots, &out, vec![]).unwrap();
            assert_eq!(state["layout_kind"], "template");
            let applied = run(&out, &state, Action::Next);
            let compared = compare_file(&out, &packet(&applied, &raw)).unwrap();
            assert_eq!(
                compared["layout"]["reference_sha256"],
                project["candidate_sha256"]
            );
            assert_eq!(
                compared["layout"]["placement"],
                project["placement_sources"][0]
            );
            assert_eq!(
                compared["observation"]["check"]["unchanged"],
                proof["inserted"]
            );
            assert_eq!(compared["observation"]["check"]["protected_loss"], 0);
            assert_ne!(project["candidate_sha256"], state["source_sha256"]);
            let prior = fixture_files(path.parent().unwrap()).unwrap();
            for side in ["working", "backup"] {
                assert!(
                    fixture_files(Path::new(applied[side].as_str().unwrap())).unwrap() == prior
                );
            }
            let restored = run(&out, &applied, Action::Restore);
            assert_eq!(restored["sha256"], state["sha256"]);
            eprintln!("template {name} variant {variant:?}, {} positions, {} skipped, map draft rechecked, world unchanged",proof["inserted"],proof["skipped"]);
            return;
        }
    }
    panic!("missing template with matching prototype")
}

#[test]
fn configured_layout_keeps_coincident_origins_and_rejects_stale_or_damaged_images() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join(ROOT);
    for path in paths(&roots) {
        let raw = fs::read(&path).unwrap();
        let (map, records) = save_objects::decode(&raw).unwrap();
        let fixed = records
            .objects
            .iter()
            .filter_map(|o| o.anchor().map(|a| (o.serial, a)))
            .collect::<Vec<_>>();
        let Some((index, (serial, anchor))) = fixed.iter().enumerate().find(|(_, (serial, a))| {
            fixed
                .iter()
                .any(|(s, b)| s != serial && a.col == b.col && a.row == b.row)
        }) else {
            continue;
        };
        let (left, top) = (0..map.width * map.height)
            .map(|p| (p % map.width, p / map.width))
            .find(|&(x, y)| fixed.iter().all(|(_, a)| (a.col, a.row) != (x, y)))
            .unwrap();
        let expected = fixture_files(path.parent().unwrap()).unwrap();
        let source = selected(&path);
        let preview = crate::save_structures::generation::rehearse_save_objects(
            source.clone(),
            crate::save_structures::generation::Selection::Copy {
                serials: vec![*serial],
                left,
                top,
            },
        )
        .unwrap();
        let result = &preview["result"];
        let revision = result["layout_revision"].as_str().unwrap();
        let draft = |x, rev: &str| Origin::Layout {
            source: source.clone(),
            selection: layout::Selection::Copy {
                serials: vec![*serial],
                left: x,
                top,
            },
            revision: rev.to_owned(),
        };
        assert!(create(draft(left, &"a".repeat(64)), &roots, &out, vec![]).is_err());
        assert!(create(draft(map.width, revision), &roots, &out, vec![]).is_err());
        let before = create(draft(left, revision), &roots, &out, vec![]).unwrap();
        let id = before["id"].as_str().unwrap();
        let work = Path::new(before["working"].as_str().unwrap());
        let backup = Path::new(before["backup"].as_str().unwrap());
        let image = Path::new(before["layout_path"].as_str().unwrap());
        let original = fs::read(image).unwrap();
        let a: Value = serde_json::from_slice(&original).unwrap();
        assert_eq!(a["anchors"].as_array().unwrap().len(), fixed.len());
        assert_eq!(a["anchors"][index], json!(anchor));
        assert_eq!(a["copied_from"], json!([]));
        let added = run(&out, &before, Action::Next);
        let dest = temp.path().join("save_projects");
        assert!(storage::open(&out, id)
            .unwrap()
            .export(added["stamp"].as_str().unwrap(), &dest, &[])
            .is_err());
        assert!(!dest.exists());
        let applied = fs::read(image).unwrap();
        let b: Value = serde_json::from_slice(&applied).unwrap();
        assert_eq!(b["copied_from"], json!([index]));
        let anchors = b["anchors"].as_array().unwrap();
        assert_eq!(anchors.len(), fixed.len() + 1);
        assert_eq!(&anchors[..fixed.len()], a["anchors"].as_array().unwrap());
        assert_eq!(
            anchors.last().unwrap(),
            &json!({"id":anchor.id,"col":left,"row":top})
        );
        assert!(
            fixture_files(work).unwrap() == expected && fixture_files(backup).unwrap() == expected
        );
        let details = storage::open(&out, id)
            .unwrap()
            .inspect(added["stamp"].as_str().unwrap())
            .unwrap();
        assert_eq!(details["layout"]["rows"][0]["record"], index);
        assert!(details["layout"]["shared"].as_u64().unwrap() > 0);
        let input = packet(&added, &raw);
        let observed = compare_file(&out, &input).unwrap();
        let snapshot = &observed["observation"];
        assert_eq!(snapshot["sha256"], source.sha256);
        assert_eq!(snapshot["before"], fixed.len());
        assert_eq!(snapshot["actual"], fixed.len());
        assert_eq!(snapshot["projected"], fixed.len() + 1);
        assert_eq!(snapshot["original_anchors"], a["anchors"]);
        assert_eq!(snapshot["actual_anchors"], a["anchors"]);
        assert_eq!(snapshot["original_serials"][index], *serial);
        assert_eq!(snapshot["original_serials"], snapshot["actual_serials"]);
        assert_eq!(snapshot["changes"]["rows"], json!([]));
        assert_eq!(snapshot["check"]["unchanged"], 1);
        assert_eq!(snapshot["check"]["protected_loss"], 0);
        assert_eq!(snapshot["check"]["protected_gain"], 0);
        assert_eq!(snapshot["same_instances_confirmed"], false);
        let mut damaged = input.clone();
        *damaged.last_mut().unwrap() ^= 1;
        assert!(compare_file(&out, &damaged).unwrap_err().contains("摘要"));
        assert!(compare_file(&out, &packet(&before, &raw)).is_err());
        let mut other = raw.clone();
        other[4] ^= 1;
        assert!(compare_file(&out, &packet(&added, &other))
            .unwrap_err()
            .contains("世界"));
        other[..8].copy_from_slice(&raw[..8]);
        other[0..4].fill(0);
        assert!(compare_file(&out, &packet(&added, &other)).is_err());
        assert_eq!(storage::open(&out, id).unwrap().report().unwrap(), added);
        let mut damage = applied.clone();
        damage[0] ^= 1;
        fs::write(image, &damage).unwrap();
        assert!(storage::open(&out, id).is_err());
        assert!(compare_file(&out, &input).is_err());
        assert_eq!(fs::read(image).unwrap(), damage);
        fs::write(image, &applied).unwrap();
        let undone = run(&out, &added, Action::Undo);
        assert_eq!(fs::read(image).unwrap(), original);
        let redone = run(&out, &undone, Action::Redo);
        assert_eq!(fs::read(image).unwrap(), applied);
        run(&out, &redone, Action::Restore);
        assert_eq!(fs::read(image).unwrap(), original);
        assert!(
            fixture_files(path.parent().unwrap()).unwrap() == expected
                && fixture_files(work).unwrap() == expected
        );
        eprintln!("copied one of a shared cell into layout: {} original anchors, {} files unchanged, reversed and replayed",fixed.len(),expected.len());
        return;
    }
    panic!("需要同格记录样本");
}

// A separate test executable exits without unwinding, releasing the file
// lock but leaving the pending operation exactly as a restart would see it.
#[test]
#[ignore = "Child of configured_session_interruptions; disposable session only"]
fn interruption_child() {
    let root = PathBuf::from(std::env::var_os("CTW_TRIAL_CHILD_ROOT").unwrap());
    assert!(root.starts_with(std::env::temp_dir()) && root.file_name().unwrap() == ROOT);
    let id = std::env::var("CTW_TRIAL_CHILD_ID").unwrap();
    let phase = std::env::var("CTW_TRIAL_CHILD_PHASE").unwrap();
    let mut s = storage::open(&root, &id).unwrap();
    let r = s.report().unwrap();
    let stamp = r["stamp"].as_str().unwrap();
    let op = if phase == "undo" {
        Action::Undo
    } else {
        Action::Apply
    };
    s.change(stamp, op, |point| {
        if point == phase {
            std::process::exit(34);
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(phase, "undo");
    assert_eq!(s.report().unwrap()["step"], 0);
}

#[test]
fn configured_session_interruptions() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let path = sample(&roots, true);
    let folder = path.parent().unwrap();
    let original = fixture_files(folder).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join(ROOT);
    let source = Source::selected(&selected(&path));
    let old = crate::save_table(&original[source.file()], true)
        .unwrap()
        .remove(0);
    let plan = Plan {
        technology: vec![crate::save_project::Change {
            id: old.id,
            before: old.value,
            progress: old.progress,
            after: if old.value == 2 { 0 } else { 2 },
        }],
        ..Plan::default()
    };
    let review = Review::run(&roots, &source, plan.clone()).unwrap();
    let draft = Origin::Draft {
        source: source.clone(),
        plan,
        revision: review.revision.clone(),
    };
    let start = create(draft, &roots, &output, vec![]).unwrap();
    let id = start["id"].as_str().unwrap();
    let dir = output.join(id);
    let work = Path::new(start["working"].as_str().unwrap());
    let backup = Path::new(start["backup"].as_str().unwrap());
    let child = |phase: &str| {
        let name = format!(
            "{}::interruption_child",
            module_path!().split_once("::").unwrap().1
        );
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--ignored", "--test-threads=1"])
            .env("CTW_TRIAL_CHILD_ROOT", &output)
            .env("CTW_TRIAL_CHILD_ID", id)
            .env("CTW_TRIAL_CHILD_PHASE", phase)
            .output()
            .unwrap();
        assert_eq!(
            status.status.code(),
            Some(if phase == "undo" { 0 } else { 34 }),
            "{}\n{}",
            String::from_utf8_lossy(&status.stdout),
            String::from_utf8_lossy(&status.stderr)
        );
    };
    let mut state = start.clone();
    for phase in ["before", "after"] {
        let mut s = storage::open(&output, id).unwrap();
        for action in [Action::Undo, Action::Redo, Action::Restore, Action::Recover] {
            assert!(s
                .change(state["stamp"].as_str().unwrap(), action, |_| Ok(()))
                .is_err());
        }
        let res = s.change(state["stamp"].as_str().unwrap(), Action::Apply, |point| {
            if point == phase {
                Err("模拟校验失败".into())
            } else {
                Ok(())
            }
        });
        assert!(res.unwrap_err().contains("已恢复到第 0 步"));
        drop(s);
        assert!(fixture_files(work).unwrap() == original);
        child(phase);
        let mut s = storage::open(&output, id).unwrap();
        let pending = s.report().unwrap();
        assert!(s
            .export(
                pending["stamp"].as_str().unwrap(),
                &temp.path().join("save_projects"),
                &[]
            )
            .is_err());
        assert!(s.inspect(pending["stamp"].as_str().unwrap()).is_err());
        assert!(s
            .inspect_with(pending["stamp"].as_str().unwrap(), Some(&review.bytes))
            .is_err());
        assert_eq!(pending["step"], 0);
        assert_eq!(pending["pending"], 1);
        assert_eq!(pending["actual"], usize::from(phase == "after"));
        assert!(s
            .change(
                pending["stamp"].as_str().unwrap(),
                Action::Apply,
                |_| Ok(())
            )
            .is_err());
        drop(s);
        state = run(&output, &pending, Action::Recover);
        assert!(fixture_files(work).unwrap() == original);
        assert_eq!(state["through"], 0);
    }
    let end = run(&output, &state, Action::Next);
    assert_eq!(end["sha256"], digest(&review.bytes));
    child("undo");
    let restored = storage::open(&output, id).unwrap().report().unwrap();
    assert_eq!(restored["step"], 0);
    assert_eq!(restored["through"], 1);
    assert!(fixture_files(work).unwrap() == original);
    for path in [
        backup.join(source.file()),
        work.join("info"),
        work.join(source.file()),
        backup.join("game1.sav"),
        dir.join(META),
        dir.join(STATE),
    ] {
        let correct = fs::read(&path).unwrap();
        let mut changed = correct.clone();
        changed[0] ^= 1;
        fs::write(&path, &changed).unwrap();
        assert!(storage::open(&output, id).is_err());
        assert!(fs::read(&path).unwrap() == changed);
        fs::write(&path, &correct).unwrap();
    }
    fs::write(work.join("extra"), b"outside").unwrap();
    assert!(storage::open(&output, id).is_err());
    fs::remove_file(work.join("extra")).unwrap();
    let step = dir.join(IMAGES).join(storage::image(1));
    fs::write(&step, b"wrong").unwrap();
    let mut s = storage::open(&output, id).unwrap();
    assert!(s
        .change(
            restored["stamp"].as_str().unwrap(),
            Action::Redo,
            |_| Ok(())
        )
        .is_err());
    assert!(
        fixture_files(folder).unwrap() == original
            && fixture_files(backup).unwrap() == original
            && fixture_files(work).unwrap() == original
    );
    eprintln!("failures before/after, 2 interrupted processes, undo in new process, 8 file conflicts and stale transitions checked");
}
