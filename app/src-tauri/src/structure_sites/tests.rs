use super::*;
use ctw_structure::template_objects::Marker;
use models::{Library, Pattern};

fn object(id: &str, col: usize, row: usize, serial: u32) -> Object {
    Object {
        col,
        row,
        id: id.to_string(),
        serial,
        addr: 0x500000 + serial * 8,
        class: "fixture".into(),
        registered: true,
        position: [0; 4],
    }
}
fn owner() -> Owner {
    Owner {
        pid: 123,
        signature: "A".into(),
        world_session: "f".repeat(64),
    }
}
fn registration(index: u32, x: usize, y: usize, width: usize, height: usize) -> Registration {
    Registration {
        kind: 0,
        index,
        bounds: Bounds {
            col: x,
            row: y,
            width,
            height,
        },
        anchor: [0; 4],
    }
}
fn setup() -> (Frame, Library) {
    let mut frame = Frame {
        unit: 60,
        owner: owner(),
        width: 10,
        tiles: vec![(12, 48); 90],
        registrations: vec![registration(3, 1, 2, 5, 4)],
        objects: vec![
            object("prison_door_mine", 2, 2, 22),
            object("shop", 3, 3, 35),
            object("dragon_egg", 4, 4, 4),
        ],
    };
    let cells = vec![
        (0, 0, (7, EMPTY)),
        (1, 0, (8, EMPTY)),
        (4, 0, (7, 18)),
        (4, 1, (EMPTY, 18)),
        (2, 3, (3, 5)),
        (3, 3, (9, EMPTY)),
        (4, 3, (7, 19)),
    ];
    for &(x, y, (f, i)) in &cells {
        let t = &mut frame.tiles[(2 + y) * 10 + 1 + x];
        if f != EMPTY {
            t.0 = f;
        }
        if i != EMPTY {
            t.1 = i;
        }
    }
    let mut lib = Library::default();
    let markers = vec![Marker {
        id: "prison_door_mine".into(),
        col: 1,
        row: 0,
    }];
    lib.patterns.insert(
        (5, 4),
        vec![Pattern {
            file: "room_mine_24.map".into(),
            name: "矿井".into(),
            variant: None,
            digest: "test".into(),
            cells,
            markers,
        }],
    );
    (frame, lib)
}
fn pick(frame: &Frame, lib: &Library) -> plan::Plan {
    plan::project(frame, lib).unwrap().remove(0)
}

#[test]
fn cut_only_contributed_words_and_proven_markers() {
    let (mut frame, lib) = setup();
    frame.tiles[33] = (7, 18); // Matching material in a hole is still not ours.
    let plan = pick(&frame, &lib);
    assert_eq!(plan.site["ready"], true);
    assert_eq!(plan.targets.len(), 7);
    assert_eq!(plan.layer_count(), 10);
    assert_eq!(plan.members.len(), 1);
    assert_eq!(plan.site["kept_layers"], 30);
    assert_eq!(plan.site["kept_objects"].as_array().unwrap().len(), 2);
    assert_eq!(plan.site["focus_col"], 2);
    let result = execute::rehearsal(&frame, &plan);
    assert_eq!(result.tiles[33], (7, 18));
    assert_eq!(result.tiles[21], (EMPTY, 48));
    assert_eq!(result.tiles[35], (12, EMPTY));
    assert_eq!(result.tiles[55], (EMPTY, EMPTY));
    assert_eq!(result.objects, frame.objects[1..]);
    assert_eq!(result.registrations, frame.registrations);
    assert_ne!(pick(&result, &lib).site["ready"], true);
}
#[test]
fn equal_material_in_a_hole_and_an_adjacent_extension_never_change_membership() {
    let (mut f, lib) = setup();
    let expected = pick(&f, &lib);
    for i in [20, 33, 34, 45, 53 + 10] {
        f.tiles[i] = (7, 18);
    }
    let fresh = pick(&f, &lib);
    assert_eq!(fresh.targets, expected.targets);
    assert_ne!(fresh.token(), expected.token());
    assert!(fresh.require(3, expected.token()).is_err());
}
#[test]
fn forgeries_duplicates_and_replacement_at_same_coordinate_are_rejected() {
    let (mut f, lib) = setup();
    let expected = pick(&f, &lib);
    assert!(expected.require(4, expected.token()).is_err());
    assert!(expected.require(3, &"a".repeat(64)).is_err());
    f.objects[0].serial += 1;
    let replacement = pick(&f, &lib);
    assert_ne!(replacement.token(), expected.token());
    f.objects.push(object("prison_door_mine", 2, 2, 27));
    let doubled = pick(&f, &lib);
    assert!(doubled.members.is_empty());
    assert!(!doubled.targets.iter().any(|t| (t.col, t.row) == (2, 2)));
    f.objects.pop();
    f.objects[0].registered = false;
    assert!(pick(&f, &lib).members.is_empty());
}
#[test]
fn no_template_no_rectangle_even_when_full_or_ambiguous() {
    let (mut f, mut lib) = setup();
    assert_eq!(pick(&f, &Library::default()).site["ready"], false);
    let same = lib.patterns[&(5, 4)][0].clone();
    lib.patterns.get_mut(&(5, 4)).unwrap().push(same);
    let p = pick(&f, &lib);
    assert!(p.targets.is_empty() && p.members.is_empty());
    lib.patterns.get_mut(&(5, 4)).unwrap().pop();
    f.tiles[21].0 = 810;
    let changed = pick(&f, &lib);
    assert_eq!(changed.site["ready"], false);
    assert!(changed.require(3, changed.token()).is_err());
    f.tiles.fill((EMPTY, EMPTY));
    f.objects.clear();
    assert!(plan::project(&f, &lib).unwrap().is_empty());
}

