//! Files live in disposable tool profiles. All generation and removal below
//! operate on owned Frames, including the optional real-world sample.
use super::*;
use archive::Scope;
use std::path::Path;

fn names() -> BTreeMap<u16, String> {
    (0..=512).map(|id| (id, format!("block_{id}"))).collect()
}
fn world() -> (Frame, Layout, Request) {
    let (mut f, l, r) = setup();
    for (i, x) in [0, 10].into_iter().enumerate() {
        f.registrations.push(Registration {
            index: i as u32,
            kind: 15 + i as u32,
            anchor: [0; 4],
            bounds: Bounds {
                col: x,
                row: 8,
                width: 1,
                height: 2,
            },
        });
    }
    (f, l, r)
}
fn load(dir: &Path, f: &Frame) -> History {
    let mut h = History::default();
    h.load(dir, Scope::sample(6, 1, f), f, names()).unwrap();
    h
}
fn generate(dir: &Path) -> (Frame, Frame, u32) {
    let (mut f, l, mut r) = world();
    f.tiles[3 * 12 + 3].0 = 99;
    r.overwrite = true;
    let plan = Placement::plan(&f, &l, r).unwrap();
    let mut h = load(dir, &f);
    let mut sim = Sim::new(&f);
    let mut r = commit::run(&mut sim, &f, &plan, &mut h);
    h.flush();
    h.report(&mut r);
    assert!(r["verified"] == true && r["persisted"] == true, "{r}");
    (f, sim.copy, r["record_index"].as_u64().unwrap() as u32)
}
fn moved_game(f: &mut Frame) {
    f.owner.pid += 100;
    f.owner.signature = "fresh".into();
    f.owner.world_session = "b".repeat(64);
    f.registrations.reverse();
    for (n, r) in f.registrations.iter_mut().enumerate() {
        r.index = n as u32;
    }
    for o in &mut f.objects {
        o.addr += 0x110000;
        o.class = "another base".into();
    }
    f.objects.sort();
}
fn single(h: &mut History, f: &Frame) -> plan::Plan {
    let mut plans = h.plans(f).unwrap();
    assert_eq!(plans.len(), 1);
    plans.pop().unwrap()
}
fn file(dir: &Path, f: &Frame) -> std::path::PathBuf {
    let folder = Scope::sample(6, 1, f).folder(dir).unwrap();
    std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|s| s == "json"))
        .unwrap()
}

