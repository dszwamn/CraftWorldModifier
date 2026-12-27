use super::*;
use commit::Writer;
use ctw_structure::{grid_edit::placement::footprint, template_objects::Marker};

fn owner() -> Owner {
    Owner {
        pid: 123,
        signature: "demo".into(),
        world_session: "a".repeat(64),
    }
}
pub(super) fn fixture(id: &str, x: usize, y: usize, n: u32) -> Object {
    Object {
        col: x,
        row: y,
        id: id.into(),
        serial: n,
        addr: 0x700000 + n * 16,
        class: "room".into(),
        registered: true,
        position: [0; 4],
    }
}
fn setup() -> (Frame, Layout, Request) {
    let mut frame = Frame {
        unit: 60,
        owner: owner(),
        width: 12,
        tiles: vec![(EMPTY, EMPTY); 12 * 10],
        objects: vec![fixture("shop", 4, 4, 9)],
        registrations: vec![],
    };
    frame.tiles[4 * 12 + 4] = (10, 14); // door-shaped hole, with an unrelated object
    frame.tiles[3 * 12 + 3] = (EMPTY, 30); // inner survives
    frame.tiles[3 * 12 + 5] = (31, EMPTY); // front survives
    let layout = Layout {
        name: "遗迹".into(),
        file: "room.map".into(),
        variant: 1,
        variants: 2,
        width: 5,
        height: 4,
        cells: vec![
            (0, 0, Some(0), None),
            (2, 0, None, Some(8)),
            (3, 0, Some(2), Some(5)),
            (2, 2, None, Some(9)),
        ],
        markers: vec![
            Marker {
                id: "prison_door".into(),
                col: 2,
                row: 2,
            },
            Marker {
                id: "portal".into(),
                col: 3,
                row: 2,
            },
        ],
        blocked: BTreeSet::from([(4, 4)]),
        issues: 0,
        layer_error: None,
        object_error: None,
        modes: Default::default(),
        report: Default::default(),
        token: "d".repeat(64),
    };
    let r = Request {
        file: layout.file.clone(),
        variant: 1,
        col: 3,
        row: 3,
        overwrite: false,
        tiles_only: false,
        accept_review: false,
        whole_room: false,
        charred_stones: false,
        repairs: vec![],
        token: layout.token.clone(),
    };
    (frame, layout, r)
}
/// An owned frame only. No LiveProcess, queue or native writes can be used.
struct Sim {
    copy: Frame,
    interrupt: Option<usize>,
    late: bool,
    requests: usize,
}
impl Sim {
    fn new(f: &Frame) -> Self {
        Self {
            copy: f.clone(),
            interrupt: None,
            late: false,
            requests: 0,
        }
    }
}
impl Writer for Sim {
    fn material(
        &mut self,
        original: &Frame,
        plan: &Placement,
        reverse: bool,
        issued: &mut bool,
    ) -> Result<usize> {
        commit::context(original, &self.copy, plan, &[], reverse)?;
        *issued = true;
        self.copy.tiles = crate::map_edit::blueprint::replay(
            self.copy.width,
            &self.copy.tiles,
            &plan.stamps,
            plan.request.overwrite,
            reverse,
        )?;
        Ok(plan.stamps.len())
    }
    fn verify(
        &mut self,
        original: &Frame,
        plan: &Placement,
        added: &[Object],
        after: bool,
    ) -> Result<()> {
        commit::context(original, &self.copy, plan, added, after)
    }
    fn add(
        &mut self,
        original: &Frame,
        plan: &Placement,
        added: &[Object],
        sent: &mut bool,
    ) -> Result<Object> {
        self.requests += 1;
        if self.interrupt == Some(added.len()) {
            *sent = self.late;
            return Err("interrupted".into());
        }
        let a = plan.members[added.len()].for_commit(added)?;
        if !a.fits(&self.copy) {
            return Err(CHANGED.into());
        }
        *sent = true;
        let n =
            original.objects.iter().map(|o| o.serial).max().unwrap_or(0) + 1 + added.len() as u32;
        let obj = fixture(&a.id, a.col as usize, a.row as usize, n);
        let addr = obj.addr;
        self.copy.objects.push(obj);
        self.copy.objects.sort();
        commit::addition(original, &self.copy, plan, added, addr)
    }
}
fn run(sim: &mut Sim, f: &Frame, p: &Placement) -> (Value, History) {
    let mut h = History::default();
    h.bind(&f.owner);
    let reply = commit::run(sim, f, p, &mut h);
    (reply, h)
}
fn undo(sim: &Sim, h: &mut History) -> Frame {
    let plans = h.plans(&sim.copy).unwrap();
    assert_eq!(plans.len(), 1);
    let plan = &plans[0];
    assert_eq!(plan.site["ready"], true);
    plan.require(plan.registration.index, plan.token()).unwrap();
    let restored = execute::rehearsal(&sim.copy, plan);
    assert!(h.forget(plan.registration.index));
    assert!(h.plans(&restored).unwrap().is_empty());
    restored
}
#[test]
fn sparse_dual_layers_plus_two_fixtures_restore_after_removal() {
    let (f, layout, r) = setup();
    let p = Placement::plan(&f, &layout, r).unwrap();
    assert_eq!(p.summary["cells"], 4);
    assert_eq!(p.summary["layers"], 5);
    assert_eq!(p.summary["overwritten"], 0);
    let mut sim = Sim::new(&f);
    let (reply, mut h) = run(&mut sim, &f, &p);
    assert_eq!(reply["verified"], true, "{reply}");
    assert_eq!(reply["placed_objects"], 2);
    assert_eq!(sim.copy.at(3, 3), Some((0, 30)));
    assert_eq!(sim.copy.at(5, 3), Some((31, 8)));
    assert_eq!(sim.copy.at(4, 4), Some((10, 14)));
    assert_eq!(sim.copy.at(5, 5), Some((EMPTY, 9)));
    assert_eq!(sim.copy.objects.len(), 3);
    let restored = undo(&sim, &mut h);
    assert_eq!(restored.tiles, f.tiles);
    assert_eq!(restored.objects, f.objects);
}

