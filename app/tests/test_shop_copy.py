"""Offline shop editor with a stub IPC. The separate WebView2 test uses real XML."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def scenario(browser, output, width, height):
    data = fixtures()
    data["connection_status"].update(read_only_build=27408575)
    base = dict(file="data/craft_resources.xml", file_revision="1"*64, index=0, id="iron_ore",
                before=dict(price=480, pack=40), name="铁矿石", no_shop=False)
    other = dict(base, file="mods/另一个目录/data/craft_resources_1.xml", file_revision="2"*64,
                 before=dict(price=None, pack=0), name="铁矿石 <小型> & 测试", no_shop=True)
    extra = [dict(base, id="wood_"+str(i), name="木材"+str(i), index=i) for i in range(1, 50)]
    catalog = dict(ok=True, read_only=True, files=2, total=51, unique=50, duplicates=1,
                   rows=[base, *extra, other])
    change = {k: other[k] for k in ("file", "index", "id", "file_revision", "before")}
    change["after"] = dict(price=None, pack=6)
    file = dict(file=other["file"], original=other["file_revision"], total=1, edited=1, copy="3"*64)
    project = dict(format="ctw-shop-copy/1", changes=[change], files=[file], fields=1)
    doc = dict(project=project, revision="a"*64)
    summary = dict(ok=True, read_only=True, revision=doc["revision"], verified_rollback=True, entries=1,
                   fields=1, files=1, bytes=321, unchanged=0)
    checked = dict(summary, document=doc)
    result = dict(summary, folder="out/shop-copy-1", project_path="out/shop-copy-1/shop-project.json")
    stock = data["get_procurement_catalog"]
    stock["rows"].append(dict(id="wood_1", name="木材1", price=480, pack=40, stock=0))
    stock["total"] += 1
    data.update(get_shop_copy_catalog=catalog, preview_shop_copy=checked, export_shop_copy=result,
                verify_shop_copy=summary)
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_default_timeout(6000)
    errors = []
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
    page.on("pageerror", lambda e: errors.append(str(e)))
    loc = page.locator
    open_button = loc("[data-shop-copy]")
    row = loc("[data-sx-row]")

    def get(k):
        return loc("#sx-"+k)

    def set_result(k, value):
        page.evaluate("([k,v])=>__F[k]=v", [k, value])

    def called(k):
        return page.evaluate("k=>__callArgs.filter(x=>x.name===k).map(x=>x.args)", k)

    def status():
        return get("status").inner_text()

    def upload(content):
        get("upload").set_input_files(dict(name="shop-project.json", mimeType="application/json", buffer=content))
        page.wait_for_function("()=>!document.querySelector('#sx-import').disabled")

    def close():
        page.click('.dialog-head [data-action="close-dialog"]')

    def fits(name):
        if output:
            page.screenshot(path=str(output / f"shop-copy-{name}-{width}.png"))
        issues = page.evaluate("""()=>Array.from(document.querySelectorAll(
            '.dialog,#shop-copy,.sx-main,.sx-side,.sx-bar,.sx-values,#shop-copy .btn,.heading-actions,#main'))
            .filter(n=>n.clientWidth>0&&(n.clientWidth+1<n.scrollWidth||n.clientHeight+1<n.scrollHeight))
            .map(n=>[n.className,n.id,n.clientWidth,n.scrollWidth,n.clientHeight,n.scrollHeight])""")
        assert not issues, (width, name, issues)

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=items")
        page.evaluate("async()=>{navigate('items','shop');await CTWLive.refresh()}")
        assert open_button.is_enabled() and loc('[data-live-shop-entry-save]').is_disabled()
        assert not called("get_shop_copy_catalog")
        loc('[data-shop-product="wood_1"]').click()
        original = loc("#shop-entry-info").inner_text()
        assert "木材1" in original and not loc("#cart-rows").count()
        open_button.click()
        assert get("edit").is_hidden() and get("review").is_disabled() and row.count() == 40
        assert not called("preview_shop_copy")
        fits("list")
        get("next").click()
        assert row.count() == 11
        for mode, n in (("missing", 1), ("zero", 1), ("flag", 1), ("duplicate", 2)):
            get("filter").select_option(mode)
            assert row.count() == n
        get("file").select_option(base["file"])
        assert row.count() == 1
        get("file").select_option("")
        get("search").fill("铁矿")
        assert row.count() == 2
        row.last.click()
        assert get("title").inner_text() == other["name"] and get("note").inner_text().count("no_shop") == 1
        assert get("price").input_value() == "" and get("pack").input_value() == "0"
        for key, value in (("pack", "-4"), ("pack", "1000001"), ("price", "100000001"),
                           ("price", "3.5"), ("price", "1e2"), ("pack", "１２")):
            get(key).fill(value)
            assert get("add").is_disabled() and get("search").is_disabled()
            get("reset").click()
        get("price").fill("0")
        assert get("add").is_enabled()
        get("reset").click()
        get("pack").fill("6")
        row.first.click()
        assert get("title").inner_text() == other["name"] and "未暂存" in get("tip").inner_text()
        get("add").click()
        assert get("review").is_enabled() and get("export").is_disabled()
        get("pack").fill("8")
        get("add").click()
        assert get("pack").input_value() == "8"
        get("undo").click()
        assert get("pack").input_value() == "6"
        get("redo").click()
        get("undo").click()
        fits("edit")
        for wrong in (dict(checked, bytes=0), dict(checked, verified_rollback=False),
                      dict(checked, revision="b"*64), dict(checked, fields=3), dict(checked, unchanged=1),
                      dict(checked, document=dict(doc, project=dict(project, changes=[dict(change, index=9)]))),
                      dict(checked, document=dict(doc, project=dict(project, files=[dict(file, edited=2)]))),
                      dict(checked, document=dict(doc, project=dict(project, changes=[
                          dict(change, after=dict(price=0, pack=6))])))):
            set_result("preview_shop_copy", wrong)
            get("review").click()
            assert "不一致" in status() and get("export").is_disabled() and get("verify").is_disabled()
        assert called("preview_shop_copy")[-1] == dict(changes=[change], document=None)
        set_result("preview_shop_copy", checked)
        get("review").click()
        assert row.count() == 1 and row.locator("s").inner_text() == "0" and "回退通过" in status()
        assert get("verify").is_enabled() and get("export").is_enabled()
        assert other["file"] in get("report").inner_text() and "1 条保留" in get("report").inner_text()
        assert not called("export_shop_copy")
        assert not called("compare_shop_copy_budget")
        assert not get("estimate").count() and not get("calculate").count()
        assert get("export").is_enabled() and loc("#shop-entry-info").inner_text()==original
        fits("diff")
        set_result("verify_shop_copy", dict(ok=False, cancelled=True))
        get("verify").click()
        assert "已取消" in status() and get("export").is_enabled()
        for wrong in (dict(summary, fields=4), dict(summary, entries=0), dict(summary, bytes=333),
                      dict(summary, read_only=False), dict(summary, revision="4"*64)):
            set_result("verify_shop_copy", wrong)
            get("verify").click()
            assert "不一致" in status() and get("export").is_disabled()
        get("review").click()
        set_result("export_shop_copy", dict(result, project_path="other/shop-project.json"))
        get("export").click()
        assert "不一致" in status() and get("export").is_disabled()
        get("clear").click()
        upload(b"x"*2097153)
        assert "2 MiB" in status() and get("export").is_disabled()
        set_result("preview_shop_copy", dict(ok=False, error="来源已变化"))
        upload(b"{}")
        assert "来源已变化" in status() and get("review").is_disabled()
        set_result("preview_shop_copy", checked)
        upload(json.dumps(doc).encode())
        assert called("preview_shop_copy")[-1]["changes"] is None and get("export").is_enabled()
        set_result("export_shop_copy", result)
        get("export").click()
        assert "shop-project.json" in status() and get("export").is_disabled()
        assert called("export_shop_copy")[-1] == dict(changes=[change], revision=doc["revision"])
        set_result("verify_shop_copy", summary)
        get("verify").click()
        assert called("verify_shop_copy")[-1] == dict(revision=doc["revision"])
        assert "副本一致" in status() and get("export").is_disabled()
        fits("verified")
        close()
        assert "1" in open_button.inner_text()
        open_button.click()
        assert get("review").is_enabled() and get("verify").is_disabled()
        page.evaluate("__defer.preview_shop_copy=true")
        get("review").click()
        assert get("undo").is_disabled() and get("clear").is_disabled()
        close()
        page.evaluate("__pending.preview_shop_copy.shift().resolve(__F.preview_shop_copy)")
        page.evaluate("__defer.preview_shop_copy=false")
        open_button.click()
        assert get("export").is_disabled() and "已核对" not in status()
        close()
        set_result("get_shop_copy_catalog", dict(catalog, rows=[base, *extra, dict(other, file_revision="5"*64)]))
        open_button.click()
        assert get("review").is_disabled() and "来源已变化" in status()
        assert get("list").get_attribute("inert") is not None and not row.locator("s").count()
        get("clear").click()
        close()
        set_result("get_shop_copy_catalog",catalog)
        fresh={k:extra[0][k] for k in ("file","index","id","file_revision","before")}
        fresh["after"]=dict(price=200,pack=30)
        single=dict(file=base["file"], original=base["file_revision"],total=50,edited=1,copy="6"*64)
        revised=dict(revision="7"*64,project=dict(project,files=[single],changes=[fresh],fields=2))
        set_result("preview_shop_copy",dict(checked,fields=2,unchanged=49,revision=revised["revision"],document=revised))
        open_button.click()
        upload(json.dumps(revised).encode())
        assert get("report").is_visible() and get("export").is_enabled()
        assert not get("budget").count() and not called("compare_shop_copy_budget")
        assert loc("#shop-entry-info").inner_text()==original
        fits("revised-copy")
        get("clear").click()
        close()
        set_result("get_shop_copy_catalog", dict(catalog, rows=[base, *extra, base]))
        open_button.click()
        assert get("import").is_disabled() and "不完整" in status()
        close()
        set_result("get_shop_copy_catalog", catalog)
        set_result("connection_status", dict(connected=False, reason="未连接"))
        page.evaluate("async()=>{await CTWLive.refresh()}")
        open_button.click()
        assert row.count() and get("import").is_enabled()
        assert not called("modify_shop_entry") and not called("export_procurement_cart") and not errors, errors
        print("OK", width, height, "manual open, offline, filters, duplicate, null/zero, undo, import, export, verify, stale")
    except Exception:
        if output:
            page.screenshot(path=str(output / f"shop-failure-{width}.png"))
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
        for size in [(1280, 760), (1600, 1000)]:
            scenario(browser, path, *size)
        browser.close()
