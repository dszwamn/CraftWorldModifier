"""Routed world page with real rendering, queued actions and simulated Tauri replies."""
from test_effects_ui import BUILD, PID, WORLD, calls, world_data, world_page

READ = "get_ctw_enhancement_state"
SET = "set_ctw_enhancement"
STATUS = "[data-live-enhancement-status]"
SCAN = '[data-v2="scan-rates"]'
BUILD_TIME = "build_time_multiplier"
CRAFT = "craft_speed_multiplier"
DIG = "dig_time_multiplier"
LOW = 0.009999999776482582  # the game's 0.01f32 as serialized in JSON


def rate_data(build=BUILD):
    data = world_data(build)
    rows = data[READ]["features"]
    for key, value in [(DIG, LOW), ("carry_capacity_multiplier", 2), ("run_speed_multiplier", 2),
                       ("climb_speed_multiplier", 2), ("hunger_rate_multiplier", 1),
                       ("worker_spawn_multiplier", 1), ("damage_multiplier", 2),
                       ("explosion_radius_multiplier", 2), ("item_skill_gain_multiplier", 2)]:
        rows.append(dict(key=key, available=True, enabled=False, value=value, state="available"))
    assert len(rows) == 14
    return data


def receipt(key, value, enabled=True):
    return dict(ok=True, verified=True, enabled=enabled, key=key, value=value)


def resolve_set(page, index, reply):
    page.wait_for_function("n => __pending.set_ctw_enhancement?.length === n", arg=index + 1)
    page.evaluate("([i, reply]) => __pending.set_ctw_enhancement[i].resolve(reply)", [index, reply])


def show_rates(page):
    page.evaluate("""async () => {
        navigate('world','rates');
        await CTWLive.refresh();
    }""")


def test_rate_controls():
    with world_page(rate_data()) as page:
        run, loc = page.evaluate, page.locator
        run("""() => {
          __callArgs.length = 0;  // Count only reads from the rates page.
          __defer.get_ctw_enhancement_state = true;
          __defer.set_ctw_enhancement = true;
          navigate('world','rates');
        }""")
        page.wait_for_function("__pending.get_ctw_enhancement_state?.length === 1")
        assert not loc("[data-rate-value]:enabled").count()
        run("""() => {
          navigate('world');
          navigate('world','rates');
          __defer.get_ctw_enhancement_state = false;
          __pending.get_ctw_enhancement_state[0].resolve(structuredClone(__F.get_ctw_enhancement_state));
        }""")
        build = loc('[data-rate-value="建造时间"]')
        dig = loc('[data-rate-value="挖掘时间"]')
        craft = loc('[data-rate-value="制作速度"]')
        switch = loc('[aria-label="启用制作速度倍率"]')
        refresh = loc(SCAN)
        page.wait_for_selector('[data-rate-value="挖掘时间"]:enabled')
        assert dig.input_value() == "0.01"
        assert loc("[data-rate-value]:enabled").count() == 11
        assert "11 / 11" in loc(STATUS).inner_text()
        assert not calls(page, SET)
        dig.fill("0.35")
        build.fill("0.25")
        loc('[data-rate-apply="建造时间"]').click()
        assert build.is_disabled() and refresh.is_disabled()
        assert craft.is_enabled() and dig.input_value() == "0.35"
        switch.click()
        assert switch.is_disabled() and dig.is_enabled()
        assert switch.get_attribute("aria-checked") == "true"
        # Both rows show progress immediately. The shared bridge dispatches one at a time.
        assert len(calls(page, SET)) == 1
        resolve_set(page, 0, receipt(BUILD_TIME, 0.25))
        page.wait_for_function("__pending.set_ctw_enhancement.length === 2")
        assert build.is_enabled() and switch.is_disabled() and refresh.is_disabled()
        resolve_set(page, 1, receipt(CRAFT, 10))
        page.wait_for_selector(SCAN + ":enabled")
        assert switch.get_attribute("aria-checked") == "true"
        assert build.input_value() == "0.25" and dig.input_value() == "0.35"
        switch.click()
        assert switch.get_attribute("aria-checked") == "false"
        resolve_set(page, 2, dict(ok=False, error="模拟失败"))
        page.wait_for_selector(SCAN + ":enabled")
        assert "模拟失败" in loc("#shell-error").inner_text()
        assert switch.get_attribute("aria-checked") == "true"
        assert calls(page, READ) == [{"refresh": False}]
        assert calls(page, SET)[-1] == dict(key=CRAFT, value=10, enabled=False, expected_pid=PID,
                                            expected_world_session=WORLD)
        refresh.click()
        page.wait_for_selector(SCAN + ":enabled")
        assert calls(page, READ) == [{"refresh": False}, {"refresh": True}]
        assert build.input_value() == "0.5"
        switch.click()
        # Awaiting CTWLive.refresh() before resolving the queued write would deadlock this fixture.
        run("""() => {
          __F.connection_status.pid++;
          __F.get_ctw_enhancement_state.pid++;
          __F.get_ctw_enhancement_state.world_session = 'b'.repeat(64);
          window.nextSession = CTWLive.refresh();
        }""")
        resolve_set(page, 3, receipt(CRAFT, 10))
        run("() => window.nextSession")
        page.wait_for_selector('[data-rate-value="制作速度"]:enabled')
        assert switch.get_attribute("aria-checked") == "false"
        assert not loc("#shell-error").count()
        assert len(calls(page, SET)) == 4