#[test]
fn alien_building_and_highland_crystal_are_manual_fixtures_only() {
    let (f, mut l, r) = setup();
    for (marker, id) in l
        .markers
        .iter_mut()
        .zip(["alien_caterpillar", "large_crystal_of_the_main_hall"])
    {
        assert!(!plan::fixture(id));
        marker.id = id.into();
    }
    let p = Placement::plan(&f, &l, r).unwrap();
    let mut sim = Sim::new(&f);
    let (reply, mut history) = run(&mut sim, &f, &p);
    assert_eq!(reply["verified"], true, "{reply}");
    assert_eq!(reply["placed_objects"], 2);
    let restored = undo(&sim, &mut history);
    assert_eq!(restored.tiles, f.tiles);
    assert_eq!(restored.objects, f.objects);
}

#[test]
fn special_object_catalog_does_not_authorize_room_attachments() {
    let (f, mut l, r) = setup();
    for id in [
        "home",
        "home_add",
        "additional_warehouse_hl",
        "greate_portal",
        "static_portal",
        "dark_elfs_portal",
        "dwarf_kind_portal",
        "tf_level_portal",
        "gate_main",
        "passage_f",
        "dead_lord",
        "zombie_solder",
        "hive",
        "service_marker_elf_post",
        "dwarf_goal",
        "temples",
        "chest_lev1_coop",
        "pandora_chest",
        "pirate_ship",
        "Alien_Caterpillar",
        "large_crystal_of_the_main_hall_copy",
    ] {
        assert!(!layout::declared_fixture(id), "{id}");
        l.markers[0].id = id.into();
        assert!(Placement::plan(&f, &l, r.clone()).is_err(), "{id}");
    }
}

