use super::*;

fn dwarf(index: i32, hp: f32, sat: f32) -> Dwarf {
    Dwarf {
        hero: None,
        max_satiety: 10.,
        index,
        address: 0x10000 + index as u32 * 0x100,
        name: format!("居民{index}"),
        x: 10.0,
        y: 20.0,
        hp: Some(hp),
        max_hp: Some(10.0),
        satiety: Some(sat),
        gender: 0,
    }
}

#[test]
fn all_health_only_changes_injured_rows() {
    let rows = vec![dwarf(0, 10.0, 4.0), dwarf(1, 6.0, 8.0)];
    let plan = Plan::build(&rows, (100.0, 100.0), &Request::All(Fill::Health)).unwrap();
    assert_eq!(plan.total, 2);
    assert_eq!(plan.changes.len(), 1);
    assert!(plan.skipped.is_empty());
    assert!(plan.changes[0].after.hp == Some(10.0));
    assert!(plan.changes[0].after.sat.is_none());
}

#[test]
fn one_change_rejects_invalid_or_unchanged_values() {
    let rows = vec![dwarf(0, 10.0, 4.0)];
    assert!(Plan::build(
        &rows,
        (100.0, 100.0),
        &Request::One(0, Fields::from_options(Some(10.0), None, None, None))
    )
    .unwrap()
    .changes
    .is_empty());
    assert!(Plan::build(
        &rows,
        (100.0, 100.0),
        &Request::One(0, Fields::from_options(None, None, Some(11.0), None))
    )
    .is_err());
}

#[test]
fn roster_key_rejects_duplicates_and_changes_with_identity() {
    let rows = vec![dwarf(0, 4.0, 4.0), dwarf(1, 6.0, 8.0)];
    let key = roster_key("a".repeat(64).as_str(), &rows).unwrap();
    assert_ne!(key, roster_key("b".repeat(64).as_str(), &rows).unwrap());
    let mut changed = rows.clone();
    changed[1].address += 4;
    assert_ne!(key, roster_key("a".repeat(64).as_str(), &changed).unwrap());
    let duplicate = vec![rows[0].clone(), rows[0].clone()];
    assert!(roster_key("a".repeat(64).as_str(), &duplicate).is_none());
}