#[test]
fn shared_registration_only_subtracts_claimed_layers() {
    let (mut f, mut lib) = setup();
    f.registrations.push(registration(4, 5, 2, 1, 2));
    let mut shared = lib.patterns[&(5, 4)][0].clone();
    shared.markers.clear();
    shared.cells = vec![(0, 0, (7, EMPTY)), (0, 1, (EMPTY, 18))];
    lib.patterns.insert((1, 2), vec![shared]);
    let p = pick(&f, &lib);
    assert_eq!(
        p.targets
            .iter()
            .find(|t| t.col == 5 && t.row == 2)
            .unwrap()
            .bits,
        2
    );
    assert!(!p.targets.iter().any(|t| t.col == 5 && t.row == 3));
    let after = execute::rehearsal(&f, &p);
    assert_eq!(after.tiles[25], (7, EMPTY));
    assert_eq!(after.tiles[35], f.tiles[35]);
    lib.patterns.remove(&(1, 2));
    let guarded = pick(&f, &lib);
    assert!(!guarded.targets.iter().any(|t| t.col == 5 && t.row < 4));
}

#[test]
fn unrelated_object_on_the_same_layer_protects_that_tile() {
    let (mut f, lib) = setup();
    f.objects.push(object("scroll_chest", 2, 2, 31));
    let p = pick(&f, &lib);
    assert_eq!(p.members.len(), 1);
    assert!(!p.targets.iter().any(|t| (t.col, t.row) == (2, 2)));
    let after = execute::rehearsal(&f, &p);
    assert_eq!(after.tiles[22], f.tiles[22]);
    assert!(after.objects.iter().any(|o| o.serial == 31));
}
#[test]
fn interruption_after_one_object_never_commits_tiles() {
    let (mut f, mut lib) = setup();
    f.objects.push(object("ancient_door", 5, 5, 37));
    lib.patterns.get_mut(&(5, 4)).unwrap()[0]
        .markers
        .push(Marker {
            id: "ancient_door".into(),
            col: 4,
            row: 3,
        });
    let p = pick(&f, &lib);
    let (after, r) = execute::interrupted(&f, &p, 1);
    assert_eq!(r["ok"], false);
    assert_eq!(r["deleted_objects"], 1);
    assert_eq!(r["deleted_cells"], 0);
    assert_eq!(after.tiles, f.tiles);
    assert_eq!(after.objects.len() + 1, f.objects.len());
}
#[test]
fn confirmations_are_single_use_expire_and_require_same_session() {
    let (f, lib) = setup();
    let p = pick(&f, &lib);
    let new = || {
        Some(Confirmation {
            owner: owner(),
            index: 3,
            token: p.token().into(),
            key: "token".into(),
            created: Instant::now(),
        })
    };
    let mut gate = new();
    let check = |slot: &mut Option<Confirmation>, world: &Owner| {
        Confirmation::consume(slot, world, 3, p.token(), "token")
    };
    assert!(check(&mut gate, &owner()).is_ok());
    assert!(check(&mut gate, &owner()).is_err());
    let mut switched = owner();
    switched.pid += 1;
    assert!(check(&mut new(), &switched).is_err());
    gate = new();
    gate.as_mut().unwrap().created -= Duration::from_secs(121);
    assert!(check(&mut gate, &owner()).is_err());
}

#[test]
#[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
fn both_historical_portals_match_the_python_observation_exactly() {
    use std::{fs, path::Path};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/research/portal-clean-room-20261026");
    let bytes = fs::read(root.join("reentry-20261026/portal.map.source.bin")).unwrap();
    let tpl = ctw_structure::template::decode(&bytes).unwrap();
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("portal.map"), &bytes).unwrap();
    let catalog = [
        json!({"file":"portal.map","width":tpl.grid.width,"height":tpl.grid.height,"bounds":tpl.grid.bounds,"template_version":tpl.grid.version,"size":bytes.len()}),
    ];
    let read = |tag: &str| {
        fs::read(root.join(tag))
            .unwrap()
            .chunks_exact(32)
            .map(|s| {
                (
                    u16::from_le_bytes([s[0], s[1]]),
                    u16::from_le_bytes([s[2], s[3]]),
                )
            })
            .collect::<Vec<_>>()
    };
    let empty = read("deletion-20261026/post_delete_recheck_map_tiles.bin");
    for (tag, x, w, px, dx, amount, words) in [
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
        let f = Frame {
            unit: 60,
            owner: owner(),
            width: 230,
            tiles: read(tag),
            registrations: vec![registration(7, x, 66, w, 14)],
            objects: vec![
                object("prison_door", 65, 79, 101),
                object("portal", px, 74, 102),
                object("prison_door", dx, 74, 103),
            ],
        };
        let library = Library::load(folder.path(), &catalog, &f.registrations, &tpl.names);
        let p = pick(&f, &library);
        assert_eq!(p.targets.len(), amount, "{tag} {}", p.site["note"]);
        assert_eq!(p.layer_count(), words);
        assert_eq!(p.members.len(), 2);
        let after = execute::rehearsal(&f, &p);
        assert_eq!(after.objects, vec![f.objects[0].clone()]);
        let diff = empty
            .iter()
            .zip(&after.tiles)
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(diff, 0, "mismatch with the clean historical map: {tag}");
    }
}