def test_rate_session_and_capability():
    data = rate_data(27501645)
    data["connection_status"].update(writable=False)
    with world_page(data) as page:
        run, loc = page.evaluate, page.locator
        show_rates(page)
        assert not calls(page, READ) and not calls(page, SET)
        assert loc("[data-rate-value]:disabled").count() == 11
        assert loc("[data-file-rate]").count() == 10 and "未验证" in loc(STATUS).inner_text()
        run("""async () => {
            __F.connection_status.writable = true;
            await CTWLive.refresh();
        }""")
        assert loc("[data-rate-value]:enabled").count() == 11
        dig = loc('[data-rate-value="挖掘时间"]')
        dig.fill("0.35")
        run("() => CTWLive.refresh()")
        assert dig.input_value() == "0.35"
        run("""async () => {
            __F.get_ctw_enhancement_state.world_session = 'b'.repeat(64);
            await CTWLive.refresh();
        }""")
        assert dig.input_value() == "0.01"
        run("__F.set_ctw_enhancement = {ok:true, verified:true, enabled:true, key:'dig_time_multiplier', value:0.01}")
        loc('[data-rate-apply="挖掘时间"]').click()
        assert calls(page, SET)[-1] == dict(key=DIG, value=0.01, enabled=True, expected_pid=PID,
                                            expected_world_session="b" * 64)
        for extra in (dict(pid=None), dict(pid=PID + 1), dict(build=BUILD), dict(world_session=None),
                      dict(world_session="A" * 64), dict(writable=False), dict(read_only=True)):
            run("""async ([snapshot, extra]) => {
              __F.get_ctw_enhancement_state = {...snapshot, ...extra};
              __F.get_ctw_enhancement_state.features.find(r=>r.key==='dig_time_multiplier').saved_enabled=true;
              await CTWLive.refresh();
            }""", [data[READ], extra])
            assert loc("[data-rate-value]:disabled").count() == 11
            assert not loc(".rate-row .switch.on, [data-rate-apply]:enabled").count()
            assert not loc(STATUS + ".ctw-loading-text").count()
            assert loc(SCAN).is_enabled() and len(calls(page, SET)) == 1
        run("""async () => {
            __F.connection_status.writable = false;
            __F.get_ctw_enhancement_state.read_only = false;
            __callArgs.length = 0;
            await CTWLive.refresh();
        }""")
        assert loc("[data-file-rate]").count() == 10
        assert not calls(page, READ) and not calls(page, SET)
        assert loc(SCAN).is_hidden() and not loc("[data-rate-value]:enabled").count()


def test_rate_restore_and_bad_rows():
    data = rate_data()
    rows = data[READ]["features"]
    by_key = {row["key"]: row for row in rows}
    by_key[DIG]["saved_enabled"] = True
    by_key["climb_speed_multiplier"].update(state="unsupported", saved_enabled=True, error="本项未定位")
    by_key["run_speed_multiplier"].update(state="degraded", saved_enabled=True)
    by_key["worker_spawn_multiplier"].update(state="unknown", saved_enabled=True)
    by_key["damage_multiplier"].update(value=1001, saved_enabled=True)
    rows.extend([None, dict(by_key["hunger_rate_multiplier"], saved_enabled=True),
                 dict(by_key[DIG], key="resource_floor"), dict(by_key[DIG], key="unknown_key")])
    data[SET] = receipt(DIG, LOW, enabled=False)  # plausible key and value but contradictory state
    with world_page(data) as page:
        run, loc = page.evaluate, page.locator
        show_rates(page)
        assert "恢复失败" in loc(STATUS).inner_text()
        assert calls(page, SET) == [dict(key=DIG, enabled=True, value=LOW, expected_pid=PID,
                                         expected_world_session=WORLD)]
        assert loc("[data-rate-value]:enabled").count() == 6
        for label in ("攀爬速度", "移动速度", "矮人生成速度", "伤害", "饥饿速度"):
            assert loc(f'[data-rate-value="{label}"]').is_disabled()
        assert "本项未定位" in loc('.rate-row:has([data-rate-value="攀爬速度"])').get_attribute("title")
        switch = loc('[aria-label="启用挖掘时间倍率"]')
        assert switch.is_enabled() and switch.get_attribute("aria-checked") == "false"
        run("() => CTWLive.refresh()")
        assert len(calls(page, SET)) == 1
        for value in ("0", "0.0099", "1000.1", ""):
            loc('[data-rate-value="挖掘时间"]').fill(value)
            switch.click()
            assert len(calls(page, SET)) == 1
        loc('[data-rate-value="挖掘时间"]').fill("0.01")
        run("__F.set_ctw_enhancement.enabled = true")
        switch.click()
        assert switch.get_attribute("aria-checked") == "true" and "恢复失败" not in loc(STATUS).inner_text()
        assert len(calls(page, SET)) == 2