const LIMITS: Limits = (600., 300.);
const WORLD: &str = "test world";
#[derive(Default)]
struct Mock {
    rows: Vec<Dwarf>,
    writes: Vec<(i32, Fields)>,
    batch_calls: usize,
    fail_after: Option<usize>,
    cannot_restore: bool,
    change_world: bool,
    replace_worker: bool,
    tamper: bool,
}
impl Access for Mock {
    fn check(&mut self) -> Result<()> {
        if self.change_world && !self.writes.is_empty() {
            Err("已换档".into())
        } else {
            Ok(())
        }
    }
    fn read(&mut self) -> Result<Vec<Dwarf>> {
        self.check()?;
        Ok(self.rows.clone())
    }
    fn write(&mut self, d: &Dwarf, v: Fields) -> Result<()> {
        self.check()?;
        self.writes.push((d.index, v));
        let row = &mut self.rows[d.index as usize];
        assert_eq!(row.address, d.address);
        if self.cannot_restore && self.fail_after.is_some_and(|n| self.writes.len() > n) {
            return Err("回退失败".into());
        }
        v.assign(row);
        if self.replace_worker {
            row.address += 1;
        }
        if self.tamper && self.writes.len() == 1 {
            row.hp = Some(7.);
        }
        if self.fail_after == Some(self.writes.len()) {
            Err("模拟读回失败".into())
        } else {
            Ok(())
        }
    }
    fn write_batch(&mut self, rows: &[(Dwarf, Fields)]) -> Result<()> {
        self.batch_calls += 1;
        for (dwarf, fields) in rows {
            self.write(dwarf, *fields)?;
        }
        Ok(())
    }
}
fn residents() -> Vec<Dwarf> {
    let mut rows = vec![
        dwarf(0, 2., 10.),
        dwarf(1, 10., 3.),
        dwarf(2, 0., 1.),
        dwarf(3, 4., 5.),
    ];
    rows[3].hp = None;
    rows[3].max_hp = None;
    rows[3].satiety = None;
    rows[1].name = rows[0].name.clone();
    rows
}
fn perform(io: &mut Mock, req: Request) -> Result<Plan> {
    let rows = io.rows.clone();
    let plan = Plan::build(&rows, LIMITS, &req)?;
    let key = roster_key(WORLD, &rows).unwrap();
    commit(io, WORLD, &key, &rows, &plan)?;
    Ok(plan)
}
#[test]
fn independently_restore_only_eligible_fields_and_round_trip() {
    for mode in [Fill::Health, Fill::Satiety] {
        let mut io = Mock {
            rows: residents(),
            ..Default::default()
        };
        let original = io.rows.clone();
        let p = perform(&mut io, Request::All(mode)).unwrap();
        assert_eq!(io.batch_calls, 1);
        assert_eq!(p.total, 4);
        assert_eq!(p.changes.len(), 2);
        assert_eq!(p.skipped, vec![3]);
        for (after, before) in io.rows.iter().zip(&original) {
            if mode == Fill::Health {
                assert_eq!(before.satiety, after.satiety);
            } else {
                assert_eq!(before.hp, after.hp);
            }
            assert_eq!((before.x, before.y), (after.x, after.y));
        }
        let applied = io.rows.clone();
        assert!(perform(&mut io, Request::All(mode))
            .unwrap()
            .changes
            .is_empty());
        assert_eq!(io.writes.len(), 2);
        let undo = p.changes.iter().map(Change::reversed).collect();
        perform(&mut io, Request::Replay(undo)).unwrap();
        assert_eq!(io.rows, original);
        perform(&mut io, Request::Replay(p.changes)).unwrap();
        assert_eq!(io.rows, applied);
    }
}

#[test]
fn a_late_error_restores_the_failing_worker_first_then_the_rest() {
    let mut io = Mock {
        rows: residents(),
        fail_after: Some(2),
        ..Default::default()
    };
    let e = perform(&mut io, Request::All(Fill::Health)).unwrap_err();
    assert!(e.contains("复核全部原值"), "{e}");
    assert_eq!(io.rows, residents());
    assert_eq!(
        io.writes.iter().map(|v| v.0).collect::<Vec<_>>(),
        [0, 2, 2, 0]
    );
    assert!(io
        .writes
        .iter()
        .all(|(_, v)| v.sat.is_none() && v.hp.is_some()));
}