#[test]
fn conflicts_need_explicit_opt_in_and_only_overwritten_layers_restore() {
    let (mut f, layout, mut r) = setup();
    f.tiles[3 * 12 + 3].0 = 99;
    assert!(Placement::plan(&f, &layout, r.clone()).is_err());
    r.overwrite = true;
    let p = Placement::plan(&f, &layout, r).unwrap();
    assert_eq!(p.summary["overwritten"], 1);
    let mut sim = Sim::new(&f);
    let (a, mut h) = run(&mut sim, &f, &p);
    assert_eq!(a["verified"], true);
    sim.copy.tiles[3 * 12 + 3].1 = 401;
    sim.copy.tiles[3 * 12 + 6].1 = 402;
    sim.copy.objects[1].serial += 500;
    let new = sim.copy.objects[1].clone();
    let restored = undo(&sim, &mut h);
    assert_eq!(restored.at(3, 3), Some((99, 401)));
    assert_eq!(restored.at(6, 3), Some((EMPTY, 402)));
    assert!(restored.objects.contains(&new));
}
#[test]
fn terrain_permission_cannot_displace_objects_or_fill_outside() {
    let (mut f, mut l, mut r) = setup();
    r.overwrite = true;
    r.col = 8;
    assert!(Placement::plan(&f, &l, r.clone()).is_err());
    r.col = usize::MAX;
    assert!(Placement::plan(&f, &l, r.clone()).is_err());
    r.col = 3;
    r.row = usize::MAX;
    assert!(Placement::plan(&f, &l, r.clone()).is_err());
    r.row = 3;
    l.blocked.insert((3, 3));
    assert!(Placement::plan(&f, &l, r.clone()).is_err());
    l.blocked.clear();
    f.tiles[5 * 12 + 5].0 = 62;
    assert!(Placement::plan(&f, &l, r.clone()).is_err());
    r.tiles_only = true;
    let p = Placement::plan(&f, &l, r.clone()).unwrap();
    assert!(p.members.is_empty());
    f.objects.push(fixture("shop", 3, 3, 4));
    assert!(Placement::plan(&f, &l, r).is_err());
}
#[test]
fn missing_or_ambiguous_markers_never_silently_become_tiles_only() {
    let (f, mut l, mut r) = setup();
    l.object_error = Some("no definition".into());
    assert!(Placement::plan(&f, &l, r.clone()).is_err());
    r.tiles_only = true;
    assert!(Placement::plan(&f, &l, r.clone())
        .unwrap()
        .members
        .is_empty());
    l.layer_error = Some("no material".into());
    assert!(Placement::plan(&f, &l, r.clone()).is_err());
    l.layer_error = None;
    r.variant = 2;
    assert!(Placement::plan(&f, &l, r).is_err());
}
#[test]
fn no_changes_means_no_write_but_missing_object_on_existing_backdrop_can_be_added() {
    let (mut f, l, mut r) = setup();
    let p = Placement::plan(&f, &l, r.clone()).unwrap();
    for s in &p.stamps {
        f.tiles[s.row as usize * f.width + s.col as usize] = (s.after[0], s.after[1]);
    }
    let p = Placement::plan(&f, &l, r.clone()).unwrap();
    assert!(p.stamps.is_empty());
    let mut sim = Sim::new(&f);
    let (a, mut h) = run(&mut sim, &f, &p);
    assert_eq!(a["placed_cells"], 0);
    assert_eq!(a["placed_objects"], 2);
    assert_eq!(undo(&sim, &mut h).objects, f.objects);
    r.tiles_only = true;
    assert!(Placement::plan(&f, &l, r).is_err());
}