#[test]
fn restart_rebinds_by_serial_restores_original_ground_and_forgets_after_deletion() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let (mut original, mut f, index) = generate(dir);
    let txt = std::fs::read_to_string(file(dir, &f)).unwrap();
    for s in [
        "addr",
        "pid",
        "signature",
        "world_session",
        "confirmation",
        "vtable",
        "token",
    ] {
        assert!(!txt.contains(&serde_json::to_string(&s).unwrap()));
    }
    let app_reopened = single(&mut load(dir, &f), &f);
    assert_eq!(app_reopened.registration.index, index);
    assert_eq!(app_reopened.site["restored"], true);
    assert_eq!(app_reopened.members.len(), 2);
    moved_game(&mut f);
    moved_game(&mut original);
    let mut h = load(dir, &f);
    let plan = single(&mut h, &f);
    assert!(plan.require(index, app_reopened.token()).is_err());
    assert_eq!(plan.members.len(), 2);
    assert_ne!(app_reopened.members[0].address(), plan.members[0].address());
    let restored = execute::rehearsal(&f, &plan);
    assert_eq!(restored.tiles, original.tiles);
    assert_eq!(restored.objects, original.objects);
    h.settle(&plan, &mut json!({"verified":true}));
    assert!(load(dir, &restored).plans(&restored).unwrap().is_empty());
}
#[test]
fn same_size_other_slot_other_level_and_replaced_campaign_do_not_match() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let (_, mut f, _) = generate(dir);
    for (slot, level) in [(7, 1), (6, 2)] {
        let mut h = History::default();
        h.load(dir, Scope::sample(slot, level, &f), &f, names())
            .unwrap();
        assert!(h.plans(&f).unwrap().is_empty());
    }
    f.registrations[0].bounds.col += 1;
    assert!(load(dir, &f).plans(&f).unwrap().is_empty());
    f.registrations[0].bounds.col -= 1;
    let mut other = f.registrations[0].clone();
    other.index = 81;
    other.bounds = Bounds {
        col: 3,
        row: 3,
        width: 1,
        height: 1,
    };
    f.registrations.push(other);
    let plan = single(&mut load(dir, &f), &f);
    let restored = execute::rehearsal(&f, &plan);
    assert_eq!(restored.at(3, 3), f.at(3, 3));
    assert_eq!(restored.at(6, 3), Some((EMPTY, EMPTY)));
}
#[test]
fn replacement_foreign_objects_background_and_identical_rebuild_survive() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let (_, mut f, _) = generate(dir);
    let old = f.objects.iter_mut().find(|o| o.id == "portal").unwrap();
    old.serial += 100;
    let portal = old.clone();
    f.objects.push(fixture("shop", 3, 3, 99));
    f.objects.sort();
    f.tiles[4 * 12 + 4] = (212, 177);
    f.tiles[3 * 12 + 6].1 = 299;
    let mut h = load(dir, &f);
    let q = single(&mut h, &f);
    assert!(!q.members.iter().any(|m| m.0 == portal));
    // An intermediate scan sees a removed inner layer. It must stay retired
    // even when someone places the very same material later.
    f.tiles[3 * 12 + 5].1 = EMPTY;
    single(&mut h, &f);
    f.tiles[3 * 12 + 5].1 = 8;
    moved_game(&mut f);
    let mut h = load(dir, &f);
    let plan = single(&mut h, &f);
    let end = execute::rehearsal(&f, &plan);
    assert_eq!(end.at(3, 3), f.at(3, 3));
    assert_eq!(end.at(4, 4), Some((212, 177)));
    assert_eq!(end.at(5, 3), Some((31, 8)));
    assert_eq!(end.at(6, 3), Some((EMPTY, 299)));
    assert!(end.objects.iter().any(|o| o.serial == portal.serial));
    assert!(end.objects.iter().any(|o| o.serial == 99));
    assert_eq!(plan.members.len(), 1);
    assert!(plan.site["protected_layers"].as_u64().unwrap() >= 3);
}
#[test]
fn wrong_object_same_anchor_or_reused_serial_never_binds() {
    for i in 0..5 {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let (_, f, _) = generate(dir);
        let mut current = f.clone();
        let pos = current
            .objects
            .iter()
            .position(|v| v.id == "portal")
            .unwrap();
        let o = &mut current.objects[pos];
        match i {
            0 => o.serial += 1,
            1 => o.id = "shop".into(),
            2 => o.col += 1,
            3 => o.position[1] = 1.0f64.to_bits(),
            _ => {
                let duplicate = fixture("shop", 10, 3, o.serial);
                current.objects.push(duplicate);
            }
        }
        let plan = single(&mut load(dir, &current), &current);
        assert!(!plan.members.iter().any(|m| m.0.id == "portal"));
        let later = single(&mut load(dir, &f), &f);
        assert!(!later.members.iter().any(|m| m.0.id == "portal"));
    }
}
#[test]
fn corrupt_or_relabelled_record_cannot_authorize_an_edit() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let (_, f, _) = generate(dir);
    let path = file(dir, &f);
    let raw = std::fs::read(&path).unwrap();
    let mut bad = names();
    bad.insert(8, "different".into());
    assert!(History::default()
        .load(dir, Scope::sample(6, 1, &f), &f, bad)
        .is_err());
    let mut payload: Value = serde_json::from_slice(&raw).unwrap();
    payload["body"]["records"][0][1]["cells"][0][0] = json!(999);
    for bytes in [
        serde_json::to_vec(&payload).unwrap(),
        raw[..raw.len() / 2].to_vec(),
    ] {
        std::fs::write(&path, &bytes).unwrap();
        let mut h = History::default();
        assert!(h.load(dir, Scope::sample(6, 1, &f), &f, names()).is_err());
        assert!(h.plans(&f).unwrap().is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}
#[test]
fn partial_removal_does_not_repeat_a_confirmed_object_after_restart() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let (_, f, _) = generate(dir);
    let mut h = load(dir, &f);
    let first = single(&mut h, &f);
    let (mut partial, mut result) = execute::interrupted(&f, &first, 1);
    assert_eq!(result["deleted_objects"], 1);
    h.settle(&first, &mut result);
    partial.objects.push(first.members[0].0.clone());
    partial.objects.sort();
    moved_game(&mut partial);
    let next = single(&mut load(dir, &partial), &partial);
    assert_eq!(next.members.len(), 1);
    assert_eq!(next.members[0].0.serial, first.members[1].0.serial);
}
#[test]
#[ignore = "Reads the active world and templates only. All placement, re-entry and removal occur in owned copies and a temporary directory."]
fn loaded_profile_and_reopened_structures() {
    let mut p = open().unwrap();
    let (owner, d) = Owner::current(&mut p).unwrap();
    let original = Frame::read(&mut p, &owner).unwrap();
    let scope = Scope::current(&mut p, &owner).unwrap();
    scope.verify_save(&original);
    let dictionary = crate::map_edit::structure_names(&p, d.1).unwrap();
    let mut archive = History::default();
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    archive
        .load(dir, scope.clone(), &original, dictionary.clone())
        .unwrap();
    let mut world = original.clone();
    let mut reports = 0;
    for file in ["room_mine_24.map", "portal.map", "stone_eater_room_14.map"] {
        let l = Layout::read(&mut p, &world, &archive, file, 1).unwrap();
        let plan = (0..world.tiles.len())
            .find_map(|i| {
                let (x, y) = (i % world.width, i / world.width);
                let r = Request {
                    file: l.file.clone(),
                    variant: 1,
                    col: x,
                    row: y,
                    overwrite: false,
                    tiles_only: false,
                    accept_review: false,
                    whole_room: false,
                    charred_stones: false,
                    repairs: vec![],
                    token: l.token.clone(),
                };
                Placement::plan(&world, &l, r).ok()
            })
            .expect("no free location");
        let mut sim = Sim::new(&world);
        let mut r = commit::run(&mut sim, &world, &plan, &mut archive);
        archive.flush();
        archive.report(&mut r);
        assert!(r["persisted"] == true && r["verified"] == true, "{r}");
        eprintln!(
            "detached {file} cells={} layers={} objects={}",
            r["placed_cells"], r["placed_layers"], r["placed_objects"]
        );
        world = sim.copy;
        reports += 1;
    }
    drop(archive);
    let mut reopened = History::default();
    reopened
        .load(dir, scope.clone(), &world, dictionary.clone())
        .unwrap();
    assert_eq!(reopened.plans(&world).unwrap().len(), reports);
    drop(reopened);
    moved_game(&mut world);
    let mut reentered = History::default();
    reentered
        .load(dir, scope.clone(), &world, dictionary.clone())
        .unwrap();
    for step in 0..reports {
        let mut plans = reentered.plans(&world).unwrap();
        assert_eq!(plans.len(), reports - step);
        let plan = plans.remove(0);
        assert_eq!(plan.site["restored"], true);
        world = execute::rehearsal(&world, &plan);
        reentered.settle(&plan, &mut json!({"verified":true}));
    }
    let mut check = History::default();
    check.load(dir, scope.clone(), &world, dictionary).unwrap();
    assert!(check.plans(&world).unwrap().is_empty());
    assert!(original.tiles == world.tiles);
    assert_eq!(original.objects.len(), world.objects.len());
    assert_eq!(Scope::current(&mut p, &owner).unwrap(), scope);
    eprintln!("profile={scope:?} records={reports} old/new session, all {} grid pairs restored; no game edits",original.tiles.len());
}

