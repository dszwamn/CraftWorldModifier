//! Offline state machine and single-field regressions. No live process.
use super::*;
use ctw_memory::{MemError, MockMemory};
const BASE: u32 = 0x00400000;
const OBJ: u32 = 0x12100000;
const ANIM: u32 = 0x12200000;
const TR: u32 = 0x12300000;
const TABLE: u32 = 0x12400000;
const DIM: crate::MapDimensions = (0x10300000, 0x10f00000, 230, 100, 13800.0, 6000.0);
const REALM: Rules = Rules {
    local: [true; 3],
    supported: [true; 3],
};
const FOREIGN: Rules = Rules {
    local: [false; 3],
    supported: [true; 3],
};
const NAMES: [&str; 8] = [
    "idle",
    "sleep",
    "sleep_idle",
    "spawn",
    "sit",
    "attack",
    "die",
    "spawn_allies",
];
const NEXT_LABEL: [&str; 8] = ["", "", "spawn", "sit", "idle", "idle", "", "idle"];

struct Local {
    mem: MockMemory,
    build: u32,
    writes: Vec<(u32, usize)>,
    partial: bool,
}
impl MemorySource for Local {
    fn read_build(&self) -> Option<u32> {
        Some(self.build)
    }
    fn read(&self, addr: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        self.mem.read(addr, n)
    }
    fn write(&mut self, addr: u32, b: &[u8]) -> ctw_memory::Result<()> {
        self.writes.push((addr, b.len()));
        if std::mem::take(&mut self.partial) {
            self.mem.write(addr, &b[..b.len() / 2])?;
            return Err(MemError::Unmapped { addr, len: b.len() });
        }
        self.mem.write(addr, b)
    }
}
fn put(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn label(name: &str) -> scene::Label {
    let mut out = [0u8; 28];
    let key = NAMES
        .iter()
        .position(|n| *n == name)
        .map_or(0, |i| 5001 + i as u32);
    put(&mut out, 0, key);
    out[4..4 + name.len()].copy_from_slice(name.as_bytes());
    put(&mut out, 20, name.len() as u32);
    put(&mut out, 24, 15);
    out
}
fn actor() -> encounters::Actor {
    encounters::Actor {
        name: S.into(),
        object: OBJ,
        serial: 52,
        col: 150,
        row: 26,
        hp: 364.5,
    }
}
fn fixture(i: usize) -> Local {
    let mut object = vec![0; 672];
    put(&mut object, 0, BASE + 0xc7c7d8);
    put(&mut object, 40, TR);
    put(&mut object, 108, DIM.1);
    object[124..126].copy_from_slice(&[1, 1]);
    object[536] = 1;
    put(&mut object, 540, ANIM);
    let hp = if i == 1 { 364.5f32 } else { 450. };
    put(&mut object, 228, hp.to_bits());
    put(&mut object, 232, hp.to_bits());
    let sleep = i == 1;
    put(&mut object, 616, if sleep { 0 } else { 6.4f32.to_bits() });
    put(&mut object, 628, if sleep { 0 } else { 120f32.to_bits() });
    put(&mut object, 644, 10);
    let mut tr = vec![0; 128];
    put(&mut tr, 4, OBJ);
    put(&mut tr, 124, 52);
    put(&mut tr, 28, (150.5f32 * 60.).to_bits());
    put(&mut tr, 32, (26.5f32 * 60.).to_bits());
    put(&mut tr, 36, 150);
    put(&mut tr, 40, 26);
    let mut comp = vec![0; 356];
    put(&mut comp, 0, BASE + 0xc47f50);
    put(&mut comp, 16, OBJ);
    put(&mut comp, 20, TR);
    comp[29] = 1;
    comp[64] = 1;
    comp[65] = 1;
    let mut states = vec![0; 184 * 8];
    for (n, row) in states.chunks_exact_mut(184).enumerate() {
        row[..28].copy_from_slice(&label(NAMES[n]));
        row[68..96].copy_from_slice(&label(NEXT_LABEL[n]));
        row[64] = u8::from(n < 2);
    }
    put(&mut comp, 244, TABLE);
    put(&mut comp, 248, TABLE + 184 * 8);
    put(&mut comp, 252, TABLE + 184 * 8);
    comp[280..308].copy_from_slice(&label(NAMES[i]));
    put(&mut comp, 308, i as u32);
    comp[312..340].copy_from_slice(&label(""));
    let mut mem = MockMemory::new();
    mem.map(OBJ, object)
        .map(TR, tr)
        .map(ANIM, comp)
        .map(TABLE, states);
    Local {
        mem,
        build: STEAM_27594712,
        writes: vec![],
        partial: false,
    }
}
fn read(f: &Local) -> Result<State, String> {
    scene::read_component(f, BASE, DIM, &actor(), false)
}
fn review(s: &State, action: Action) -> Review {
    Review {
        owner: PetSession {
            pid: 42,
            base: BASE,
            world_session: "1".repeat(64),
        },
        key: s.key,
        action,
        rules: REALM,
        timer: s.timer(action),
        issued: Instant::now(),
        ticket: 100,
    }
}
#[test]
fn wake_requests_the_actors_own_transition_once_and_never_sets_current_state() {
    let mut game = fixture(1);
    let s = read(&game).unwrap();
    assert_eq!(s.phase, Phase::Sleeping);
    assert_eq!(s.hp, 364.5);
    assert_eq!(s.restriction(Action::Wake, FOREIGN), None);
    let old = game.read(OBJ, 672).unwrap();
    let mut expected = game.read(ANIM, 356).unwrap();
    let plan = review(&s, Action::Wake);
    let again = scene::recheck(&game, BASE, DIM, &s).unwrap();
    request(&mut game, &again, &plan).unwrap();
    expected[312..340].copy_from_slice(&label("sleep_idle"));
    assert_eq!(game.read(ANIM, 356).unwrap(), expected);
    assert_eq!(game.read(OBJ, 672).unwrap(), old);
    let updated = read(&game).unwrap();
    assert_eq!(updated.id, "sleep");
    assert!(updated.pending_animation);
    assert!(request(&mut game, &updated, &plan).is_err());
    assert!(request(&mut game, &s, &plan).is_err());
    assert_eq!(game.writes, [(ANIM + 312, 28)]);
}
#[test]
fn seek_and_rally_only_change_one_clock_and_never_supply_a_target() {
    for (op, offset) in [(Action::Seek, 616usize), (Action::Rally, 628)] {
        let mut f = fixture(0);
        let s = read(&f).unwrap();
        let mut expected = f.read(OBJ, 672).unwrap();
        let anim = f.read(ANIM, 356).unwrap();
        request(&mut f, &s, &review(&s, op)).unwrap();
        put(&mut expected, offset, 0);
        assert_eq!(f.writes, [(OBJ + offset as u32, 4)]);
        assert_eq!(f.read(OBJ, 672).unwrap(), expected);
        assert_eq!(f.read(ANIM, 356).unwrap(), anim);
    }
}
#[test]
fn short_writes_are_restored_before_the_simulation_resumes() {
    for (i, op) in [(1, Action::Wake), (0, Action::Rally), (0, Action::Seek)] {
        let mut f = fixture(i);
        let s = read(&f).unwrap();
        let old = f.read(ANIM, 356).unwrap();
        let obj = f.read(OBJ, 672).unwrap();
        f.partial = true;
        assert!(matches!(
            request(&mut f, &s, &review(&s, op)),
            Err(Issue::Rejected(_))
        ));
        assert_eq!(f.read(ANIM, 356).unwrap(), old);
        assert_eq!(f.read(OBJ, 672).unwrap(), obj);
    }
}
#[test]
fn stale_or_unverified_actors_are_never_written() {
    let baseline = read(&fixture(1)).unwrap();
    for (addr, buf) in [
        (TR + 124, 53u32.to_le_bytes().to_vec()),
        (TR + 108, OBJ.to_le_bytes().to_vec()),
        (TR + 28, f32::NAN.to_le_bytes().to_vec()),
        (OBJ + 540, TR.to_le_bytes().to_vec()),
        (OBJ + 108, 1u32.to_le_bytes().to_vec()),
        (ANIM + 16, TR.to_le_bytes().to_vec()),
        (OBJ + 536, vec![0]),
        (OBJ + 122, vec![1]),
        (OBJ + 228, 0f32.to_le_bytes().to_vec()),
        (ANIM + 308, u32::MAX.to_le_bytes().to_vec()),
        (ANIM + 29, vec![0]),
        (ANIM + 168, vec![1]),
        (ANIM + 244, u32::MAX.to_le_bytes().to_vec()),
        (ANIM + 64, vec![0]),
        (ANIM + 65, vec![0]),
        (ANIM + 66, vec![1]),
        (TABLE + 184 * 2 + 24, 32u32.to_le_bytes().to_vec()),
        (TABLE + 184 * 2 + 68, label("die").to_vec()),
        (TABLE + 184 * 2 + 4, vec![0]),
        (TABLE + 184 * 2, 0u32.to_le_bytes().to_vec()),
        (TABLE + 184 * 3 + 64, vec![1]),
        (OBJ + 616, f32::INFINITY.to_le_bytes().to_vec()),
    ] {
        let mut f = fixture(1);
        f.mem.write(addr, &buf).unwrap();
        assert!(
            scene::recheck(&f, BASE, DIM, &baseline).is_err(),
            "{addr:#x}"
        );
        assert!(f.writes.is_empty());
    }
    let mut f = fixture(1);
    f.build = 0;
    assert!(read(&f).is_err());
    assert!(request(&mut f, &baseline, &review(&baseline, Action::Wake)).is_err());
    assert!(f.writes.is_empty());
}

#[test]
fn at_most_one_operation_permitted_during_sleep_and_no_overlap_in_transitions() {
    for i in 0..8 {
        let s = read(&fixture(i)).unwrap();
        assert_eq!(s.restriction(Action::Wake, REALM).is_none(), i == 1);
        for op in [Action::Seek, Action::Rally] {
            assert_eq!(s.restriction(op, REALM).is_none(), i == 0)
        }
        for change in 0..4 {
            let mut x = s.clone();
            match change {
                0 => x.key.native_base = true,
                1 => x.paused = true,
                2 => x.pending_animation = true,
                _ => x.reserve = 1,
            }
            for op in [Action::Wake, Action::Seek, Action::Rally] {
                assert!(x.restriction(op, REALM).is_some());
            }
        }
    }
    let mut s = read(&fixture(0)).unwrap();
    assert!(s.restriction(Action::Rally, FOREIGN).is_some());
    assert!(s.restriction(Action::Seek, FOREIGN).is_none());
    s.counter = 1;
    assert!(s.restriction(Action::Rally, REALM).is_some());
}
#[test]
fn review_is_bound_to_actor_action_world_age_and_timer() {
    let mut s = read(&fixture(0)).unwrap();
    let mut r = review(&s, Action::Seek);
    r.check(&r.owner, s.key.entity, r.action, 100).unwrap();
    assert!(r.check(&r.owner, s.key.entity, Action::Rally, 100).is_err());
    assert!(r.check(&r.owner, s.key.entity, r.action, 99).is_err());
    let mut other = r.owner.clone();
    other.world_session = "a".repeat(64);
    assert!(r.check(&other, s.key.entity, r.action, 100).is_err());
    let mut other = s.key.entity;
    other.col += 1;
    assert!(r.check(&r.owner, other, r.action, 100).is_err());
    other = s.key.entity;
    other.serial += 1;
    assert!(r.check(&r.owner, other, r.action, 100).is_err());
    assert!(r.validate(&s, FOREIGN).is_err());
    s.search += 2.;
    assert!(r.validate(&s, REALM).is_err());
    s.search = 2.;
    r.validate(&s, REALM).unwrap();
    r.issued -= Duration::from_secs(30);
    assert!(r.validate(&s, REALM).is_err());
}
#[test]
fn animation_is_not_damage_or_new_army_evidence() {
    let s = read(&fixture(0)).unwrap();
    let mut ev = Evidence::default();
    for _ in 0..2 {
        ev.sample(Action::Seek, &s)
    }
    assert_eq!(ev.message(Action::Seek, None).0, "searched");
    let mut attacking = read(&fixture(5)).unwrap();
    attacking.targets = 2;
    ev.sample(Action::Seek, &attacking);
    assert_eq!(ev.message(Action::Seek, None).0, "attack");
    assert_eq!(ev.targets, 2);
    let mut ev = Evidence::default();
    ev.sample(Action::Rally, &read(&fixture(7)).unwrap());
    assert_eq!(ev.message(Action::Rally, None).0, "unconfirmed");
    ev.sample(Action::Rally, &s);
    assert!(ev.message(Action::Rally, Some(0)).1.contains("暂未发现"));
    assert!(ev.message(Action::Rally, None).1.contains("无法核对"));
    let mut ev = Evidence::default();
    for i in [2, 3, 4] {
        ev.sample(Action::Wake, &read(&fixture(i)).unwrap())
    }
    assert_eq!(ev.message(Action::Wake, None).0, "rising");
    ev.sample(Action::Wake, &s);
    assert_eq!(ev.message(Action::Wake, None).0, "awake");
}
#[test]
fn counting_ignores_duplicate_or_preexisting_serials_and_unknown_outcomes() {
    let a = Observation {
        object: OBJ,
        serial: Some(7),
        species: Some(ESCORTS[0]),
        alive: true,
        pos: Some(PetCell { col: 40, row: 25 }),
        mob: None,
    };
    let found = fresh_allies(
        &[a],
        &json!({"allies":[{"serial":7},{"serial":8},{"serial":8}]}),
    )
    .unwrap();
    assert_eq!(found, vec![json!({"serial":8})]);
    assert!(fresh_allies(&[], &json!({"allies":null})).is_none());
}
#[test]
fn supplement_requires_an_awake_actor_exact_allies_and_a_nearby_point() {
    let s = read(&fixture(0)).unwrap();
    let point = PetCell { col: 150, row: 30 };
    for id in ESCORTS {
        let kind = Species::picker(id).unwrap();
        assert!(allowed(&s, FOREIGN, DIM, kind, point).is_ok());
        assert!(allowed(&s, REALM, DIM, kind, PetCell { col: 157, row: 26 }).is_ok());
        assert!(allowed(&s, REALM, DIM, kind, PetCell { col: 157, row: 27 }).is_err());
        assert!(allowed(&s, REALM, DIM, kind, PetCell { col: 142, row: 26 }).is_err());
        assert!(allowed(&s, REALM, DIM, kind, PetCell { col: -5, row: 26 }).is_err());
        assert!(allowed(
            &s,
            Rules {
                local: [false; 3],
                supported: [false; 3]
            },
            DIM,
            kind,
            point
        )
        .is_err());
        for i in [1, 2, 3, 4, 6, 7] {
            assert!(allowed(&read(&fixture(i)).unwrap(), REALM, DIM, kind, point).is_err());
        }
    }
    assert!(allowed(&s, REALM, DIM, Species::picker("sheep").unwrap(), point).is_err());
}
#[test]
fn only_exact_commands_and_existing_unique_entities() {
    assert!(serde_json::from_str::<Action>("\"attack\"").is_err());
    assert!(
        serde_json::from_value::<Target>(json!({"serial":14,"col":2,"row":3,"extra":0})).is_err()
    );
    let mut mob = Observation {
        object: OBJ,
        serial: Some(52),
        species: Some(S),
        alive: true,
        pos: Some(PetCell { col: 150, row: 26 }),
        mob: Some((OBJ, 450.0)),
    };
    assert_eq!(
        listed(&[mob.clone()]).unwrap(),
        json!({"serial":52,"col":150,"row":26})
    );
    assert!(listed(&[mob.clone(), mob.clone()]).is_none());
    mob.alive = false;
    assert!(listed(&[mob]).is_none());
}

#[test]
fn padding_and_alias_are_not_lifecycle_flags() {
    let mut f = fixture(1);
    let before = read(&f).unwrap();
    f.mem.write(ANIM + 30, &[0xcc, 0xcc]).unwrap();
    f.mem.write(ANIM + 32, b"abc\0").unwrap();
    assert_eq!(read(&f).unwrap().key, before.key);
    assert!(f.writes.is_empty());
}
