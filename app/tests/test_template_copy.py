"""Two viewport replays for the local layer picker. Uses synthetic placements."""
import argparse
import copy
import json
from pathlib import Path

from replay_save_maps import APP,CHROME,INIT,capture,fixtures,sync_playwright


def sample(grid):
    """An arch with a large hole and an independent layer."""
    w,h=grid["width"],grid["height"]
    tiles=grid["tiles"]
    a,b=[r["id"] for r in grid["materials"][:2]]
    left,top=next((x,y) for y in range(h-6) for x in range(w//3,w-8)
                  if all(tiles[(y+j)*w+x+i]==[65535,65535] for i in range(8) for j in range(6)))
    steps=[]
    changed={}
    def add(side,x,y,right,bottom,target):
        steps.append(dict(layer=["front","inner"][side],left=x+left,top=y+top,right=right+left,
                          bottom=bottom+top,filter={"only":65535},target=target))
        for j in range(y,bottom+1):
            for i in range(x,right+1):
                changed.setdefault((j+top)*w+left+i,[65535,65535])[side]=target
    add(0,0,1,1,5,a)
    add(0,2,0,5,0,b)
    add(0,6,1,7,5,a)
    add(1,1,1,6,1,b)
    add(1,0,5,7,5,b)
    cells=[[i,*changed[i]] for i in sorted(changed)]
    project=dict(format="ctw-map-copy/1",file=grid["file"],source_sha256=grid["sha256"],steps=steps,
                 cells=len(cells),front=24,inner=14,water=0,explored=0,candidate_sha256="e"*64,
                 blocked=None,fill_groups=[dict(start=0,count=5)])
    plan=dict(ok=True,read_only=True,revision="b"*64,project=project,
              changes=dict(total=len(cells),cells=cells,terrain=[],front=24,inner=14,explored=0,water=0,
                           per_step=[10,4,10,6,8],missing_ids=[]),
              placement=dict(area=dict(left=left,top=top,right=left+7,bottom=top+5),
                             request=dict(left=left,top=top,nearest=False,variant=None,scope="both"),
                             name="演练 · 双层拱门",file="arch.map",added_front=24,added_inner=14,
                             unchanged=0,examined=1,objects_edited=0,fixed_cells=18,object_conflicts=0,
                             object_skipped=dict(invalid=0,outside=0,duplicate=0,unselected=0),
                             object_locations=[dict(id="portal",name="主传送门",col=left+3,row=top+3,present=0),
                                               dict(id="prison_door",name="监狱门",col=left+5,row=top+3,present=2)],
                             template_sha256="c"*64))
    ref=dict(start=0,file="arch.map",template_sha256="c"*64,left=left,top=top,scope="both",variant=None)
    project["placement_sources"]=[ref]
    plan["verified_placements"]=[dict(source=copy.deepcopy(ref),name="演练 · 双层拱门",
            area=copy.deepcopy(plan["placement"]["area"]),added_front=24,added_inner=14,unchanged=0)]
    choice=dict(width=8,height=6,both=True,front=True,inner=True)
    rows=[dict(file="arch.map",name="演练 · 双层拱门",category="演练",choices=[choice]),
          dict(file="portal.map",name="组合 · 传送门",category="演练",choices=[choice]*24),
          dict(file="unsupported.map",name="分段待核对",category="其他",choices=[])]
    index=json.loads((APP/"src-tauri/src/data/structure_layers.json").read_text(encoding="utf-8"))
    labels=json.loads((APP/"src-tauri/src/data/structure_templates.json").read_text(encoding="utf-8"))
    names={m["name"].lower() for m in grid["materials"]}
    for file,_,_,_,_,title,category,*_ in labels:
        if file=="portal.map":
            continue
        choices=[]
        for info in index[file]:
            front,inner=set(info["front"]),set(info["inner"])
            valid=info["width"]<=w and info["height"]<=h
            choices.append(dict(width=info["width"],height=info["height"],
                                front=valid and bool(front) and front<=names,
                                inner=valid and bool(inner) and inner<=names,
                                both=valid and bool(front|inner) and (front|inner)<=names))
        rows.append(dict(file=file,name=title,category=category,choices=choices))
    return plan,dict(ok=True,read_only=True,source_sha256=grid["sha256"],rows=rows)


def replay(data,output):
    if output:
        output.mkdir(parents=True,exist_ok=True)
    first=next(v for v in data["views"] if v["version"]==1)
    catalog=data["catalog"]
    slot=next(i for i,r in enumerate(catalog["slots"]) if r["slot"]==first["slot"] and r["profile"]==first["profile"])
    plan,options=sample(first)
    request=plan["placement"]["request"]
    f=fixtures()
    f.update(connection_status={"connected":False},get_save_manager_catalog=catalog,get_offline_save_map=first,
             get_template_copy_options=options,preview_template_copy=plan,preview_save_map_copy=plan)
    errors=[]
    with sync_playwright() as pw:
        browser=pw.chromium.launch(headless=True,executable_path=CHROME)
        for w,h in [(1280,760),(1600,1000)]:
            page=browser.new_page(viewport={"width":w,"height":h})
            page.set_default_timeout(6500)
            page.on("pageerror",lambda e:errors.append(str(e)))
            page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
            def el(k):
                return page.locator("#mc-"+k)
            def wait(text):
                page.wait_for_function("s=>document.querySelector('#mc-status')?.textContent.includes(s)",arg=text)
            def check_layout():
                for css in (".dialog","#map-copy",".mc-toolbar",".mc-footer","#mc-placement"):
                    assert page.locator(css).evaluate("e=>e.scrollWidth<=e.clientWidth+1 && e.scrollHeight<=e.clientHeight+1"),css
            def shot(label):
                if output:
                    page.screenshot(path=str(output/f"template-{label}-{w}.png"))
            def replace(value):
                page.evaluate("v=>__F.preview_template_copy=v",value)
            try:
                page.goto((APP/"dist/index.html").as_uri()+"?page=saves")
                page.evaluate("()=>CTWLive.refresh()")
                page.locator(f'[data-live-slot="{slot}"]').click()
                page.locator('.snapshots [data-view="maps"]').click()
                page.select_option("#saved-file",first["file"])
                page.click("#saved-load")
                page.click("#saved-edit")
                page.wait_for_function("document.getElementById('mc-canvas')?.width>400")
                assert not page.evaluate("__calls.includes('get_template_copy_options')")
                el("template").click()
                el("search").wait_for()
                assert el("stage").is_disabled() and el("placement").is_visible()
                assert el("locations").is_hidden()
                el("files").select_option("portal.map")
                assert el("variant").is_visible() and el("stage").is_disabled()
                el("variant").select_option("18")
                assert el("stage").is_enabled()
                check_layout()
                shot("picker")
                el("scope").select_option("inner")
                assert not el("variant").input_value() and el("stage").is_disabled()
                el("match").uncheck()
                for file,n,label in [("portal_old.map",16,"左 2 · 中 4 · 右 2"),("portal_m.map",3,"右侧 3"),("ww_portal_01.map",4,"左 2 · 右 2")]:
                    el("files").select_option(file)
                    assert el("variant").is_visible() and el("stage").is_disabled()
                    assert el("variant").locator("option").count()==n+1
                    el("variant").select_option(str(n))
                    assert label in el("variant").locator("option:checked").inner_text()
                    assert el("stage").is_enabled() and el("accept").is_disabled()
                    assert "每组手选" in el("summary").inner_text()
                    check_layout()
                    if n==16:
                        shot("manual")
                el("files").select_option("unsupported.map")
                assert el("stage").is_disabled() and el("near").is_disabled()
                el("match").check()
                el("scope").select_option("both")
                el("search").fill("不存在的文件名")
                assert not el("files").input_value() and el("near").is_disabled()
                el("search").fill("拱门")
                el("files").select_option("arch.map")
                el("pick").click()
                el("canvas").click()
                assert int(el("x").input_value())>0 and int(el("y").input_value())>0
                for k,v in [("x",request["left"]),("y",request["top"])]:
                    el(k).fill(str(v))
                assert not page.evaluate("__calls.includes('preview_template_copy')")
                el("stage").click()
                wait("仅预览")
                page.wait_for_function("document.querySelector('#mc-display').innerText.includes('未加入草稿')")
                assert el("accept").is_enabled() and el("save").is_hidden()
                check_layout()
                assert "固定对象占 18 格" in el("status").inner_text()
                shot("preview")
                assert not el("locations").input_value() and el("locations").is_visible() and el("all").is_hidden()
                assert el("locations").locator("option").count()==4
                original=el("canvas").evaluate("c=>c.toDataURL()")
                el("locations").select_option("all")
                page.wait_for_function("v=>document.querySelector('#mc-canvas').toDataURL()!==v",arg=original)
                assert "同格未见固定对象" in el("point").inner_text()
                check_layout()
                shot("positions")
                el("locations").select_option("1")
                assert "监狱门" in el("point").inner_text() and "已有 2 个固定对象" in el("point").inner_text()
                el("original").click()
                assert el("locations").is_disabled() and "监狱门" not in el("point").inner_text()
                el("copy").click()
                assert el("locations").is_enabled() and "监狱门" in el("point").inner_text()
                el("locations").select_option("0")
                assert "主传送门" in el("point").inner_text() and "已有" not in el("point").inner_text()
                el("locations").select_option("")
                assert "主传送门" not in el("point").inner_text()
                el("see-inner").click()
                page.wait_for_function("document.querySelector('#mc-display').innerText.includes('内层')")
                el("x").fill("-1")
                assert el("accept").is_disabled() and el("stage").is_disabled()
                assert el("locations").is_hidden() and el("all").is_visible()
                el("x").fill(str(request["left"]))
                for change in [dict(name="伪造名称"),dict(added_front=23),dict(unchanged=1),dict(source=None)]:
                    wrong=copy.deepcopy(plan)
                    wrong["verified_placements"][0].update(change)
                    replace(wrong)
                    el("stage").click()
                    page.wait_for_function("document.querySelector('#mc-status').dataset.state==='error'")
                    assert el("accept").is_disabled() and el("history").locator("div").count()==0
                for change in [dict(objects_edited=1),dict(fixed_cells=-1),dict(fixed_cells=20001),
                               dict(fixed_cells=None),dict(object_conflicts=1),dict(object_conflicts=-1)]:
                    wrong=copy.deepcopy(plan)
                    wrong["placement"].update(change)
                    replace(wrong)
                    el("stage").click()
                    wait("已有分组不一致")
                    assert el("accept").is_disabled()
                m=plan["placement"]["object_locations"][0]
                for refs in ["bad",[dict(m,col=request["left"]+9)],[dict(m,serial=7)],[dict(m,present=-1)],
                             [m,m],[m,dict(m,id="gate",present=2)],[dict(m,id="<bad>")]]:
                    wrong=copy.deepcopy(plan)
                    wrong["placement"]["object_locations"]=refs
                    replace(wrong)
                    el("stage").click()
                    wait("模板对象")
                    assert el("accept").is_disabled() and el("locations").is_hidden()
                for refs in [None,[]]:
                    partial=copy.deepcopy(plan)
                    partial["placement"]["object_locations"]=refs
                    if refs is None:
                        partial["placement"]["object_skipped"]=None
                    replace(partial)
                    el("stage").click()
                    wait("仅预览")
                    assert el("locations").is_hidden() and el("accept").is_enabled()
                    assert ("位置未核实" in el("status").inner_text())==(refs is None)
                for info in [None,{},dict(invalid=-1),dict(outside=4096),dict(unselected=1),
                             dict(duplicate=1),dict(unknown=2),dict(invalid=1.5)]:
                    wrong=copy.deepcopy(plan)
                    if not info:
                        wrong["placement"]["object_skipped"]=info
                    else:
                        wrong["placement"]["object_skipped"].update(info)
                    replace(wrong)
                    el("stage").click()
                    wait("模板对象")
                    assert el("locations").is_hidden() and el("accept").is_disabled()
                partial=copy.deepcopy(plan)
                partial["placement"]["object_skipped"].update(invalid=1,outside=3,duplicate=2)
                replace(partial)
                el("stage").click()
                wait("坐标无效 1、越界 3、重复 2")
                assert not el("locations").input_value() and el("locations").is_visible()
                assert el("accept").is_enabled()
                el("locations").select_option("all")
                check_layout()
                shot("partial")
                issues=[
                    dict(record=1,id="statue",name="雕像",pixels=[-30,90],relative=None,reason="invalid"),
                    *[dict(record=i,id="door",name="门",pixels=[90,30+60*i],relative=None,reason="outside") for i in [2,3,4]],
                    *[dict(record=i,id="arch",name="拱门",pixels=[150,210],relative=[2,3],reason="duplicate") for i in [5,6]]]
                annotated=copy.deepcopy(partial)
                annotated["placement"]["object_issues"]=issues
                replace(annotated)
                el("stage").click()
                wait("仅预览")
                assert not el("locations").input_value()
                assert el("locations").locator("optgroup option").count()==6
                el("locations").select_option("issue-0")
                assert "原图第 1 条" in el("point").inner_text()
                assert "(-30, 90)" in el("point").inner_text() and "未映射" in el("point").inner_text()
                el("locations").select_option("issue-3")
                assert "布局外" in el("point").inner_text()
                el("locations").select_option("issue-4")
                assert "同名同格重复" in el("point").inner_text()
                assert f'({request["left"]+2}, {request["top"]+3})' in el("point").inner_text()
                el("original").click()
                assert "同名同格" not in el("point").inner_text()
                el("copy").click()
                assert "同名同格" in el("point").inner_text()
                check_layout()
                shot("duplicate")
                for index,change in [(0,dict(record=0)),(0,dict(relative=[0,0])),(2,dict(record=2)),
                        (1,dict(pixels=[None,70])),(5,dict(relative=[3,4])),(4,dict(relative=[8,2])),
                        (4,dict(reason="unknown")),(5,dict(id="portal"))]:
                    wrong=copy.deepcopy(annotated)
                    wrong["placement"]["object_issues"][index].update(change)
                    replace(wrong)
                    el("stage").click()
                    wait("模板对象")
                    assert el("accept").is_disabled() and el("locations").is_hidden()
                annotated["placement"]["object_locations"]=[]
                replace(annotated)
                el("stage").click()
                wait("仅预览")
                assert el("locations").is_visible() and el("locations").locator("option").count()==7
                el("locations").select_option("issue-5")
                assert "同名同格重复" in el("point").inner_text()
                partial["placement"]["object_locations"]=[]
                replace(partial)
                el("stage").click()
                wait("坐标无效 1、越界 3、重复 2")
                assert el("locations").is_hidden() and el("accept").is_enabled()
                replace(dict(ok=False,error="(7, 8) 有 2 个固定对象，未添加内层。可查找附近空位。"))
                el("stage").click()
                wait("2 个固定对象")
                assert el("accept").is_disabled() and el("stage").is_enabled()
                nearby=copy.deepcopy(plan)
                nearby["placement"]["request"].update(nearest=True,left=request["left"]-1)
                nearby["placement"].update(examined=3,object_conflicts=2)
                el("x").fill(str(request["left"]-1))
                replace(nearby)
                el("near").click()
                wait("跳过 2 个起点")
                assert el("accept").is_enabled() and int(el("x").input_value())==request["left"]
                check_layout()
                shot("near")
                el("x").fill(str(request["left"]+1))
                el("x").fill(str(request["left"]))
                wrong=copy.deepcopy(plan)
                wrong["changes"]["cells"][0][1]=plan["project"]["steps"][0]["target"]
                assert wrong["changes"]["cells"]!=plan["changes"]["cells"]
                replace(wrong)
                el("stage").click()
                wait("逐格重算")
                assert el("accept").is_disabled()
                replace(plan)
                el("stage").click()
                wait("仅预览")
                page.keyboard.press("Escape")
                assert el("editor").is_visible() and el("save").is_disabled() and not el("left").input_value()
                el("template").click()
                el("files").select_option("arch.map")
                el("stage").click()
                wait("仅预览")
                el("accept").click()
                wait("已加入 1 组放置")
                assert el("locations").is_hidden() and el("all").is_visible()
                assert el("save").is_enabled() and el("history").locator("div").count()==1
                shot("draft")
                el("undo").click()
                assert el("save").is_disabled()
                el("redo").click()
                wait("已加入 1 组放置")
                assert el("locations").is_hidden() and el("all").is_visible()
                assert page.evaluate("__callArgs.filter(c=>c.name==='preview_save_map_copy').at(-1).args.fill_groups")==[{"start":0,"count":5}]
                assert page.evaluate("__callArgs.filter(c=>c.name==='preview_save_map_copy').at(-1).args.placement_sources")==plan["project"]["placement_sources"]
                locate=el("history").locator("button[data-fill]")
                assert "双层拱门" in locate.inner_text()
                locate.click()
                wait("38/38 层")
                assert not el("left").input_value() and el("add").is_disabled()
                check_layout()
                el("undo").click()
                el("template").click()
                el("stage").click()
                wait("仅预览")
                el("cancel").click()
                assert el("redo").is_enabled() and el("save").is_disabled()
                assert not errors,errors
                print("template UI ok",w,h)
            except Exception:
                shot("failed")
                print("template UI errors",errors,page.locator("#mc-status").text_content(timeout=1000))
                raise
            finally:
                page.close()
        browser.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",type=Path)
    replay(capture(),parser.parse_args().output)
