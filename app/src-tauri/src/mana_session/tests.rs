use super::*;
use transaction::Field;

fn pair(current: f32, maximum: f32) -> Pair {
    Pair::new(current, maximum).unwrap()
}
fn world(id: u32) -> World {
    World::new(id, "a".repeat(64)).unwrap()
}

#[derive(Default)]
enum Fault {
    #[default]
    None,
    Fail(usize),
    Lost(usize),
    Applied(usize),
    External(usize),
    Rollback,
}
struct Mock {
    pair: Pair,
    steps: Vec<(Field, f32)>,
    fault: Fault,
}
impl Mock {
    fn new(p: Pair) -> Self {
        Self {
            pair: p,
            steps: vec![],
            fault: Fault::None,
        }
    }
}
impl Store for Mock {
    fn read(&mut self) -> Result<Pair> {
        if matches!(self.fault,Fault::Lost(n) if n==self.steps.len()) {
            return Err("disconnect".into());
        }
        Ok(self.pair)
    }
    fn put(&mut self, k: Field, v: f32) -> Result<()> {
        self.steps.push((k, v));
        let n = self.steps.len();
        if matches!(self.fault,Fault::Fail(i) if i==n)
            || (matches!(self.fault, Fault::Rollback) && n >= 2)
        {
            return Err("failed".into());
        }
        match k {
            Field::Current => self.pair.current = v,
            Field::Maximum => self.pair.maximum = v,
        }
        assert!(self.pair.current <= self.pair.maximum);
        if matches!(self.fault,Fault::External(i) if i==n) {
            self.pair.current = 0.5
        }
        if matches!(self.fault,Fault::Applied(i) if i==n) {
            return Err("reported failed after change".into());
        }
        Ok(())
    }
}
#[test]
fn inputs_and_arithmetic() {
    let p = pair(20., 41.);
    for (op, arg, expected) in [
        ("set", 3., 3.),
        ("add", -25., 0.),
        ("percent", 50., 20.5),
        ("zero", 0., 0.),
        ("fill", 0., 41.),
    ] {
        assert_eq!(p.target(op, Some(arg), None).unwrap(), pair(expected, 41.));
    }
    assert_eq!(
        p.target("add", Some(-31.), Some(false)).unwrap(),
        pair(10., 10.)
    );
    assert_eq!(
        p.target("multiply", Some(2.), Some(true)).unwrap(),
        pair(82., 82.)
    );
    assert_eq!(
        p.target("set", Some(200.), Some(false)).unwrap(),
        pair(20., 200.)
    );
    for n in [0., -1., f64::INFINITY, 1e8 + 1., f64::NAN] {
        assert!(p.target("set", Some(n), Some(true)).is_err());
    }
    assert!(p.target("percent", Some(101.), None).is_err());
    assert!(p.target("add", None, None).is_err());
    assert!(Pair::new(50., 49.).is_err());
}
#[test]
fn current_never_exceeds_maximum_and_noop_skips_writes() {
    let low = pair(10., 10.);
    let high = pair(41., 55.);
    let mut s = Mock::new(low);
    transaction::apply(&mut s, low, low).unwrap();
    assert!(s.steps.is_empty());
    transaction::apply(&mut s, low, high).unwrap();
    transaction::apply(&mut s, high, low).unwrap();
    assert_eq!(
        s.steps,
        [
            (Field::Maximum, 55.),
            (Field::Current, 41.),
            (Field::Current, 10.),
            (Field::Maximum, 10.)
        ]
    );
    assert_eq!(s.pair, low);
}
#[test]
fn interrupted_or_reported_failed_step_restores_both_fields() {
    for (from, to) in [
        (pair(10., 10.), pair(30., 40.)),
        (pair(30., 40.), pair(10., 10.)),
    ] {
        for fault in [
            Fault::Fail(1),
            Fault::Fail(2),
            Fault::Applied(1),
            Fault::Applied(2),
        ] {
            let mut m = Mock::new(from);
            m.fault = fault;
            assert_eq!(transaction::apply(&mut m, from, to), Err(Failure::Restored));
            assert_eq!(m.pair, from);
        }
    }
}
#[test]
fn lost_external_and_failed_rollback_are_not_reported_as_recovered() {
    let from = pair(2., 5.);
    let to = pair(20., 20.);
    for (fault, n) in [
        (Fault::Lost(0), 0),
        (Fault::Lost(1), 1),
        (Fault::External(1), 1),
        (Fault::External(2), 2),
        (Fault::Rollback, 3),
    ] {
        let mut m = Mock::new(from);
        m.fault = fault;
        let result = transaction::apply(&mut m, from, to);
        assert_eq!(
            result,
            Err(if n == 0 {
                Failure::Stale
            } else {
                Failure::Unknown
            })
        );
        assert_eq!(m.steps.len(), n);
    }
}
#[test]
fn recovery_matches_both_values_and_world_including_zero() {
    let zero = pair(0., 30.);
    let filled = pair(10., 10.);
    let owner = world(1);
    let mut state = State::default();
    let mut mock = Mock::new(zero);
    state.observe(&owner, zero);
    state.commit(&mut mock, zero, filled, true).unwrap();
    assert_eq!(state.restore(&owner, filled), Some(zero));
    assert_eq!(state.restore(&world(2), filled), None);
    assert_eq!(state.restore(&owner, pair(10., 30.)), None);
    state.commit(&mut mock, filled, zero, false).unwrap();
    assert!(state.restore(&owner, zero).is_none());
    state.commit(&mut mock, zero, filled, true).unwrap();
    state.observe(&owner, pair(5., 10.));
    assert_eq!(state.restore(&owner, filled), None);
}
#[test]
fn reserve_checks_strict_threshold_and_recomputes_using_new_limit() {
    let mut rules = Rules::default();
    let switch = Switch::Reserve(Some(25.), Some(75.));
    for (a, b) in [
        (0., 0.),
        (50., 50.),
        (20., 10.),
        (-1., 10.),
        (50., 101.),
        (1., f64::NAN),
    ] {
        assert!(rules
            .change(Switch::Reserve(Some(a), Some(b)), true, None)
            .is_err());
    }
    rules = rules.change(switch, true, None).unwrap();
    for (now, cap, target) in [
        (25., 100., 25.),
        (24.99, 100., 75.),
        (110., 120., 110.),
        (25., 200., 150.),
        (0., 41., 30.75),
    ] {
        assert_eq!(rules.project(pair(now, cap)), Ok(pair(target, cap)));
    }
    assert!(rules.allows(pair(80., 100.), pair(10., 100.)).is_err());
    assert_eq!(rules.change(switch, false, None).unwrap(), Rules::default());
}
#[test]
fn incompatible_rules_and_stale_maximum_are_rejected() {
    let p = pair(10., 40.);
    let c = Switch::Current;
    let r = Switch::Reserve(Some(20.), Some(80.));
    let m = Switch::Maximum(Some(40.));
    let rules = Rules::default();
    let lock = rules.change(c, true, Some(p)).unwrap();
    assert!(lock.change(r, true, None).is_err());
    assert!(rules
        .change(r, true, None)
        .unwrap()
        .change(c, true, Some(p))
        .is_err());
    assert!(lock.project(pair(1., 9.)).is_err());
    assert!(lock.change(m, true, Some(pair(10., 50.))).is_err());
    let both = lock.change(m, true, Some(p)).unwrap();
    assert_eq!(both.project(pair(2., 20.)), Ok(p));
    assert_eq!(both.change(m, false, None).unwrap(), lock);
    assert!(both.allows(p, pair(10., 80.)).is_err());
}
#[test]
fn late_worker_cannot_run_after_stop_world_change_or_unknown_state() {
    let mut state = State::default();
    let mut s = Mock::new(pair(5., 20.));
    for pid in [1, 2] {
        let owner = world(pid);
        state.observe(&owner, s.pair);
        state.rules.current = Some(8.);
        let ticket = state.generation;
        assert!(state.apply_rules(&mut s, &owner, ticket));
        assert_eq!(s.pair, pair(8., 20.));
        let n = s.steps.len();
        state.clear(None);
        assert!(!state.apply_rules(&mut s, &owner, ticket));
        state.rules.current = Some(9.);
        assert!(!state.apply_rules(&mut s, &owner, ticket));
        assert_eq!(s.steps.len(), n);
    }
    let ticket = state.generation;
    s.fault = Fault::Lost(s.steps.len());
    assert!(!state.apply_rules(&mut s, &world(2), ticket));
    assert_eq!(state.rules, Rules::default());
    assert!(state.error.is_some());
}