#[test]
fn failed_rollback_has_no_success_claim_or_retry() {
    let mut io = Mock {
        rows: residents(),
        fail_after: Some(2),
        cannot_restore: true,
        ..Default::default()
    };
    let e = perform(&mut io, Request::All(Fill::Satiety)).unwrap_err();
    assert!(e.contains("无法确认已恢复"));
    assert_ne!(io.rows, residents());
    assert_eq!(io.writes.len(), 4);
}
#[test]
fn mismatch_is_reverted_and_replacement_blocks_stale_rollback() {
    let mut io = Mock {
        rows: residents(),
        tamper: true,
        ..Default::default()
    };
    assert!(perform(&mut io, Request::All(Fill::Health))
        .unwrap_err()
        .contains("读回不符"));
    assert_eq!(io.rows, residents());
    for change_world in [true, false] {
        let mut io = Mock {
            rows: residents(),
            change_world,
            replace_worker: !change_world,
            fail_after: Some(1),
            ..Default::default()
        };
        assert!(perform(&mut io, Request::All(Fill::Health))
            .unwrap_err()
            .contains("无法确认"));
        assert_eq!(io.writes.len(), 1);
    }
}
#[test]
fn same_name_ignores_unrequested_fields_and_rejects_stale_history() {
    let mut io = Mock {
        rows: residents(),
        ..Default::default()
    };
    let f = Fields::from_options(Some(0.), None, None, Some(0.));
    let plan = perform(&mut io, Request::One(1, f)).unwrap();
    assert_eq!(io.rows[0], residents()[0]);
    assert_eq!(io.rows[1].x, 0.);
    assert_eq!(io.rows[1].satiety, Some(0.));
    let c = plan.changes[0].reversed();
    assert!(perform(&mut io, Request::Replay(vec![c, c])).is_err());
    io.rows[1].x = 22.;
    assert!(perform(&mut io, Request::Replay(vec![c])).is_err());
    assert_eq!(io.writes.len(), 1);
    io.rows[1].x = 0.;
    io.rows[1].hp = Some(1.);
    perform(&mut io, Request::Replay(vec![c])).unwrap();
    assert_eq!(io.rows[1].hp, Some(1.));
    assert_eq!(io.rows[1].satiety, Some(3.));
    assert!(replay(&json!({"kind":"heal","items":[{"address":"0x10000","hp":10}]})).is_err());
}
#[test]
fn invalid_coordinates_limits_and_empty_inputs_are_rejected() {
    let rows = residents();
    for fields in [
        Fields::default(),
        Fields {
            x: Some(LIMITS.0),
            ..Default::default()
        },
        Fields {
            y: Some(-1.),
            ..Default::default()
        },
        Fields {
            sat: Some(f32::NAN),
            ..Default::default()
        },
        Fields {
            sat: Some(10.01),
            ..Default::default()
        },
        Fields {
            hp: Some(f32::INFINITY),
            ..Default::default()
        },
    ] {
        assert!(Plan::build(&rows, LIMITS, &Request::One(1, fields)).is_err());
    }
    let mut altered = rows.clone();
    altered[0].hp = Some(11.);
    let p = Plan::build(&altered, LIMITS, &Request::All(Fill::Health)).unwrap();
    assert_eq!(p.skipped, [0, 3]);
    assert!(roster_key(WORLD, &[]).is_none());
    let k = roster_key(WORLD, &rows);
    altered[0].hp = Some(5.);
    altered[2].satiety = Some(0.);
    altered[2].x = 5.;
    assert_eq!(roster_key(WORLD, &altered), k);
    altered[0].max_hp = Some(12.);
    assert_ne!(roster_key(WORLD, &altered), k);
}

#[test]
#[ignore = "read-only resident identity, health and satiety plan; no writes"]
fn hero_vital_plan_read_only() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let dims = crate::map_dimensions(&mut p, base).unwrap();
    let image = p.image_path();
    let ui = crate::read_dwarves_from(&mut p);
    assert!(ui.ok && ui.skipped == 0);
    let world = ui.world_session.as_ref().unwrap();
    let rows = Game::new(&mut p, base)
        .read_dwarves(image.as_deref())
        .unwrap();
    let key = roster_key(world, &rows);
    println!(
        "ROSTER_ONLY total={} keys={} ui={} names={} blank={}",
        rows.len(),
        key.is_some(),
        ui.roster_key.is_some(),
        ui.dwarves.iter().filter(|r| r.name_key.is_some()).count(),
        rows.iter().filter(|r| r.name.is_empty()).count()
    );
    assert!(key.is_some() && key == ui.roster_key);
    for mode in [Fill::Health, Fill::Satiety] {
        let plan = Plan::build(&rows, (dims.4, dims.5), &Request::All(mode)).unwrap();
        println!(
            "ALL_ONLY targets={} actual_changes={} unavailable={:?}",
            plan.total,
            plan.changes.len(),
            plan.skipped
        );
        assert_eq!(plan.total, rows.len());
        assert!(plan.skipped.is_empty());
    }
    for d in &rows {
        let Some(hero) = d.hero else { continue };
        let row = &ui.dwarves[d.index as usize];
        let skills = crate::read_dwarf_skills(row.address.clone());
        let gear = crate::read_dwarf_equipment(row.address.clone());
        let pack = crate::get_dwarf_backpack(row.index);
        let individual = Plan::build(
            &rows,
            (dims.4, dims.5),
            &Request::One(
                d.index,
                Fields::from_options(None, None, d.max_hp, Some(d.max_satiety)),
            ),
        )
        .unwrap();
        println!("READ_HERO {} #{} {} name_key={} hp={:?}/{:?} food={:?}/{} skills={:?} gear={:?} pack={} single={} submissions=0",
          hero.id,hero.serial,d.name,row.name_key.is_some(),d.hp,d.max_hp,d.satiety,d.max_satiety,
          skills["skills"].as_array().map(Vec::len),gear["slots"].as_array().map(Vec::len),pack["ok"],individual.total);
        for r in [&skills, &gear, &pack] {
            assert_eq!(r["ok"], true, "{}", r["error"]);
            assert_eq!(r["native_name"], d.name);
            assert_eq!(r["address"], row.address);
        }
        assert!(
            row.name_key.is_some() && d.hp.is_some() && d.max_hp.is_some() && d.satiety.is_some()
        );
    }
    assert_eq!(
        crate::world_session::source(&mut p).as_deref(),
        Some(world.as_str())
    );
}

