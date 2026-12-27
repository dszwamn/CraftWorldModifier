"""Offline object review in the production HTML, using actual Rust reports."""
import argparse
import copy
import json
from pathlib import Path

from rust_checks import run_sample
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def samples():
    text = run_sample("object_review::archive::tests::full_plan_to_follow_up_examples",
                      CTW_OBJECT_ARCHIVE_EXAMPLE="1")
    example = json.loads(text.split("OBJECT_ARCHIVE_SAMPLE ", 1)[1].splitlines()[0])
    text = run_sample("structure_sites::tests::synthetic_room_ui_reports",
                      CTW_UI_FIXTURES="1")
    for key in ["CTW_OBJECTS", "CTW_PAIR", "CTW_LATEST"]:
        example[key] = json.loads(text.split(key+"=", 1)[1].splitlines()[0])
    return example


def check_export_button(browser):
    """Reuse the disconnected map fixture. Only the preview key is sent for export."""
    from test_live_object_mod import LiveObjects, APPLY, PREVIEW, SPAWN, BATCH

    case = LiveObjects()
    case.browser = browser
    try:
        _, chosen = case.select_two(True)
        case.click_point(23, 13)
        case.click_point(0, 0)
        plan = case.manage_plan(chosen, [(23, 13), (0, 0)], True)
        case.update(PREVIEW, dict(plan, exportable=True))
        case.loc("[data-object-preview]").click()
        button = case.loc("[data-object-export]")
        button.wait_for()
        case.loc("[data-object-apply]").click()
        assert button.is_hidden()
        case.loc("[data-object-cancel]").click()
        reply = dict(plan, exportable=True, same_instances=True, path="reports/object-review.json",
                     actual=dict(missing=[], unexpected=[]), replaced=[])
        case.update("recheck_object_selection", reply)
        button.click()
        result = case.loc("[data-object-result]").inner_text()
        assert reply["path"] in result and "不能确认同一实例" in result, result
        assert case.calls("recheck_object_selection") == [dict(key=plan["key"], export=True)]
        case.click_point(22, 13)
        assert button.is_hidden()
        assert not any(case.calls(k) for k in (APPLY, SPAWN, BATCH))
        case.tearDown()
    finally:
        case.doCleanups()


