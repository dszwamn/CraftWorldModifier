"""常驻效果的法术限制。只使用构建后的页面和离线 IPC 替身。"""
from test_effects_ui import BUILD, PID, REFRESH, TOGGLE, WORLD, calls, world_page
from test_rate_controls import READ, SET, rate_data, receipt, resolve_set, show_rates

PYRAMID = "pyramid_spell_limit"
MARKER = "spawn_marker_spell_limit"
LIMITS = ".live-world [data-limit-key] .switch"
ITEM = '.live-world [aria-label="无限物品"]'


def switch(page, key):
    return page.locator(f'.live-world [data-limit-key="{key}"] .switch')


def test_world_switches_and_readback():
    with world_page(rate_data()) as page:
        run, loc = page.evaluate, page.locator
        show_rates(page)
        assert loc("[data-rate-value]:enabled").count() == 11
        assert not loc("[data-limit-key], .spell-limits, [data-limit-summary]").count()
        loc('[data-rate-value="挖掘时间"]').fill("0.35")
        run("navigate('features')")
        loc('[data-feature-id="F048"]').click()
        page.wait_for_selector(LIMITS + ":enabled")
        assert not loc("[data-view-limits], .rates-grid").count()
        assert loc(".live-world .switch:enabled").count() == 11
        assert loc(".live-world [data-patch-key]").count() == 9
        assert "11 / 11" in loc("#world-read-status").inner_text()
        for width, height in [(1100, 680), (1280, 760), (1600, 1000)]:
            page.set_viewport_size(dict(width=width, height=height))
            assert loc(LIMITS).evaluate_all("""buttons => buttons.every(b => {
                const r = b.getBoundingClientRect();
                return document.elementFromPoint(r.x + r.width/2, r.y + r.height/2) === b;
            })""")
        run("""() => {
          __defer.set_ctw_enhancement = __defer.get_ctw_enhancement_state = true;
          __callArgs.length = 0;
        }""")
        for i, (key, label, enabled) in enumerate([
            (PYRAMID, "忽略金字塔法术限制", True), (MARKER, "忽略召唤标记法术限制", False)
        ]):
            button = switch(page, key)
            assert button.get_attribute("aria-label") == label
            assert button.get_attribute("aria-checked") == str(not enabled).lower()
            button.evaluate("b => {b.click(); b.click()}")
            assert button.is_disabled() and button.get_attribute("aria-busy") == "true"
            assert button.get_attribute("aria-checked") == str(enabled).lower()
            assert loc(LIMITS + ":enabled").count() == 1 and loc(ITEM).is_enabled()
            resolve_set(page, i, dict(receipt(key, 1, enabled), pid=PID, build=BUILD, world_session=WORLD))
            page.wait_for_function("n => __pending.get_ctw_enhancement_state?.length === n", arg=i+1)
            assert button.is_disabled()
            run("""([i,key,enabled]) => {
              const data = __F.get_ctw_enhancement_state;
              data.features.find(r => r.key === key).enabled = enabled;
              __pending.get_ctw_enhancement_state[i].resolve(structuredClone(data));
            }""", [i, key, enabled])
            assert button.is_enabled() and button.get_attribute("aria-busy") == "false"
            assert button.get_attribute("aria-checked") == str(enabled).lower()
            assert calls(page, SET)[i] == dict(key=key, value=1, enabled=enabled,
                                                expected_pid=PID, expected_world_session=WORLD)
        assert len(calls(page, SET)) == 2 and not calls(page, TOGGLE)
        assert calls(page, READ) == [dict(refresh=False)] * 2
        assert not loc("#shell-error").count()
        run("__defer.get_ctw_enhancement_state = false")
        show_rates(page)
        assert loc('[data-rate-value="挖掘时间"]').input_value() == "0.35"