// A separate process has none of the in-memory state of its parent.
#[test]
fn cold_start_opens_an_independent_process() {
    const CHECK: &str = "CTW_STRUCTURE_READ_TEST_DIR";
    if let Some(path) = std::env::var_os(CHECK) {
        let (f, l, r) = world();
        let mut before = f.clone();
        before.tiles[3 * 12 + 3].0 = 99;
        let plan = Placement::plan(
            &before,
            &l,
            Request {
                overwrite: true,
                ..r
            },
        )
        .unwrap();
        let mut sim = Sim::new(&before);
        let _ = run(&mut sim, &before, &plan);
        moved_game(&mut sim.copy);
        let mut h = load(Path::new(&path), &sim.copy);
        let recovered = single(&mut h, &sim.copy);
        assert_eq!(recovered.site["restored"], true);
        assert_eq!(recovered.members.len(), 2);
        let end = execute::rehearsal(&sim.copy, &recovered);
        assert_eq!(end.tiles, before.tiles);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (_, world, _) = generate(dir.path());
    let path = file(dir.path(), &world);
    let bytes = std::fs::read(&path).unwrap();
    let child=std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--exact").arg("structure_sites::generation::tests::persistence::cold_start_opens_an_independent_process")
        .env(CHECK,dir.path()).output().unwrap();
    let log = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success() && log.contains("1 passed"), "{log}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn edit_then_back_to_same_material_is_not_reclaimed() {
    let dir = tempfile::tempdir().unwrap();
    let (_, f, idx) = generate(dir.path());
    let mut h = load(dir.path(), &f);
    let old = single(&mut h, &f);
    h.protect(&[(6, 3, 2), (4, 4, 3), (6, 3, 2)]);
    h.flush();
    let fresh = single(&mut load(dir.path(), &f), &f);
    assert!(fresh.require(idx, old.token()).is_err());
    let end = execute::rehearsal(&f, &fresh);
    assert_eq!(end.at(6, 3), Some((EMPTY, 5)));
    assert_eq!(end.at(4, 4), f.at(4, 4));
    assert_eq!(fresh.site["protected_layers"], 1);
}

#[test]
fn protect_crossing_object_and_original_room_at_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let (_, mut f, _) = generate(dir.path());
    let mut crossing = fixture("shop", 2, 3, 901);
    crossing.position = [150.0_f64, 210.0, 180.0, 60.0].map(f64::to_bits);
    f.objects.push(crossing.clone());
    f.objects.sort();
    let mut h = load(dir.path(), &f);
    let plan = single(&mut h, &f);
    assert!(plan.surrounding.contains(&crossing));
    let after = execute::rehearsal(&f, &plan);
    assert_eq!(after.at(3, 3), f.at(3, 3));
    assert!(after.objects.contains(&crossing));
    assert_eq!(after.at(5, 3), Some((31, EMPTY)));
    let mut changed = f.clone();
    changed.objects.retain(|o| o.serial != 901);
    assert!(execute::check_context(&f, &changed, &plan, 0, false).is_err());
    let mut status = json!({"verified":true});
    h.settle(&plan, &mut status);
    assert!(status["history_warning"].is_string());
    let still = single(&mut load(dir.path(), &after), &after);
    assert_eq!(still.site["ready"], false);
}