def run(browser, example, width, height, output):
    f = fixtures()
    f["connection_status"] = dict(connected=False)
    f["compare_object_archive"] = example["result"]
    errors = []
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_default_timeout(9000)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    page.on("pageerror", lambda e: errors.append(str(e)))
    loc = page.locator

    def el(name):
        return loc("#oa-"+name)

    def upload(which, doc, name=None):
        data = doc if isinstance(doc, str) else json.dumps(doc, ensure_ascii=False, separators=(",", ":"))
        el(which+"-file").set_input_files(dict(name=name or which+".json", mimeType="application/json",
                                              buffer=data.encode("utf-8")))

    def review(response):
        page.evaluate("v=>__F.compare_object_archive=v", response)
        el("check").click()
        page.wait_for_function("()=>!document.querySelector('#oa-check').disabled")

    def fit(name):
        if output:
            page.screenshot(path=str(output/(name+"-"+str(width)+".png")))
        issues = page.evaluate("""()=>[...document.querySelectorAll(
            '.dialog,.dialog .btn,.oa-files,.oa-controls,.oa-scroll,[data-object-archive]')]
          .filter(e=>e.clientWidth&&(e.clientWidth+1<e.scrollWidth||
            !e.classList.contains('oa-scroll')&&e.clientHeight+1<e.scrollHeight))
          .map(e=>[e.className,e.scrollWidth,e.clientWidth,e.scrollHeight,e.clientHeight])""")
        assert not issues, issues

    def open_viewer():
        loc("[data-object-archive]").click()
        assert el("check").is_disabled() and el("body").is_hidden()

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=map")
        page.evaluate("async()=>{navigate('map','entities');await CTWLive.refresh()}")
        assert not loc("#object-archive").count()
        open_viewer()
        upload("source", example["remove"], "wrong.txt")
        assert "JSON" in el("note").inner_text() and el("check").is_disabled()
        upload("source", example["remove"], "清单"+"很长"*46+".json")
        upload("later", example["latest"])
        assert el("body").is_hidden() and not page.evaluate("__calls.includes('compare_object_archive')")
        fit("objects-ready")
        review(example["result"])
        assert el("body").is_visible(), el("note").inner_text()
        assert "原位仍在" in el("body").inner_text() and "数量符合 0" in el("totals").inner_text()
        assert "未选对象减少 2" in el("totals").inner_text()
        assert loc('[data-oa-role="shared"]').count()==2
        el("search").fill("1， 2")
        assert loc("[data-oa-role]").count()==3
        el("search").fill("")
        el("role").select_option("outside")
        assert loc("[data-oa-role]").count()==2
        el("role").select_option("all")
        el("mode").select_option("other")
        assert loc("[data-oa-role]").count()==4 and not loc('[data-oa-role="target"]').count()
        upload("source", example["copy"])
        assert el("body").is_hidden() and not loc("[data-oa-role]").count()
        reply=example["copy_result"]
        for bad in [dict(reply,same_world_confirmed=True),dict(reply,can_delete=True),dict(reply,executed=True),
                    dict(reply,read_only=False),dict(reply,latest_ms=1),dict(reply,actual=0),dict(reply,action="remove"),
                    dict(reply,check=dict(reply["check"],protected_loss=99)),
                    dict(reply,check=dict(reply["check"],rows=reply["check"]["rows"][:-1]))]:
            review(bad)
            assert el("body").is_hidden() and "不一致" in el("note").inner_text(), el("note").inner_text()
        review(reply)
        assert "落点有 1 个" in el("body").inner_text()
        el("mode").select_option("all")
        assert loc('[data-oa-role="origin"]').count()==1
        fit("objects-copy")
        points = example["individual"]
        doc, answer = points["document"], points["result"]
        upload("source", doc)
        upload("later", points["latest"])
        review(answer)
        assert el("body").is_visible(), el("note").inner_text()
        assert "逐个选点" in el("note").inner_text() and "同格同类仅核对数量" in el("note").inner_text()
        targets = loc('[data-oa-role="target"]')
        assert targets.locator("td:nth-child(3)").all_text_contents() == ["8,7", "0,0", "6,4"]
        assert targets.locator("td:nth-child(6)").all_text_contents() == ["1", "0", "2"]
        for i, origin in enumerate(["3,3", "1,2", "1,2"]):
            assert f"第 {i+1} 项 · 来源 {origin}" in targets.nth(i).inner_text()
        assert "未选对象减少 1" in el("totals").inner_text()
        fit("objects-individual")
        for bad in [dict(answer, same_instances_confirmed=True), dict(answer, can_apply=True),
                    dict(answer, key="live"), dict(answer, scope="anchor_counts")]:
            review(bad)
            assert el("body").is_hidden() and "不一致" in el("note").inner_text()
        p = doc["projection"]
        for changes in [dict(source=p["source"][::-1]), dict(copies=p["copies"][::-1]),
                        dict(action=dict(p["action"], left=0)), dict(source=[p["source"][0]]*3)]:
            upload("source", dict(doc, projection=dict(p, **changes)))
            review(answer)
            assert el("body").is_hidden() and "不一致" in el("note").inner_text()
        grouped = example["counted_remove"]
        upload("source", grouped["document"])
        upload("later", grouped["latest"])
        review(grouped["result"])
        assert "原位保留 1 个" in el("body").inner_text() and targets.count()==1
        disk=example["disk"]
        upload("source",disk["document"])
        upload("later",disk["latest"])
        review(disk["result"])
        assert "存档固定对象" in el("note").inner_text() and el("body").is_visible(),el("note").inner_text()
        assert "原位保留 1 个" in el("body").inner_text()
        fit("objects-disk")
        for bad in [dict(disk["document"],outside=1),dict(disk["document"],selected=[1]),dict(disk["document"],selected=[2,2])]:
            upload("source",bad)
            review(disk["result"])
            assert el("body").is_hidden() and "不一致" in el("note").inner_text()
        upload("later",example["latest"])
        legacy = dict(example["copy"],format="ctw-object-review/1")
        legacy.pop("sha256")
        legacy.pop("captured_ms")
        upload("source", legacy)
        review(dict(reply,format=legacy["format"],sha256=None,captured_ms=None))
        assert "旧清单" in el("note").inner_text()
        # Exercise pagination independently of the smaller recorded scenes.
        later=json.loads(example["latest"])
        many=copy.deepcopy(reply)
        plan=copy.deepcopy(example["copy"])
        for i in range(106):
            a=dict(id=f"extra_{i}",col=6,row=6)
            later["world"]["objects"].append(a)
            many["actual"]+=1
            many["check"]["protected_gain"]+=1
            many["check"]["rows"].append(dict(anchor=a,role="outside",before=0,expected=0,actual=1))
        upload("source",plan)
        upload("later",later)
        review(many)
        assert loc("[data-oa-role]").count()==50 and el("prev").is_disabled()
        el("next").click()
        el("next").click()
        assert el("next").is_disabled() and loc("[data-oa-role]").count()==10
        el("prev").click()
        fit("objects-many")
        upload("source",example["CTW_PAIR"])
        upload("later",example["CTW_LATEST"])
        review(example["CTW_OBJECTS"])
        assert "生成对照" in el("note").inner_text(), el("note").inner_text()
        assert "数量符合 1" in el("totals").inner_text()
        assert loc('[data-oa-role="target"]').count()==2
        assert "原位仍在" in el("body").inner_text() and "原位未见" in el("body").inner_text()
        fit("objects-room")
        review(dict(ok=False,error="后续全图必须晚于对象清单或生成记录"))
        assert "必须晚于" in el("note").inner_text() and el("body").is_hidden()
        page.evaluate("__defer.compare_object_archive=true")
        el("check").click()
        page.wait_for_function("()=>__pending.compare_object_archive?.length")
        assert all(el(k).is_disabled() for k in ["source","later","check"])
        page.click('.dialog-head [data-action="close-dialog"]')
        page.evaluate("__pending.compare_object_archive.shift().resolve(__F.compare_object_archive)")
        open_viewer()
        assert not loc("[data-oa-role]").count()
        assert not set(page.evaluate("__calls")).intersection({"preview_object_selection","recheck_object_selection",
            "apply_object_selection","spawn_special_entity","spawn_special_entity_batch",
            "scan_map_world_objects","export_world_baseline","set_map_write_enabled"})
        assert not errors, errors
        print("OK",width,height,"object archive: old, copy, individual, counted removal, generation, stale, invalid, paging, no live scene")
    except Exception:
        if output:
            page.screenshot(path=str(output/"objects-failure.png"))
        print(errors, str(loc(".dialog").all_inner_texts())[-510:])
        raise
    finally:
        page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    destination=parser.parse_args().output
    if destination:
        destination.mkdir(parents=True,exist_ok=True)
    data=samples()
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        try:
            check_export_button(browser)
            for w,h in [(1280,760),(1600,1000)]:
                run(browser,data,w,h,destination)
        finally:
            browser.close()