def test_rate_retry_and_leave():
    data = rate_data()
    data[READ]["features"][-1]["saved_enabled"] = True
    with world_page(data) as page:
        run, loc = page.evaluate, page.locator
        run("""() => {
            __defer.get_ctw_enhancement_state = true;
            navigate('world','rates');
        }""")
        page.wait_for_function("__pending.get_ctw_enhancement_state?.length === 1")
        run("""async () => {
            navigate('world');
            __defer.get_ctw_enhancement_state = false;
            __pending.get_ctw_enhancement_state[0].resolve(structuredClone(__F.get_ctw_enhancement_state));
            await CTWLive.refresh();
        }""")
        assert not calls(page, SET)
        run("""() => {
            __defer.get_ctw_enhancement_state = true;
            navigate('world','rates');
        }""")
        page.wait_for_function("__pending.get_ctw_enhancement_state.length === 2")
        run("""() => {
            __defer.get_ctw_enhancement_state = false;
            __pending.get_ctw_enhancement_state[1].reject(new Error('模拟倍率读取失败'));
        }""")
        page.wait_for_selector(SCAN + ":enabled")
        assert "模拟倍率读取失败" in loc(STATUS).inner_text()
        assert not loc(STATUS + "[aria-busy=true]").count()
        run("""() => {
            __F.set_ctw_enhancement = {ok:true,verified:true,enabled:true,key:'item_skill_gain_multiplier',value:2};
        }""")
        loc(SCAN).click()
        page.wait_for_selector(SCAN + ":enabled")
        assert calls(page, READ)[-1] == {"refresh": True}
        assert len(calls(page, SET)) == 1
        assert loc('[aria-label="启用物品技能经验倍率"]').get_attribute("aria-checked") == "true"


def test_linked_world_hints():
    data = rate_data()
    for row in data["get_other_features"]["features"]:
        if row["key"] == "fast_climb":
            row["status"] = "on"
    for row in data[READ]["features"]:
        if row["key"] == "hunger_rate_multiplier":
            row.update(enabled=True, state="installed")
    with world_page(data) as page:
        loc, run = page.locator, page.evaluate
        show_rates(page)
        climb = loc('.rate-row:has([data-rate-value="攀爬速度"]) p.help')
        assert "快速攀爬已开启" in climb.inner_text()
        assert not loc(".spell-limits, [data-limit-key], [data-limit-summary]").count()
        assert "法术限制" not in loc(".rates-bottom").inner_text()
        run("async () => {navigate('world'); await CTWLive.refresh()}")
        hunger = loc('.toggle-row:has([aria-label="不会饥饿"]) small')
        assert "饥饿速度倍率已开启" in hunger.inner_text()
        run("""async () => {
            __F.get_other_features.world_session = 'b'.repeat(64);
            await CTWLive.refresh();
        }""")
        assert "倍率已开启" not in hunger.inner_text()
        show_rates(page)
        assert "快速攀爬已开启" not in climb.inner_text()
        assert not calls(page, SET) and not calls(page, "toggle_other_feature")


def test_queued_rate_session():
    with world_page(rate_data()) as page:
        run = page.evaluate
        show_rates(page)
        run("""() => {
            __defer.connection_status = true;
            window.reconnect = CTWLive.refresh();
        }""")
        page.wait_for_function("__pending.connection_status?.length > 0")
        run("""() => {
            __defer.connection_status = false;
            __defer.set_ctw_enhancement = true;
            document.querySelector('[aria-label="启用制作速度倍率"]').click();
            document.querySelector('[aria-label="启用挖掘时间倍率"]').click();
            __F.connection_status.pid++;
            __F.get_ctw_enhancement_state.pid++;
            __F.get_ctw_enhancement_state.world_session = 'b'.repeat(64);
            __pending.connection_status[0].resolve(structuredClone(__F.connection_status));
        }""")
        page.wait_for_function("""() => __pending.set_ctw_enhancement?.length > 0 ||
            document.querySelectorAll('[data-rate-value]:enabled').length === 11""")
        run("""async () => {
            __defer.set_ctw_enhancement = false;
            __pending.set_ctw_enhancement?.[0].reject(new Error('旧会话'));
            await window.reconnect;
        }""")
        assert not page.locator('#shell-error,.rate-row[aria-busy=true]').count()
        assert page.locator('[data-rate-value]:enabled').count() == 11
        assert not any(c["key"] == DIG for c in calls(page, SET))


if __name__ == "__main__":
    test_rate_controls()
    test_rate_session_and_capability()
    test_rate_restore_and_bad_rows()
    test_rate_retry_and_leave()
    test_linked_world_hints()
    test_queued_rate_session()
    print("Rate controls passed")
