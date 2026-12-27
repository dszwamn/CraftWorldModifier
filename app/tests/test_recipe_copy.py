"""Recipe-copy window and interrupted response checks, against stub IPC."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def scenario(browser, output, width, height):
    f = fixtures()
    f["connection_status"]["read_only_build"] = 27408575
    before = ["wood"]+[""]*8
    after = [""]*9
    material = dict(slot=1, id="wood", name="木材")
    row = dict(id="ladder", key="source:0", file="data/recipes.xml", index=0, name="木梯",
               output="ladder", output_count=2, ingredients=[material], file_revision="1"*64, editable=True,
               craft_need="workbench", craft_need_name="工作台")
    ids = ["mushroom-pies", "Ent-mushroom_tree"]
    materials = [material, dict(id=ids[0],name="蘑菇派"), dict(id=ids[1],name="蘑菇树")]
    f["get_recipe_editor_catalog"] = dict(ok=True, count=1, files=1, recipes=[row],
                                           materials=materials, different_installation=True)
    f["get_recipe_editor_recipe"] = dict(row, ok=True, grid=before)
    change = dict(file=row["file"], id=row["id"], index=0, file_revision=row["file_revision"],
                  before=before, after=after)
    file = dict(file=row["file"],original=row["file_revision"],copy="b"*64,total=6,edited=1)
    doc = dict(project=dict(format="ctw-recipe-copy/1", changes=[change],files=[file],changed_cells=1),revision="a"*64)
    success = dict(ok=True,read_only=True,verified_rollback=True,revision=doc["revision"])
    review = dict(success,document=doc)
    result = dict(success,files=["data\\recipes.xml"],project_path="copies/recipe-project.json",folder="copies",
                  changed_cells=1,changed_recipes=1)
    verified = dict(success,verified_files=1,verified_bytes=420,changed_recipes=1,changed_cells=1,unchanged=5)
    f.update(preview_recipe_copy=review,export_recipe_copy=result,verify_recipe_copy=verified)
    errors = []
    page=browser.new_page(viewport={"width":width,"height":height})
    page.set_default_timeout(6300)
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    page.on("pageerror",lambda e:errors.append(str(e)))
    L=page.locator

    def set_result(k,v):
        page.evaluate("([k,v])=>__F[k]=v",[k,v])

    def last(k):
        return page.evaluate("k=>__callArgs.filter(x=>x.name===k).at(-1)?.args",k)

    def upload(raw):
        L("#rc-file").set_input_files(dict(name="copy.json",mimeType="application/json",buffer=raw))
        page.wait_for_function("()=>!document.querySelector('#rc-import').disabled")

    def verify(name):
        if output:
            page.screenshot(path=str(output/(name+"-"+str(width)+".png")))
        issues=page.evaluate("""()=>Array.from(document.querySelectorAll(
            '.dialog,.dialog .btn,.rc-line,.recipe-main,.recipe-main .card-footer,.recipe-main .card-footer .btn,[data-rc-open]'))
            .filter(e=>e.clientWidth>0&&(e.clientHeight+1<e.scrollHeight||e.clientWidth+1<e.scrollWidth))
            .map(e=>[e.className,e.clientWidth,e.scrollWidth,e.clientHeight,e.scrollHeight])""")
        assert not issues, (width,name,issues)
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=items")
        page.evaluate("async()=>{navigate('items','recipes');await CTWLive.refresh()}")
        page.wait_for_selector('[data-craft-cell="0"]')
        assert L("#recipe-output").inner_text() == "木梯 × 2"
        assert L("#recipe-output").get_attribute("title") == "ladder"
        assert "需要 工作台" in L(".recipe-main-head p").inner_text()
        page.fill("#recipe-filter", "木梯 工作台")
        assert L("[data-recipe-name]").count() == 1
        page.fill("#recipe-filter", "")
        assert not L("#recipe-copy").count() and L("[data-rc-add]").is_disabled()
        assert L("[data-material-id]").count()==len(materials)
        for identifier in ids:
            page.fill("#material-filter",identifier)
            page.click(f'[data-material-id="{identifier}"]')
            assert L('[data-craft-cell="0"]').get_attribute("title")==identifier
            assert L('[data-craft-cell="0"]').inner_text() == next(m["name"] for m in materials if m["id"]==identifier)
            assert L("[data-rc-add]").is_enabled()
        page.click("[data-rc-add]")
        page.click("[data-rc-open]")
        assert "wood → Ent-mushroom_tree" in L("#rc-list").inner_text()
        for ident in ["-bad","bad-","bad--bad","../path","a,b","x"*513, "id\n"]:
            malformed=dict(change,after=[ident]+[""]*8)
            set_result("preview_recipe_copy",dict(review,document=dict(doc,project=dict(doc["project"],changes=[malformed]))))
            upload(json.dumps(doc).encode())
            assert "不一致" in L("#rc-status").inner_text() and L("#rc-export").is_disabled(), ident
        valid=dict(change,after=[ids[0]]+[""]*8)
        special=dict(doc,project=dict(doc["project"],changes=[valid]))
        set_result("preview_recipe_copy",dict(review,document=special))
        upload(json.dumps(special).encode())
        assert "wood → mushroom-pies" in L("#rc-list").inner_text() and L("#rc-export").is_enabled()
        page.click("[data-rc-edit]")
        assert L('[data-craft-cell="0"]').get_attribute("title")==ids[0]
        page.fill("#material-filter","")
        page.click('[data-v2="clear-recipe-cell"]')
        page.click("[data-rc-add]")
        assert L("[data-rc-add]").is_disabled()
        assert L('[data-v2="save-runtime-recipe"]').is_visible() and L('[data-v2="save-runtime-recipe"]').is_disabled()
        verify("recipe-edit")
        page.click("[data-rc-open]")
        assert L("#rc-export").is_disabled() and "wood → 空" in L("#rc-list").inner_text()
        for bad in [dict(review,revision="b"*64),dict(review,verified_rollback=False),
                    dict(review,document=dict(doc,project=dict(doc["project"],changed_cells=9))),
                    dict(review,document=dict(doc,project=dict(doc["project"],changes=[dict(change,id="other")])))]:
            set_result("preview_recipe_copy",bad)
            page.click("#rc-preview")
            assert L("#rc-export").is_disabled() and "不一致" in L("#rc-status").inner_text()
        assert last("preview_recipe_copy")==dict(changes=[change],document=None)
        set_result("preview_recipe_copy",review)
        page.click("#rc-preview")
        assert "另 5 条未改" in L("#rc-status").inner_text()
        verify("recipe-preview")
        assert L("#rc-verify").is_enabled()
        set_result("verify_recipe_copy",dict(ok=False,cancelled=True,read_only=True))
        page.click("#rc-verify")
        assert "已取消" in L("#rc-status").inner_text() and L("#rc-export").is_enabled()
        for bad in [dict(verified,verified_files=2),dict(verified,changed_cells=2),
                    dict(verified,revision="b"*64),dict(verified,read_only=False),
                    dict(verified,verified_bytes=0),dict(verified,unchanged=8),
                    dict(verified,verified_rollback=False),dict(verified,changed_recipes=3)]:
            set_result("verify_recipe_copy",bad)
            page.click("#rc-verify")
            assert "不一致" in L("#rc-status").inner_text() and L("#rc-export").is_disabled()
        set_result("verify_recipe_copy",dict(ok=False,error="副本缺少文件 · data/recipes.xml"))
        page.click("#rc-verify")
        assert "data/recipes.xml" in L("#rc-status").inner_text()
        assert last("verify_recipe_copy")==dict(revision=doc["revision"])
        assert not last("export_recipe_copy")
        page.click("#rc-preview")
        set_result("export_recipe_copy",dict(result,files=["mods/x/data/recipes.xml"]))
        page.click("#rc-export")
        assert "不一致" in L("#rc-status").inner_text() and L("#rc-export").is_disabled()
        page.click("#rc-clear")
        upload(b"x"*2097153)
        assert "2 MB" in L("#rc-status").inner_text()
        set_result("preview_recipe_copy",dict(ok=False,error="原始文件内容已变化"))
        upload(b"{}")
        assert "已变化" in L("#rc-status").inner_text() and not L(".rc-card").count()
        page.click("#rc-undo")
        assert L(".rc-card").count()==1 and L("#rc-export").is_disabled()
        set_result("preview_recipe_copy",review)
        upload(json.dumps(doc).encode())
        assert last("preview_recipe_copy")["changes"] is None and L("#rc-export").is_enabled()
        set_result("export_recipe_copy",result)
        page.click("#rc-export")
        assert last("export_recipe_copy")==dict(changes=[change],revision=doc["revision"])
        assert "recipe-project.json" in L("#rc-status").inner_text()
        exports=page.evaluate("__calls.filter(n=>n==='export_recipe_copy').length")
        set_result("verify_recipe_copy",verified)
        page.click("#rc-verify")
        assert "副本一致 · 1 个 XML" in L("#rc-status").inner_text()
        assert page.evaluate("__calls.filter(n=>n==='export_recipe_copy').length")==exports
        assert L("#rc-export").is_disabled()
        verify("recipe-verified")
        page.click("#rc-clear")
        assert L("#rc-verify").is_disabled()
        upload(json.dumps(doc).encode())
        assert L("#rc-verify").is_enabled()
        page.evaluate("__defer.verify_recipe_copy=true")
        page.click("#rc-verify")
        assert all(L("#rc-"+k).is_disabled() for k in ["import","preview","verify","export","undo","clear"])
        page.click('.dialog-head [data-action="close-dialog"]')
        page.evaluate("__pending.verify_recipe_copy.shift().resolve(__F.verify_recipe_copy)")
        page.click("[data-rc-open]")
        assert L("#rc-verify").is_disabled() and not L("#rc-status").inner_text()
        page.evaluate("__defer.preview_recipe_copy=true")
        page.click("#rc-preview")
        assert L("#rc-clear").is_disabled() and L("#rc-undo").is_disabled()
        page.click('.dialog-head [data-action="close-dialog"]')
        page.evaluate("__pending.preview_recipe_copy.shift().resolve(__F.preview_recipe_copy)")
        page.click("[data-rc-open]")
        assert L("#rc-export").is_disabled() and not L("#rc-status").inner_text()
        assert not set(page.evaluate("__calls")).intersection({"sync_recipe_grid_to_local","save_recipe_grid"})
        assert not errors,errors
        print("OK",width,height,"draft, stale, malformed, source mismatch, import, export, verify folder, cancel, no original write")
    except Exception:
        if output:
            page.screenshot(path=str(output/"recipe-failure.png"))
        print(errors)
        raise
    finally:
        page.close()


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    path=parser.parse_args().output
    if path:
        path.mkdir(parents=True,exist_ok=True)
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        for w,h in [(1280,760),(1600,1000)]:
            scenario(browser,path,w,h)
        browser.close()