#[test]
fn natural_deletion_cannot_claim_manual_layers_or_entities() {
    let dir = tempfile::tempdir().unwrap();
    let (_, f, _) = generate(dir.path());
    let mut h = load(dir.path(), &f);
    let mut natural = single(&mut h, &f);
    natural.restore = None;
    natural.registration.index = 1;
    natural.site["generated"] = json!(false);
    natural.site["record_index"] = json!(1);
    let orig = natural.token().to_string();
    h.protect_rooms(std::slice::from_mut(&mut natural)).unwrap();
    assert!(natural.targets.is_empty() && natural.members.is_empty());
    assert_eq!(natural.site["ready"], false);
    assert_ne!(natural.token(), orig);
}

#[test]
fn second_window_cannot_resurrect_removed_records() {
    let d = tempfile::tempdir().unwrap();
    let (_, f, _) = generate(d.path());
    let mut h = load(d.path(), &f);
    let mut second = load(d.path(), &f);
    let plan = single(&mut h, &f);
    let _ = execute::rehearsal(&f, &plan);
    h.settle(&plan, &mut json!({"verified":true}));
    let result = std::fs::read(file(d.path(), &f)).unwrap();
    assert!(second.require_live(plan.registration.index).is_err());
    second.protect(&[(3, 3, 1)]);
    second.flush();
    let mut warning = json!({});
    second.report(&mut warning);
    assert!(warning["history_warning"].is_string());
    assert_eq!(std::fs::read(file(d.path(), &f)).unwrap(), result);
    assert!(load(d.path(), &f).plans(&f).unwrap().is_empty());
}

