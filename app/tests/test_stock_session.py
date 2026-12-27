"""F025–F028. Drive the built page with controlled inventory and late replies."""
import argparse
import json
from pathlib import Path

from test_live_data import (APP, CHROME, INIT, fixtures, stock_result, stock_source,
                            sync_playwright, whole_result)

CTX = stock_source(123)
ONE, LOCK = "modify_item_qty", "toggle_item_lock"
BATCH, COMMON = "apply_item_quick_selection", "apply_item_quick_settings"
PREVIEW, ALL = "preview_all_item_quantities", "set_all_item_quantities"


def exercise(browser, width, height, output):
    f = fixtures()
    f["get_item_quick_settings"].update(CTX)
    f["read_items"].update(CTX)
    f["get_locked_items"] = dict(ok=True, pid=123, locked=[])
    page = browser.new_page(viewport=dict(width=width, height=height))
    page.set_default_timeout(4300)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    ev, loc = page.evaluate, page.locator

    def calls(cmd):
        return ev("k=>__callArgs.filter(x=>x.name===k).map(x=>x.args)", cmd)

    def set_result(cmd, data):
        ev("([k,v])=>{__F[k]=v}", [cmd, data])

    def refresh():
        ev("()=>CTWLive.refresh()")

    def screenshot(name):
        if output:
            page.screenshot(path=str(output/f"{name}-{width}.png"))

    def close():
        loc('.dialog-head [data-action="close-dialog"]').click()

    def lock_scan(rows):
        set_result("get_locked_items", dict(CTX, ok=True, locked=rows))

    def row(i):
        return loc(f'[data-item="{i}"]')

    def box(i):
        return loc(f'[data-check="{i}"]')

    amount = loc("#item-amount")
    submit = loc('[data-action="apply-item"]')
    toggle = loc('[aria-label="锁定数量"]')
    batch = loc('[data-action="apply-bulk"]')
    confirm = loc('[data-confirm-items]')
    whole = loc('[data-v2="whole-inventory"]')
    preview = loc('[data-live-whole-preview]')
    apply_all = loc('[data-live-whole-apply]')
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=items")
        row(3).click()
        assert submit.is_enabled()
        amount.fill("0")
        ev("__defer.modify_item_qty=true")
        submit.click()
        assert submit.is_disabled() and toggle.is_disabled()
        assert calls(ONE) == [dict(CTX, name_en="live_item_3", slot="0x20030", before=203, qty=0)]
        ev("""()=>{__F.read_items.world_session='f'.repeat(64);return CTWLive.refresh()}""")
        ev("""()=>{__defer.modify_item_qty=false;
            __pending.modify_item_qty.shift().resolve({ok:false,error:'来自旧世界'})}""")
        page.wait_for_function("""() => !document.querySelector('[data-action="apply-item"]').disabled""")
        assert not loc("#shell-error").count()
        assert "来自旧世界" not in loc("#toast-root").inner_text()
        ev("__F.read_items.world_session='b'.repeat(64)")
        refresh()
        row(3).click()
        amount.fill("99999")
        wrong = dict(stock_result(123, [("live_item_2","0x20030",203,99999)]),
                     before=203, after=99999, changed=True)
        set_result(ONE, wrong)
        submit.click()
        assert "回读不符" in loc("#shell-error").inner_text()
        correct = dict(stock_result(123, [("live_item_3","0x20030",203,99999)]),
                       before=203, after=99999, changed=True)
        set_result(ONE, correct)
        amount.fill("99999")
        submit.click()
        assert len(calls(ONE))==3 and not loc("#shell-error").count()
        amount.fill("0")
        lock_scan([dict(name="live_item_3", qty=0)])
        set_result(LOCK, dict(stock_result(123,[("live_item_3","0x20030",203,0)], locked=1),
                              before=203, after=0, changed=True, enabled=True))
        toggle.click()
        assert calls(LOCK)==[dict(CTX,slot="0x20030",before=203,name_en="live_item_3",qty=0,enabled=True)]
        assert toggle.get_attribute("aria-checked")=="true"
        box(3).check()
        loc("#bulk-amount").fill("4")
        batch.click()
        assert not confirm.count() and not calls(BATCH)
        lock_scan([])
        set_result(LOCK,dict(CTX,ok=True,enabled=False,name_en="live_item_3",qty=0))
        toggle.click()
        assert calls(LOCK)[1]==dict(CTX,name_en="live_item_3",qty=0,enabled=False)
        box(5).check()
        batch.click()
        assert confirm.is_visible()
        ev("__F.read_items.catalog_token='f'.repeat(64)")
        refresh()
        confirm.click()
        assert not calls(BATCH) and not loc("[data-check]:checked").count()
        ev("__F.read_items.catalog_token='c'.repeat(64)")
        refresh()
        for i in [5,3]:
            box(i).check()
        loc("#bulk-amount").fill("0")
        batch.click()
        duplicate=stock_result(123,[("live_item_5","0x20050",205,0)]*2)
        set_result(BATCH,duplicate)
        confirm.click()
        assert len(calls(BATCH))==1 and loc("[data-check]:checked").count()==2
        assert "勾选数量不一致" in loc("#shell-error").inner_text()
        set_result(BATCH,stock_result(123,[("live_item_5","0x20050",205,0),("live_item_3","0x20030",203,0)]))
        batch.click()
        confirm.click()
        assert len(calls(BATCH))==2 and not loc("[data-check]:checked").count()
        assert not calls(ALL) and not loc("#shell-error").count()
        ev("__F.read_items.world_session=null")
        refresh()
        assert submit.is_disabled() and toggle.is_disabled()
        ev("__F.read_items.world_session='b'.repeat(64);__F.get_locked_items.pid=999")
        refresh()
        assert submit.is_disabled()
        lock_scan([])
        ev("navigate('items','quick')")
        refresh()
        assert whole.is_enabled()
        whole.click()
        value=loc("#live-whole-qty")
        value.fill("-1")
        assert preview.is_disabled() and apply_all.is_hidden()
        value.fill("777")
        set_result(PREVIEW,dict(whole_result(True),**CTX,added=8))
        preview.click()
        assert "不一致" in loc("#whole-review").inner_text() and not calls(ALL)
        set_result(PREVIEW,dict(whole_result(True),**CTX))
        preview.click()
        assert apply_all.is_enabled() and "从零补入 3" in loc("#whole-review").inner_text()
        assert ev("""()=>[...document.querySelectorAll('#whole-review,.dialog,.dialog button')].every(
          el=>!el.clientWidth||el.scrollWidth<=el.clientWidth+1)""")
        screenshot("whole")
        value.fill("0")
        assert apply_all.is_hidden() and preview.is_enabled() and not calls(ALL)
        zero=dict(whole_result(True),**CTX,quantity=0,added=0,increased=0,decreased=0,cleared=12)
        set_result(PREVIEW,zero)
        preview.click()
        assert "确认清零 12 项" in apply_all.inner_text()
        ev("__F.get_item_quick_settings.world_session='f'.repeat(64)")
        refresh()
        if apply_all.is_enabled():
            apply_all.click()
        assert not calls(ALL)
        close()
        ev("__F.get_item_quick_settings.world_session='b'.repeat(64)")
        refresh()
        whole.click()
        value.fill("0")
        preview.click()
        set_result(ALL,dict(zero,preview=False,readback_ok=True,written=12,snapshot="e"*64))
        apply_all.click()
        assert apply_all.is_hidden() and "不一致" in loc("#whole-review").inner_text()
        preview.click()
        set_result(ALL,dict(zero,preview=False,readback_ok=True,written=12))
        apply_all.click()
        assert calls(ALL)==[dict(CTX,quantity=0,snapshot="d"*64)]*2
        assert not loc("#whole-review").count() and "变更 12 项" in loc("#toast-root").inner_text()
        assert not calls(COMMON)
        ev("""()=>{__F.get_item_quick_settings.items[0].current_qty=450;
                     __F.get_item_quick_settings.items[1].current_qty=0}""")
        refresh()
        top_up=loc("#common-top-up")
        quick_all=loc("[data-quick-apply-all]")
        assert not top_up.is_checked() and "多 250" in loc("#common-rows").inner_text()
        assert "缺 50" in loc("#common-rows").inner_text()
        top_up.check()
        quick_all.click()
        quick_confirm=loc("[data-confirm-common]")
        assert "保留 450" in loc("#common-review").inner_text()
        assert "0 → 50" in loc("#common-review").inner_text()
        assert "确认补足 1 项" in quick_confirm.inner_text()
        screenshot("common-review")
        ev("__F.get_item_quick_settings.items[0].current_qty=440")
        refresh()
        quick_confirm.click()
        assert not calls(COMMON)
        set_result(COMMON,dict(stock_result(123,[("iron_ore","0x18",440,440),("bread","0x19",0,50)]),top_up=True))
        quick_all.click()
        quick_confirm.click()
        assert calls(COMMON)==[dict(CTX,all=True,top_up=True,settings={
            "bread":dict(slot="0x19",before=0,qty=50,lock=True),
            "iron_ore":dict(slot="0x18",before=440,qty=200,lock=False)})]
        assert "已补足 1 项，保留 1 项" in loc("#toast-root").inner_text()
        ev("__F.get_item_quick_settings.items[1].current_qty=50")
        refresh()
        assert quick_all.is_disabled()
        top_up.uncheck()
        assert quick_all.is_enabled()
        screenshot("common")
        ev("__F.connection_status.read_only_build=27408575")
        refresh()
        assert top_up.is_hidden()
        assert whole.is_disabled() or whole.is_hidden()
        ev("navigate('items')")
        refresh()
        assert (submit.is_hidden() or submit.is_disabled()) and batch.is_hidden()
        assert len(calls(ONE))==3 and len(calls(LOCK))==2 and not errors,errors
        print(f"OK {width}x{height} stale, zero, locks, checked, duplicate, preview, changed digest, read-only")
    except Exception:
        print(errors,ev("__callArgs.slice(-6).map(c=>c.name)"), loc("#toast-root").inner_text())
        screenshot("stock-failed")
        raise
    finally:
        page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    folder=parser.parse_args().output
    if folder:
        folder.mkdir(parents=True,exist_ok=True)
    with sync_playwright() as playwright:
        browser=playwright.chromium.launch(executable_path=CHROME,headless=True)
        for size in [(1100,680),(1280,760),(1600,1000)]:
            exercise(browser,*size,folder)
        browser.close()
