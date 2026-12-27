"""Offline slot-session and object placement events with synthetic IPC receipts."""
import json
import re

from test_live_data import APP, CHROME, INIT, sync_playwright


def sample():
    file = "game1.sav"
    flags = dict(ok=True, read_only=True, isolated=True, loaded_in_game=False)
    session = dict(flags, id="trial-"+"1"*24, created_ms=1000, slot="slot1", stamp="7"*64,
                   file=file, source_sha256="1"*64, copy_sha256="2"*64, layout_revision="3"*64,
                   layout=dict(name="objects.json", size=95, sha256="4"*64), layout_kind="copy",
                   total=1, actual=1, step=1, through=1, sequence=1, pending=None, unchanged=2,
                   steps=[dict(title="复制布局", size=300, sha256="2"*64)], count=2,
                   working="fixture/work", backup="fixture/backup", layout_path="fixture/work/objects.json",
                   size=300, sha256="2"*64, files=[dict(name=file, size=8192, sha256="1"*64),
                                                dict(name="info", size=50, sha256="5"*64)])
    layout = dict(format="ctw-object-layout/1", file=file, source_sha256="1"*64,
                  copy_sha256="2"*64, revision="3"*64, selection=dict(serials=[8, 6, 9], left=3, top=4))
    rows = [dict(source=n, serial=101+i, id="dragon_egg", col=3+i, row=4)
            for i, n in enumerate(layout["selection"]["serials"])]
    proof = dict(rows=rows, original=40, first=101, next=104, added_bytes=300, restored_sha256="1"*64,
                 rooms=2, residents=4, creatures=36, globals=8, ground=2, quests=12, links=80)
    project = dict(format="ctw-object-placement/1", file=file, layout=layout, kind="copy",
                   origins=[[0, 0], [1, 0], [2, 0]], proof=proof, loaded_in_game=False,
                   marker_origin="copy", stock=120, technologies=50, width=32, height=32,
                   original_bytes=8192, result_bytes=8492, result_sha256="6"*64)
    preview = dict(flags, id=session["id"], stamp=session["stamp"], revision="8"*64, project=project)
    folder = "D:/离线测试/"+"独立副本"*26
    parent = dict(preview, path=folder, original_path=folder+"/original/"+file,
                  save_path=folder+"/applied/"+file, project_path=folder+"/placement.json")
    return dict(list_slot_sessions=dict(flags, skipped=0, rows=[dict(session, interrupted=False)]),
                open_slot_session=session, preview_slot_placement=preview, export_slot_placement=parent,
                open_saved_placement=parent)


def child(parent, ids, folder="D:/离线测试/移除副本"):
    p = parent["project"]
    retained = len(p["proof"]["rows"])-len(ids)
    restored = retained == 0
    project = dict(format="ctw-object-removal/1", file=p["file"], parent=p, parent_revision=parent["revision"],
                   removed=ids, retained=p["proof"]["original"]+retained, stock=p["stock"], technologies=p["technologies"],
                   result_sha256="1"*64 if restored else "a"*64, result_bytes=p["original_bytes"]+100*retained,
                   original_restored=restored, loaded_in_game=False)
    return dict(ok=True, read_only=True, isolated=True, loaded_in_game=False, project=project, revision="9"*64,
                path=folder, original_path=folder+"/original/game1.sav", added_path=folder+"/added/game1.sav",
                save_path=folder+"/applied/game1.sav", project_path=folder+"/removal.json")