#[test]
fn cleared_registration_only_stays_out_while_survivors_are_unchanged() {
    let (f, lib) = setup();
    let p = pick(&f, &lib);
    let after = execute::rehearsal(&f, &p);
    let mut session = Session::default();
    session.cleared.insert(3, Session::fingerprint(&p, true));
    assert!(!session.visible(&pick(&after, &lib)));
    assert!(session.visible(&p));
    assert!(session.visible(&pick(&after, &lib)));
    let mut new_world = after.clone();
    new_world.owner.world_session = "e".repeat(64);
    session.cleared.insert(3, Session::fingerprint(&p, true));
    assert!(session.visible(&pick(&new_world, &lib)));
}

/// Self-contained reports for the two browser replays. Only the counts, grid
/// dimensions and portal position matter to the UI. No game or save is read.
#[test]
fn synthetic_room_ui_reports() {
    use ctw_structure::room_review::World;
    const W: usize = 230;
    const H: usize = 100;
    const X: usize = 20;
    const Y: usize = 12;
    let mut before = World {
        width: W, height: H,
        materials: BTreeMap::from([(1, "stone".to_owned())]),
        tiles: vec![(EMPTY, EMPTY); W * H],
        objects: Vec::new(),
    };
    // A common distant cell lets the two fresh worlds be compared.
    before.tiles[W + 1] = (1, 1);
    let mut after = before.clone();
    let mut expected = Vec::new();
    let mut layers = vec![vec![b'0'; 18]; 14];
    // Leave margins and an opening. The test deliberately keeps two unrelated
    // block layers and a tree inside the bounding box, outside the mask.
    let cells = (0..252)
        .filter(|n| (2..12).contains(&(n / 18)) && !(n % 18 == 1 && n / 18 < 10));
    for (i, n) in cells.enumerate() {
        let both = i < 95;
        after.tiles[(Y + n / 18) * W + X + n % 18] = (if both { 1 } else { EMPTY }, 1);
        layers[n / 18][n % 18] = if both { b'3' } else { b'2' };
        expected.push((n, both.then_some(1u16), Some(1u16)));
    }
    assert_eq!(expected.len(), 172);
    let lines: Vec<String> = layers.into_iter().map(|line| String::from_utf8(line).unwrap()).collect();
    let mask: Vec<String> = lines.iter().map(|line| line.chars()
        .map(|ch| if ch == '0' { '0' } else { '1' }).collect()).collect();
    let portal = json!({"id":"portal","col":X+12,"row":Y+8});
    let door = json!({"id":"prison_door","col":X+4,"row":Y+8});
    let tree = json!({"id":"tree","col":X+1,"row":Y+1});
    after.tiles[(Y + 1) * W + X + 1] = (1, 1);
    let objects = json!([portal, door, tree]);
    after.objects = serde_json::from_value(objects.clone()).unwrap();
    let bounds = json!({"col":X,"row":Y,"width":18,"height":14});
    let room = json!({
        "name":"主传送门房间","file":"sample.map","col":X,"row":Y,"width":18,"height":14,
        "focus_col":X+12,"focus_row":Y+8,"focus_bounds":bounds,"candidate_bounds":bounds,
        "occupied_cells":172,"occupied_bounds":bounds,"can_delete":false,"linked_objects":objects,
        "mask":mask,"mask_width":18,"mask_height":14,"mask_origin_col":X,"mask_origin_row":Y,
        "mask_confidence":"template","occupancy_state":"template","record_index":1,
        "template_match":{"kind":"fixed","file":"sample.map","record_index":1,"bounds":bounds,
            "layers":lines,"expected":expected,"objects":[portal,door],
            "both":95,"front_only":0,"inner_only":77,"other_layers":0}
    });
    let replay = crate::room_history::generation::replay_fixture(before, after, &room);
    assert_eq!(replay["changes"]["added"], 267);
    assert_eq!(replay["changes"]["replay"]["remaining_layers"], 2);
    assert_eq!(replay["changes"]["replay"]["remaining_objects"], 1);
    if std::env::var_os("CTW_UI_FIXTURES").is_some() {
        println!("CTW_GENERATION={replay}");
        println!("CTW_ROOM={room}");
    }
}
