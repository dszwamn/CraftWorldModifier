use super::*;

#[test]
#[ignore = "Reads installed templates, publisher binding and current world only. Never submits a request."]
fn inspect_loaded_rooms() {
    let mut p = open().unwrap();
    let (owner, d) = Owner::current(&mut p).unwrap();
    let frame = Frame::read(&mut p, &owner).unwrap();
    let s = p.read_bytes(p.base + 0xe1837c, 24).unwrap();
    let n = u32::from_le_bytes(s[16..20].try_into().unwrap()) as usize;
    if n <= 15 && s[..n].is_ascii() {
        println!("Script root {:?}", std::str::from_utf8(&s[..n]).unwrap());
    } else {
        println!("Script root long {} bytes", n);
    }
    let mut h = History::default();
    h.bind(&owner);
    let mut errors = vec![];
    for file in [
        CASTLE,
        OLD_CASTLE,
        GOLEM,
        "room_mine_01.map",
        "room_mine_24.map",
        "tf_left_bridge.map",
        "t.map",
    ] {
        let layout = Layout::read(&mut p, &frame, &h, file, 1).unwrap();
        println!(
            "WHOLE {file} {} × {} {:?}",
            layout.width,
            layout.height,
            layout.modes.public()
        );
        if file == GOLEM && layout.modes.stone.is_none() {
            errors.push("charred-stone".to_string());
        }
        if layout.modes.whole.is_none() {
            errors.push(format!("{file} {:?}", layout.modes.reason));
            continue;
        }
        let spot = (0..frame.tiles.len())
            .find_map(|idx| {
                let (x, y) = ((idx % frame.width + 32) % frame.width, idx / frame.width);
                let r = Request {
                    file: file.into(),
                    variant: 1,
                    col: x,
                    row: y,
                    token: layout.token.clone(),
                    whole_room: true,
                    accept_review: true,
                    tiles_only: false,
                    overwrite: false,
                    repairs: vec![],
                    charred_stones: false,
                };
                Placement::plan(&frame, &layout, r).ok()
            })
            .expect("no empty spot");
        // No editor state, game queue, script or placement changes.
        let spec = spot.native.as_ref().unwrap();
        let _seal = runtime::definition(&p, d, file, spec).unwrap();
        current_layout(&spot, &frame, &frame).unwrap();
        println!("PLAN {file} {}", spot.summary);
    }
    assert!(errors.is_empty(), "{errors:?}");
    owner.require(&mut p).unwrap();
}

