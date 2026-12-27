use super::*;
use ctw_memory::MockMemory;

fn legacy_sites() -> (MockMemory, Vec<Site>) {
    let e = crate::OTHER_FEATURE_PATCHES
        .into_iter()
        .find(|e| e.0 == "fast_climb")
        .unwrap();
    let sites = resolve(0x500000, None, e).unwrap();
    let mut m = MockMemory::new();
    for site in &sites {
        m.map(site.address, site.off.to_vec());
    }
    (m, sites)
}
#[test]
fn paired_effect_is_applied_and_reverted_as_a_unit() {
    let (mut m, sites) = legacy_sites();
    let start = m.snapshot();
    assert_eq!(transaction(&mut m, &sites, true, |_, _| Ok(())).unwrap(), 2);
    let on = m.snapshot();
    assert_eq!(state(&m, &sites), Ok(true));
    assert_eq!(
        transaction(&mut m, &sites, true, |_, _| panic!()).unwrap(),
        0
    );
    assert_eq!(on, m.snapshot());
    assert_eq!(
        transaction(&mut m, &sites, false, |_, _| Ok(())).unwrap(),
        2
    );
    assert_eq!(start, m.snapshot());
}
#[test]
fn invalid_mixed_or_partial_state_never_reports_success() {
    let (mut m, sites) = legacy_sites();
    let start = m.snapshot();
    let mut count = 0;
    let error = transaction(&mut m, &sites, true, |_, _| {
        count += 1;
        if count == 2 {
            Err("second".into())
        } else {
            Ok(())
        }
    })
    .unwrap_err();
    assert!(error.contains("已核对恢复"));
    assert_eq!(m.snapshot(), start);
    m.write(sites[0].address, sites[0].on).unwrap();
    let mixed = m.snapshot();
    assert_eq!(state(&m, &sites).unwrap_err(), MIXED);
    assert!(transaction(&mut m, &sites, true, |_, _| panic!()).is_err());
    assert_eq!(m.snapshot(), mixed);
    m.write(sites[1].address, &[0]).unwrap();
    assert!(state(&m, &sites).is_err());
}
#[test]
fn version_profile_covers_only_supported_nonmap_actions() {
    let mut points = std::collections::BTreeSet::new();
    let mut num = 0;
    for e in crate::OTHER_FEATURE_PATCHES {
        if e.0 == "reveal_map" {
            continue;
        }
        let sites = resolve(0x600000, Some(STEAM_27594712), e).unwrap();
        assert_eq!(sites.len(), e.2.len());
        for site in sites {
            assert!(points.insert(site.address));
            let guard = site.guard.unwrap();
            let mut m = MockMemory::new();
            let mut data = vec![0; CONTEXT as usize * 2 + site.off.len()];
            data[12..12 + site.off.len()].copy_from_slice(site.off);
            m.map(site.address - 12, data);
            assert!(site.state(&m).is_err(), "matching one byte is insufficient");
            assert!(guard.skip.count_ones() <= 12);
        }
        num += 1;
    }
    assert_eq!((num, points.len()), (8, 9));
}
#[test]
#[ignore = "Copies approved game state into a MockMemory. Never submits a game change."]
fn loaded_nonmap_effects_round_trip_only_in_snapshot() {
    let p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(p.read_only_build(), Some(STEAM_27594712));
    let mut tested = Vec::new();
    let mut all = 0;
    for e in crate::OTHER_FEATURE_PATCHES {
        if e.0 == "reveal_map" {
            continue;
        }
        let sites = resolve(p.base, p.read_only_build(), e).unwrap();
        let before = state(&p, &sites).unwrap_or_else(|err| panic!("{} {err}", e.0));
        let mut sim = MockMemory::new();
        for site in &sites {
            let from = site.address - CONTEXT;
            let bytes = p.read(from, 2 * CONTEXT as usize + site.off.len()).unwrap();
            sim.map(from, bytes);
        }
        let baseline = sim.snapshot();
        assert_eq!(
            transaction(&mut sim, &sites, !before, |_, _| Ok(())).unwrap(),
            sites.len()
        );
        assert_eq!(state(&sim, &sites), Ok(!before));
        assert_eq!(
            transaction(&mut sim, &sites, before, |_, _| Ok(())).unwrap(),
            sites.len()
        );
        assert_eq!(sim.snapshot(), baseline);
        assert_eq!(state(&p, &sites), Ok(before));
        tested.push(e.0);
        all += sites.len();
    }
    assert_eq!((tested.len(), all), (8, 9));
    eprintln!("Steam 27594712, isolated effect round-trips {tested:?} sites={all}");
}
