use super::*;
#[test]
#[ignore = "only reads current single-player weather, no timers or changes"]
fn current_weather_read_only() {
    let state = read_weather_control();
    let mut summary = state.clone();
    summary.as_object_mut().unwrap().remove("world_session");
    eprintln!("WEATHER_ONLY {}", summary);
    assert_eq!(state["ok"], true);
    assert_eq!(state["build"], 27594712);
    assert_eq!(state["world_session"].as_str().unwrap().len(), 64);
    assert!(state["weather"]["timer"].as_f64().unwrap().is_finite());
    let generic = crate::get_environment_state();
    assert_eq!(
        generic["weather"]["precipitation"],
        state["weather"]["level"]
    );
}

use run::{Runner, Sky};
const MAP: Map = Map { w: 230, h: 100 };
struct Fake {
    reading: Reading,
    sent: Vec<(Hazard, i32, i32)>,
    released: u32,
    fades: u32,
    linked: bool,
    alive: bool,
    fails: bool,
    emitter: bool,
    flash: bool,
    suppress_flash: bool,
}
fn original() -> Reading {
    Reading {
        region: "test".into(),
        climate: 2,
        kind: Kind::Clear,
        forced: 0,
        level: 0,
        timer: 231.,
        phase: 0.,
    }
}
fn fake() -> Fake {
    Fake {
        reading: original(),
        sent: vec![],
        released: 0,
        fades: 0,
        linked: true,
        alive: true,
        fails: false,
        emitter: true,
        flash: false,
        suppress_flash: false,
    }
}
fn job(plan: Plan) -> Task {
    Task::new(7, World::new(123, "1".repeat(64)).unwrap(), plan, 0)
}
impl Sky for Fake {
    type Funnel = u32;
    fn sample(&mut self) -> Result<Reading> {
        if !self.linked {
            return Err(CHANGED.into());
        }
        Ok(self.reading.clone())
    }
    fn sunny(&mut self, keep: bool) -> Result<()> {
        self.reading.kind = Kind::Clear;
        self.reading.forced = 0;
        self.reading.level = 0;
        self.reading.timer = if keep { 600. } else { 231. };
        Ok(())
    }
    fn climate(&mut self, n: i32) -> Result<()> {
        self.reading.climate = n;
        Ok(())
    }
    fn rain(&mut self, snow: bool, level: i32, band: Option<(f32, f32)>) -> Result<bool> {
        self.reading.climate = i32::from(!snow);
        self.reading.forced = level;
        if self.fails {
            return Err("模拟写后读取失败".into());
        }
        if self.emitter {
            self.reading.kind = if snow { Kind::Snow } else { Kind::Rain };
            self.reading.level = level;
        }
        if let Some((a, b)) = band {
            assert!(a >= 0. && b <= 230. && a < b)
        }
        Ok(self.emitter)
    }
    fn release(
        &mut self,
        prior: &Reading,
        fade: bool,
        sunny: bool,
        controlled: bool,
    ) -> Result<()> {
        if !self.linked {
            return Err(CHANGED.into());
        }
        self.released += 1;
        if fade {
            self.fades += 1;
            self.sunny(false)?
        }
        if sunny {
            self.reading.timer = prior.timer
        }
        self.reading.climate = prior.climate;
        if controlled {
            self.reading.forced = prior.forced
        }
        Ok(())
    }
    fn event(&mut self, k: Hazard, x: i32, y: i32) -> Result<Option<u32>> {
        if self.fails {
            return Err("模拟回执中断".into());
        }
        self.sent.push((k, x, y));
        if k == Hazard::Lightning {
            self.flash = !self.suppress_flash;
        }
        Ok((k == Hazard::Tornado).then_some(self.sent.len() as u32))
    }
    fn flashing(&mut self) -> Result<bool> {
        let visible = self.flash;
        self.flash = false;
        Ok(visible)
    }
    fn exists(&mut self, _: u32) -> Result<bool> {
        Ok(self.alive)
    }
    fn settle(&mut self, _: u32, _: i32, _: i32) -> Result<()> {
        Ok(())
    }
}