#[test]
fn changing_world_tiles_objects_or_token_invalidates_previous_preview() {
    let (mut f, l, r) = setup();
    let p = Placement::plan(&f, &l, r.clone()).unwrap();
    let sample = Sample {
        frame: f.clone(),
        token: l.token.clone(),
    };
    sample.compare(&f, &p).unwrap();
    f.tiles[0].0 = 12; // outside
    sample
        .compare(&f, &Placement::plan(&f, &l, r.clone()).unwrap())
        .unwrap();
    f.tiles[4 * 12 + 4].0 = 55;
    let next = Placement::plan(&f, &l, r).unwrap();
    assert!(!p.matches(&next));
    assert!(sample.compare(&f, &next).is_err());
    let auth = || {
        Some(Authorization {
            owner: owner(),
            plan: p.clone(),
            key: "k".into(),
            created: Instant::now(),
        })
    };
    let accept =
        |a: &mut Option<Authorization>, o: &Owner, t: &str| Authorization::consume(a, o, t, "k");
    let mut slot = auth();
    assert!(accept(&mut slot, &owner(), &l.token).is_ok());
    assert!(accept(&mut slot, &owner(), &l.token).is_err());
    let mut old = auth();
    old.as_mut().unwrap().created -= Duration::from_secs(122);
    assert!(accept(&mut old, &owner(), &l.token).is_err());
    assert!(accept(&mut auth(), &owner(), "forged").is_err());
    let changed = Owner {
        pid: 124,
        ..owner()
    };
    assert!(accept(&mut auth(), &changed, &l.token).is_err());
    let mut sim = Sim::new(&sample.frame);
    let (_, mut h) = run(&mut sim, &sample.frame, &p);
    h.bind(&changed);
    assert!(h.plans(&sim.copy).unwrap().is_empty());
}
#[test]
fn rejected_first_fixture_restores_terrain_and_late_requests_are_never_repeated() {
    let (f, l, r) = setup();
    let p = Placement::plan(&f, &l, r).unwrap();
    for (n, late) in [(0, false), (0, true), (1, false), (1, true)] {
        let mut sim = Sim::new(&f);
        sim.interrupt = Some(n);
        sim.late = late;
        let (receipt, mut h) = run(&mut sim, &f, &p);
        assert_eq!(receipt["verified"], false);
        assert_eq!(receipt["placed_objects"], n);
        assert_eq!(sim.requests, n + 1);
        if n == 0 && !late {
            assert_eq!(receipt["reverted"], true, "{receipt}");
            assert_eq!(sim.copy.tiles, f.tiles);
            assert!(h.plans(&sim.copy).unwrap().is_empty());
        } else {
            let restored = undo(&sim, &mut h);
            assert_eq!(restored.tiles, f.tiles);
            assert_eq!(restored.objects, f.objects);
        }
    }
}
#[test]
fn fake_or_displaced_object_cannot_be_counted_as_a_room_attachment() {
    let (f, l, r) = setup();
    let p = Placement::plan(&f, &l, r).unwrap();
    let mut sim = Sim::new(&f);
    sim.material(&f, &p, false, &mut false).unwrap();
    let mut check = |o: Object| {
        let addr = o.addr;
        sim.copy.objects.truncate(1);
        sim.copy.objects.push(o);
        commit::addition(&f, &sim.copy, &p, &[], addr)
    };
    let real = fixture("prison_door", 5, 5, 10);
    assert!(check(real.clone()).is_ok());
    assert!(check(Object {
        registered: false,
        ..real.clone()
    })
    .is_err());
    assert!(check(Object {
        row: 4,
        ..real.clone()
    })
    .is_err());
    assert!(check(Object {
        serial: 9,
        ..real.clone()
    })
    .is_err());
    assert!(check(Object {
        id: "portal".into(),
        ..real
    })
    .is_err());
}

