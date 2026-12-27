//! Deterministic playback. This driver only touches its own records.
use super::*;
use operation::{perform, Driver};
use snapshot::Identity;

fn world() -> World {
    World {
        pid: 52,
        signature: "map-230".into(),
        world_session: "f".repeat(64),
    }
}
fn gate(id: &str, serial: u32, parts: [bool; 5], active: bool) -> Gate {
    let start = if id == "portal" { 69 } else { 1750 };
    Gate {
        key: Identity {
            id: id.into(),
            serial,
            address: 0x400000 + serial * 16,
            col: 95,
            row: 43,
            pos: [57f32.to_bits(), 42f32.to_bits()],
            start: 0x20000 + serial * 32,
            definition: 0x11000,
            instance: 0x14000,
            ids: (start..start + 5).collect(),
        },
        parts: parts.to_vec(),
        active: Some(active),
        problem: None,
    }
}
fn ticket(s: &Snapshot, serial: u32) -> Ticket {
    Ticket {
        frame: s.clone(),
        serial,
        token: s.find(serial).unwrap().token(&s.owner).unwrap(),
        confirmation: "confirm".into(),
        time: Instant::now(),
    }
}
#[derive(Clone, Copy, Default)]
enum Fail {
    #[default]
    None,
    NoChange,
    UnexpectedGate,
    OtherPart,
    LostAnswer,
    Displaced,
    Inactive,
    Regress,
}
#[derive(Default)]
struct Fault {
    when: usize,
    fail: Fail,
}
struct Fake {
    snap: Snapshot,
    log: Vec<(u32, Action)>,
    fault: Fault,
    final_read: bool,
}
impl Fake {
    fn new(target: Gate) -> Self {
        Self {
            snap: Snapshot {
                owner: world(),
                gates: vec![
                    gate("portal", 1, [false; 5], false),
                    target,
                    gate("portal", 3, [true; 5], true),
                ],
            },
            log: vec![],
            fault: Default::default(),
            final_read: false,
        }
    }
    fn apply(&mut self) -> Value {
        let a = ticket(&self.snap, 2);
        perform(self, a)
    }
}
impl Driver for Fake {
    fn read(&mut self, _: &World) -> Check<Snapshot> {
        let now = self.snap.clone();
        if self.final_read {
            self.snap.gates[1].active = Some(false);
        }
        Ok(now)
    }
    fn send(&mut self, step: &Step<'_>) -> Result<(), (bool, String)> {
        assert_eq!(&self.snap, step.frame);
        let serial = step.target.key.serial;
        self.log.push((serial, step.action));
        let fault = if self.fault.when == self.log.len() {
            self.fault.fail
        } else {
            Fail::None
        };
        match fault {
            Fail::LostAnswer => return Err((true, "等待超时".into())),
            Fail::NoChange => return Ok(()),
            Fail::UnexpectedGate => self.snap.gates[0].parts[1] = true,
            Fail::OtherPart => self.snap.gates[1].parts[4] = true,
            Fail::Displaced => self.snap.gates[1].key.col += 1,
            Fail::Inactive => self.snap.gates[1].active = Some(false),
            Fail::Regress => self.final_read = true,
            _ => {}
        }
        let g = &mut self.snap.gates[1];
        match step.action {
            Action::NewPart(n) => {
                let i = g.key.ids.iter().position(|&id| id == n).unwrap();
                assert!(!g.parts[i]);
                g.parts[i] = true;
                g.active = Some(g.parts == [true; 5]);
            }
            Action::AllowAll => {
                assert_eq!(g.parts, [true; 5]);
                g.active = Some(!matches!(fault, Fail::Inactive));
            }
        }
        Ok(())
    }
}
#[test]
fn every_partial_combination_matches_python_and_protects_the_other_gates() {
    for kind in ["portal", "primal_portal"] {
        for pattern in 0..32 {
            let mut sim = Fake::new(gate(
                kind,
                2,
                std::array::from_fn(|i| pattern & (1 << i) != 0),
                false,
            ));
            let before = sim.snap.clone();
            let mut expected = before.gates[1]
                .key
                .ids
                .iter()
                .enumerate()
                .filter(|(i, _)| pattern & (1 << i) == 0)
                .map(|(_, &p)| (2, Action::NewPart(p)))
                .collect::<Vec<_>>();
            let missing = expected.len();
            expected.push((2, Action::AllowAll));
            let answer = sim.apply();
            assert_eq!(answer["verified"], true, "{kind} {pattern} {answer}");
            assert_eq!(answer["added"], missing);
            assert_eq!(answer["portal"]["active"], true);
            assert_eq!(
                answer["portal"]["parts"],
                json!([true, true, true, true, true])
            );
            assert_eq!(answer["portal"]["ready"], false);
            assert_ne!(
                answer["portal"]["token"],
                before.gates[1].token(&before.owner).unwrap()
            );
            assert_eq!(sim.log, expected);
            assert_eq!(sim.snap.gates[0], before.gates[0]);
            assert_eq!(sim.snap.gates[2], before.gates[2]);
        }
    }
}
#[test]
fn no_duplicate_activation_or_unverified_layout() {
    let ready = gate("portal", 2, [true; 5], true);
    let mut bad = gate("portal", 2, [false; 5], false);
    bad.problem = Some("部件名称与资源表不符".into());
    let mut unknown = bad.clone();
    unknown.problem = None;
    unknown.parts.pop();
    for g in [ready, bad, unknown] {
        let mut sim = Fake::new(g);
        assert_eq!(sim.apply()["submitted"], false);
        assert!(sim.log.is_empty());
    }
}
#[test]
fn callbacks_and_mismatched_postconditions_are_not_proof_of_activation() {
    for fault in [
        Fail::NoChange,
        Fail::UnexpectedGate,
        Fail::OtherPart,
        Fail::Displaced,
        Fail::LostAnswer,
        Fail::Inactive,
        Fail::Regress,
    ] {
        let mut sim = Fake::new(gate("portal", 2, [false; 5], false));
        let when = if matches!(fault, Fail::Inactive | Fail::Regress) {
            6
        } else {
            2
        };
        sim.fault = Fault { when, fail: fault };
        let reply = sim.apply();
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["submitted"], true);
        assert_eq!(reply["added"], when - 1);
        assert_eq!(sim.log.len(), when);
    }
}
#[test]
fn moving_part_change_reused_serial_or_change_of_world_reject_stale_preview() {
    for change in 0..6 {
        let mut io = Fake::new(gate("portal", 2, [false; 5], false));
        let t = ticket(&io.snap, 2);
        match change {
            0 => io.snap.owner.world_session = "1".repeat(64),
            1 => io.snap.gates[1].key.address += 0x10,
            2 => io.snap.gates[1].key.pos[1] += 1,
            3 => io.snap.gates[1].parts[2] = true,
            4 => io.snap.gates[0].key.serial = 532,
            _ => {
                io.snap.gates.remove(1);
            }
        }
        let r = perform(&mut io, t);
        assert_eq!(r["submitted"], false);
        assert!(io.log.is_empty());
    }
}
#[test]
fn proof_is_one_time_and_bound_to_selected_serial_and_world() {
    let f = Fake::new(gate("portal", 2, [false; 5], false));
    let new = || Some(ticket(&f.snap, 2));
    let token = f.snap.gates[1].token(&world()).unwrap();
    let ok = |slot: &mut Option<Ticket>| Ticket::consume(slot, &world(), 2, &token, "confirm");
    let mut stored = new();
    ok(&mut stored).unwrap();
    assert!(ok(&mut stored).is_err());
    let mut later = new();
    later.as_mut().unwrap().time -= Duration::from_secs(121);
    assert!(ok(&mut later).is_err());
    assert!(Ticket::consume(&mut new(), &world(), 1, &token, "confirm").is_err());
    assert!(Ticket::consume(&mut new(), &world(), 2, "forged", "confirm").is_err());
    assert!(Ticket::consume(&mut new(), &world(), 2, &token, "").is_err());
    assert!(Ticket::consume(
        &mut new(),
        &World { pid: 53, ..world() },
        2,
        &token,
        "confirm"
    )
    .is_err());
}