#[test]
fn catalog_binds_a_single_game_asset_to_each_selection() {
    let entries = catalog();
    assert_eq!(
        entries.len(),
        include_str!("catalog.sha256").lines().count()
    );
    for (key, expected) in entries {
        assert!(expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(known_file(key, expected), "{key}");
    }
    let d = catalog()[CASTLE];
    for name in [
        "",
        "foo.map",
        "../l1_coop_castle.map",
        OLD_CASTLE,
        "l1_coop_castle.MAP",
    ] {
        assert!(!known_file(name, d));
    }
    assert!(!known_file(CASTLE, &"0".repeat(64)));
    for x in [8, 12] {
        assert!(archive_optional(GOLEM, 1, (24, 12), STONE, x, 8));
        for (file, variant, size, id, col, row) in [
            (CASTLE, 1, (24, 12), STONE, x, 8),
            (GOLEM, 1, (24, 12), CRATER, x, 8),
            (GOLEM, 2, (24, 12), STONE, x, 8),
            (GOLEM, 1, (24, 11), STONE, x, 8),
            (GOLEM, 1, (24, 12), STONE, x + 1, 8),
            (GOLEM, 1, (24, 12), STONE, x, 9),
        ] {
            assert!(!archive_optional(file, variant, size, id, col, row));
        }
    }
}

#[test]
#[ignore = "Installed .map files and read-only registry. Plans, receipts and removal run only on detached frames."]
fn inspect_supported_assemblies() {
    use ctw_structure::grid_edit::placement::footprint;
    let mut p = open().unwrap();
    let (owner, d) = Owner::current(&mut p).unwrap();
    let image = std::path::PathBuf::from(p.image_path().unwrap());
    let root = image.parent().unwrap().join("Levels");
    let names = crate::map_edit::structure_names(&p, d.1).unwrap();
    let table = crate::get_structure_catalog();
    let rows = table["rows"].as_array().unwrap();
    let mut all = vec![];
    let mut reasons = BTreeMap::<String, usize>::new();
    let empty = Frame {
        unit: 60,
        owner: owner.clone(),
        width: d.2 as usize,
        tiles: vec![(EMPTY, EMPTY); d.2 as usize * d.3 as usize],
        objects: vec![],
        registrations: vec![],
    };
    for entry in rows {
        let file = entry["file"].as_str().unwrap();
        let (t, bytes) = crate::room_templates::checked_file(&root, entry).unwrap();
        let digest = crate::save_snapshots::digest(&bytes);
        assert!(known_file(file, &digest), "{file}");
        let mut fp = match footprint(&t, &bytes, 1, &names) {
            Ok(fp) => fp,
            Err(_) => {
                *reasons.entry("materials".into()).or_default() += 1;
                continue;
            }
        };
        let mut report = attachments::Report::default();
        let problem = match attachments::project(file, 1, &digest, &t, &mut fp) {
            Ok(r) => {
                report = r;
                None
            }
            Err(e) => Some(e),
        };
        if fp.width > d.2 as usize
            || fp.height > d.3 as usize
            || fp.cells.len() > attachments::capacity(file, 1)
        {
            *reasons.entry("size".into()).or_default() += 1;
            continue;
        }
        all.push((file, t, bytes, digest, fp, report, problem));
    }
    let ids = all.iter().flat_map(|(_, _, _, _, fp, report, _)| {
        fp.objects
            .markers
            .iter()
            .map(|m| m.id.as_str())
            .chain(report.repairable.iter().map(|m| m.id.as_str()))
    });
    let available = crate::world_objects::catalog_items(&p, d.1, ids).unwrap();
    let mut eligible = 0;
    let mut with_items = 0;
    let mut anchors = 0;
    let mut highlighted = BTreeSet::new();
    let mut approved = 0;
    for (file, t, bytes, digest, mut fp, mut report, problem) in all {
        let err = problem.or_else(|| {
            attachments::registered(&mut report, &mut fp.objects.markers, &available).err()
        });
        let modes = Modes::read(
            &p,
            d,
            file,
            &digest,
            &t,
            &bytes,
            &fp,
            &names,
            &report,
            err.as_ref(),
        );
        if modes.whole.is_none() {
            let reason = modes.reason.unwrap();
            println!("LAYER_ONLY {file} {reason}");
            *reasons.entry(reason).or_default() += 1;
            continue;
        }
        let layout = Layout {
            name: file.into(),
            file: file.into(),
            variant: 1,
            variants: fp.variant_count,
            width: fp.width,
            height: fp.height,
            cells: fp.cells,
            markers: fp.objects.markers,
            blocked: BTreeSet::new(),
            issues: report.skipped.len(),
            token: digest,
            layer_error: None,
            object_error: err,
            modes,
            report,
        };
        let r = Request {
            file: file.into(),
            variant: 1,
            token: layout.token.clone(),
            whole_room: true,
            accept_review: true,
            col: 0,
            row: 0,
            overwrite: false,
            tiles_only: false,
            repairs: vec![],
            charred_stones: false,
        };
        let plan = Placement::plan(&empty, &layout, r).unwrap_or_else(|e| panic!("{file} {e}"));
        let bp = plan.native.as_ref().unwrap();
        if matches!(file, CASTLE | OLD_CASTLE | GOLEM) {
            highlighted.insert(file);
        }
        eligible += 1;
        if layout.report.reviewed {
            approved += 1;
        }
        with_items += usize::from(!plan.members.is_empty());
        anchors += plan.members.len();
        println!(
            "ROOM_READY {file} {} {} {} {}",
            plan.stamps.len(),
            plan.members.len(),
            bp.actors.len(),
            bp.optional.len()
        );
        on_detached_frames(&empty, &plan);
    }
    assert_eq!(highlighted, BTreeSet::from([CASTLE, OLD_CASTLE, GOLEM]));
    owner.require(&mut p).unwrap();
    println!("ROOM_COUNTS total={} eligible={eligible} with_items={with_items} anchors={anchors} reviewed={approved} reasons={reasons:?}",rows.len());
    assert_eq!(eligible + reasons.values().sum::<usize>(), rows.len());
}
fn on_detached_frames(original: &Frame, plan: &Placement) {
    let blueprint = plan.native.as_ref().unwrap();
    let mut copy = original.clone();
    copy.tiles =
        crate::map_edit::blueprint::replay(copy.width, &copy.tiles, &plan.stamps, false, false)
            .unwrap();
    for (i, m) in plan.members.iter().enumerate() {
        copy.objects.push(super::super::tests::fixture(
            &m.id,
            m.col as usize,
            m.row as usize,
            1000 + i as u32,
        ));
    }
    copy.objects.sort();
    let mut h = History::default();
    h.bind(&original.owner);
    let n = blueprint.actors.len();
    let evidence = json!({"expected":n,"confirmed":0,"candidates":n});
    let reply = receipt::collect(original, plan, &copy, &copy, evidence, &mut h).unwrap();
    assert_eq!(reply["verified"], true, "{} {reply}", plan.request.file);
    assert_eq!(reply["complete"], n == 0 && blueprint.optional.is_empty());
    let paths = h.plans(&copy).unwrap();
    assert_eq!(paths.len(), 1);
    let undo = &paths[0];
    assert_eq!(
        undo.site["ready"], true,
        "{} {}",
        plan.request.file, undo.site
    );
    undo.require(undo.registration.index, undo.token()).unwrap();
    let restored = execute::rehearsal(&copy, undo);
    assert_eq!(restored.objects, original.objects);
    assert!(restored.tiles == original.tiles, "{}", plan.request.file);
}

#[test]
fn water_checks_depth_and_extent() {
    let b = Bounds {
        col: 1,
        row: 1,
        width: 2,
        height: 2,
    };
    let mut cells = [0xe0i64; 16];
    cells[7] = 31;
    assert!(dry(&cells, 4, b).is_ok());
    cells[10] |= 1;
    assert!(dry(&cells, 4, b).unwrap_err().contains("(2, 2)"));
    assert!(dry(&cells[..6], 4, b).is_err());
}

fn controlled_room() -> (Frame, Layout, Request) {
    let f = Frame {
        owner: Owner {
            pid: 125,
            signature: "map-test".into(),
            world_session: "a".repeat(64),
        },
        unit: 60,
        width: 40,
        tiles: vec![(EMPTY, EMPTY); 40 * 24],
        objects: vec![],
        registrations: vec![],
    };
    let points = vec![
        Marker {
            id: STONE.into(),
            col: 8,
            row: 8,
        },
        Marker {
            id: STONE.into(),
            col: 12,
            row: 8,
        },
    ];
    let bp = Blueprint {
        digest: catalog()[GOLEM].into(),
        scope: None,
        stone_id: Some(42),
        actors: vec![Marker {
            id: GOLEM_KIND.into(),
            col: 17,
            row: 7,
        }],
        optional: points.clone(),
        extra_top: 0,
        note: "controlled".into(),
    };
    let layout = Layout {
        file: GOLEM.into(),
        name: "魔像".into(),
        variant: 1,
        variants: 1,
        width: 24,
        height: 12,
        token: "a".repeat(64),
        cells: vec![
            (8, 8, Some(10), Some(11)),
            (12, 8, Some(10), Some(11)),
            (17, 7, Some(21), Some(11)),
            (9, 8, Some(10), Some(31)),
        ],
        markers: vec![],
        blocked: BTreeSet::new(),
        layer_error: None,
        object_error: Some("no object".into()),
        issues: 2,
        report: Default::default(),
        modes: Modes {
            whole: Some(bp),
            stone: Some(42),
            stone_points: points,
            ..Default::default()
        },
    };
    let r = Request {
        file: GOLEM.into(),
        variant: 1,
        col: 2,
        row: 3,
        token: layout.token.clone(),
        overwrite: false,
        tiles_only: false,
        accept_review: true,
        whole_room: true,
        charred_stones: true,
        repairs: vec![],
    };
    (f, layout, r)
}
fn projected(f: &Frame, p: &Placement) -> Frame {
    let mut copy = f.clone();
    copy.tiles = crate::map_edit::blueprint::replay(
        f.width,
        &f.tiles,
        &p.stamps,
        p.request.overwrite,
        false,
    )
    .unwrap();
    copy
}
fn spawn_match() -> Value {
    json!({"confirmed":1,"expected":1,"candidates":1,"readable":true,
            "rows":[{"id":GOLEM_KIND,"observed_id":GOLEM_KIND,"status":"confirmed","col":19,"row":10}]})
}
#[test]
fn supplement_edits_exactly_the_missing_craters_and_survives_removal() {
    use super::super::tests::fixture;
    let (f, l, r) = controlled_room();
    let plan = Placement::plan(&f, &l, r).unwrap();
    for independent in 0..=2 {
        let mut current = projected(&f, &plan);
        current.tiles[10 * 40 + 19].0 = EMPTY; // service tile consumed by the exact creature
        for k in 0..independent {
            current
                .objects
                .push(fixture(STONE, 10 + 4 * k, 11, 200 + k as u32));
        }
        let edit = stones::patch(&f, &plan, &current, &current).unwrap();
        if independent == 2 {
            assert!(edit.is_none());
        } else {
            let patch = edit.unwrap();
            assert_eq!(patch.stamps.len(), 2 - independent);
            for t in &patch.stamps {
                assert!(matches!(t.col, 10 | 14) && t.row == 11);
                assert_eq!(t.before, [10, 11]);
                assert_eq!(t.after, [42, 11]);
            }
            current = projected(&current, &patch);
        }
        assert_eq!(current.at(11, 11), Some((10, 31))); // adjacent identical, unrelated crater
        let mut h = History::default();
        h.bind(&f.owner);
        let reply = receipt::collect(&f, &plan, &current, &current, spawn_match(), &mut h).unwrap();
        assert_eq!(reply["complete"], true, "{reply}");
        assert_eq!(reply["optional_confirmed"], 2);
        assert_eq!(reply["optional_objects"], independent);
        assert_eq!(reply["optional_tiles"], 2 - independent);
        assert_eq!(reply["consumed_layers"], 1);
        current.tiles[10 * 40 + 19].0 = 21; // a new player block at the old service point
        current.tiles[10 * 40 + 11] = (91, 92); // later addition at a hole
        let mut plans = h.plans(&current).unwrap();
        let remove = plans.pop().unwrap();
        remove
            .require(remove.registration.index, remove.token())
            .unwrap();
        let cleared = execute::rehearsal(&current, &remove);
        assert_eq!(cleared.at(19, 10), Some((21, EMPTY)));
        assert_eq!(cleared.at(11, 10), Some((91, 92)));
        assert!(cleared.objects.is_empty());
        assert_eq!(cleared.at(10, 11), Some((EMPTY, EMPTY)));
        assert_eq!(cleared.at(14, 11), Some((EMPTY, EMPTY)));
    }
}
#[test]
fn supplemental_stones_are_opt_in_and_unrelated_changes_stop_the_correction() {
    let (f, l, mut r) = controlled_room();
    let plan = Placement::plan(&f, &l, r.clone()).unwrap();
    let original = projected(&f, &plan);
    for change in 0..5 {
        let mut edited = original.clone();
        match change {
            0 => edited.tiles[40 * 11 + 10].1 = 512,
            1 => edited.tiles[40 * 11 + 14].0 = 999,
            2 => edited
                .objects
                .push(super::super::tests::fixture("shop", 10, 11, 480)),
            3 => edited.tiles[40 * 3 + 1].0 = 9,
            _ => edited.owner.pid += 1,
        }
        assert!(stones::patch(&f, &plan, &edited, &edited).is_err());
        assert!(stones::patch(&f, &plan, &original, &edited).is_err());
    }
    let mut half = original.clone();
    half.tiles[40 * 11 + 10].0 = 42;
    let single = stones::patch(&f, &plan, &half, &half).unwrap().unwrap();
    assert_eq!(single.stamps.len(), 1);
    assert_eq!(single.stamps[0].col, 14);
    r.charred_stones = false;
    let native = Placement::plan(&f, &l, r.clone()).unwrap();
    assert!(!native.matches(&plan));
    assert!(stones::patch(&f, &native, &original, &original).is_err());
    for opt in 0..4 {
        let mut bad = r.clone();
        match opt {
            0 => bad.overwrite = true,
            1 => bad.accept_review = false,
            2 => bad.tiles_only = true,
            _ => bad.repairs.push([1, 1, 1]),
        }
        assert!(Placement::plan(&f, &l, bad).is_err());
    }
    let mut occupied = f.clone();
    occupied.tiles[40 * 10 + 11].1 = 2;
    assert!(Placement::plan(&occupied, &l, r.clone()).is_err());
    r.whole_room = false;
    r.charred_stones = true;
    let overlay = Placement::plan(&occupied, &l, r).unwrap();
    assert!(overlay.native.is_none());
    let after = projected(&occupied, &overlay);
    assert_eq!(after.at(11, 10), Some((EMPTY, 2)));
    assert_eq!(after.at(10, 11), Some((42, 11)));
}
#[test]
fn unexpected_outer_changes_or_unreadable_actors_never_count_as_complete() {
    let (f, l, r) = controlled_room();
    let plan = Placement::plan(&f, &l, r).unwrap();
    let mut full = projected(&f, &plan);
    full.tiles[11 * 40 + 10].0 = 42;
    full.tiles[11 * 40 + 14].0 = 42;
    let mut h = History::default();
    h.bind(&f.owner);
    let mut bad = spawn_match();
    bad["readable"] = json!(false);
    let reply = receipt::collect(&f, &plan, &full, &full, bad, &mut h).unwrap();
    assert_eq!(reply["verified"], true);
    assert_eq!(reply["complete"], false);
    assert!(h.plans(&full).unwrap()[0]
        .site
        .to_string()
        .contains("部分确认"));
    full.tiles[3 * 40 + 1].1 = 92;
    let mut h = History::default();
    h.bind(&f.owner);
    let reply = receipt::collect(&f, &plan, &full, &full, spawn_match(), &mut h).unwrap();
    assert_eq!(reply["verified"], false);
    assert_eq!(reply["outside_changes"], 1);
    let restored = execute::rehearsal(&full, &h.plans(&full).unwrap()[0]);
    assert_eq!(restored.at(1, 3), Some((EMPTY, 92)));
}