#[test]
fn no_landmarks_placement_does_not_invalidate_its_own_world_witness() {
    let root = tempfile::tempdir().unwrap();
    let (mut original, _, _) = setup();
    original.objects.clear();
    for (n, tile) in original.tiles.iter_mut().enumerate() {
        *tile = ((n % 3) as u16, 41);
    }
    let mut h = load(root.path(), &original);
    let mut f = original.clone();
    let mut changes = vec![];
    for (n, tile) in f.tiles.iter_mut().take(60).enumerate() {
        changes.push(Stamp {
            col: (n % f.width) as i32,
            row: (n / f.width) as i32,
            before: [tile.0, tile.1],
            after: [105, tile.1],
        });
        tile.0 = 105;
    }
    h.add(history::Placed {
        name: "段落".into(),
        file: "sample.map".into(),
        variant: 1,
        bounds: Bounds {
            col: 0,
            row: 0,
            width: 12,
            height: 5,
        },
        overlaps: vec![],
        objects: vec![],
        protected: vec![0; changes.len()],
        changes,
    });
    h.flush();
    moved_game(&mut f);
    let plan = single(&mut load(root.path(), &f), &f);
    assert_eq!(plan.layer_count(), 60);
    assert_eq!(execute::rehearsal(&f, &plan).tiles, original.tiles);
    for (n, t) in f.tiles.iter_mut().enumerate().skip(60) {
        *t = ((n % 4) as u16, 51);
    }
    assert!(load(root.path(), &f).plans(&f).unwrap().is_empty());
}

#[test]
fn regular_map_refresh_watches_just_live_layers_in_the_same_session() {
    let root = tempfile::tempdir().unwrap();
    let (_, f, _) = generate(root.path());
    let mut h = load(root.path(), &f);
    let (mut front, mut inner): (Vec<_>, Vec<_>) = f
        .tiles
        .iter()
        .map(|&(a, b)| (i64::from(a), i64::from(b)))
        .unzip();
    let changed = |h: &History, a: &[i64], b: &[i64]| h.changed_on_map(&f.owner, f.width, a, b);
    assert!(!changed(&h, &front, &inner));
    front[0] = 1;
    inner[3 * f.width + 3] = 6; // only the front belongs to the record here
    assert!(!changed(&h, &front, &inner));
    let pos = 3 * f.width + 5;
    inner[pos] = 115;
    assert!(changed(&h, &front, &inner));
    let mut game = f.clone();
    moved_game(&mut game);
    assert!(!h.changed_on_map(&game.owner, f.width, &front, &inner));
    let mut changed_frame = f.clone();
    changed_frame.tiles[pos].1 = 115;
    single(&mut h, &changed_frame);
    assert!(!changed(&h, &front, &inner));
    let restored = execute::rehearsal(&f, &single(&mut load(root.path(), &f), &f));
    assert_eq!(restored.tiles[pos], f.tiles[pos]);
}

