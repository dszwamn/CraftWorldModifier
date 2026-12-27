"""Browser interaction and stale-response checks. Desktop IPC coverage lives in desktop_map_copy.js."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

from replay_save_maps import APP, CHROME, INIT, capture, fixtures, sync_playwright


def replay(data, output):
    if output:
        output.mkdir(parents=True, exist_ok=True)
    catalog = data["catalog"]
    first = next(v for v in data["views"] if v["version"] == 1)
    slot = next(i for i, r in enumerate(catalog["slots"]) if r["slot"] == first["slot"]
                and r["profile"] == first["profile"])
    f = fixtures()
    f.update(connection_status={"connected": False}, get_save_manager_catalog=catalog, get_offline_save_map=first)
    errors = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=True, executable_path=CHROME)
        page = browser.new_page(viewport={"width":1280, "height":760})
        page.set_default_timeout(5000)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
        def mc(k):
            return page.locator("#mc-"+k)
        def click(k):
            mc(k).click()
        def shot(name):
            if output:
                page.screenshot(path=str(output / (name+".png")))
        def fit():
            for css in (".dialog", "#map-copy", ".mc-toolbar", ".mc-panel", ".mc-footer", "#main"):
                assert page.locator(css).evaluate("e=>e.scrollWidth<=e.clientWidth+1 && e.scrollHeight<=e.clientHeight+1"), css
        def wait(s):
            page.wait_for_function("s=>document.querySelector('#mc-status')?.textContent.includes(s)", arg=s)
        def coord(k):
            return int(mc(k).input_value())
        def fixture(k, v):
            page.evaluate("([k,v])=>__F[k]=v",[k,v])
        try:
            page.goto((APP/"dist/index.html").as_uri()+"?page=saves")
            page.evaluate("()=>CTWLive.refresh()")
            page.locator(f'[data-live-slot="{slot}"]').click()
            page.locator('.snapshots [data-view="maps"]').click()
            assert page.is_disabled("#saved-edit")
            page.select_option("#saved-file", first["file"])
            page.click("#saved-load")
            page.click("#saved-edit")
            page.wait_for_function("document.getElementById('mc-canvas')?.width>400")
            assert mc("pan").get_attribute("aria-pressed")=="true" and mc("add").is_disabled()
            assert not page.evaluate("__calls.some(n=>n.endsWith('_save_map_copy'))")
            fit()
            shot("editor-empty")
            box=mc("canvas").bounding_box()
            x,y=box["x"]+box["width"]*.5,box["y"]+box["height"]*.5
            page.mouse.click(x,y)
            assert not mc("left").input_value()
            click("pick")
            page.mouse.click(x,y)
            assert coord("left")==coord("right") and coord("top")==coord("bottom")
            page.mouse.move(x+30,y+25)
            page.mouse.down()
            page.mouse.move(x-30,y-25,steps=8)
            page.mouse.up()
            assert coord("left")<coord("right") and coord("top")<coord("bottom")
            click("in")
            page.wait_for_function("document.getElementById('mc-fit').innerText==='150%'")
            click("pan")
            page.mouse.move(x,y)
            page.mouse.down()
            page.mouse.move(x+85,y+20,steps=5)
            page.mouse.up()
            shot("editor-pan")
            click("fit")
            click("all")
            assert coord("right")==first["width"]-1 and coord("bottom")==first["height"]-1
            mc("target").select_option("65535")
            mc("right").fill(str(first["width"]))
            assert mc("add").is_disabled()
            w,h=first["width"],first["height"]
            x,y=w//2,h//2
            hist=Counter(a for i,(a,b) in enumerate(first["tiles"]) if a!=65535
                         and x-18<=i%w<=x+18 and y-12<=i//w<=y+12)
            m=max(first["materials"],key=lambda a:hist[a["id"]])
            step=dict(layer="front",left=x-18,top=y-12,right=x+18,bottom=y+12,filter={"only":m["id"]},target=65535)
            for k in ("left","top","right","bottom"):
                mc(k).fill(str(step[k]))
            mc("filter").select_option(str(m["id"]))
            cells=[[i,65535,b] for i,(a,b) in enumerate(first["tiles"]) if a==m["id"]
                   and x-18<=i%w<=x+18 and y-12<=i//w<=y+12]
            assert cells
            simulated = b'q' * first["size"]
            project=dict(format="ctw-map-copy/1",file=first["file"],source_sha256=first["sha256"],
                         steps=[step],cells=len(cells),front=len(cells),inner=0,water=0,explored=0,candidate_sha256=sha256(simulated).hexdigest(),blocked=None)
            response=dict(ok=True,read_only=True,revision="b"*64,project=project,
                          changes=dict(cells=cells,total=len(cells),water=0,explored=0,terrain=[],front=len(cells),inner=0,per_step=[len(cells)],missing_ids=[]))
            key="preview_save_map_copy"
            fixture(key,{**response,"project":{**project,"file":"game1111.sav"}})
            click("add")
            wait("不一致")
            assert mc("save").is_disabled()
            fixture(key,{**response,"changes":{**response["changes"],"cells":[[w*h,65535,65535]]+cells[1:]}})
            click("add")
            wait("无效的格子")
            assert mc("save").is_disabled()
            fixture(key,dict(response,project=dict(project,retained_unused_ids=[m["id"]]),
                             changes=dict(response["changes"],missing_ids=[m["id"]])))
            click("add")
            wait("图层用量不一致")
            assert mc("save").is_disabled() and mc("check").is_disabled()
            fixture(key,response)
            click("add")
            wait("独立对象")
            assert not mc("save").is_disabled()
            assert page.evaluate("__callArgs.filter(c=>c.name==='preview_save_map_copy').at(-1).args.steps")==[step]
            assert str(len(cells)) in mc("totals").inner_text()
            fit()
            shot("editor-preview")
            assert not mc("check").is_disabled()
            mc("history").locator("[data-stroke]").click()
            assert all(coord(k)==step[k] for k in ("left","top","right","bottom"))
            assert mc("filter").input_value()==str(m["id"]) and mc("target").input_value()=="65535"
            assert mc("pan").get_attribute("aria-pressed")=="true"
            click("transfer")
            wait("带入暂存")
            assert not page.evaluate("__calls.includes('export_save_map_copy')")
            fit()
            def check_copy(raw, msg):
                mc("check-file").set_input_files(dict(name="test.sav", mimeType="application/octet-stream", buffer=raw))
                wait(msg)
            check_copy(simulated[1:], "文件长度与预览不符")
            check_copy(b'z'+simulated[1:], "文件与预览不一致")
            fixture(key, dict(response,revision="e"*64))
            check_copy(simulated, "步骤已变化")
            fixture(key,response)
            check_copy(simulated, "SHA-256 与当前 1 步预览一致")
            assert not page.evaluate("__calls.includes('export_save_map_copy')")
            fit()
            page.set_viewport_size({"width":1600,"height":1000})
            click("save")
            fit()
            shot("editor-confirm")
            assert mc("confirm").is_visible() and not page.evaluate("__calls.includes('export_save_map_copy')")
            assert mc("keep").is_visible() and not mc("keep").is_checked()
            mc("keep").check()
            page.keyboard.press("Escape")
            assert mc("confirm").is_hidden() and mc("keep").is_hidden() and page.is_visible("#map-copy")
            page.once("dialog",lambda d:d.dismiss())
            page.keyboard.press("Escape")
            assert page.is_visible("#map-copy")
            fixture("export_save_map_copy",dict(ok=False,error="原存档内容已变化，请重新读取地图"))
            click("draft")
            wait("原存档内容已变化")
            last_export=lambda:page.evaluate("__callArgs.filter(c=>c.name==='export_save_map_copy').at(-1).args")
            assert not last_export()["include_save"] and "keep_original" not in last_export()
            receipt=dict(ok=True,read_only=True,revision=response["revision"],source_sha256=first["sha256"],
                         copy_sha256=project["candidate_sha256"],cells=project["cells"],
                         save_path="test/"+first["file"],project_path="test/map-project.json")
            for misplaced in [None,"other/original/"+first["file"],"test/"+first["file"]]:
                click("save")
                assert not mc("keep").is_checked()
                mc("keep").check()
                fixture("export_save_map_copy",dict(receipt,original_path=misplaced))
                click("confirm")
                wait("返回的文件信息与预览不符")
                assert last_export()["keep_original"] and mc("keep").is_hidden()
            fixture("export_save_map_copy",dict(receipt,original_path="test/original/"+first["file"]))
            click("save")
            mc("keep").check()
            fit()
            click("confirm")
            wait("已保留原档")
            assert last_export()["keep_original"] and last_export()["include_save"]
            # Reuse an actual grid. The before image, outline and IPC replies
            # are synthetic so we can inject a single wrong field at a time.
            cells2=first["tiles"]
            near=[i for i,(a,b) in enumerate(cells2[:-w-1])
                  if i%w<w-1 and all(65535 not in cells2[n] for n in (i,i+1,i+w,i+w+1))]
            i=min(near,key=lambda n:abs(n%w-w//2)+abs(n//w-h//2))
            j=i+w+1
            a,b=cells2[i]
            c,d=cells2[j]
            left,top=i%w,i//w
            bounds=dict(left=left,top=top,right=left+1,bottom=top+1)
            world=dict(width=w,height=h,tiles=cells2)
            before=cells2.copy()
            before[i]=[65535,b]
            before[j]=[c,65535]
            outline=dict(area=bounds,expected=[[0,a,b],[3,c,d]],objects=[dict(id="gate",col=left,row=top)])
            label="测试房间.map"
            base=dict(label=label,outline=outline,world=world)
            group=dict(format="ctw-room-pair/1",revision="c"*64,before=dict(world=dict(world,tiles=before)),
                       after=dict(baseline=base))
            proof=dict(revision=group["revision"],label=label,scope="both",width=w,height=h,
                       matched_cells=w*h,can_delete=False,same_world_confirmed=False,area=bounds,objects_edited=0,
                       anchors_kept=1,unchanged=2,replaced=0,added_front=1,added_inner=1)
            one=dict(layer="front",left=left,top=top,right=left,bottom=top,filter={"only":a},target=65535)
            two=dict(layer="inner",left=left+1,top=top+1,right=left+1,bottom=top+1,filter={"only":d},target=65535)
            paired=dict(response,project=dict(project,cells=2,front=1,inner=1,steps=[one,two],clear_segments=2),
                        changes=dict(response["changes"],front=1,inner=1,total=2,cells=[[i,65535,b],[j,c,65535]],per_step=[1,1]),
                        evidence=proof,revision="d"*64)
            def choose_pair(item=group):
                mc("room-file").set_input_files(dict(name="room-pair.json",mimeType="application/json",
                                                      buffer=json.dumps(item,ensure_ascii=False).encode()))
                wait("选择要从副本")
                assert mc("room").is_hidden() and mc("both").is_visible() and mc("add").is_disabled()
            def rejected(value,msg,item=group):
                fixture("preview_generation_copy",value)
                choose_pair(item)
                click("both")
                wait(msg)
                assert "生成对照" not in mc("history").inner_text() and str(len(cells)) in mc("totals").inner_text()
            page.set_viewport_size({"width":1280,"height":760})
            page.once("dialog",lambda d:d.dismiss())
            click("room")
            assert mc("both").is_hidden() and mc("save").is_enabled()
            choose_pair()
            fit()
            shot("editor-choose-pair")
            page.keyboard.press("Escape")
            assert mc("both").is_hidden() and mc("room").is_visible()
            rejected(dict(paired,evidence=dict(proof,scope="front")),"地图复核结果不一致")
            rejected(dict(paired,evidence=dict(proof,objects_edited=1)),"地图复核结果不一致")
            bad=before.copy()
            bad[i]=[a,b]
            rejected(paired,"新增图层数量",dict(group,before=dict(world=dict(world,tiles=bad))))
            rejected(dict(paired,project=dict(paired["project"],steps=[dict(one,left=left+1,right=left+1,filter={"only":cells2[i+1][0]}),two])),
                     "操作区段超出")
            rejected(dict(paired,changes=dict(paired["changes"],cells=[[i+1,65535,cells2[i+1][1]],[j,c,65535]])),
                     "非新增位置")
            fixture("preview_generation_copy",paired)
            choose_pair()
            click("both")
            wait("结构归属未确认")
            page.wait_for_function("parseInt(document.getElementById('mc-fit').textContent)>100")
            assert not any(mc(k).input_value() for k in ("left","top","right","bottom"))
            assert mc("pan").get_attribute("aria-pressed")=="true" and mc("add").is_disabled()
            assert label in mc("history").inner_text() and mc("steps").inner_text()=="操作记录 · 1"
            assert "前景 1 · 内层 1" in mc("totals").inner_text()
            assert page.evaluate("__callArgs.filter(c=>c.name==='preview_generation_copy').at(-1).args.scope")== "both"
            assert mc("status").evaluate("e=>e.scrollHeight<=e.clientHeight+1")
            fit()
            shot("editor-pair")
            click("original")
            page.wait_for_function("document.getElementById('mc-display').innerText.includes('原图')")
            src=mc("canvas").evaluate("e=>e.toDataURL()")
            click("copy")
            page.wait_for_function("document.getElementById('mc-display').innerText.includes('金色')")
            assert src!=mc("canvas").evaluate("e=>e.toDataURL()")
            click("undo")
            assert mc("undo").is_disabled() and mc("redo").is_enabled()
            fixture(key,paired)
            click("redo")
            wait("结构归属未确认")
            assert mc("redo").is_disabled()
            click("save")
            wait("1 步，含 2 个清空区段")
            fit()
            shot("editor-pair-confirm")
            click("cancel")
            def import_draft(doc):
                mc("file").set_input_files(dict(name="map-project.json",mimeType="application/json",
                                                buffer=json.dumps(doc).encode()))
            import_draft(dict(paired["project"],clear_segments=9000))
            wait("清空区段数量无效")
            assert label in mc("history").inner_text()
            import_draft(dict(paired["project"],steps=[one,one]))
            wait("清空区段重叠")
            assert label in mc("history").inner_text()
            import_draft(dict(paired["project"],steps=[dict(one,filter="any"),two]))
            wait("清空区段只允许")
            assert label in mc("history").inner_text()
            # Exceed the historical 128-step / 128 KB limit with an exact,
            # sparse group. No rectangle can substitute for these cells.
            available=Counter(m for tile in cells2 for m in tile)
            run,output_cells=[],[]
            for n,(front,inner) in enumerate(cells2):
                if front==65535 or n%2 or available[front]<2:
                    continue
                available[front]-=1
                run.append(dict(one,left=n%w,right=n%w,top=n//w,bottom=n//w,filter={"only":front}))
                output_cells.append([n,65535,inner])
                if len(run)==4104:
                    break
            n=len(run)
            assert n>128
            large=dict(response,project=dict(project,cells=n,front=n,inner=0,steps=run,clear_segments=n),
                       changes=dict(response["changes"],front=n,inner=0,total=n,cells=output_cells,per_step=[1]*n))
            assert len(json.dumps(large["project"]))>128*1024
            fixture(key,large)
            import_draft(large["project"])
            wait("草稿已载入")
            assert mc("steps").inner_text()=="操作记录 · 1" and "清空组" in mc("history").inner_text()
            assert str(n)+" 个区段" in mc("history").inner_text() and "归属证据" in mc("status").inner_text()
            assert page.evaluate("__callArgs.filter(c=>c.name==='preview_save_map_copy').at(-1).args.clear_segments")==n
            fit()
            shot("editor-grouped")
            click("undo")
            assert mc("save").is_disabled() and mc("redo").is_enabled()
            click("redo")
            wait("草稿不含结构归属证据")
            assert mc("save").is_enabled() and mc("redo").is_disabled()
            import_draft(dict(large["project"],clear_segments=n-1))
            wait("不一致")
            assert str(n)+" 个区段" in mc("history").inner_text()
            click("undo")
            fixture(key,response)
            for k in ("left","top","right","bottom"):
                mc(k).fill(str(step[k]))
            mc("filter").select_option(str(m["id"]))
            mc("target").select_option("65535")
            click("add")
            wait("原存档保持不变")
            assert mc("redo").is_disabled() and label not in mc("history").inner_text()
            page.evaluate("()=>{__defer.preview_save_map_copy=true;__pending.preview_save_map_copy=[]}")
            click("add")
            page.wait_for_function("__pending.preview_save_map_copy.length===1")
            page.evaluate("""()=>{
                const row=__F.get_save_manager_catalog.slots[Number(document.querySelector('#saved-slot').value)];
                row.files.find(f=>f.name===document.querySelector('#saved-file').value).modified_ms++;
                return CTWLive.refresh();
            }""")
            assert not page.locator("#map-copy").count()
            assert page.is_disabled("#saved-edit")
            page.evaluate("r=>__pending.preview_save_map_copy[0].resolve(r)",response)
            assert not page.locator("#map-copy").count() and page.is_hidden("#saved-canvas")
            assert not errors and not page.evaluate("window.__CTW_ERRORS"),errors
            print("map-copy UI ok: 1280x760 / 1600x1000, tools, selection, zoom, source, counts, confirm, paired observations, grouped draft, stale IPC",n)
        finally:
            browser.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",type=Path)
    replay(capture(),parser.parse_args().output)
