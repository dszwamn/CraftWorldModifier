use super::*;
use ctw_structure::{
    room_review::{Outline, World},
    template::decode,
};
use serde_json::json;

const CAVE: Area = Area {
    left: 0,
    top: 0,
    right: 9,
    bottom: 5,
};
const PORTAL: Area = Area {
    left: 8,
    top: 0,
    right: 10,
    bottom: 1,
};
const EMPTY: u16 = u16::MAX;

// A tiny valid template, independent of the installed catalog and saved games.
// The front is rock except at (9,0). There are no object or segment records.
fn template() -> Vec<u8> {
    let mut bytes = [629u32, 0, 0, 9, 5, 0, 0, 0, 1, 91, 5]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    bytes.extend_from_slice(b"ROCK\0");
    bytes.extend([0u32, 10, 6].into_iter().flat_map(u32::to_le_bytes));
    for i in 0..60 {
        bytes.extend_from_slice(&if i == 9 { EMPTY } else { 91 }.to_le_bytes());
        bytes.extend_from_slice(&[255; 4]);
        bytes.extend_from_slice(&[0; 16]);
    }
    bytes.resize(bytes.len() + 15 * 7 + 25, 0);
    bytes
}
fn sample() -> Baseline {
    let mut tiles = vec![(EMPTY, EMPTY); 66];
    for y in 0..6 {
        for x in 0..10 {
            tiles[y * 11 + x] = (1, EMPTY);
        }
    }
    tiles[8] = (2, EMPTY);
    tiles[9] = (2, EMPTY);
    tiles[19] = (EMPTY, EMPTY);
    tiles[20] = (1, 2);
    let object = Anchor {
        id: "portal".into(),
        col: 8,
        row: 0,
    };
    Baseline {
        label: "portal.map · 组合 1".into(),
        world: World {
            width: 11,
            height: 6,
            tiles,
            materials: BTreeMap::from([(1, "rock".into()), (2, "door".into())]),
            objects: vec![object.clone()],
        },
        outline: Outline {
            area: PORTAL,
            expected: vec![(0, Some(2), None), (1, Some(2), None), (4, None, Some(2))],
            objects: vec![object],
        },
    }
}
fn evidence(b: &Baseline) -> Option<Evidence> {
    let bytes = template();
    classify(
        b,
        0,
        CAVE,
        &"1".repeat(64),
        "grotto13.map",
        &decode(&bytes).unwrap(),
        &bytes,
    )
}

#[test]
fn overlap_selection_keeps_the_opposite_layer_and_extra_objects() {
    let mut basis = sample();
    let rooms = [
        Room {
            kind: 1,
            area: CAVE,
        },
        Room {
            kind: 0,
            area: PORTAL,
        },
    ];
    for occupied in [false, true] {
        if occupied {
            basis.world.objects.push(Anchor {
                id: "other".into(),
                col: 9,
                row: 0,
            });
        }
        let evidence = evidence(&basis).unwrap();
        assert_eq!(
            (
                evidence.retained,
                evidence.exterior,
                evidence.absent,
                evidence.displaced,
                evidence.portal_only
            ),
            (57, 56, 1, 1, 2)
        );
        assert!(!evidence.can_delete && !evidence.ownership_confirmed);
        let sep = Separation {
            basis: &basis,
            evidence,
            rooms: &rooms,
            index: 1,
        };
        let rev = &sep.evidence.revision;
        let anchors = &basis.outline.objects;
        assert!(sep.selection(rev, Scope::Both, &[]).is_err());
        assert!(sep.selection("old", Scope::Both, anchors).is_err());
        assert!(select_picked_layers(&basis, &rooms, 1, Scope::Both, anchors).is_err());
        let mut want = vec![(8, EMPTY, EMPTY)];
        if !occupied {
            want.push((9, EMPTY, EMPTY));
        }
        assert_eq!(
            sep.selection(rev, Scope::Front, anchors).unwrap().cells,
            want
        );
        assert_eq!(
            sep.selection(rev, Scope::Inner, anchors).unwrap().cells,
            [(20, 1, EMPTY)]
        );
        want.push((20, 1, EMPTY));
        let sel = sep.selection(rev, Scope::Both, anchors).unwrap();
        assert_eq!(sel.cells, want);
        assert_eq!(
            (sel.occupied, sel.released, sel.registration),
            (usize::from(occupied), 1, 1)
        );
    }
}

#[test]
fn identical_material_lost_exterior_or_another_registration_stays_protected() {
    let mut b = sample();
    b.world.tiles[8].0 = 1;
    b.outline.expected[0].1 = Some(1);
    b.validate().unwrap();
    assert!(evidence(&b).is_none());
    for (pos, id) in [(0, EMPTY), (0, 2), (19, 2), (20, 2)] {
        let mut b = sample();
        b.world.tiles[pos].0 = id;
        b.validate().unwrap();
        assert!(evidence(&b).is_none());
    }
    let mut rooms = vec![
        Room {
            kind: 0,
            area: PORTAL,
        },
        Room {
            kind: 1,
            area: CAVE,
        },
    ];
    assert_eq!(other(&rooms, 0, PORTAL), Some(1));
    for area in [
        CAVE,
        PORTAL,
        Area {
            left: 0,
            top: 1,
            right: 1,
            bottom: 1,
        },
    ] {
        rooms.push(Room { kind: 1, area });
        assert!(other(&rooms, 0, PORTAL).is_none());
        rooms.pop();
    }
    let row = json!({"file":"grotto13.map","bounds":[1,2,10,7]});
    assert!(only_template(std::slice::from_ref(&row), CAVE).is_some());
    assert!(only_template(&[row.clone(), row], CAVE).is_none());
    assert!(only_template(&[json!({"file":"other.map","bounds":[0,0,9,5]})], CAVE).is_none());
    let mut bytes = template();
    let n = bytes.len();
    bytes[n - 9] = 1;
    bytes.resize(n + 32, 0);
    assert!(classify(
        &sample(),
        0,
        CAVE,
        &"1".repeat(64),
        "grotto13.map",
        &decode(&bytes).unwrap(),
        &bytes
    )
    .is_none());
}