#[test]
#[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
fn both_python_world_captures_are_reproduced_at_exact_origins_then_undone() {
    use std::{fs, path::Path};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/research/portal-clean-room-20261026");
    let bytes = fs::read(root.join("reentry-20261026/portal.map.source.bin")).unwrap();
    let tpl = ctw_structure::template::decode(&bytes).unwrap();
    let read = |path: &str| {
        fs::read(root.join(path))
            .unwrap()
            .chunks_exact(32)
            .map(|r| {
                (
                    u16::from_le_bytes([r[0], r[1]]),
                    u16::from_le_bytes([r[2], r[3]]),
                )
            })
            .collect::<Vec<Tile>>()
    };
    let (mut f, mut l, mut r) = setup();
    f.tiles = read("deletion-20261026/post_delete_recheck_map_tiles.bin");
    f.width = 230;
    f.objects = vec![fixture("prison_door", 65, 79, 1)];
    l.blocked.clear();
    l.file = "portal.map".into();
    r.file = l.file.clone();
    r.row = 66;
    let total = footprint(&tpl, &bytes, 1, &tpl.names)
        .unwrap()
        .variant_count;
    assert_eq!(total, 24);
    for (tag, x, w, px, dx, cells, words) in [
        (
            "deletion-20261026/pre_delete_map_tiles.bin",
            104,
            23,
            116,
            108,
            216,
            333,
        ),
        (
            "reentry-20261026/map_tiles.bin",
            107,
            18,
            119,
            111,
            172,
            267,
        ),
    ] {
        let expected = read(tag);
        let mut exact = vec![];
        for n in 1..=total {
            let fp = footprint(&tpl, &bytes, n, &tpl.names).unwrap();
            if (fp.width, fp.height, fp.cells.len()) != (w, 14, cells) {
                continue;
            }
            l.width = fp.width;
            l.height = fp.height;
            l.cells = fp.cells;
            l.markers = fp.objects.markers;
            l.variant = n;
            r.variant = n;
            r.col = x;
            assert!(fp.objects.issues.is_empty());
            let p = Placement::plan(&f, &l, r.clone()).unwrap();
            if p.summary["layers"] != words {
                continue;
            }
            let mut sim = Sim::new(&f);
            let (reply, mut h) = run(&mut sim, &f, &p);
            assert_eq!(reply["verified"], true, "{reply}");
            if sim.copy.tiles != expected {
                continue;
            }
            assert_eq!(sim.copy.objects.len(), 3);
            for (id, col) in [("portal", px), ("prison_door", dx)] {
                assert!(sim
                    .copy
                    .objects
                    .iter()
                    .any(|o| o.id == id && o.col == col && o.row == 74));
            }
            let restored = undo(&sim, &mut h);
            assert_eq!(restored.tiles, f.tiles);
            assert_eq!(restored.objects, f.objects);
            exact.push(n);
        }
        assert_eq!(exact.len(), 1, "{tag} candidates: {exact:?}");
        println!(
            "{tag} combo {} · {cells} cells · {words} layers · 2 fixtures",
            exact[0]
        );
    }
}

