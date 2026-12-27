"""Offline spell-copy UI. The WebView2 test separately verifies actual files."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def field(name, label, value, kind="int", default=None, reason=None):
    return dict(name=name, label=label, value=None if value is None else str(value),
                kind=kind, default=value if default is None else default, reason=reason)


def scenario(browser, output, width, height):
    data = fixtures()
    data["connection_status"].update(read_only_build=27408575)
    base = dict(file="data/items.xml", file_revision="1"*64, index=91, item="mportal",
                spell="magic_portal", title="魔法传送门", fields=[
                    field("time", "持续时间", 240), field("radius", "放置范围", 1),
                    field("use_mana", "法力消耗", 2)])
    special = dict(base, item="mportal_s", index=97, fields=[
        field("time", "持续时间", -1, default=240, reason="保留特殊值"), field("radius", "放置范围", 1),
        field("use_mana", "法力消耗", None, default=2, reason="未定义")])
    fire = dict(base, item="mfireball", spell="magic_fireball", title="火球术", index=126, fields=[
        field("healt", "伤害", -1.8, "float"), field("radius", "爆炸半径", 2),
        field("count", "火球数量", 5), field("use_mana", "法力消耗", 5)])
    ice = dict(base, item="micearrow", spell="magic_icearrow", title="冰箭术", index=127, fields=[
        field("radius", "作用半径", 2), field("count", "箭矢数量", 5), field("healt", "伤害", 15),
        field("use_mana", "法力消耗", 5), field("time", "持续时间", 5)])
    mod = dict(fire, file="mods/额外物品 & 测试/data/items_2.xml", file_revision="2"*64,
               fields=[dict(fire["fields"][0], value="-3.5"), *fire["fields"][1:]])
    extra = [dict(base, index=150+i, spell="magic_"+name, item="m"+name, title=label,
                  fields=[field("use_mana", "法力消耗", i)]) for i,(name,label) in enumerate([
                      ("light","魔法之光"),("compas","魔法罗盘"),("horn","魔法号角"),("forest","魔法森林"),
                      ("rain","降雨魔法"),("imp","召唤小鬼"),("collect","收集魔法"),("transform","变形魔法"),
                      ("explosion","爆炸魔法")])]
    rows = [base, special, fire, ice, mod, *extra]
    catalog = dict(ok=True, read_only=True, files=18, entries=len(rows), spells=12,
                   fields=sum(len(r["fields"]) for r in rows), rows=rows)
    change = {k: mod[k] for k in ("file", "file_revision", "index", "item", "spell")}
    changes = [dict(change, field="healt", before="-3.5", after="-2.25"),
               dict(change, field="use_mana", before="5", after="0")]
    file = dict(file=mod["file"], original=mod["file_revision"], fields=2, bytes=348, copy="3"*64)
    project = dict(format="ctw-magic-copy/1", changes=changes, files=[file])
    doc = dict(project=project, revision="a"*64)
    summary = dict(ok=True, read_only=True, revision=doc["revision"], fields=2,
                   entries=1, files=1, bytes=348, verified_rollback=True)
    checked = dict(summary, document=doc)
    result = dict(summary, folder="out/magic-copy-1", project_path="out/magic-copy-1/magic-project.json")
    data.update(get_magic_copy_catalog=catalog, preview_magic_copy=checked, export_magic_copy=result,
                verify_magic_copy=summary)
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_default_timeout(5000)
    errors = []
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
    page.on("pageerror", lambda e: errors.append(str(e)))
    loc = page.locator
    open_button = loc("[data-magic-copy]")
    row = loc("[data-mx-row]")

    def get(k):
        return loc("#mx-"+k)

    def set_result(k, value):
        page.evaluate("([k,v])=>__F[k]=v", [k, value])

    def called(k):
        return page.evaluate("k=>__callArgs.filter(x=>x.name===k).map(x=>x.args)", k)

    def upload(content):
        get("upload").set_input_files(dict(name="magic-project.json", mimeType="application/json", buffer=content))
        page.wait_for_function("()=>!document.querySelector('#mx-import').disabled")

    def close():
        page.click('.dialog-head [data-action="close-dialog"]')

    def fits(name):
        if output:
            page.screenshot(path=str(output / f"magic-copy-{name}-{width}.png"))
        issues = page.evaluate("""()=>Array.from(document.querySelectorAll(
            '.dialog,#magic-copy,.mx-main,.mx-side,.mx-bar,#mx-values,#magic-copy .btn,.heading-actions'))
            .filter(n=>n.clientWidth>0&&(n.clientWidth+1<n.scrollWidth||n.clientHeight+1<n.scrollHeight))
            .map(n=>[n.className,n.id,n.clientWidth,n.scrollWidth,n.clientHeight,n.scrollHeight])""")
        assert not issues, (width, name, issues)

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=magic")
        page.evaluate("async()=>{navigate('magic','');await CTWLive.refresh()}")
        assert open_button.count() == 1 and open_button.is_enabled()
        assert not called("get_magic_copy_catalog") and not loc("[data-magic-apply]").count()
        open_button.click()
        assert get("edit").is_hidden() and get("review").is_disabled() and row.count() == len(rows)
        assert not called("preview_magic_copy")
        fits("list")
        get("filter").select_option("multiple")
        assert row.count() == 4
        get("filter").select_option("protected")
        assert row.count() == 1
        row.first.click()
        assert "保留特殊值" in get("values").inner_text() and "未定义" in get("values").inner_text()
        assert loc("#mx-values input").count() == 1
        fits("special")
        get("filter").select_option("")
        get("search").fill("箭矢")
        assert row.count() == 1 and get("edit").is_hidden()
        row.first.click()
        assert loc("#mx-values input").count() == 5
        fits("ice")
        get("search").fill("magic_fireball")
        assert row.count() == 2 and get("edit").is_hidden()
        get("file").select_option(mod["file"])
        assert row.count() == 1
        row.first.click()
        assert mod["file"] in get("origin").inner_text() and get("value-healt").input_value() == "-3.5"
        assert "-1.8" in get("values").inner_text()
        for key, value in (("healt", "-1e3"), ("healt", "-."), ("healt", " -3"), ("healt", ".2"),
                           ("use_mana", "-1"), ("count", "3.5"), ("radius", "2147483648"), ("count", "１２")):
            get("value-"+key).fill(value)
            assert get("add").is_disabled() and get("search").is_disabled()
            get("reset").click()
        get("value-healt").fill("-3.500000001")
        assert get("add").is_disabled() and get("search").is_enabled()
        get("value-healt").fill("-2.25")
        get("value-use_mana").fill("0")
        row.first.click()
        assert "尚未保存" in get("tip").inner_text() and get("add").is_enabled()
        get("add").click()
        assert get("review").is_enabled() and get("export").is_disabled()
        assert "2 个参数" in get("total").inner_text()
        fits("draft")
        get("value-use_mana").fill("")
        get("add").click()
        assert get("value-use_mana").input_value() == "5" and "1 个参数" in get("total").inner_text()
        get("value-healt").fill("")
        get("add").click()
        assert get("review").is_disabled()
        get("undo").click()
        get("undo").click()
        assert get("value-use_mana").input_value() == "0"
        get("remove").click()
        get("undo").click()
        get("redo").click()
        assert get("review").is_disabled()
        get("undo").click()
        for invalid in [dict(checked, fields=3), dict(checked, bytes=3480), dict(checked, verified_rollback=False),
                        dict(checked, document=dict(doc, project=dict(project, changes=[changes[0], changes[0]]))),
                        dict(checked, document=dict(doc, project=dict(project, changes=[changes[0], dict(changes[1], after="3")])))]:
            set_result("preview_magic_copy", invalid)
            get("review").click()
            assert get("export").is_disabled() and get("verify").is_disabled()
        set_result("preview_magic_copy", checked)
        get("review").click()
        assert called("preview_magic_copy")[-1] == dict(changes=changes, document=None)
        assert not get("export").is_disabled() and row.count() == 1 and loc(".mx-diff").count() == 2
        assert "-3.5 → -2.25" in get("report").inner_text()
        fits("review")
        set_result("verify_magic_copy",dict(ok=False,cancelled=True,read_only=True))
        get("verify").click()
        assert "已取消" in get("status").inner_text() and get("export").is_enabled()
        set_result("verify_magic_copy",summary)
        get("export").click()
        assert json.loads(called("export_magic_copy")[-1]["document"]) == doc
        assert "magic-project.json" in get("status").inner_text() and get("export").is_disabled()
        get("verify").click()
        assert called("verify_magic_copy")[-1] == dict(revision=doc["revision"])
        assert "副本一致" in get("status").inner_text()
        close()
        assert "2" in open_button.inner_text()
        open_button.click()
        assert get("review").is_enabled() and get("export").is_disabled()
        page.evaluate("__defer.preview_magic_copy=true")
        get("review").click()
        assert get("undo").is_disabled()
        close()
        open_button.click()
        page.evaluate("__pending.preview_magic_copy.shift().resolve(__F.preview_magic_copy)")
        page.evaluate("__defer.preview_magic_copy=false")
        assert get("export").is_disabled() and get("report").is_hidden()
        get("clear").click()
        n = len(called("preview_magic_copy"))
        upload(b"x"*2097153)
        assert "2 MiB" in get("status").inner_text() and n == len(called("preview_magic_copy"))
        set_result("preview_magic_copy",dict(ok=False, error="法术清单格式无效"))
        upload(b"bad")
        assert "格式无效" in get("status").inner_text() and get("review").is_disabled()
        set_result("preview_magic_copy",checked)
        upload(json.dumps(doc).encode())
        assert get("export").is_enabled()
        set_result("export_magic_copy",dict(result,project_path="other.json"))
        get("export").click()
        assert get("export").is_disabled() and get("verify").is_disabled()
        assert "不一致" in get("status").inner_text()
        close()
        set_result("get_magic_copy_catalog",dict(catalog,rows=[dict(r,file_revision="e"*64) if r is mod else r for r in rows]))
        open_button.click()
        assert get("review").is_disabled() and "来源已变化" in get("status").inner_text()
        assert get("list").get_attribute("inert") is not None and not row.locator("em").count()
        get("clear").click()
        assert get("list").get_attribute("inert") is None
        close()
        set_result("get_magic_copy_catalog",dict(catalog,rows=rows[:-1]+[base]))
        open_button.click()
        assert get("import").is_disabled() and "不完整" in get("status").inner_text()
        close()
        set_result("get_magic_copy_catalog",catalog)
        set_result("connection_status",dict(connected=False, reason="未连接"))
        page.evaluate("async()=>{await CTWLive.refresh()}")
        open_button.click()
        assert row.count() == len(rows) and get("import").is_enabled()
        close()
        page.evaluate("async()=>{navigate('magic','portals');await CTWLive.refresh()}")
        assert not open_button.count()
        # The XML path also works offline. The only implicit change is one
        # unsaved input, and a late reply must not replace the next screen.
        prepare="prepare_portal_duration_copy"
        btn=loc("#portal-copy-duration")
        duration=loc("#portal-multiplier")
        assert btn.is_visible() and duration.is_enabled() and not called(prepare)
        loc('[data-portal-multiplier="2"]').click()
        assert duration.input_value()=="2"
        duration.fill("-1")
        btn.click()
        assert not called(prepare)
        duration.fill("2")
        c={k:base[k] for k in ("file","file_revision","index","item","spell")}
        c.update(field="time",before="240",after="480")
        target=dict(ok=True,read_only=True,applied=False,verified_rollback=True,revision="6"*64,token=None,
                    pid=None,original=240,target=480,multiplier=2,change=c)
        for bad in [dict(target,target=481),dict(target,change=dict(c,item="mportal_s")),
                    dict(target,change=dict(c,file_revision="b"*64)),dict(target,token="stale"),
                    dict(target,change=dict(c,field="radius"))]:
            set_result(prepare,bad)
            btn.click()
            page.wait_for_selector("#portal-copy-duration:enabled")
            assert not loc("#magic-copy").count()
        set_result(prepare,target)
        page.evaluate("__defer.prepare_portal_duration_copy=true")
        btn.click()
        assert btn.is_disabled()
        duration.fill("3")
        page.evaluate("__pending.prepare_portal_duration_copy.shift().resolve(__F.prepare_portal_duration_copy)")
        page.wait_for_selector("#portal-copy-duration:enabled")
        assert not loc("#magic-copy").count()
        page.evaluate("__defer.prepare_portal_duration_copy=false")
        duration.fill("2")
        btn.click()
        assert called(prepare)[-1]==dict(token=None,multiplier=2)
        assert get("value-time").input_value()=="480" and get("value-use_mana").input_value()=="2"
        assert get("review").is_disabled() and get("add").is_enabled() and get("export").is_disabled()
        fits("duration")
        get("reset").click()
        assert get("value-time").input_value()=="240" and get("add").is_disabled()
        close()
        assert not any(called(c) for c in ("modify_magic_item","cast_magic_collect","cast_magic_collect_full_map",
                                          "set_magic_portal_duration_multiplier"))
        assert not errors, errors
        print("OK", width, height, "manual, independent, special, float, undo, rejection, import, export, verify, stale")
    except Exception:
        if output:
            page.screenshot(path=str(output / f"magic-failure-{width}.png"))
        print(errors, get("status").inner_text() if get("status").count() else "")
        raise
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    path = parser.parse_args().output
    if path:
        path.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        for size in [(1100,680),(1280,760),(1600,1000)]:
            scenario(browser, path, *size)
        browser.close()
