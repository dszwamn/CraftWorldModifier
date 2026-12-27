"""Clock controls on the real frontend with isolated in-memory replies."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright

WORLD = "b" * 64
LABELS = dict(game_time="游戏时刻", game_speed="游戏速度", countdown="红门倒计时", pandora="潘多拉倒计时")


def exercise(browser, width, height, output):
    f = fixtures()
    f["connection_status"].update(build=27594712, read_only_build=27594712, writable=True)
    for key in ("read_basics", "read_time", "get_gold_economy_state", "get_xp_control_state",
                "get_timer_locks", "get_wave_countdown_state", "get_monster_portal_event_state"):
        f[key].update(pid=123, world_session=WORLD)
    f["read_basics"].update(ok=True, errors=[], timer_seconds=250.5)
    f["read_time"].update(speed=2, active_speed=2)
    f["get_timer_locks"].update(pandora_supported=True)
    f["get_monster_portal_event_state"]["detail"].update(build=27594712)
    page = browser.new_page(viewport=dict(width=width, height=height))
    page.set_default_timeout(5000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    # A periodic read can occur before Playwright dispatches the click. Change
    # the reported state only once the mocked command actually executes.
    init = INIT.replace("    if (name==='get_tech_node_detail'", """
    if (name==='set_timer_lock') {
        const r=__F.set_timer_lock;
        const lock={enabled:r.enabled,target:r.target,pending:!!r.pending,error:r.error};
        __F.get_timer_locks.locks[r.kind]=lock;
        if (r.kind==='countdown') __F.get_monster_portal_event_state.timer_lock=structuredClone(lock);
    }
    if (name==='get_tech_node_detail'""")
    page.add_init_script(init.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    evaluate = page.evaluate
    calls = lambda: evaluate("__callArgs.filter(c=>c.name==='set_timer_lock').map(c=>c.args)")
    refresh = lambda: evaluate("()=>CTWLive.refresh()")
    button = lambda key: page.locator(f'[aria-label="锁定{LABELS[key]}"]')
    note = page.locator("#timer-lock-note")

    def arrange(kind, enabled, target=None, pending=False, error=None, observed=False):
        state = dict(enabled=enabled, target=target, pending=pending, error=error)
        evaluate("""([k,v,observed])=>{
          if (observed) __F.get_timer_locks.locks[k]=v;
          __F.set_timer_lock={ok:true,kind:k,pid:123,world_session:'b'.repeat(64),...v};
        }""", [kind, state, observed])

    expected_calls = []

    def check_action(kind, enabled, target=None):
        expected_calls.append(dict(pid=123, world_session=WORLD, kind=kind, enabled=enabled, target=target))
        assert calls() == expected_calls, calls()

    def check_pending():
        pan = button("pandora")
        assert pan.is_enabled() and pan.get_attribute("aria-checked") == "false"
        label = pan.locator("..").locator("span")
        assert label.is_visible() and label.inner_text() == "核对中 · 取消"
        assert "点击取消" in pan.get_attribute("title")
        assert "取消" in note.inner_text() and "加载中" not in note.inner_text()

    def wait_ready(k):
        page.wait_for_function("""n=>!document.querySelector('[aria-label="锁定'+n+'"]').disabled""", arg=LABELS[k])

    try:
        page.goto((APP/"dist/index.html").as_uri() + "?page=basics")
        evaluate("()=>{navigate('basics','rules');return CTWLive.refresh()}")
        pan = button("pandora")
        assert pan.is_enabled() and not calls()
        arrange("pandora", False, pending=True)
        pan.click()
        wait_ready("pandora")
        check_action("pandora", True)
        check_pending()
        if output:
            page.screenshot(path=str(output/f"timer-{width}.png"))
        assert evaluate("""()=>[...document.querySelectorAll('.lock-strip>div,#timer-lock-note')].every(el=>el.scrollWidth<=el.clientWidth+1)""")
        arrange("pandora", False)
        pan.click()
        wait_ready("pandora")
        check_action("pandora", False)
        assert pan.get_attribute("aria-checked") == "false" and "取消" not in note.inner_text()
        assert pan.locator("..").locator("span").inner_text() == "潘多拉倒计时"
        assert "点击取消" not in pan.get_attribute("title")
        arrange("pandora", False, pending=True)
        pan.click()
        wait_ready("pandora")
        check_action("pandora", True)
        check_pending()
        arrange("pandora", True, 298.5, observed=True)
        refresh()
        assert pan.get_attribute("aria-checked") == "true" and "298.5" in pan.get_attribute("title")
        n = len(calls())
        arrange("pandora", False, error="已有潘多拉盒子，已停止", observed=True)
        refresh()
        assert pan.get_attribute("aria-checked") == "false" and "已有潘多拉盒子" in note.inner_text()
        assert len(calls()) == n
        arrange("pandora", False)
        for kind, target in [("game_time", 310), ("game_speed", 2), ("countdown", 250.5)]:
            for enabled in [True, False]:
                value = target if enabled else None
                arrange(kind, enabled, value)
                button(kind).click()
                wait_ready(kind)
                check_action(kind, enabled, value)
                assert button(kind).get_attribute("aria-checked") == str(enabled).lower()
                if enabled:
                    assert str(value) in button(kind).get_attribute("title")
                if kind in ("game_time", "game_speed"):
                    evaluate("()=>{navigate('basics');return CTWLive.refresh()}")
                    assert page.locator('[data-time="黄昏"]').is_disabled() == (kind=="game_time" and enabled)
                    assert page.locator('[data-speed]').first.is_disabled() == (kind=="game_speed" and enabled)
                    assert page.locator(".day-cycle").get_attribute("aria-disabled") == str(kind=="game_time" and enabled).lower()
                    evaluate("()=>{navigate('basics','rules');return CTWLive.refresh()}")
        evaluate("__defer.set_timer_lock=true")
        arrange("pandora", False, pending=True)
        pan.click()
        page.wait_for_function("()=>__pending.set_timer_lock?.length===1")
        pan.evaluate("b=>b.click()")
        assert pan.is_disabled()
        check_action("pandora", True)
        assert len(calls()) == n + 7
        evaluate("""()=>{__F.get_timer_locks.world_session='c'.repeat(64);
            __F.get_timer_locks.locks.pandora.pending=false; return CTWLive.refresh()}""")
        evaluate("""()=>{__defer.set_timer_lock=false;__pending.set_timer_lock.shift().resolve(
          {...__F.set_timer_lock,pending:true});}""")
        assert all(button(k).is_disabled() for k in LABELS)
        assert "取消" not in note.inner_text()
        evaluate("""()=>{__F.get_timer_locks.world_session='b'.repeat(64);
            __F.get_timer_locks.pandora_supported=false; return CTWLive.refresh()}""")
        assert pan.is_disabled() and button("countdown").is_enabled()
        evaluate("()=>{navigate('world','director');return CTWLive.refresh()}")
        wave = page.locator('[data-v2="wave-lock"]')
        for enabled in (True, False):
            value = 252.5 if enabled else None
            arrange("countdown", enabled, value)
            wave.click()
            page.locator(f'[data-v2="wave-lock"][aria-pressed="{str(enabled).lower()}"]:enabled').wait_for()
            check_action("countdown", enabled, value)
            assert wave.inner_text() == ("解除锁定" if enabled else "锁定倒计时")
            for key in ("wave-plus", "wave-time"):
                assert page.locator(f'[data-v2="{key}"]').is_disabled() == enabled
        evaluate("""()=>{__F.connection_status.writable=false;
            __F.get_timer_locks.pandora_supported=true;return CTWLive.refresh()}""")
        assert wave.is_hidden() and wave.is_disabled()
        evaluate("()=>{navigate('basics','rules');return CTWLive.refresh()}")
        assert all(button(k).is_disabled() for k in LABELS)
        for kind in LABELS:
            button(kind).evaluate("b=>b.click()")
        assert calls() == expected_calls and len(calls()) == n + 9
        assert not evaluate("__calls.some(k=>['write_time','write_speed','set_wave_countdown'].includes(k))")
        assert not errors, errors
        print(f"OK {width}x{height}: arm/cancel, chest stop, 3 clocks, stale reply, wave page, read-only")
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    folder = parser.parse_args().output
    if folder:
        folder.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as playwright:
        chrome = playwright.chromium.launch(executable_path=CHROME, headless=True)
        for size in [(1100, 680), (1280, 760), (1600, 1000)]:
            exercise(chrome, *size, folder)
        chrome.close()
