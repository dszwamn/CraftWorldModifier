"""F001–F003. Exercise the built page against in-memory IPC, never a live write."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright

A, B = "b" * 64, "c" * 64
APPLY = "gold_apply_operation"
RULE = "set_gold_economy_rule"
TOGGLE = "toggle_gold_lock"
LEGACY = (RULE, "save_gold_economy_preset", "copy_gold_economy_preset", "rename_gold_economy_preset")
WRITES = (APPLY, TOGGLE, "add_gold", "write_gold", *LEGACY)


def exercise(browser, width, height, output):
    f = fixtures()
    f["connection_status"].update(build=27594712, read_only_build=27594712, writable=True)
    f["get_gold_economy_state"].update(pid=123, current=0, rule=None)
    f["get_timer_locks"].update(pid=123, world_session=A)
    f["get_xp_control_state"].update(pid=123, world_session=A)
    f["read_time"].update(pid=123, world_session=A)
    f["get_gold_economy_state"]["presets"]["损坏"] = dict(mode="fixed", fixed=5, floor=1)
    page = browser.new_page(viewport=dict(width=width, height=height), device_scale_factor=1.25)
    page.set_default_timeout(4800)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    # 仅当替身收到命令后才改变读数，自动轮询不能提前看到下一笔余额。
    init = INIT.replace("    if (name==='get_tech_node_detail'", """
    const r=__F[name], b=__F.read_basics;
    if (r?.ok && r.pid===b.pid && r.world_session===b.world_session) {
      if ((name==='gold_apply_operation' || name==='add_gold') && r.before===b.gold) {
        b.gold_restore=args.operation==='restore'?null:r.before;
        b.gold=r.after;
        __F.read_gold.value=r.after;
        __F.get_gold_economy_state.current=r.after;
      }
      if (name==='toggle_gold_lock')
        __F.get_timer_locks.locks.gold={enabled:r.enabled,target:r.enabled?r.value:null};
    }
    if (name==='get_tech_node_detail'""")
    page.add_init_script(init.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    loc = page.locator
    evaluate = page.evaluate
    amount = loc("#gold-target")
    mode = loc("#gold-mode")
    apply = loc('[data-action="apply-gold"]')
    restore = loc('[data-action="restore-gold"]')
    quick = loc('#ov-actions [data-action="quick-gold"]')
    toggle = loc('[aria-label="锁定金币数量"]')
    direct = loc("#v2-gold-direct-target")
    submit = loc('[data-v2="apply-gold-direct"]')
    balance = loc("#gold-rule-current")
    retired = loc('#v2-gold-mode,#v2-gold-floor,#v2-gold-ceiling,[data-v2="save-rule-profile"],'
                  '[data-v2="apply-gold-rule"],[data-v2="stop-gold-rule"],[data-gold-preset],[data-preset-op]')

    def show(*args):
        evaluate("a=>{navigate(...a);return CTWLive.refresh()}", list(args))

    def update(world, balance, previous=None):
        evaluate("""([w,b,p])=>{
          Object.assign(__F.read_basics,{gold:b,world_session:w,gold_restore:p});
          Object.assign(__F.read_gold,{value:b,world_session:w});
          Object.assign(__F.get_gold_economy_state,{current:b,world_session:w});
          for (const k of ['get_timer_locks','read_time','get_xp_control_state']) __F[k].world_session=w;
        }""", [world, balance, previous])

    def calls(name):
        return evaluate("n=>__callArgs.filter(c=>c.name===n).map(c=>c.args)", name)

    def count():
        return evaluate("keys=>__calls.filter(k=>keys.includes(k)).length", WRITES)

    def reply(name, world=A, **fields):
        evaluate("([k,v])=>__F[k]=v", [name, dict(ok=True, pid=123, world_session=world, **fields)])

    def refresh():
        evaluate("()=>CTWLive.refresh()")

    def change(button, operation, before, value, after):
        n = count()
        reply(APPLY, before=before, after=after)
        button.click()
        assert count() == n+1
        assert calls(APPLY)[-1] == dict(pid=123, world_session=A, operation=operation,
                                        expected=before, value=value)
        if amount.count():
            assert amount.input_value() == str(after) and mode.input_value() == "set"
            assert amount.locator("xpath=ancestor::*[contains(@class,'resource-card')]").locator(
                ".resource-number").inner_text().strip() == f"{after:,} G"
        else:
            assert balance.inner_text() == f"{after:,}"
        assert not loc("#shell-error").is_visible()

    def check_chips(attribute, before):
        chips = loc(f"[{attribute}]")
        assert chips.evaluate_all("(nodes,key)=>nodes.map(n=>n.getAttribute(key))", attribute) == [
            "100", "1000", "10000", "double"]
        for key, operation, value in (("100", "add", 100), ("1000", "add", 1000),
                                      ("10000", "add", 10000), ("double", "multiply", 2)):
            after = before + value if operation == "add" else before * value
            change(loc(f'[{attribute}="{key}"]'), operation, before, value, after)
            before = after
        return before

    def snapshot(stage):
        if output:
            page.screenshot(path=str(output / f"gold-{stage}-{width}.png"), scale="css")
        for element in (loc(".resource-card").first, loc(".rule-card").first):
            if element.count():
                assert element.evaluate("""el=>[el,...el.querySelectorAll('button,select,label,.input-line')].every(
                    e=>!e.clientWidth || e.scrollWidth<=e.clientWidth+1)"""), stage

    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=basics")
        show("basics")
        assert amount.input_value() == "0" and restore.is_hidden() and mode.is_visible()
        change(loc('[data-add-gold="1000"]'), "add", 0, 1000, 1000)
        refresh()
        assert amount.input_value() == "1000" and count() == 1
        assert calls(APPLY) == [dict(pid=123, world_session=A, operation="add", expected=0, value=1000)]
        assert "恢复至 0 G" in restore.inner_text()
        snapshot("restore")
        change(restore, "restore", 1000, 0, 0)
        assert restore.is_hidden()
        amount.fill("989")
        total = check_chips("data-add-gold", 0)
        amount.fill("0")
        change(apply, "set", total, 0, 0)
        for op, arg, before, after in [("add", "51", 0, 51), ("multiply", "1.5", 51, 77),
                                       ("percent", "50", 77, 39), ("add", "-4", 39, 35)]:
            mode.select_option(op)
            amount.fill(arg)
            assert loc("#gold-label").inner_text() == f"目标 {after}"
            change(apply, op, before, float(arg), after)
        previous = count()
        for op, value in [("set", "-1"), ("set", "2000000001"), ("add", "1.2"), ("percent", "-1")]:
            mode.select_option(op)
            amount.fill(value)
            apply.click()
        assert count() == previous
        amount.fill("900")
        update(A, 36)
        refresh()
        assert amount.input_value() == "36" and mode.input_value() == "set" and restore.is_hidden()
        amount.fill("999")
        update(B, 36)
        refresh()
        assert amount.input_value() == "36" and count() == previous
        amount.fill("200")
        evaluate("__defer.gold_apply_operation=true")
        apply.click()
        evaluate("""()=>document.querySelector('[data-action="apply-gold"]').click()""")
        assert count() == previous+1 and calls(APPLY)[-1] == dict(
            pid=123, world_session=B, operation="set", expected=36, value=200)
        assert apply.is_disabled() and loc('[data-add-gold]:enabled').count() == 0
        update(A, 12)
        refresh()
        evaluate("""()=>{__defer.gold_apply_operation=false;
          __pending.gold_apply_operation.shift().resolve({ok:true,pid:123,world_session:'c'.repeat(64),before:36,after:200});}""")
        page.wait_for_function("()=>!document.getElementById('gold-target').disabled")
        assert amount.input_value() == "12" and "已更新为 200" not in loc("body").inner_text()
        update(None, 12)
        refresh()
        assert apply.is_disabled() and restore.is_hidden()
        show("basics", "rules")
        assert not retired.count()
        assert toggle.is_disabled() and direct.is_disabled() and submit.is_disabled()
        assert loc("[data-v2-gold-quick]:disabled").count() == 4
        update(A, 12)
        refresh()
        for enabled in [True, False]:
            reply(TOGGLE, enabled=enabled, value=12, kind="gold")
            n = count()
            toggle.click()
            assert count() == n+1
            assert calls(TOGGLE)[-1] == dict(pid=123, world_session=A, enabled=enabled)
            page.wait_for_function("""e=>document.querySelector('[aria-label="锁定金币数量"]').getAttribute('aria-checked')===String(e)""", arg=enabled)
        show("overview")
        assert loc("#ov-gold").inner_text() == "12"
        reply("add_gold", before=12, after=1012)
        quick.click()
        assert calls("add_gold") == [dict(pid=123, world_session=A, delta=1000)]
        assert loc("#ov-gold").inner_text() == "1,012"
        show("basics", "rules")
        assert not retired.count() and balance.inner_text() == "1,012"
        direct.fill("888")
        total = check_chips("data-v2-gold-quick", 1012)
        snapshot("direct")
        n = count()
        for invalid in ("", "-1", "5.2", "2000000001"):
            direct.fill(invalid)
            submit.click()
        assert count() == n and balance.inner_text() == f"{total:,}"
        direct.fill("0")
        change(submit, "set", total, 0, 0)
        direct.fill("2000000000")
        change(submit, "set", 0, 2000000000, 2000000000)
        change(loc('[data-v2-gold-quick="double"]'), "multiply", 2000000000, 2, 2000000000)
        update(B, 5)
        refresh()
        assert balance.inner_text() == "5" and not retired.count()
        # 金额完全匹配但回执来自旧世界，不能把它当作成功。
        reply(APPLY, world=A, before=5, after=105)
        n = count()
        loc('[data-v2-gold-quick="100"]').click()
        assert count() == n+1 and calls(APPLY)[-1] == dict(
            pid=123, world_session=B, operation="add", expected=5, value=100)
        assert "金币结果未确认" in loc("#shell-error").inner_text() and balance.inner_text() == "5"
        evaluate("__F.connection_status.writable=false")
        refresh()
        previous = count()
        assert toggle.is_disabled() and direct.is_disabled() and submit.is_disabled()
        assert loc("[data-v2-gold-quick]:disabled").count() == 4 and not retired.count()
        loc("[data-v2-gold-quick]").first.evaluate("b=>b.click()")
        submit.evaluate("b=>b.click()")
        update(A, 0, 600)
        show("basics")
        assert apply.is_disabled() and restore.is_hidden() and mode.is_hidden()
        assert amount.is_disabled() and loc('[data-add-gold]:disabled').count() == 4
        loc('[data-add-gold="1000"]').evaluate("b=>b.click()")
        show("overview")
        assert quick.is_disabled()
        quick.evaluate("b=>b.click()")
        assert not evaluate("keys=>__calls.some(k=>keys.includes(k))", LEGACY)
        assert calls(TOGGLE) == [dict(pid=123, world_session=A, enabled=on) for on in (True, False)]
        assert not calls("write_gold") and count() == previous and not errors, errors
        print(f"OK {width}x{height}: immediate chips, restore, arithmetic, bounds, stale replies, lock, overview, read-only")
    except Exception:
        print(errors, evaluate("__callArgs.filter(c=>/gold/.test(c.name)).slice(-4)"))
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