#[test]
fn recruited_hero_and_twelve_residents_restore_together_and_separately() {
    let mut rows: Vec<_> = (0..13)
        .map(|i| dwarf(i, 3. + (i % 5) as f32, 1.25))
        .collect();
    let person = &mut rows[12];
    person.hero = Some(ctw_game::hero::Hero {
        id: "hero_barry",
        title: "天才发明家：矮迪生",
        serial: 286381,
    });
    person.name = person.hero.unwrap().title.to_string();
    person.max_hp = Some(70.);
    person.hp = Some(70.);
    person.satiety = Some(8.);
    let mut without_name = rows.clone();
    without_name[12].name.clear();
    assert_eq!(roster_key(WORLD, &without_name), None);
    let key = roster_key(WORLD, &rows).unwrap();
    let mut io = Mock {
        rows: rows.clone(),
        ..Default::default()
    };
    let healed = perform(&mut io, Request::All(Fill::Health)).unwrap();
    assert_eq!(healed.total, 13);
    assert_eq!(healed.changes.len(), 12);
    assert!(healed.skipped.is_empty());
    assert_eq!(io.rows[12].hp, Some(70.));
    assert!(io.rows.iter().all(|d| d.max_hp == d.hp));
    let fed = perform(&mut io, Request::All(Fill::Satiety)).unwrap();
    assert_eq!(fed.changes.len(), 13);
    assert!(fed.skipped.is_empty());
    assert!(io.rows.iter().all(|d| d.satiety == Some(10.)));
    let edited = perform(
        &mut io,
        Request::One(12, Fields::from_options(None, None, Some(50.), Some(9.))),
    )
    .unwrap();
    assert_eq!(edited.changes.len(), 1);
    assert_eq!(io.rows[12].hp, Some(50.));
    assert_eq!(io.rows[12].satiety, Some(9.));
    for plan in [edited, fed, healed] {
        perform(
            &mut io,
            Request::Replay(plan.changes.iter().map(Change::reversed).collect()),
        )
        .unwrap();
    }
    assert_eq!(io.rows, rows);
    io.rows[12].hero.as_mut().unwrap().serial += 1;
    assert_ne!(roster_key(WORLD, &io.rows), Some(key));
}

#[test]
fn full_satiety_means_the_individual_limit() {
    let mut rows = vec![dwarf(0, 8., 3.), dwarf(1, 8., 14.)];
    rows[1].max_satiety = 20.;
    let mut io = Mock {
        rows,
        ..Default::default()
    };
    assert!(perform(
        &mut io,
        Request::One(0, Fields::from_options(None, None, None, Some(11.)))
    )
    .is_err());
    assert!(perform(
        &mut io,
        Request::One(1, Fields::from_options(None, None, None, Some(21.)))
    )
    .is_err());
    assert!(io.writes.is_empty());
    let filled = perform(&mut io, Request::All(Fill::Satiety)).unwrap();
    assert_eq!(filled.changes.len(), 2);
    assert_eq!(io.rows[0].satiety, Some(10.));
    assert_eq!(io.rows[1].satiety, Some(20.));
}