/// Only the initial frame and local templates are read. All edits including
/// attachment registration, interrupted writes and removals run on a Sim.
#[test]
#[ignore = "Requires a running world. Perform all stamps on detached memory, never in game"]
fn replay_installed_layouts_on_a_detached_live_map() {
    let (original, layouts) = {
        let mut p = open().unwrap();
        let (owner, _) = Owner::current(&mut p).unwrap();
        let original = Frame::read(&mut p, &owner).unwrap();
        let mut h = History::default();
        h.bind(&owner);
        let layouts = [
            ("room_mine_24.map", 1),
            ("grotto01.map", 1),
            ("portal.map", 1),
            ("primal_portal.map", 1),
            ("stone_eater_room_14.map", 1),
            ("portal.map", 24),
            ("room_mine_01.map", 1),
            ("tf_left_bridge.map", 1),
            ("ww_warehouse_02.map", 1),
            ("stone_eater_room_18.map", 1),
            ("stone_eater_room_07.map", 1),
            ("ww_portal_01.map", 3),
            ("aliens_room_2.map", 1),
            ("l1_coop_castle.map", 1),
        ]
        .into_iter()
        .map(|(file, n)| Layout::read(&mut p, &original, &h, file, n).unwrap())
        .collect::<Vec<_>>();
        (original, layouts)
    };
    for l in layouts {
        let find = |overwrite| {
            (0..original.tiles.len()).find_map(|k| {
                let x = if overwrite {
                    k % original.width
                } else {
                    (k % original.width + original.width / 3) % original.width
                };
                let y = if overwrite {
                    original.tiles.len() / original.width - 1 - k / original.width
                } else {
                    k / original.width
                };
                let r = Request {
                    file: l.file.clone(),
                    variant: l.variant,
                    col: x,
                    row: y,
                    overwrite,
                    tiles_only: false,
                    accept_review: l.report.needs_review(),
                    whole_room: false,
                    charred_stones: false,
                    repairs: l
                        .report
                        .repairable
                        .iter()
                        .zip(&l.report.support)
                        .map(|(r, &[x, y])| [r.record, x, y])
                        .collect(),
                    token: l.token.clone(),
                };
                let p = Placement::plan(&original, &l, r).ok()?;
                (!overwrite || p.summary["overwritten"] != 0).then_some(p)
            })
        };
        assert_eq!(l.layer_error, None, "{}", l.file);
        assert_eq!(l.object_error, None, "{}", l.file);
        let placement = find(false).expect("no open spot in loaded fixture");
        if l.file == "ww_portal_01.map" && l.variant == 3 {
            // Regression at the edge of a large live object's footprint.
            // This is a historical coordinate. A changed save may have
            // terrain here instead, in which case it must refuse placement.
            let mut r = placement.request.clone();
            r.col = 116;
            r.row = 0;
            match Placement::plan(&original, &l, r) {
                Ok(p) => {
                    let mut copy = Sim::new(&original);
                    let (reply, mut records) = run(&mut copy, &original, &p);
                    assert_eq!(reply["verified"], true);
                    let back = undo(&copy, &mut records);
                    assert_eq!(back.objects, original.objects);
                    assert!(back.tiles == original.tiles);
                    println!("EDGE_REPLAY verified (116,0)");
                }
                Err(e) => println!("EDGE_REPLAY avoided (116,0) {e}"),
            }
        }
        let mut sim = Sim::new(&original);
        let (reply, mut h) = run(&mut sim, &original, &placement);
        assert_eq!(reply["verified"], true, "{reply}");
        println!(
            "{} combo {} ({},{}) changes={} layers={} anchors={}",
            l.file,
            l.variant,
            placement.bounds.col,
            placement.bounds.row,
            reply["placed_cells"],
            reply["placed_layers"],
            reply["placed_objects"]
        );
        let reverted = undo(&sim, &mut h);
        if reverted.tiles != original.tiles || reverted.objects != original.objects {
            for (i, (a, b)) in original
                .tiles
                .iter()
                .zip(&reverted.tiles)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .take(12)
            {
                let (x, y) = (i % original.width, i / original.width);
                let guards = original
                    .objects
                    .iter()
                    .filter(|o| o.protection(original.unit).contains(x, y))
                    .map(|o| (&o.id, o.col, o.row, o.protection(original.unit)))
                    .collect::<Vec<_>>();
                println!("MISMATCH ({x},{y}) {a:?} -> {b:?} objects {guards:?}");
            }
            println!(
                "OBJECT_DIFF {} vs {}",
                original.objects.len(),
                reverted.objects.len()
            );
        }
        assert!(reverted.tiles == original.tiles && reverted.objects == original.objects);
        if l.file == "room_mine_24.map" {
            let replacement = find(true).expect("no terrain in current fixture");
            let mut sim = Sim::new(&original);
            let (reply, mut h) = run(&mut sim, &original, &replacement);
            assert_eq!(reply["verified"], true);
            let reverted = undo(&sim, &mut h);
            println!(
                "replaced and restored {} original layers",
                replacement.summary["overwritten"]
            );
            assert!(reverted.tiles == original.tiles && reverted.objects == original.objects);
        }
    }
}

#[test]
fn original_room_holes_and_later_claims_have_different_provenance() {
    let (mut f, l, r) = setup();
    let original = Registration {
        index: 1,
        kind: 1,
        anchor: [1; 4],
        bounds: Bounds {
            col: 1,
            row: 1,
            width: 4,
            height: 3,
        },
    };
    f.registrations.push(original);
    let p = Placement::plan(&f, &l, r).unwrap();
    let mut sim = Sim::new(&f);
    let (reply, mut h) = run(&mut sim, &f, &p);
    assert_eq!(reply["verified"], true);
    assert_eq!(h.plans(&sim.copy).unwrap()[0].targets.len(), 4);
    // A new registration claims (3,3) after placement. Leave that layer alone.
    sim.copy.registrations[0].anchor[0] = 5;
    let restored = undo(&sim, &mut h);
    assert_eq!(restored.at(3, 3), Some((0, 30)));
    assert_eq!(restored.at(5, 3), f.at(5, 3));
}