// The optional installation audit projects real files onto owned terrain,
// then re-opens a disposable receipt under new process addresses. No production
// Writer, save directory or process handle is available to this helper.
pub(in crate::structure_sites::generation) fn replay_reviewed(
    l: &Layout,
    names: &BTreeMap<u16, String>,
) {
    let width = (l.width + 6).max(16);
    let height = (l.height + 6).max(12);
    let mut f = Frame {
        unit: 60,
        owner: owner(),
        width,
        tiles: vec![(EMPTY, EMPTY); width * height],
        objects: vec![fixture("shop", 0, 0, 27)],
        registrations: vec![],
    };
    for (i, x) in [0, width - 1].into_iter().enumerate() {
        f.registrations.push(Registration {
            index: i as u32,
            kind: 15 + i as u32,
            anchor: [0; 4],
            bounds: Bounds {
                col: x,
                row: 0,
                width: 1,
                height: 2,
            },
        });
    }
    f.tiles[0] = (1, 2);
    let mut r = Request {
        file: l.file.clone(),
        variant: l.variant,
        col: 3,
        row: 3,
        overwrite: false,
        tiles_only: false,
        accept_review: false,
        whole_room: false,
        charred_stones: false,
        repairs: vec![],
        token: l.token.clone(),
    };
    let key = format!("{}#{}", l.file, l.variant);
    if l.report.needs_review() || l.object_error.is_some() {
        assert!(
            Placement::plan(&f, l, r.clone()).is_err(),
            "{key} did not require review"
        );
        r.accept_review = true;
    }
    let only = l.object_error.is_some();
    if only {
        assert!(Placement::plan(&f, l, r.clone()).is_err(), "{key}");
    }
    let mut bare = r.clone();
    bare.tiles_only = true;
    bare.accept_review = false;
    let blocks = Placement::plan(&f, l, bare).unwrap();
    assert!(blocks.members.is_empty());
    let plan = if only {
        blocks
    } else {
        if !l.report.repairable.is_empty() {
            let partial = Placement::plan(&f, l, r.clone()).expect("may skip optional markers");
            assert_eq!(partial.summary["skipped"], l.issues);
            assert!(l.report.support.len() >= l.report.repairable.len());
            for (option, &[x, y]) in l.report.repairable.iter().zip(&l.report.support) {
                r.repairs.push([option.record, x, y]);
            }
            let mut invalid = r.clone();
            invalid.repairs[0][1] = usize::MAX;
            assert!(Placement::plan(&f, l, invalid).is_err());
            let mut invalid = r.clone();
            invalid.repairs[0][0] = 0;
            assert!(Placement::plan(&f, l, invalid).is_err());
            let mut invalid = r.clone();
            invalid.tiles_only = true;
            assert!(Placement::plan(&f, l, invalid).is_err());
        }
        let p = Placement::plan(&f, l, r).unwrap_or_else(|e| panic!("{key} {e}"));
        assert_eq!(
            p.members.len(),
            l.markers.len() + l.report.repairable.len(),
            "{key}"
        );
        assert_eq!(p.summary["skipped"], l.issues - l.report.repairable.len());
        assert_eq!(p.stamps, blocks.stamps, "{key}");
        p
    };
    let root = tempfile::tempdir().unwrap();
    let load = |f: &Frame| {
        let mut history = History::default();
        history
            .load(root.path(), Scope::sample(6, 1, f), f, names.clone())
            .unwrap();
        history
    };
    let mut h = load(&f);
    let mut sim = Sim::new(&f);
    let mut reply = commit::run(&mut sim, &f, &plan, &mut h);
    h.flush();
    h.report(&mut reply);
    assert!(
        reply["verified"] == true && reply["persisted"] == true,
        "{key} {reply}"
    );
    assert_eq!(reply["placed_objects"], plan.members.len(), "{key}");
    assert_eq!(sim.copy.at(0, 0), Some((1, 2)));
    moved_game(&mut sim.copy);
    moved_game(&mut f);
    let mut h = load(&sim.copy);
    let p = single(&mut h, &sim.copy);
    assert_eq!(p.members.len(), plan.members.len(), "{key}");
    let restored = execute::rehearsal(&sim.copy, &p);
    assert_eq!(restored.objects, f.objects, "{key}");
    assert!(
        restored.tiles == f.tiles,
        "{key} changed a non-template layer or failed to restore"
    );
}

#[test]
fn ownership_is_retired_at_first_conflicting_live_identity() {
    for serial_conflict in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (_, mut f, _) = generate(dir.path());
        let mut h = load(dir.path(), &f);
        let original = f.objects.iter().find(|o| o.id == "portal").unwrap().clone();
        assert!(single(&mut h, &f)
            .members
            .iter()
            .any(|m| m.0.id == "portal"));
        let mut other = fixture("shop", 10, 3, 801);
        if serial_conflict {
            other.serial = original.serial;
        } else {
            other.addr = original.addr;
        }
        f.objects.push(other);
        let ambiguous = single(&mut h, &f);
        assert!(!ambiguous.members.iter().any(|m| m.0.id == "portal"));
        f.objects.pop();
        assert!(!single(&mut h, &f)
            .members
            .iter()
            .any(|m| m.0.id == "portal"));
        moved_game(&mut f);
        let plan = single(&mut load(dir.path(), &f), &f);
        assert!(!plan.members.iter().any(|m| m.0.id == "portal"));
        assert!(execute::rehearsal(&f, &plan)
            .objects
            .iter()
            .any(|o| o.id == "portal"));
    }
}
