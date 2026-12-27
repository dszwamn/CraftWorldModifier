"""Inventory copy browser checks. All commands here use a fake, in-memory store."""
import argparse
import json
from hashlib import sha256
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def check_resource_pages(page, name, records):
    """Compare every displayed ID and original index with the source, then return to page one."""
    total = len(records)
    pages = max(1, (total + 49) // 50)
    pager = page.locator(f"#{name}-pages")
    pager.wait_for(state="visible")
    assert "每页 50 项" in pager.inner_text()
    buttons = {k: pager.locator(f'[data-list-page="{k}"]') for k in ("first", "prev", "next", "last")}
    assert all(b.is_visible() for b in buttons.values())

    def verify(number):
        start = (number - 1) * 50
        end = min(start + 50, total)
        assert pager.locator(f"#{name}-range").inner_text() == f"{start+1 if total else 0}–{end} / {total} 项"
        assert pager.locator(f"#{name}-page-count").inner_text() == f"第 {number} / {pages} 页"
        for action, button in buttons.items():
            boundary = 1 if action in ("first", "prev") else pages
            assert button.is_disabled() == (number == boundary), (name, number, action)
        if name == "hidden":
            actual = page.locator("[data-hidden-row]").evaluate_all(
                """rows=>rows.map(r=>[r.dataset.hiddenRow, r.querySelector('small').textContent])""")
            expected = [[str(r["index"]), r["id"]] for r in records[start:end]]
            assert not page.locator("[data-hidden-check]").count()
        else:
            actual = page.locator("[data-offline-item]").evaluate_all(
                """rows=>rows.map(r=>[r.dataset.offlineItem, r.querySelector('[data-offline-select]').dataset.offlineSelect,
                    (r.querySelector('small') || r.querySelector('b')).textContent])""")
            expected = [[str(i), str(i), records[i]["id"]] for i in range(start, end)]
        assert actual == expected, (name, number, actual, expected)
        return len(actual)

    seen = verify(1)
    for number in range(2, pages + 1):
        buttons["next"].click()
        seen += verify(number)
    assert seen == total
    if pages > 1:
        for action, number in (("prev", pages-1), ("last", pages), ("first", 1)):
            buttons[action].click()
            verify(number)


def replay(output):
    if output:
        output.mkdir(parents=True, exist_ok=True)
    f = fixtures()
    f["connection_status"].update(read_only_build=27313933)
    f["get_save_manager_catalog"]["slots"][0]["files"].extend([
        {"name":"game2.sav","size":1098000,"modified_ms":1700030000000},
        {"name":"game2.sav.bak","size":1087000,"modified_ms":1700020000000}])
    rows = [dict(id="live_item_"+str(i), title="测试物品 "+str(i), quantity=i) for i in range(90)]
    rows[0]["title"] = "<矿石>"
    rows[1]["quantity"] = 2000000000
    original, candidate = b'a'*4096, b'b'*4096
    source = dict(file="game1.sav", sha256=sha256(original).hexdigest(), slot="slot2")
    data = dict(ok=True, chain_length=len(rows), entries=rows, size=len(original), **source)
    f["get_offline_save_data"] = data
    edits = [dict(id="live_item_0", before=0, after=12), dict(id="live_item_1", before=2000000000, after=0)]
    doc = dict(format="ctw-inventory-copy/1", source_sha256=source["sha256"], file=source["file"], copy_sha256=sha256(candidate).hexdigest(),
               total=len(rows), changed=2, entries=edits)
    ok = dict(ok=True, read_only=True, revision="c"*64, verified_rollback=True)
    review = dict(ok, project=doc)
    export = dict(ok, changed=2, copy_sha256=doc["copy_sha256"], source_sha256=source["sha256"],
                  save_path="test/game1.sav", project_path="test/inventory-project.json")
    f.update(preview_inventory_copy=review, export_inventory_copy=export)
    errors = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width":1280,"height":760})
        page.set_default_timeout(5200)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))

        def ic(k):
            return page.locator("#ic-"+k)

        def set_result(key, value):
            page.evaluate("([k,v])=>__F[k]=v", [key, value])

        def wait(text):
            page.wait_for_function("s=>document.querySelector('#ic-status')?.textContent.includes(s) && !document.querySelector('#ic-search')?.disabled", arg=text)

        def last(name):
            return page.evaluate("n=>__callArgs.filter(c=>c.name===n).at(-1).args", name)

        def upload(d):
            raw = d if isinstance(d, bytes) else json.dumps(d).encode()
            ic("file").set_input_files(dict(name="plan.json", mimeType="application/json", buffer=raw))

        def verify(file, text):
            ic("copy-file").set_input_files(dict(name="test.sav", mimeType="application/octet-stream", buffer=file))
            wait(text)

        def fit():
            for sel in (".dialog", "#inventory-copy", ".ic-actions", ".ic-tools", ".ic-footer"):
                assert page.locator(sel).evaluate("e=>e.scrollWidth<=e.clientWidth+1 && e.scrollHeight<=e.clientHeight+1"), sel

        def shot(name):
            if output:
                page.screenshot(path=str(output/(name+".png")))

        try:
            page.goto((APP/"dist/index.html").as_uri()+"?page=items")
            page.evaluate("()=>CTWLive.refresh()")
            page.locator('[data-inv-open="single"]').wait_for()
            for wh in [(1100,680),(1280,760),(1600,1000)]:
                page.set_viewport_size({"width":wh[0],"height":wh[1]})
                assert page.locator("#main").evaluate("m=>m.scrollHeight<=m.clientHeight+1")
                for sel in ('[data-inv-open="single"]','[data-inv-open="selected"]','[data-clear-checked]'):
                    if page.locator(sel).is_visible():
                        assert page.locator(sel).evaluate("b=>b.getBoundingClientRect().bottom<=document.querySelector('footer').getBoundingClientRect().top"),(sel,wh)
                if wh[0]==1100:shot("inventory-small")
            page.set_viewport_size({"width":1280,"height":760})
            page.fill('#item-amount','0')
            page.locator('[data-copy-increment="100"]').click()
            page.click('[data-inv-open="single"]')
            assert ic("source").input_value()==""
            ic("source").select_option("1")
            wait("匹配 1 项")
            assert page.locator('[data-ic-row]:checked').count()==1 and ic("qty").input_value()=="100"
            ic("apply").click()
            assert ic("changed").inner_text()=="变更 1 项"
            page.locator('[data-ic-row]').uncheck()
            assert ic("check").is_disabled() and "取消勾选" in ic("status").inner_text()
            page.locator('[data-ic-row]').check()
            assert ic("check").is_enabled()
            ic("undo").click()
            assert ic("check").is_disabled()
            page.click('.dialog [data-action="close-dialog"]')
            page.locator('[data-check="0"]').check()
            page.locator('[data-check="1"]').check()
            assert page.is_hidden('[data-action="apply-bulk"]')
            page.click('[data-inv-open="selected"]')
            assert ic("source").input_value()=="" and not page.locator("[data-ic-row]").count()
            set_result("get_offline_save_data", dict(data, entries=rows[1:], chain_length=89))
            ic("source").select_option("1")
            wait("存档缺少 1 项")
            assert ic("apply").is_disabled() and ic("export").is_disabled()
            set_result("get_offline_save_data", dict(data, entries=rows+[dict(rows[0], id="LIVE_ITEM_0")], chain_length=91))
            ic("refresh").click()
            assert "无效或重复" in ic("status").inner_text() and ic("pick").is_disabled()
            set_result("get_offline_save_data", data)
            ic("refresh").click()
            wait("匹配 2 项")
            assert "<矿石>" in page.locator("#inventory-copy").inner_text() and not page.locator("#inventory-copy script").count()
            ic("mode").select_option("add")
            ic("qty").fill("1")
            ic("apply").click()
            wait("越界")
            assert ic("undo").is_disabled() and ic("check").is_disabled()
            ic("mode").select_option("sub")
            ic("apply").click()
            wait("越界")
            assert ic("undo").is_disabled()
            ic("mode").select_option("min")
            ic("qty").fill("20")
            ic("apply").click()
            assert ic("changed").inner_text()=="变更 1 项"
            ic("mode").select_option("reset")
            ic("apply").click()
            assert ic("changed").inner_text()=="变更 0 项" and ic("check").is_disabled()
            ic("clear").click()
            ic("search").fill("矿石")
            ic("pick").click()
            ic("search").fill("live_item_1")
            assert "筛选外 1 项" in ic("selected").inner_text()
            ic("mode").select_option("set")
            ic("qty").fill("25")
            ic("apply").click()
            assert ic("changed").inner_text()=="变更 1 项"
            ic("undo").click()
            ic("refresh").click()
            wait("匹配 2 项")
            for bad in [dict(doc, source_sha256="3"*64), dict(doc, entries=[edits[0],edits[0]]),
                        dict(doc,entries=[edits[0],dict(edits[1],id="live_item_4")]),
                        dict(doc,entries=[edits[0],dict(edits[1],after=-1)]),dict(doc,entries=[None])]:
                upload(bad)
                page.wait_for_function("()=>!document.querySelector('#ic-import').disabled")
                assert ic("changed").inner_text()=="变更 0 项" and ic("undo").is_disabled()
            upload(dict(doc,copy_sha256="8"*64))
            wait("未导入")
            assert ic("export").is_disabled() and ic("undo").is_disabled() and ic("redo").is_disabled()
            upload(doc)
            wait("已导入 2 项")
            ic("undo").click()
            ic("redo").click()
            assert ic("export").is_disabled()
            set_result("preview_inventory_copy",dict(review,project=dict(doc,entries=[dict(edits[0],after=33),edits[1]])))
            ic("check").click()
            wait("清单摘要不一致")
            assert ic("export").is_disabled()
            set_result("preview_inventory_copy",review)
            ic("check").click()
            wait("已复核 2 项")
            args = dict(source=dict(source, profile="x"), changes=edits)
            assert last("preview_inventory_copy")==args
            assert page.locator(".ic-edit").count()==2
            fit()
            assert ic("qty").input_value()=="" and page.locator(".ic-pager").is_hidden()
            assert page.locator(".dialog").bounding_box()["height"]<520
            shot("inventory-1280")
            assert ic("verify").is_enabled()
            verify(candidate[:-1],"文件长度与预览不符")
            verify(original,"原档内容")
            verify(candidate[:-1]+b'3',"文件与预览不一致")
            assert ic("export").is_enabled() and not page.evaluate("__calls.includes('export_inventory_copy')")
            set_result("preview_inventory_copy",dict(review,revision="e"*64))
            verify(candidate,"已变化")
            assert ic("verify").is_disabled() and ic("export").is_disabled()
            set_result("preview_inventory_copy",review)
            ic("check").click()
            wait("已复核 2 项")
            verify(candidate,"SHA-256 与当前 2 项库存变化一致")
            assert last("preview_inventory_copy")==args and not page.evaluate("__calls.includes('export_inventory_copy')")
            assert ic("export").is_enabled()
            fit()
            assert ic("keep").is_visible() and not ic("keep").is_checked()
            set_result("export_inventory_copy",dict(export,revision="0"*64))
            ic("export").click()
            wait("导出结果与预览不一致")
            assert ic("export").is_disabled()
            ic("check").click()
            wait("已复核 2 项")
            ic("keep").check()
            for damaged in [export,dict(export,original_path="test/other/game1.sav"),
                            dict(export,original_path="test/original/game1.sav",save_path="other/game1.sav")]:
                set_result("export_inventory_copy",damaged)
                ic("export").click()
                wait("导出结果与预览不一致")
                assert ic("export").is_disabled()
                ic("check").click()
                wait("已复核 2 项")
                ic("keep").check()
            set_result("export_inventory_copy",dict(export,original_path="test/original/game1.sav"))
            ic("export").click()
            wait("已导出 2 项")
            assert last("export_inventory_copy")==dict(args, revision=ok["revision"],keep_original=True)
            assert "已保留原档" in ic("status").inner_text() and ic("keep").is_hidden()
            assert ic("export").is_disabled() and ic("verify").is_enabled()
            verify(candidate,"SHA-256 与当前 2 项库存变化一致")
            assert ic("export").is_disabled() and ic("verify").is_enabled()
            shot("inventory-verified")
            ic("undo").click()
            assert ic("verify").is_disabled()
            page.click('.dialog [data-action="close-dialog"]')
            page.set_viewport_size({"width":1600,"height":1000})
            page.evaluate("()=>navigate('saves','inventory')")
            page.evaluate("()=>CTWLive.refresh()")
            page.click('[data-inv-open="disk"]')
            page.wait_for_selector('[data-ic-row]:enabled')
            assert ic("source").is_disabled() and page.locator('[data-ic-row]').count()==40
            ic("all").check()
            ic("next").click()
            page.locator('[data-ic-row]').last.check()
            assert "已选 41 项" in ic("selected").inner_text()
            ic("pick").click()
            assert "已选 90 项" in ic("selected").inner_text()
            ic("qty").fill("0")
            ic("apply").click()
            assert ic("confirmation").is_visible() and ic("check").is_disabled()
            assert "全库 90 项" in ic("summary").inner_text() and "归零 89 项" in ic("summary").inner_text()
            assert ic("changed").inner_text()=="变更 0 项"
            fit()
            shot("inventory-all-confirm")
            ic("decline").click()
            assert ic("changed").inner_text()=="变更 0 项" and ic("undo").is_disabled()
            ic("apply").click()
            ic("accept").click()
            assert ic("changed").inner_text()=="变更 89 项"
            fit()
            shot("inventory-1600")
            ic("undo").click()
            assert ic("changed").inner_text()=="变更 0 项"
            page.evaluate("()=>{__defer.preview_inventory_copy=true}")
            upload(doc)
            page.wait_for_function("()=>__pending.preview_inventory_copy?.length===1")
            assert ic("apply").is_disabled() and ic("export").is_disabled()
            page.click('.dialog [data-action="close-dialog"]')
            page.evaluate("v=>__pending.preview_inventory_copy[0].resolve(v)",review)
            assert not page.locator("#inventory-copy").count()
            assert not page.evaluate("__calls.some(c=>['confirm_offline_save_edit','apply_item_quick_selection'].includes(c))")
            page.evaluate("__defer.preview_inventory_copy=false")
            world=page.locator("#offline-world")
            assert world.is_visible() and world.input_value()=="game1.sav" and world.locator("option").count()==2
            assert last("get_offline_save_data")["file"]=="game1.sav"
            page.locator("[data-offline-item]").first.click()
            page.fill("#offline-search","live_item_0")
            second=dict(data, file="game2.sav", sha256="5"*64, header={"version":2}, copy_only=True,
                        entries=[dict(id="wood",title="木材",quantity=72)], chain_length=1,
                        technology=[dict(id="craft",title="工艺",progress=1.0,state=2,state_text="已完成")],
                        technology_count=1)
            page.evaluate("()=>{__defer.get_offline_save_data=true;__pending.get_offline_save_data=[]}")
            world.select_option("game2.sav")
            assert not page.locator("[data-offline-item]").count() and page.input_value("#offline-search")==""
            assert page.locator('[data-inv-open="disk"]').is_disabled()
            world.select_option("game1.sav")
            page.wait_for_function("()=>__pending.get_offline_save_data.length===2")
            page.evaluate("v=>__pending.get_offline_save_data[1].resolve(v)",data)
            page.wait_for_selector("[data-offline-item]")
            page.evaluate("v=>__pending.get_offline_save_data[0].resolve(v)",second)
            page.evaluate("__defer.get_offline_save_data=false")
            assert world.input_value()=="game1.sav" and data["chain_length"]==len(rows)==90
            check_resource_pages(page, "offline", rows)
            world.select_option("game2.sav")
            assert "所选世界不符" in page.locator("#offline-table").inner_text()
            assert page.locator('[data-inv-open="disk"]').is_disabled()
            world.select_option("game1.sav")
            set_result("get_offline_save_data",second)
            world.select_option("game2.sav")
            assert last("get_offline_save_data")==dict(profile="x",slot="slot2",file="game2.sav",include_zero=True)
            assert world.input_value()=="game2.sav" and "本地" in page.locator("#offline-source").inner_text()
            check_resource_pages(page, "offline", second["entries"])
            page.locator("[data-offline-item]").first.click()
            assert "木材" in page.locator("#offline-item-name").inner_text()
            assert page.locator("#confirm-offline-btn").is_hidden() and page.locator("#offline-qty").is_hidden()
            for width,height in [(1100,680),(1280,760),(1600,1000)]:
                page.set_viewport_size({"width":width,"height":height})
                shot("secondary-world-"+str(width))
                assert page.evaluate("""()=>Array.from(document.querySelectorAll(
                  '.offline-query,.offline-layout,.offline-layout .catalog-toolbar,.offline-layout .row-between,.offline-layout .btn'))
                  .every(e=>!e.clientWidth||e.scrollWidth<=e.clientWidth+1)"""),width
            set_result("get_offline_save_data",dict(second,sha256="4"*64))
            page.click('[data-inv-open="disk"]')
            page.wait_for_function("()=>document.querySelector('#ic-status').innerText.includes('已变化')")
            assert ic("check").is_disabled() and not page.locator("[data-ic-row]").count()
            set_result("get_offline_save_data",second)
            ic("refresh").click()
            page.wait_for_selector('[data-ic-row]:enabled')
            assert ic("source").is_disabled() and "game2.sav" in ic("meta").inner_text()
            page.click('.dialog [data-action="close-dialog"]')
            page.click('[data-offline-tab="tech"]')
            check_resource_pages(page, "offline", second["technology"])
            assert "工艺" in page.locator("#offline-table").inner_text()
            assert page.locator("#offline-item-name").inner_text()=="请先选择条目"
            page.click('[data-inv-open="disk"]')
            assert "game2.sav" in page.locator(".sp-head").inner_text()
            page.click('.dialog [data-action="close-dialog"]')
            set_result("get_offline_save_data",data)
            page.click('[data-offline-tab="inventory"]')
            world.select_option("game1.sav")
            check_resource_pages(page, "offline", rows)
            assert page.locator("#confirm-offline-btn").is_visible()
            assert not page.evaluate("__calls.some(c=>c.startsWith('prepare_offline')||c==='confirm_offline_save_edit')")
            targets = [dict(id="live_item_0", qty=12, lock=True), dict(id="live_item_1", qty=0, lock=False)]
            common = dict(ok=True, limit=200, items=[dict(e,title=e["id"],current_qty=None,available=False)
                         for e in targets], choices={})
            set_result("get_item_quick_settings",common)
            set_result("preview_inventory_copy",review)
            set_result("get_offline_save_data",data)
            page.set_viewport_size({"width":1280,"height":760})
            page.evaluate("async()=>{navigate('items','quick');await CTWLive.refresh()}")
            button=page.locator('[data-inv-open="quick"]')
            assert button.inner_text()=="整份清单转副本"
            button.click()
            assert ic("source").input_value()=="" and ic("import").is_hidden() and ic("qty").is_hidden()
            ic("source").select_option("1")
            wait("已匹配 2 项")
            assert "1 项会减少" in ic("status").inner_text() and "锁定不套用" in page.locator("#inventory-copy").inner_text()
            assert not page.locator("[data-ic-row]:enabled").count()
            for group,expected in [("short","缺 12"),("over","多 2,000,000,000")]:
                ic("view").select_option(group)
                assert page.locator("[data-ic-gap]").all_inner_texts()==[expected]
            ic("view").select_option("all")
            set_result("get_offline_save_data",dict(data,entries=rows[1:],chain_length=len(rows)-1))
            ic("refresh").click()
            wait("存档缺少 1 项")
            assert ic("view").input_value()=="missing" and ic("apply").is_disabled()
            assert page.locator("[data-ic-gap=missing]").inner_text()=="缺少记录" and "live_item_0" in page.locator("#inventory-copy tbody").inner_text()
            set_result("get_offline_save_data",data)
            ic("refresh").click()
            wait("已匹配 2 项")
            ic("mode").select_option("min")
            wait("需补 1 项")
            assert "共 12 件" in ic("status").inner_text() and "保留 1 项" in ic("status").inner_text()
            ic("apply").click()
            assert ic("mode").is_disabled() and ic("changed").inner_text()=="变更 1 项"
            set_result("preview_inventory_copy",dict(review,project=dict(doc,changed=1,entries=edits[:1])))
            ic("check").click()
            wait("已复核 1 项")
            minimum=last("preview_inventory_copy")
            assert not ic("keep").is_checked()
            assert minimum["quick"]==dict(all=True,entries=targets,minimum=True) and minimum["changes"]==edits[:1]
            ic("transfer").click()
            wait("带入暂存")
            assert ic("export").is_enabled()
            set_result("export_inventory_copy",dict(export,changed=1))
            ic("export").click()
            wait("已导出 1 项")
            assert last("export_inventory_copy")==dict(minimum,revision=ok["revision"])
            fit()
            shot("quick-minimum")
            ic("undo").click()
            assert ic("mode").is_enabled() and ic("redo").is_enabled()
            ic("mode").select_option("set")
            assert ic("redo").is_disabled() and ic("export").is_disabled()
            ic("view").select_option("all")
            set_result("preview_inventory_copy",review)
            ic("apply").click()
            assert ic("changed").inner_text()=="变更 2 项" and ic("apply").is_disabled()
            ic("undo").click()
            assert ic("changed").inner_text()=="变更 0 项"
            ic("redo").click()
            ic("check").click()
            wait("已复核 2 项")
            quick_args=last("preview_inventory_copy")
            verify(candidate,"SHA-256 与当前 2 项库存变化一致")
            assert last("preview_inventory_copy")==quick_args
            assert quick_args["quick"]==dict(all=True,entries=targets) and quick_args["changes"]==edits
            fit()
            shot("quick-copy-1280")
            set_result("export_inventory_copy",dict(ok=False,error="清单目标已变化"))
            ic("export").click()
            wait("清单目标已变化")
            assert ic("export").is_disabled()
            assert last("export_inventory_copy")==dict(quick_args,revision=ok["revision"])
            page.click('.dialog [data-action="close-dialog"]')
            page.locator('[data-common-item="live_item_1"]').check()
            assert button.inner_text()=="所选转副本（1）"
            button.click()
            ic("source").select_option("1")
            wait("已匹配 1 项")
            ic("mode").select_option("min")
            wait("均已达到目标")
            assert ic("apply").is_disabled() and ic("check").is_disabled()
            ic("mode").select_option("set")
            ic("apply").click()
            set_result("preview_inventory_copy",dict(review,project=dict(doc,changed=1,entries=edits[1:])))
            ic("check").click()
            wait("已复核 1 项")
            assert last("preview_inventory_copy")["quick"]==dict(all=False,entries=targets[1:])
            assert last("preview_inventory_copy")["changes"]==edits[1:]
            assert not page.evaluate("__calls.some(c=>['apply_item_quick_settings','save_item_quick_setting','confirm_offline_save_edit'].includes(c))")
            page.click('.dialog [data-action="close-dialog"]')
            hidden=dict(ok=True,pid=123,catalog_token="a"*64,total=2314,hidden_count=4,
                rows=[dict(index=i,id="live_item_"+str(i),name="测试物品 "+str(i),stock=n,price=9,shop_count=3,category="资源/材料")
                      for i,n in [(1,201),(17,0),(18,0),(19,None)]],
                inventory_summary=dict(stocked=1,empty=2,unknown=1,priced=4))
            # Keep the original selectable rows and put unconfirmed entries on the next page.
            hidden["rows"].extend(dict(index=i,id=f"extra_{i}",name=f"测试物品 {i}",stock=None,price=9,shop_count=3)
                                  for i in range(20,70))
            hidden["hidden_count"]=len(hidden["rows"])
            hidden["inventory_summary"].update(unknown=51,priced=54)
            set_result('get_resource_tech_control_state',hidden)
            set_result('read_items',dict(f['read_items'],pid=123,catalog_token=hidden['catalog_token']))
            def hide():
                page.evaluate("async()=>{navigate('items','hidden');await CTWLive.refresh()}")
                page.locator('#hidden-local').wait_for()
            hide()
            check_resource_pages(page, "hidden", hidden["rows"])
            assert not page.locator('[data-hidden-check]').count() and page.locator('[data-local-pick="19"]').is_disabled()
            page.fill('#hidden-filter','#17')
            page.locator('[data-local-pick="17"]').check()
            page.fill('#hidden-filter','#1')
            page.click('#hl-pick')
            page.fill('#hidden-filter','')
            page.select_option('#hidden-scope','picked')
            assert page.locator('[data-hidden-row]').count()==2 and '显示 1 项' in page.locator('#hl-show').inner_text()
            page.click('#hl-copy')
            ic("source").select_option("1")
            wait("匹配 2 项")
            assert page.locator('[data-ic-row]:checked').count()==2
            page.click('.dialog [data-action="close-dialog"]')
            page.select_option('#hidden-scope','all')
            page.click('#hl-show')
            page.select_option('#hidden-scope','shown')
            assert page.locator('[data-hidden-row]').count()==1
            shot('local-hidden')
            page.click('#hl-inventory')
            page.wait_for_selector('[data-local-item="17"]')
            assert page.locator('#item-status').input_value()=='temporary' and not page.locator('[data-item]').count()
            page.click('[data-local-copy="17"]')
            ic("source").select_option("1")
            wait("匹配 1 项")
            assert page.locator('[data-ic-row]:checked').count()==1 and 'live_item_17' in page.locator('#inventory-copy tbody').inner_text()
            page.click('.dialog [data-action="close-dialog"]')
            page.select_option('#item-status','')
            assert page.locator('[data-item]').count()==13 and page.locator('[data-local-item]').count()==1
            assert page.locator('[data-local-item] [data-check]').count()==0
            shot('local-inventory')
            page.click('[data-local-hide="17"]')
            assert page.locator('[data-item]').count()==13 and not page.locator('[data-local-item]').count()
            hide()
            page.select_option('#hidden-scope','empty')
            page.click('#hl-pick')
            page.click('#hl-show')
            assert '（2）' in page.locator('#hl-inventory').inner_text()
            page.locator('[data-local-pick="17"]').check()
            page.click('#hl-restore')
            assert '（1）' in page.locator('#hl-inventory').inner_text()
            page.click('#hl-restore')
            assert page.locator('#hl-inventory').is_disabled()
            page.click('#hl-pick')
            page.click('#hl-show')
            set_result('get_resource_tech_control_state',dict(hidden,catalog_token="b"*64))
            page.click('[data-v2="refresh-hidden"]')
            page.wait_for_function("document.querySelector('#hl-inventory').disabled")
            assert not page.evaluate("__calls.some(k=>['show_hidden_resources','restore_hidden_resources','set_hidden_resources','apply_item_quick_setting'].includes(k))")
            assert not errors and not page.evaluate("window.__CTW_ERRORS"),errors
            print("inventory-copy UI ok: 1100x680 / 1280x760 / 1600x1000, world selection, delayed responses, full scope, quick targets and gaps, temporary hidden rows, limits, history, import, stale review and output")
        except Exception:
            shot("inventory-error")
            raise
        finally:
            browser.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",type=Path)
    replay(parser.parse_args().output)