def run(browser):
    page = browser.new_page(viewport=dict(width=1100, height=700))
    page.route("**/*", lambda route: route.abort())
    page.set_default_timeout(3000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    data = sample()
    parent = data["open_saved_placement"]
    partial = child(parent, [101, 103], "D:/离线测试/"+"移除副本"*30)
    full = child(parent, [101, 102, 103])
    template = (APP.parent/"docs/rust-port/ui-prototype-v6.html").read_text(encoding="utf-8")
    page.set_content('<div class="dialog"><section id="save-project"></section></div>')
    for css in re.findall(r"<style[^>]*>(.*?)</style>", template, re.S):
        page.add_style_tag(content=css)
    page.add_script_tag(content=INIT.replace("FIXTURE", json.dumps(data)))
    for name in ("slot-placement.js", "slot-session.js"):
        page.add_script_tag(path=str(APP/name))
    page.evaluate("""() => {
        window.start = () => CTWSlotSession({viewer:document.querySelector('#save-project'),
            current:()=>true,invoke:__TAURI__.core.invoke,back:()=>{}});
        start();
    }""")
    loc = page.locator
    remove = loc("#slp-remove")
    pick = lambda n: loc(f'[data-slp-pick="{n}"]')
    calls = lambda: page.evaluate("__callArgs.filter(c=>c.name==='remove_placed_objects').map(c=>c.args)")
    update = lambda cmd, value: page.evaluate("([k,v])=>__F[k]=v", [cmd, value])
    ids = lambda: loc("[data-added-object]").evaluate_all("rows=>rows.map(r=>Number(r.dataset.addedObject))")

    def fit():
        assert page.evaluate("""()=>[...document.querySelectorAll('.dialog,.sp-scroll,.sp-line,#slp-note')]
            .filter(e=>e.clientWidth).every(e=>e.scrollWidth<=e.clientWidth+1&&
              (e.classList.contains('sp-scroll')||e.scrollHeight<=e.clientHeight+1))""")

    def reopen(value):
        update("open_saved_placement", value)
        loc("#ss-reopen-placement").click()

    def check_result(states):
        assert ids() == [101, 102, 103]
        assert loc("[data-added-object] td:last-child").all_inner_texts() == states
        assert not loc("#slp-remove, [data-slp-pick], #slp-all").count()
        assert loc("#slp-export").is_hidden() and "未验证" in loc(".slp-info").inner_text()

    loc("[data-session]").click()
    loc("#ss-placement").click()
    assert ids() == [101, 102, 103] and not loc("#slp-remove, [data-slp-pick], #slp-path").count()
    loc("#slp-export").click()
    assert remove.is_disabled() and not loc("[data-slp-pick]:checked").count() and not calls()
    loc("#slp-all").check()
    assert loc("[data-slp-pick]:checked").count() == 3
    fit()
    loc("#slp-all").uncheck()
    assert remove.is_disabled()
    pick(103).check()
    pick(101).check()
    page.evaluate("__defer.remove_placed_objects=true")
    remove.evaluate("b=>{b.click();b.click()}")
    assert calls() == [dict(path=parent["path"], revision=parent["revision"], serials=[101, 103])]
    assert loc("#sc-back").is_disabled() and remove.is_disabled() and pick(102).is_disabled()
    page.evaluate("__pending.remove_placed_objects.shift().reject(Error('目录已变化'))")
    assert remove.is_enabled() and "目录已变化" in loc("#slp-note").inner_text()
    page.evaluate("__defer.remove_placed_objects=false")
    m = partial["project"]
    for bad in [dict(partial, isolated=False), dict(partial, loaded_in_game=True),
                child(parent, [101, 103], parent["path"].lower()), dict(partial, added_path=partial["original_path"]),
                dict(partial, project_path=parent["project_path"]), dict(partial, revision="old"),
                *[dict(partial, project=dict(m, **change)) for change in [
                    dict(parent_revision="a"*64), dict(parent=dict(m["parent"], width=33)),
                    dict(removed=[101, 102]), dict(retained=1), dict(stock=1), dict(technologies=1),
                    dict(result_sha256="1"*64), dict(result_bytes=8192), dict(original_restored=True)]]]:
        update("remove_placed_objects", bad)
        remove.click()
        assert remove.is_enabled() and "不符" in loc("#slp-note").inner_text()
        assert loc("#slp-path").inner_text() == parent["save_path"] and not loc("#slp-result-path").count()
    update("remove_placed_objects", partial)
    remove.click()
    check_result(["已移除", "保留", "已移除"])
    assert loc("#slp-path").inner_text() == parent["save_path"]
    assert loc("#slp-result-path").inner_text() == partial["save_path"]
    fit()
    loc("#sc-back").click()
    assert loc("#ss-placement").evaluate("b=>b===document.activeElement")
    loc("#ss-list").click()
    count = len(calls())
    for bad in [dict(parent, revision=""), dict(parent, save_path=parent["original_path"]),
                child(parent, [8]), child(parent, []), child(parent, [103, 101]), child(parent, [101, 101]),
                dict(full, project=dict(full["project"], result_sha256="b"*64)),
                dict(full, project=dict(full["project"], result_bytes=8193))]:
        reopen(bad)
        assert "不符" in loc("#ss-message").inner_text() and not remove.count()
    reopen(partial)
    check_result(["已移除", "保留", "已移除"])
    assert loc("#slp-path").inner_text() == partial["save_path"] and "复核通过" in loc("#slp-note").inner_text()
    loc("#sc-back").click()
    assert loc("#ss-reopen-placement").evaluate("b=>b===document.activeElement")
    reopen(parent)
    assert remove.is_disabled() and len(calls()) == count
    loc("#slp-all").check()
    update("remove_placed_objects", full)
    remove.click()
    assert calls()[-1]["serials"] == [101, 102, 103] and len(calls()) == count+1
    check_result(["已移除"]*3)
    assert "逐字节还原" in loc(".ss-placement p").inner_text()
    loc("#sc-back").click()
    reopen(full)
    check_result(["已移除"]*3)
    loc("#sc-back").click()
    single = sample()["open_saved_placement"]
    p = single["project"]
    p["layout"]["selection"]["serials"] = [8]
    p["origins"] = [[0, 0]]
    p["proof"].update(rows=p["proof"]["rows"][:1], next=102, added_bytes=100)
    p["result_bytes"] = 8292
    reopen(single)
    pick(101).check()
    pick(101).evaluate("box=>box.dataset.slpPick='8'")
    remove.click()
    assert remove.is_disabled() and len(calls()) == count+1
    loc("#sc-back").click()
    reopen(single)
    update("remove_placed_objects", child(single, [101]))
    pick(101).check()
    remove.click()
    assert calls()[-1]["serials"] == [101] and ids() == [101]
    assert "共保留 40 条" in loc(".ss-placement strong").inner_text() and not remove.count()
    loc("#sc-back").click()
    batch = sample()["open_saved_placement"]
    p = batch["project"]
    p.update(kind="batch", origins=[[0, 0]]*16, result_bytes=9792)
    p["layout"]["selection"] = dict(batch=dict(id="dragon_egg", count=16, col=3, row=4, spacing=1))
    p["proof"].update(next=117, added_bytes=1600, rows=[
        dict(source=8, serial=101+i, id="dragon_egg", col=3+i%4, row=4+i//4) for i in range(16)])
    reopen(batch)
    fit()
    loc("#slp-all").check()
    pick(105).uncheck()
    assert loc("#slp-all").evaluate("box=>box.indeterminate")
    selected = [n for n in range(101, 117) if n != 105]
    update("remove_placed_objects", child(batch, selected))
    remove.click()
    assert calls()[-1]["serials"] == selected and not remove.count()
    assert loc('[data-added-object="105"] td:last-child').inner_text() == "保留"
    fit()
    loc("#sc-back").click()
    reopen(parent)
    pick(102).check()
    page.evaluate("__defer.remove_placed_objects=true")
    remove.click()
    assert calls()[-1]["serials"] == [102]
    page.evaluate("start()")
    reopen(parent)
    page.evaluate("v=>__pending.remove_placed_objects.shift().resolve(v)", child(parent, [102]))
    assert remove.is_disabled() and not loc("#slp-result-path").count() and not errors, errors
    page.close()
    print("OK slot placement export, single/batch selection, retries, partial/full removal, reopen and stale response")


if __name__ == "__main__":
    with sync_playwright() as pw:
        chrome = pw.chromium.launch(executable_path=CHROME, headless=True)
        try:
            run(chrome)
        finally:
            chrome.close()