mod persistence;
pub(super) use persistence::replay_reviewed;

#[test]
fn case_sensitive_variants_restore_only_the_recorded_stairs_and_decorations() {
    for pair in [
        ["fishborn_statue_01", "drilling_machine_02_l"],
        ["dark_elfs_staircase_l", "dark_elfs_staircase_r"],
        ["side_staircase_l", "side_staircase_r"],
        ["vip_staircase_l", "vip_staircase_r"],
        ["statue_dwarf_tf_l", "statue_dwarf_tf_broken"],
    ] {
        let (f, mut l, r) = setup();
        for (marker, id) in l.markers.iter_mut().zip(pair) {
            assert!(!plan::fixture(id));
            marker.id = id.into();
        }
        let p = Placement::plan(&f, &l, r).unwrap();
        let mut sim = Sim::new(&f);
        let (reply, mut history) = run(&mut sim, &f, &p);
        assert_eq!(reply["verified"], true, "{reply}");
        assert_eq!(reply["placed_objects"], 2);
        let restored = undo(&sim, &mut history);
        assert_eq!(restored.tiles, f.tiles);
        assert_eq!(restored.objects, f.objects);
    }
}

#[test]
fn room_point_requires_exact_foreground_and_exact_same_run_peer() {
    let (mut frame, _, _) = setup();
    let mut a = Fixture {
        owner: frame.owner.clone(),
        id: "trolley_switch".into(),
        col: 3,
        row: 3,
        tile: (145, 30),
        template_front: Some(145),
        reviewed: true,
        peer_id: None,
        peer: None,
    };
    assert!(!a.fits(&frame)); // template has not written its own rail yet
    frame.tiles[3 * frame.width + 3] = (145, 30);
    assert!(a.fits(&frame));
    assert!(a.cell_matches([145, 0, 30, 0], std::iter::empty()));
    assert!(!a.cell_matches([145, 0, 31, 0], std::iter::empty()));
    assert!(!a.cell_matches([144, 0, 30, 0], std::iter::empty()));
    a.reviewed = false;
    assert!(!a.fits(&frame));
    a.reviewed = true;
    a.id = "stone_eater_cave5".into();
    a.peer_id = Some("stone_eater_cave2".into());
    a.template_front = None;
    a.tile = (EMPTY, 30);
    frame.tiles[3 * frame.width + 3] = a.tile;
    let peer = fixture("stone_eater_cave2", 3, 3, 123);
    frame.objects.push(peer.clone());
    assert!(a.for_commit(&[]).is_err());
    assert!(a.for_commit(&[peer.clone(), peer.clone()]).is_err());
    assert!(a
        .for_commit(&[fixture("stone_eater_cave1", 3, 3, 123)])
        .is_err());
    let grant = a.for_commit(&[peer.clone()]).unwrap();
    assert!(grant.fits(&frame));
    let mut row = json!({"id":peer.id,"address":format!("0x{:x}",peer.addr),"col":3,"row":3,
        "vtable":"room","serial":123,"registered":true,"world_x":0.0,"world_y":0.0,"world_width":0.0,"world_height":0.0});
    let bytes = [255, 255, 30, 0];
    assert!(grant.cell_matches(bytes, [&row].into_iter()));
    assert!(!grant.cell_matches(bytes, [&row, &row].into_iter()));
    row["serial"] = json!(124);
    assert!(!grant.cell_matches(bytes, [&row].into_iter()));
    frame.objects.last_mut().unwrap().serial += 1;
    assert!(!grant.fits(&frame));
}

