"""Exercise F007 and the XP lock in a local page with isolated IPC replies."""
import argparse
import json
import os
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright

CTX = dict(pid=123, world_session="b" * 64)
APPLY, LOCK = "xp_apply_progress", "toggle_xp_lock"
TABLE = [0, 100, 200, 400, 800, 1400, 2100, 3200]
# The Rust promotion test can pass its exact serialized receipts to this browser check.
RUST_RECEIPTS = {r['requested_xp']:r for r in json.loads(os.getenv('CTW_XP_RECEIPTS','[]'))}


def frame(xp):
    level = sum(v <= xp for v in TABLE)
    return dict(xp=xp, level=level, level_start_xp=TABLE[level-1], next_xp=TABLE[level])


def exercise(browser, width, height, output):
    f = fixtures()
    f["connection_status"].update(build=27594712,read_only_build=27594712,writable=True)
    for k in ["get_timer_locks", "get_gold_economy_state", "get_xp_control_state", "read_time"]:
        f[k].update(CTX)
    f["read_basics"].update(level=2, xp=150, level_start_xp=100, xp_next=200)
    f["get_xp_control_state"].update(max_level=len(TABLE)-1, thresholds=TABLE)
    page = browser.new_page(viewport=dict(width=width, height=height))
    page.set_default_timeout(5000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    init = INIT.replace("    if (name==='get_tech_node_detail'", """
    const r=__F[name], b=__F.read_basics, x=__F.get_xp_control_state;
    if (r?.ok && r.world_session===b.world_session) {
      if(name==='xp_apply_progress' && !window.__skipChange) {
        const {xp,level,level_start_xp,next_xp}=r.after;
        Object.assign(x,r.after,{remaining:next_xp-xp,progress_percent:100*(xp-level_start_xp)/(next_xp-level_start_xp)});
        Object.assign(b,{xp,level,level_start_xp,xp_next:next_xp});
      }
      if (name==='toggle_xp_lock')
        __F.get_timer_locks.locks.xp={enabled:r.enabled,target:r.target};
    }
    if (name==='get_tech_node_detail'""")
    page.add_init_script(init.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    evaluate, loc = page.evaluate, page.locator
    calls = lambda command: evaluate("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)", command)
    refresh = lambda: evaluate("()=>CTWLive.refresh()")
    btn = lambda k: loc(f'[data-v2="{k}"]')
    field = loc("#v2-level-target")
    progress = loc("#v2-xp-progress")
    lock = loc('[aria-label="锁定经验数值"]')
    level = loc("#level-target")
    direct = loc('[data-action="apply-level"]')
    status = loc("#live-xp-status")
    next_level, apply = btn("next-level"), btn("apply-v2-level")

    def show(*args):
        evaluate("a=>{navigate(...a);return CTWLive.refresh()}", list(args))

    def reply(k, **fields):
        evaluate("([k,v])=>__F[k]=v", [k, {**CTX, "ok": True, **fields}])

    def change(button, action, before, after, value=None):
        if action in ("next", "level") and RUST_RECEIPTS:
            receipt = RUST_RECEIPTS[after]
            assert receipt["native"] is False and receipt["before"] == frame(before)
            assert receipt["after"] == frame(after)
            evaluate("v=>__F.xp_apply_progress=v",receipt)
        else:
            reply(APPLY, before=frame(before), after=frame(after), changed=before != after,
                  native=False, requested_xp=after, readback_ok=True)
        n = len(calls(APPLY))
        button.click()
        assert calls(APPLY)[n:] == [dict(**CTX, action=action, value=value, expected=frame(before))]
        if status.count():
            assert "未确认" not in status.inner_text() and f"Lv.{frame(after)['level']}" in loc("#live-xp-balance").inner_text()

    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=basics")
        show("basics", "rules")
        progress.fill("12.5")
        change(btn("apply-progress"), "progress", 150, 112, 12.5)
        change(btn("next-xp"), "next_minus_one", 112, 199)
        assert "199 / 200" in loc("#live-xp-balance").inner_text()
        n = len(calls(APPLY))
        for amount, target in [(1, 3), (5, 7)]:
            loc(f'[data-level-add="{amount}"]').click()
            assert field.input_value() == str(target)
        for invalid in ("2", "8", "2.5", ""):
            field.fill(invalid)
            apply.click()
        progress.fill("100")
        btn("apply-progress").click()
        assert len(calls(APPLY)) == n
        for enabled in (True, False):
            reply(LOCK, kind="xp", enabled=enabled, target=199 if enabled else None)
            lock.click()
            assert calls(LOCK)[-1] == dict(**CTX, enabled=enabled, expected=frame(199) if enabled else None)
            assert lock.get_attribute("aria-checked") == str(enabled).lower()
            assert next_level.is_disabled() == apply.is_disabled() == progress.is_disabled() == enabled
        change(next_level, "next", 199, 200)
        assert field.input_value() == progress.input_value() == ""
        evaluate("window.__skipChange=true")
        field.fill("5")
        reply(APPLY, before=frame(200), after=frame(201), native=True, requested_xp=800, readback_ok=True)
        apply.click()
        assert "未确认" in status.inner_text() and next_level.is_disabled() and lock.is_disabled()
        assert loc('#shell-error[data-command="xp_apply_progress"]').is_visible()
        evaluate("__F.get_xp_control_state.native_pending=true")
        btn("refresh-xp").click()
        assert apply.is_disabled()
        evaluate("__F.get_xp_control_state.native_pending=false;window.__skipChange=false")
        refresh()
        assert apply.is_disabled()
        btn("refresh-xp").click()
        assert apply.is_enabled() and not loc("#shell-error").count()
        field.fill("5")
        change(apply, "level", 200, 800, 5)
        assert "最高 7 级" in status.inner_text()
        if output:
            page.screenshot(path=str(output / f"xp-{width}.png"))
        show("basics")
        assert level.input_value() == "6" and not direct.is_disabled()
        evaluate("__F.get_xp_control_state.xp=801")
        refresh()
        assert direct.is_disabled()
        evaluate("__F.get_xp_control_state.xp=800")
        refresh()
        change(direct, "level", 800, 1400, 6)
        assert level.input_value() == "7"
        assert not loc('#shell-error[data-command="xp_apply_progress"]').count()
        # A wrong or missing planned threshold must remain a rejection on both pages.
        evaluate("window.__skipChange=true")
        reply(APPLY,before=frame(1400),after=frame(2100),native=False,readback_ok=True,changed=True)
        direct.click()
        assert direct.is_disabled() and loc('#shell-error[data-command="xp_apply_progress"]').is_visible()
        evaluate("__F.get_xp_control_state.native_pending=true")
        loc('[data-action="refresh"]').first.click()
        assert direct.is_disabled()
        evaluate("window.__skipChange=false;__F.get_xp_control_state.native_pending=false")
        loc('[data-action="refresh"]').first.click()
        page.wait_for_function("()=>!document.querySelector('[data-action=apply-level]').disabled")
        assert not loc('#shell-error[data-command="xp_apply_progress"]').count()
        show("basics", "rules")
        field.fill("7")
        evaluate("__defer.xp_apply_progress=true")
        n = len(calls(APPLY))
        apply.click()
        assert apply.is_disabled() and next_level.is_disabled() and lock.is_disabled()
        evaluate("""()=>{document.querySelector('[data-v2="next-level"]').click();
          for (const k of ['get_xp_control_state','read_basics','get_timer_locks'])
              __F[k].world_session='c'.repeat(64);return CTWLive.refresh()}""")
        evaluate("""()=>{__defer.xp_apply_progress=false;__pending.xp_apply_progress.shift().resolve({
          ok:false,retry_safe:false,submitted:true,error:'上一世界'})}""")
        page.wait_for_function("()=>!document.getElementById('v2-level-target').disabled")
        assert len(calls(APPLY)) == n+1 and not field.input_value() and "未确认" not in status.inner_text()
        evaluate("__F.get_xp_control_state.max_level=6")
        refresh()
        assert next_level.is_disabled() and apply.is_disabled() and btn("apply-progress").is_enabled()
        evaluate("__F.get_xp_control_state.level_start_xp=0")
        refresh()
        assert btn("apply-progress").is_disabled() and lock.is_disabled()
        evaluate("__F.get_xp_control_state.level_start_xp=1400;Object.assign(__F.connection_status,{build:27408575,read_only_build:27408575,writable:false})")
        refresh()
        assert btn("refresh-xp").is_enabled() and apply.is_disabled() and btn("apply-progress").is_disabled()
        assert loc(".lock-strip .switch:disabled").count() == 8
        show("basics")
        assert direct.is_disabled() and len(calls(APPLY)) == n+1 and len(calls(LOCK)) == 2 and not errors, errors
        print(f"OK {width}x{height}: boundaries, promotion, lock, pending, stale replies, ceiling and read-only")
    except Exception:
        print(errors, evaluate("__callArgs.filter(c=>/xp/.test(c.name)).slice(-4)"))
        if output:
            page.screenshot(path=str(output / f"xp-failed-{width}.png"))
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