def test_background_read_retry_and_availability():
    data = rate_data()
    for row in data[READ]["features"]:
        if row["key"] in (PYRAMID, "dig_time_multiplier"):
            row.update(state="available", saved_enabled=True)
    with world_page(data) as page:
        run, loc = page.evaluate, page.locator
        run("""() => {
          __callArgs.length = 0;
          __defer.get_ctw_enhancement_state = true;
          window.refreshed = false;
          CTWLive.refresh().then(() => { window.refreshed = true });
        }""")
        page.wait_for_function("window.refreshed && __pending.get_ctw_enhancement_state?.length === 1")
        assert loc(LIMITS + '[aria-busy="true"]:disabled').count() == 2
        assert loc(".live-world [data-patch-key]:enabled").count() == 9
        assert loc(REFRESH).is_enabled() and loc("#director-countdown").inner_text() != "—"
        run("() => CTWLive.refresh()")
        assert calls(page, READ) == [dict(refresh=False)]
        run("""() => {
          __defer.get_ctw_enhancement_state = false;
          __pending.get_ctw_enhancement_state[0].reject(Error('模拟读取失败'));
        }""")
        assert "模拟读取失败" in loc("#world-read-status").inner_text()
        assert not loc(".live-world .ctw-loading-text").count()
        assert loc(LIMITS + ":disabled").count() == 2 and loc(ITEM).is_enabled()
        loc(REFRESH).click()
        page.wait_for_selector(LIMITS + ":enabled")
        assert loc(LIMITS + ":enabled").count() == 2
        run("""async () => {
          const rows = __F.get_ctw_enhancement_state.features;
          Object.assign(rows.find(r => r.key === 'pyramid_spell_limit'), {state:'degraded', error:'本项未定位'});
          await CTWLive.refresh();
        }""")
        assert switch(page, PYRAMID).is_disabled() and switch(page, MARKER).is_enabled()
        assert "本项未定位" in switch(page, PYRAMID).get_attribute("title")
        run("""async () => {
          const rows = __F.get_ctw_enhancement_state.features;
          rows.push(null, {...rows.find(r => r.key === 'spawn_marker_spell_limit')});
          await CTWLive.refresh();
        }""")
        assert loc(LIMITS + ":disabled").count() == 2 and loc(ITEM).is_enabled()
        assert not calls(page, SET) and not calls(page, TOGGLE)


def test_failed_write_and_inconsistent_readback():
    with world_page(rate_data()) as page:
        run, loc = page.evaluate, page.locator
        button = switch(page, PYRAMID)
        run("__callArgs.length = 0")
        success = receipt(PYRAMID, 1)
        for bad in [dict(ok=False, error="写入被拒绝"), dict(success, verified=False),
                    dict(success, key=MARKER), dict(success, world_session="b"*64), dict(success, value=2)]:
            run("r => {__F.set_ctw_enhancement = r}", bad)
            button.click()
            assert button.get_attribute("aria-checked") == "false" and button.is_enabled()
            assert loc("#shell-error").count() and not calls(page, READ)
        run("r => {__F.set_ctw_enhancement = r}", success)
        button.click()
        assert "读回不一致" in loc("#shell-error").inner_text()
        assert button.get_attribute("aria-checked") == "false" and button.is_enabled()
        run("__F.get_ctw_enhancement_state.world_session = 'b'.repeat(64)")
        button.click()
        assert loc(LIMITS + ":disabled").count() == 2 and loc(ITEM).is_enabled()
        assert "会话未确认" in loc("#world-read-status").inner_text()
        assert not loc(LIMITS + ".on").count()


def test_session_guards_and_late_replies():
    data = rate_data()
    with world_page(data) as page:
        run, loc = page.evaluate, page.locator
        for extra in [dict(pid=PID+1), dict(build=27501645), dict(writable=False),
                      dict(read_only=True), dict(world_session="b"*64), dict(features=None)]:
            run("""async ([data, extra]) => {
              __F.get_ctw_enhancement_state = {...data, ...extra};
              await CTWLive.refresh();
            }""", [data[READ], extra])
            assert loc(LIMITS + ":disabled").count() == 2 and loc(ITEM).is_enabled()
        run("""async data => {
          __F.get_ctw_enhancement_state = data;
          __defer.set_ctw_enhancement = true;
          await CTWLive.refresh();
        }""", data[READ])
        button = switch(page, PYRAMID)
        button.click()
        page.wait_for_function("__pending.set_ctw_enhancement?.length === 1")
        run("""async () => {
          __F.get_other_features.world_session = __F.get_ctw_enhancement_state.world_session = 'b'.repeat(64);
          await CTWLive.refresh();
        }""")
        resolve_set(page, 0, receipt(PYRAMID, 1))
        assert button.is_enabled() and button.get_attribute("aria-checked") == "false"
        assert not loc("#shell-error").count()
        run("""async () => {
          __callArgs.length = 0;
          __F.connection_status.writable = false;
          await CTWLive.refresh();
        }""")
        assert loc(".live-world .switch:disabled").count() == 11
        assert not calls(page, READ) and not calls(page, SET)


if __name__ == "__main__":
    test_world_switches_and_readback()
    test_background_read_retry_and_availability()
    test_failed_write_and_inconsistent_readback()
    test_session_guards_and_late_replies()
    print("World spell limits passed")