#[test]
fn single_rain_and_snow_restore_override_without_killing_event() {
    for p in [
        Plan::Rain {
            level: 1,
            seconds: None,
        },
        Plan::Snow {
            level: 2,
            seconds: None,
        },
    ] {
        let t = job(p);
        let mut sky = fake();
        let mut r = Runner::new(&t, MAP, original());
        let result = r.step(&mut sky, Duration::ZERO).unwrap().unwrap();
        assert_eq!(sky.reading.level, p.rain().unwrap().1);
        r.finish(&mut sky, Ok(result)).unwrap();
        assert_ne!(sky.reading.kind, Kind::Clear);
        assert_eq!(
            (
                sky.released,
                sky.fades,
                sky.reading.climate,
                sky.reading.forced
            ),
            (1, 0, 2, 0)
        );
    }
}
#[test]
fn stop_and_timeout_release_settings_in_all_hold_modes() {
    for p in [
        Plan::Rain {
            level: 3,
            seconds: Some(5),
        },
        Plan::Snow {
            level: 3,
            seconds: Some(0),
        },
        Plan::Sunny { seconds: 6 },
        Plan::Climate {
            climate: 0,
            weather: None,
            seconds: 3,
        },
        Plan::Band {
            col: 90,
            width: 20,
            end_col: Some(115),
            seconds: 40,
            speed: 5.,
            level: 3,
            snow: true,
        },
        Plan::Lightning {
            seconds: 10,
            count: 2,
            interval_ms: 400,
        },
    ] {
        let t = job(p);
        let mut sky = fake();
        let mut r = Runner::new(&t, MAP, original());
        assert!(r.step(&mut sky, Duration::ZERO).unwrap().is_none());
        if matches!(p, Plan::Lightning { .. }) {
            assert_eq!(t.view()["starting"], true);
            r.step(&mut sky, Duration::from_millis(500)).unwrap();
            assert_eq!(t.view()["starting"], false);
            assert_eq!(sky.sent.len(), 2);
        }
        if matches!(p, Plan::Band { .. }) {
            r.step(&mut sky, Duration::from_secs(3)).unwrap();
            assert_eq!(t.view()["band"], json!([95., 115.]));
        }
        if p.seconds() == Some(0) {
            assert!(r
                .step(&mut sky, Duration::from_secs(300))
                .unwrap()
                .is_none());
            t.stop()
        }
        let finished = r.step(&mut sky, Duration::from_secs(400)).unwrap().unwrap();
        r.finish(&mut sky, Ok(finished)).unwrap();
        assert_eq!(sky.reading.climate, 2);
        assert_eq!(sky.reading.forced, 0);
        assert_eq!(sky.reading.timer, 231.);
        assert_eq!(sky.released, 1);
    }
}
#[test]
fn no_success_without_emitter_and_no_cleanup_into_a_different_world() {
    let t = job(Plan::Snow {
        level: 2,
        seconds: Some(4),
    });
    for changed in [false, true] {
        let mut sky = fake();
        sky.emitter = false;
        let mut r = Runner::new(&t, MAP, original());
        assert!(r.step(&mut sky, Duration::ZERO).unwrap().is_none());
        sky.linked = !changed;
        let why = r.step(&mut sky, Duration::from_secs(15)).unwrap_err();
        assert!(r.finish(&mut sky, Err(why)).is_err());
        assert_eq!(sky.released, u32::from(!changed));
        assert_eq!(t.view()["emitted"], 0);
    }
}
#[test]
fn interrupted_writes_restore_original_climate() {
    for p in [
        Plan::Lightning {
            count: 1,
            seconds: 0,
            interval_ms: 600,
        },
        Plan::Rain {
            level: 2,
            seconds: None,
        },
    ] {
        let t = job(p);
        let mut sky = fake();
        sky.fails = true;
        sky.reading.climate = 0;
        let mut r = Runner::new(&t, MAP, sky.reading.clone());
        let err = r.step(&mut sky, Duration::ZERO).unwrap_err();
        assert!(r.finish(&mut sky, Err(err)).is_err());
        assert_eq!(sky.reading.climate, 0);
        assert_eq!(sky.reading.forced, 0);
    }
}
#[test]
fn native_requests_are_paced_and_stopping_is_final() {
    for p in [
        Plan::Lightning {
            count: 2,
            interval_ms: 500,
            seconds: 0,
        },
        Plan::FireRain {
            col: 115,
            row: 7,
            width: 9,
            count: 3,
            interval_ms: 500,
        },
    ] {
        let t = job(p);
        let mut sky = fake();
        let mut r = Runner::new(&t, MAP, original());
        for ms in [0, 125, 440] {
            assert!(r
                .step(&mut sky, Duration::from_millis(ms))
                .unwrap()
                .is_none())
        }
        assert_eq!(sky.sent.len(), 1);
        r.step(&mut sky, Duration::from_millis(520)).unwrap();
        assert_eq!(sky.sent.len(), 2);
        t.stop();
        let stop = r.step(&mut sky, Duration::from_secs(2)).unwrap().unwrap();
        r.finish(&mut sky, Ok(stop)).unwrap();
        assert_eq!(sky.sent.len(), 2);
        assert_eq!(sky.released, 0);
    }
}
#[test]
fn tornado_replenishment_tracks_only_its_live_entities() {
    let p = Plan::Tornado {
        col: 90,
        row: 25,
        count: 1,
        seconds: 10,
    };
    let t = job(p);
    let mut sky = fake();
    let mut r = Runner::new(&t, MAP, original());
    for second in 0..5 {
        r.step(&mut sky, Duration::from_secs(second)).unwrap();
    }
    assert_eq!(sky.sent, vec![(Hazard::Tornado, 90, 25)]);
    sky.alive = false;
    r.step(&mut sky, Duration::from_secs(5)).unwrap();
    assert_eq!(sky.sent.len(), 2);
    t.stop();
    assert!(r.step(&mut sky, Duration::from_secs(7)).unwrap().is_some());
    assert_eq!(sky.sent.len(), 2);
}
#[test]
fn reject_stale_actions_and_stop_tokens_without_opening_game() {
    let t = Arc::new(job(Plan::Sunny { seconds: 0 }));
    let s = Service {
        generation: 7,
        task: Some(t.clone()),
        ..Default::default()
    };
    assert!(s.ready(7).is_err());
    assert!(s.cancel(8).is_err());
    assert!(!t.stopped());
    s.cancel(7).unwrap();
    assert!(t.stopped());
    assert!(s.ready(7).is_err());
    t.edit(|p| p.finished = Some(Instant::now()));
    assert!(s.ready(6).is_err());
    s.ready(7).unwrap();
    let v = start_weather_control(
        1,
        "3".repeat(64),
        0,
        Plan::Tornado {
            col: 0,
            row: 0,
            count: 2,
            seconds: 0,
        },
        false,
        None,
    );
    assert_eq!(v["ok"], false);
    assert!(v["error"].as_str().unwrap().contains("确认"));
}