#[test]
fn fixture_grants_and_catalog_search_are_independent_and_exact() {
    let key = "room_mine_01.map";
    assert!(attachments::lookup(key).unwrap().contains("铁路转辙机"));
    assert!(attachments::allowed(
        key,
        1,
        (14, 10),
        "trolley_switch",
        7,
        4
    ));
    assert!(!attachments::allowed(
        key,
        1,
        (14, 10),
        "trolley_switch",
        6,
        4
    ));
    assert!(!attachments::allowed(key, 1, (14, 10), "trolley", 7, 4));
    assert!(!attachments::allowed(
        key,
        2,
        (14, 10),
        "trolley_switch",
        7,
        4
    ));
    assert!(!attachments::allowed(
        key,
        1,
        (14, 11),
        "trolley_switch",
        7,
        4
    ));
    for id in [
        "dead_lord",
        "zombie_solder",
        "primal_stone_charred_03",
        "home",
        "home_add",
        "unknown",
    ] {
        assert!(!attachments::extended(id), "{id}");
    }
    for line in include_str!("attachment-index.txt").lines() {
        let mut names = line.split_whitespace();
        let file = names.next().unwrap();
        for id in names {
            let name = world_objects::display_name(id);
            assert!(
                name.chars().any(|c| ('一'..='龥').contains(&c)),
                "{file} {id} {name}"
            );
            assert!(attachments::lookup(file).unwrap().contains(&name));
        }
    }
    let big = "mountain.map";
    assert_eq!(attachments::saved_capacity(big, 1, (100, 73)), 4649);
    assert_eq!(attachments::saved_capacity(big, 2, (100, 73)), TOO_MANY);
    assert_eq!(attachments::saved_capacity(big, 1, (100, 74)), TOO_MANY);
    assert_eq!(
        attachments::saved_capacity("other.map", 1, (100, 73)),
        TOO_MANY
    );
}

#[test]
fn missing_room_definition_keeps_independent_markers_without_automatic_consent() {
    let (frame, mut layout, mut r) = setup();
    layout.report.reviewed = true;
    let known = BTreeMap::from([
        ("prison_door".to_owned(), Some(44)),
        ("portal".to_owned(), None),
    ]);
    attachments::registered(&mut layout.report, &mut layout.markers, &known).unwrap();
    layout.issues = layout.report.skipped.len();
    let info = layout.public();
    assert_eq!(info["objects_ready"], false);
    assert_eq!(info["partial_ready"], true);
    assert_eq!(info["requires_review"], true);
    assert_eq!(info["unresolved"], 1);
    assert!(Placement::plan(&frame, &layout, r.clone()).is_err());
    r.accept_review = true;
    let plan = Placement::plan(&frame, &layout, r.clone()).unwrap();
    assert_eq!(plan.summary["skipped"], 1);
    assert_eq!(plan.members.len(), 1);
    assert_eq!(plan.members[0].id, "prison_door");
    r.repairs = vec![[1, 0, 0]];
    assert!(Placement::plan(&frame, &layout, r).is_err());
}

#[test]
fn generation_and_removal_share_the_same_footprint_for_neighboring_objects() {
    let (f, l, r) = setup();
    // The single-cell item in the hole at (4,4) is fine. This other
    // object's centre sits outside, but it covers a target at (3,3).
    let valid = Placement::plan(&f, &l, r.clone()).unwrap();
    let mut door = fixture("prison_door", 2, 3, 788);
    door.position = [150.0f64, 210., 180., 60.].map(f64::to_bits);
    assert!(!valid.bounds.contains(door.col, door.row));
    assert!(door.protection(f.unit).contains(3, 3));
    let mut changed = f.clone();
    changed.objects.push(door);
    changed.objects.sort();
    assert!(Placement::plan(&changed, &l, r).is_err());
    let sample = Sample {
        frame: f.clone(),
        token: l.token.clone(),
    };
    assert!(sample.compare(&changed, &valid).is_err());
    assert!(commit::context(&f, &changed, &valid, &[], false).is_err());
    let mut simulated = Sim::new(&f);
    let (_, mut history) = run(&mut simulated, &f, &valid);
    let restored = undo(&simulated, &mut history);
    assert_eq!(restored.tiles, f.tiles);
    assert_eq!(restored.objects, f.objects);
}
