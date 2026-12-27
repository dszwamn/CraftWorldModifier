"""Mana controls against isolated command fixtures, with no process writes."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright

WORLD = "b" * 64
CURRENT, MAXIMUM, RESERVE = "mana_apply_operation", "mana_apply_max_operation", "set_mana_reserve_rule"
LOCK, CAP = "toggle_mana_lock", "set_mana_max_lock"
CONTEXT = dict(pid=123, world_session=WORLD)


def exercise(browser, width, height, output):
    f = fixtures()
    f["connection_status"].update(build=27594712, read_only_build=27594712, writable=True)
    for k in ["read_basics", "get_timer_locks", "get_gold_economy_state", "get_xp_control_state", "read_time"]:
        f[k].update(CONTEXT)
    page = browser.new_page(viewport=dict(width=width, height=height))
    page.set_default_timeout(5000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    init = INIT.replace("    if (name==='get_tech_node_detail'", """
    const r=__F[name], b=__F.read_basics, locks=__F.get_timer_locks;
    if (r?.ok && r.world_session===b.world_session) {
      if ((name==='mana_apply_operation' || name==='mana_apply_max_operation') && r.readback_ok===true) {
        b.mana_restore=args.operation==='restore'?null:{current:b.mana_current,maximum:b.mana_max};
        b.mana_current=r.current;b.mana_max=r.maximum;
      }
      if (['toggle_mana_lock','set_mana_max_lock'].includes(name))
        locks.locks[r.kind]={enabled:r.enabled,target:r.target};
    }
    if (name==='get_tech_node_detail'""")
    page.add_init_script(init.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    evaluate, loc = page.evaluate, page.locator
    calls = lambda command: evaluate("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)", command)
    writes = lambda: sum(len(calls(k)) for k in (CURRENT, MAXIMUM, RESERVE, LOCK, CAP))
    refresh = lambda: evaluate("()=>CTWLive.refresh()")
    mode, box, sync = loc("#mana-mode"), loc("#mana-max"), loc("#mana-sync")
    apply = loc('[data-action="apply-mana"]')
    restore = loc('[data-action="restore-mana"]')
    fill = loc('[data-action="fill-mana"]')
    retired = loc('[data-v2="apply-reserve"],[data-v2="stop-reserve"],'
                  '#v2-mana-low,#v2-mana-restore,[data-mana-percent]')
    pair = box.locator('xpath=ancestor::*[contains(@class,"resource-card")]').locator(".resource-number")
    lock = loc('[aria-label="锁定当前法力"]')
    cap = loc('[aria-label="锁定法力上限"]')

    def show(*args):
        evaluate("a=>{navigate(...a);return CTWLive.refresh()}", list(args))

    def reply(k, **fields):
        evaluate("([k,v])=>__F[k]=v", [k, {**CONTEXT, "ok": True, **fields}])

    def change(command, action, op, before, after, value=None, **extra):
        reply(command, before_current=before[0], before_max=before[1], current=after[0],
              maximum=after[1], readback_ok=True, changed=before != after)
        payload = dict(**CONTEXT, operation=op, expected_current=before[0], expected_max=before[1], **extra)
        if value is not None:
            payload["value"] = value
        n = len(calls(command))
        before_writes = writes()
        action.click()
        page.wait_for_function("()=>!document.querySelector('[data-action=apply-mana]').disabled")
        assert calls(command)[n:] == [payload] and writes() == before_writes+1, (op, payload, calls(command)[-1:])
        assert box.input_value() == str(after[1]) and mode.input_value() == "max-set"
        assert pair.inner_text().strip() == f"{after[0]:.1f} / {after[1]:.1f}"
        assert not loc("#shell-error").is_visible()

    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=basics")
        show("basics")
        assert box.input_value() == "41" and restore.is_hidden() and mode.is_visible()
        assert mode.locator("option").evaluate_all("opts=>opts.map(o=>o.value)") == [
            "max-set", "max-add", "max-multiply", "set", "add", "percent"]
        assert not retired.count()
        box.fill("10")
        refresh()
        assert box.input_value() == "10"
        change(MAXIMUM, apply, "set", (20, 41), (10, 10), 10, sync_current=False)
        assert "20.0 / 41.0" in restore.get_attribute("title")
        change(CURRENT, restore, "restore", (10, 10), (20, 41), 20, restore_max=41)
        assert restore.is_hidden()
        mode.select_option("max-multiply")
        sync.check()
        box.fill("2")
        change(MAXIMUM, apply, "multiply", (20, 41), (82, 82), 2, sync_current=True)
        mode.select_option("add")
        assert sync.is_hidden()
        box.fill("-82")
        change(CURRENT, apply, "add", (82, 82), (0, 82), -82)
        change(CURRENT, fill, "fill", (0, 82), (82, 82))
        assert "0.0 / 82.0" in restore.get_attribute("title")
        change(CURRENT, restore, "restore", (82, 82), (0, 82), 0, restore_max=82)
        mode.select_option("percent")
        box.fill("101")
        n = writes()
        apply.click()
        assert writes() == n
        box.fill("50")
        change(CURRENT, apply, "percent", (0, 82), (41, 82), 50)
        assert evaluate("""()=>[...document.querySelectorAll('.resource-card button,.resource-card select,.resource-card .input-line')].every(el=>!el.clientWidth || el.scrollWidth<=el.clientWidth+1)""")
        if output:
            page.screenshot(path=str(output / f"mana-{width}.png"))
        box.fill("120")
        sync.check()
        evaluate("""()=>{__F.read_basics.mana_max=84;__F.read_basics.mana_restore=null;return CTWLive.refresh()}""")
        assert box.input_value() == "84" and not sync.is_checked() and restore.is_hidden()
        show("basics", "rules")
        assert not retired.count() and lock.is_enabled() and cap.is_enabled()
        for k, control, kind, value in [(LOCK, lock, "mana", 41), (CAP, cap, "mana_max", 84)]:
            for on in (True, False):
                reply(k, kind=kind, enabled=on, target=value if on else None)
                count = writes()
                control.click()
                expected = dict(**CONTEXT, enabled=on)
                if k == CAP:
                    expected["target"] = value if on else None
                assert writes() == count+1 and calls(k)[-1] == expected
                assert control.get_attribute("aria-checked") == str(on).lower()
                if on:
                    assert str(value) in control.get_attribute("title")
                    show("basics")
                    assert sync.is_disabled() and not sync.is_checked()
                    assert box.is_disabled() == (k == CAP) and apply.is_disabled() == (k == CAP)
                    assert fill.is_disabled() == (k == LOCK)
                    mode.select_option("percent")
                    assert box.is_disabled() == (k == LOCK) and apply.is_disabled() == (k == LOCK)
                    if k == LOCK:
                        fill.evaluate("b=>b.click()")
                        apply.evaluate("b=>b.click()")
                    else:
                        mode.select_option("max-set")
                        apply.evaluate("b=>b.click()")
                    assert writes() == count+1
                    show("basics", "rules")
                    assert control.get_attribute("aria-checked") == "true"
        assert calls(RESERVE) == [] and not retired.count()
        show("basics")
        mode.select_option("percent")
        box.fill("25")
        change(CURRENT, apply, "percent", (41, 84), (21, 84), 25)
        mode.select_option("max-add")
        box.fill("16")
        change(MAXIMUM, apply, "add", (21, 84), (21, 100), 16, sync_current=False)
        mode.select_option("set")
        box.fill("101")
        change(CURRENT, apply, "set", (21, 100), (100, 100), 101)
        mode.select_option("max-add")
        box.fill("-16")
        change(MAXIMUM, apply, "add", (100, 100), (84, 84), -16, sync_current=False)
        reply(MAXIMUM, before_current=84, before_max=84, current=84, maximum=900,
              readback_ok=True, changed=True)
        box.fill("900")
        evaluate("__defer.mana_apply_max_operation=true")
        apply.click()
        n = writes()
        assert calls(MAXIMUM)[-1] == dict(**CONTEXT, operation="set", expected_current=84,
                                           expected_max=84, value=900, sync_current=False)
        assert apply.is_disabled() and fill.is_disabled() and box.is_disabled()
        evaluate("""()=>{document.querySelector('[data-action="apply-mana"]').click();
            for(const k of ['read_basics','get_timer_locks','read_time','get_xp_control_state','get_gold_economy_state'])
              __F[k].world_session='c'.repeat(64);
            __F.read_basics.mana_current=35;__F.read_basics.mana_restore=null;return CTWLive.refresh()}""")
        evaluate("""()=>{__defer.mana_apply_max_operation=false;
            __pending.mana_apply_max_operation.shift().resolve(__F.mana_apply_max_operation)}""")
        page.wait_for_function("()=>!document.getElementById('mana-max').disabled")
        assert writes() == n and box.input_value() == "84" and restore.is_hidden()
        assert pair.inner_text().strip() == "35.0 / 84.0" and not loc("#shell-error").is_visible()
        # 返回值正确也必须有读回确认。
        reply(CURRENT, world_session="c"*64, before_current=35, before_max=84,
              current=84, maximum=84, readback_ok=False, changed=True)
        fill.click()
        assert calls(CURRENT)[-1] == dict(pid=123, world_session="c"*64, operation="fill",
                                          expected_current=35, expected_max=84)
        assert "法力或上限未确认" in loc("#shell-error").inner_text()
        assert writes() == n+1 and pair.inner_text().strip() == "35.0 / 84.0"
        n = writes()
        evaluate("__F.connection_status.writable=false")
        refresh()
        assert mode.is_hidden() and box.is_disabled() and apply.is_disabled() and fill.is_disabled()
        assert restore.is_hidden() and sync.is_disabled()
        fill.evaluate("b=>b.click()")
        apply.evaluate("b=>b.click()")
        show("basics", "rules")
        assert not retired.count() and lock.is_disabled() and cap.is_disabled()
        lock.evaluate("b=>b.click()")
        cap.evaluate("b=>b.click()")
        assert calls(RESERVE) == []
        assert writes() == n and not errors, errors
        print(f"OK {width}x{height}: six modes, zero, restore, independent locks, retired rules, late reply and read-only")
    except Exception:
        print(errors, evaluate("__callArgs.filter(c=>/mana/.test(c.name)).slice(-3)"))
        raise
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