// The ignored test uses a redacted map for offline page exercises.
// It never calls any weather action or the application write queue.
#[test]
#[ignore = "read-only game map and weather integration"]
fn current_weather_map_read_only() {
    let reading = read_weather_control();
    assert_eq!(reading["ok"], true);
    let mut map = crate::map_scan();
    assert_eq!(map["ok"], true);
    for field in ["world_session", "width", "height", "pid"] {
        assert_eq!(map[field], reading[field], "{field}");
    }
    let mut game = GameWeather::open(None).unwrap();
    let region = game.sample().unwrap();
    let report = game.local.definitions();
    let count = game
        .local
        .fire_rain_ready()
        .expect("cannot verify the projectile availability");
    assert!(count > 0);
    eprintln!("FIRE_RAIN_READY objects={}", count);
    eprintln!(
        "EFFECTS_ONLY {} {} {} {}",
        report.0, report.1, region.region, game.cell
    );
    let dims = game.map;
    let bad = Plan::Tornado {
        col: dims.w,
        row: 0,
        count: 1,
        seconds: 0,
    };
    assert!(bad.validate(dims).is_err());
    let people = map["dwarves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| json!({"col":x["col"],"row":x["row"]}))
        .collect::<Vec<_>>();
    map["dwarves"] = json!(people);
    let fields = map.as_object_mut().unwrap();
    fields.retain(|k, _| {
        matches!(
            k.as_str(),
            "ok" | "cells"
                | "width"
                | "height"
                | "front"
                | "w2"
                | "water"
                | "bg"
                | "explored"
                | "dwarves"
        )
    });
    eprintln!("WX_MAP_ONLY {map}");
    assert!(report.0 && report.1, "本局缺少龙卷风或火球定义");
}

#[test]
fn clear_start_and_restore_leave_natural_weather_alone() {
    let mut sky = fake();
    sky.reading.level = 2;
    sky.reading.kind = Kind::Rain;
    let t = job(Plan::Natural {});
    let mut r = Runner::new(&t, MAP, sky.reading.clone());
    let done = r.step(&mut sky, Duration::ZERO).unwrap().unwrap();
    r.finish(&mut sky, Ok(done)).unwrap();
    assert_eq!(sky.reading.kind, Kind::Rain);
    let t = job(Plan::Clear {});
    let mut r = Runner::new(&t, MAP, sky.reading.clone());
    let done = r.step(&mut sky, Duration::ZERO).unwrap().unwrap();
    r.finish(&mut sky, Ok(done)).unwrap();
    assert_eq!(sky.reading.kind, Kind::Clear);
    assert_eq!(sky.reading.forced, 0);
}

#[test]
fn left_edge_starts_moving_on_the_first_tick_and_no_stationary_routes() {
    let make = |end| Plan::Band {
        snow: true,
        level: 1,
        col: 0,
        width: 24,
        speed: 4.,
        end_col: Some(end),
        seconds: 60,
    };
    assert!(make(10).validate(MAP).is_err());
    let moving = make(50);
    moving.validate(MAP).unwrap();
    assert_eq!(moving.band(MAP, 1.), Some((4., 28.)));
    assert_eq!(moving.band(MAP, 50.), Some((38., 62.)));
}

#[test]
fn stop_during_an_opening_burst_prevents_later_events() {
    let mut sky = fake();
    let t = job(Plan::Lightning {
        count: 4,
        interval_ms: 1500,
        seconds: 1,
    });
    let mut r = Runner::new(&t, MAP, original());
    for s in [0, 2, 4, 6] {
        assert!(r.step(&mut sky, Duration::from_secs(s)).unwrap().is_none());
    }
    assert_eq!(sky.sent.len(), 4);
    assert!(r.step(&mut sky, Duration::from_secs(7)).unwrap().is_some());
    let t = job(Plan::Tornado {
        col: 10,
        row: 8,
        count: 3,
        seconds: 10,
    });
    let mut r = Runner::new(&t, MAP, original());
    r.step(&mut sky, Duration::ZERO).unwrap();
    t.stop();
    let end = r.step(&mut sky, Duration::from_secs(3)).unwrap().unwrap();
    assert!(r.finish(&mut sky, Ok(end)).unwrap().contains("已停止"));
    assert_eq!(sky.sent.len(), 5);
}

#[test]
fn climate_can_drive_a_visible_change_or_wait_for_nature() {
    for (climate, weather, kind) in [
        (0, Some(3), Kind::Snow),
        (1, Some(2), Kind::Rain),
        (2, Some(0), Kind::Clear),
        (0, None, Kind::Rain),
        (1, None, Kind::Rain),
        (2, None, Kind::Rain),
    ] {
        let t = job(Plan::Climate {
            climate,
            weather,
            seconds: 10,
        });
        t.plan.validate(MAP).unwrap();
        let mut sky = fake();
        sky.reading.kind = Kind::Rain;
        sky.reading.level = 1;
        sky.reading.climate = 1;
        let prior = sky.reading.clone();
        let mut r = Runner::new(&t, MAP, prior.clone());
        assert!(r.step(&mut sky, Duration::ZERO).unwrap().is_none());
        assert_eq!(sky.reading.kind, kind);
        assert_eq!(sky.reading.climate, climate);
        assert_eq!(sky.reading.forced, weather.unwrap_or_default());
        assert_eq!(sky.reading.level, weather.unwrap_or(1));
        assert_eq!(t.view()["starting"], false);
        assert!(r.step(&mut sky, Duration::from_secs(9)).unwrap().is_none());
        let ended = r.step(&mut sky, Duration::from_secs(10)).unwrap().unwrap();
        r.finish(&mut sky, Ok(ended)).unwrap();
        assert_eq!(sky.reading.climate, prior.climate);
        assert_eq!(sky.reading.forced, prior.forced);
        assert_eq!(sky.fades, u32::from(weather.is_some() && climate != 2));
        if weather.is_none() {
            assert_eq!(sky.reading.kind, prior.kind)
        }
    }
    for (climate, v) in [(0, 0), (1, -1), (1, 4), (2, 3), (3, 0)] {
        assert!(Plan::Climate {
            climate,
            weather: Some(v),
            seconds: 5
        }
        .validate(MAP)
        .is_err());
    }
}

#[test]
fn linked_climate_does_not_start_countdown_before_snow_and_stops_cleanly() {
    let t = job(Plan::Climate {
        climate: 0,
        weather: Some(2),
        seconds: 10,
    });
    let mut sky = fake();
    sky.emitter = false;
    let mut r = Runner::new(&t, MAP, original());
    assert!(r.step(&mut sky, Duration::ZERO).unwrap().is_none());
    assert_eq!(t.view()["starting"], true);
    assert_eq!(t.view()["remaining"], 10);
    t.stop();
    let s = r.step(&mut sky, Duration::from_secs(1)).unwrap().unwrap();
    r.finish(&mut sky, Ok(s)).unwrap();
    assert_eq!((sky.reading.climate, sky.reading.forced), (2, 0));
}

#[test]
fn one_lightning_receipt_alone_never_means_success() {
    let t = job(Plan::Lightning {
        count: 2,
        interval_ms: 500,
        seconds: 0,
    });
    let mut sky = fake();
    sky.suppress_flash = true;
    sky.reading.climate = 0;
    let mut r = Runner::new(&t, MAP, sky.reading.clone());
    let error = r.step(&mut sky, Duration::ZERO).unwrap_err();
    assert!(error.contains("没有读到新的天空闪光"));
    assert_eq!(sky.sent.len(), 1);
    assert_eq!(t.view()["emitted"], 0);
    assert!(r.finish(&mut sky, Err(error)).is_err());
    assert_eq!(sky.reading.climate, 0);
}

#[test]
fn earlier_lightning_is_not_counted_or_restarted() {
    let t = job(Plan::Lightning {
        count: 1,
        interval_ms: 500,
        seconds: 0,
    });
    let mut sky = fake();
    sky.flash = true;
    let mut r = Runner::new(&t, MAP, original());
    assert!(r.step(&mut sky, Duration::ZERO).unwrap().is_none());
    assert!(sky.sent.is_empty());
    assert_eq!(t.view()["emitted"], 0);
    assert!(r
        .step(&mut sky, Duration::from_millis(600))
        .unwrap()
        .is_some());
    assert_eq!(sky.sent.len(), 1);
    assert_eq!(t.view()["emitted"], 1);
}

#[test]
fn a_cancelled_countdown_never_opens_or_modifies_the_game() {
    let plan = Plan::Lightning {
        count: 1,
        interval_ms: 1500,
        seconds: 0,
    };
    let t = Task::new(2, World::new(123, "a".repeat(64)).unwrap(), plan, 5);
    assert!(t.view()["waiting"].as_u64().unwrap() > 0);
    t.stop();
    assert!(run::start(&t).unwrap().contains("已取消"));
    let bad = start_weather_control(1, "a".repeat(64), 0, plan, true, Some(9));
    assert_eq!(bad["ok"], false);
    assert!(bad["error"].as_str().unwrap().contains("准备时间"));
}

#[test]
fn a_fireball_that_did_not_move_is_not_counted_and_ends_the_batch() {
    let t = job(Plan::FireRain {
        col: 150,
        row: 26,
        width: 12,
        count: 3,
        interval_ms: 400,
    });
    let mut sky = fake();
    let mut r = Runner::new(&t, MAP, original());
    assert!(r.step(&mut sky, Duration::ZERO).unwrap().is_none());
    assert_eq!(t.view()["emitted"], 1);
    sky.fails = true;
    let e = r.step(&mut sky, Duration::from_millis(410)).unwrap_err();
    t.finish(r.finish(&mut sky, Err(e)));
    let end = t.view();
    assert_eq!(end["running"], false);
    assert_eq!(end["failed"], true);
    assert_eq!(end["emitted"], 1);
    assert!(end["message"].as_str().unwrap().contains("已核实 1 枚"));
}

#[test]
fn no_weather_action_is_authorised_by_an_old_flash_timeout() {
    let t = job(Plan::Lightning {
        seconds: 0,
        interval_ms: 300,
        count: 2,
    });
    let mut sky = fake();
    let mut r = Runner::new(&t, MAP, original());
    sky.flash = true;
    assert!(r.step(&mut sky, Duration::ZERO).unwrap().is_none());
    sky.flash = true;
    let msg = r.step(&mut sky, Duration::from_secs(5)).unwrap_err();
    assert!(msg.contains("仍未结束"));
    assert!(sky.sent.is_empty());
}
