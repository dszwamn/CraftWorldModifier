"""Drive the structure UI with a synthetic world pair and Rust's comparison code. Offline only."""
import argparse
import json
from rust_checks import run_sample
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def recorded():
    text = run_sample("structure_sites::tests::synthetic_room_ui_reports",
                      CTW_UI_FIXTURES="1")
    rows = {line.split("=",1)[0]:json.loads(line.split("=",1)[1]) for line in text.splitlines()
            if line.startswith(("CTW_ROOM=","CTW_GENERATION=","CTW_FOLLOW=","CTW_LATEST=","CTW_PAIR="))}
    return rows["CTW_ROOM"], rows["CTW_GENERATION"], rows["CTW_FOLLOW"], rows["CTW_LATEST"], rows["CTW_PAIR"]


def check(browser, output, room, report, follow, latest, pair, w, h):
    f=fixtures()
    f["connection_status"].update(pid=789,read_only_build=27313933)
    for cmd in ("read_basics","read_gold","read_time","map_scan"):
        f[cmd]["pid"]=789
    key="a"*64
    scan=f["scan_map_structures"]
    scan.update(count=0,structures=[],map_width=230,map_height=100,empty_records=[],signature="before")
    after=dict(scan,signature="after",count=2,structures=[dict(room,review_key=key)])
    before=dict(ok=True,read_only=True,can_delete=False,pid=789,signature="before",info=report["before"],
                path="temporary/"+"s"*170+"/world-baseline.json",token="chosen")
    review=dict(report,archived=False,pid=789,signature="after",token="chosen",review_key=key)
    ready=dict(ok=True,revision=report["revision"],path="temporary/output.json",read_only=True,can_delete=False)
    f.update(export_world_baseline=before,compare_room_generation=review,
             export_room_generation=ready,read_room_generation=report)
    errors=[]
    page=browser.new_page(viewport={"width":w,"height":h})
    page.set_default_timeout(6200)
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    page.on("pageerror",lambda e: errors.append(str(e)))
    L=page.locator

    def update(key,v):
        page.evaluate("([k,v])=>__F[k]=v",[key,v])

    def last(key):
        return page.evaluate("k=>__callArgs.filter(r=>r.name===k).at(-1)?.args",key)

    def close():
        page.click('.dialog-head [data-action="close-dialog"]')

    def verify(name):
        if output:
            page.screenshot(path=str(output/(name+"-"+str(w)+".png")))
        issues=page.evaluate("""()=>Array.from(document.querySelectorAll('.dialog,.dialog .btn,.dialog .room-actions'))
            .filter(e=>e.clientWidth>0 && (e.clientWidth+1<e.scrollWidth||e.clientHeight+1<e.scrollHeight))
            .map(e=>[e.className,e.clientWidth,e.scrollWidth,e.clientHeight,e.scrollHeight])""")
        assert not issues, (name,w,issues)

    document=json.dumps(pair,ensure_ascii=False,separators=(",",":"))
    recent=json.dumps(latest,ensure_ascii=False,separators=(",",":"))
    def recheck():
        L("[data-rf-file]").set_input_files(dict(name="later.json",mimeType="application/json",buffer=recent.encode()))

    def upload():
        with page.expect_file_chooser() as fc:
            page.click("[data-room-archive]")
        fc.value.set_files(dict(name="pair.json",mimeType="application/json",buffer=document.encode()))

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=map")
        page.evaluate("async()=>{navigate('map','structures');await CTWLive.refresh()}")
        assert L("[data-room-archive]").is_visible() and not L(".room-history").count()
        page.click('[data-v2="scan-structures"]')
        page.wait_for_selector("[data-world-baseline]")
        assert not L("[data-room-index],[data-room-export],[data-room-generation]").count()
        update("export_world_baseline",dict(before,pid=888))
        page.click("[data-world-baseline]")
        assert "不符" in L("[data-room-message]").inner_text()
        update("export_world_baseline",before)
        page.click("[data-world-baseline]")
        assert last("export_world_baseline")==dict(pid=789,signature="before")
        assert "已保存全图" in L("[data-room-message]").inner_text()
        verify("empty-capture")
        close()
        update("scan_map_structures",after)
        page.click('[data-v2="scan-structures"]')
        page.click("[data-room-index]")
        page.wait_for_selector("[data-room-generation]")
        assert L("[data-room-last]").is_hidden() and not L(".room-history").count()
        verify("matched-selection")
        page.click("[data-room-generation]")
        assert L("[data-world-last]").is_visible() and not last("compare_room_generation")
        verify("world-chooser")
        for bad in (dict(review,signature="before"),dict(review,review_key="b"*64),
                    dict(review,before=dict(report["before"],sha256="b"*64)),
                    dict(review,changes=dict(review["changes"],added=999)),
                    dict(review,same_world_confirmed=True),dict(review,can_delete=True)):
            update("compare_room_generation",bad)
            page.click("[data-world-last]")
            assert "不一致" in L("[data-world-note]").inner_text() and not L(".room-history").count()
        update("compare_room_generation",review)
        page.click("[data-world-last]")
        page.wait_for_selector(".room-history canvas")
        assert last("compare_room_generation")==dict(token="chosen",document=None,review_key=key)
        copy=L(".room-history").inner_text()
        assert "从空新增 267" in copy and "新增 2" in copy and "仍差 2 层、1 个对象" in copy
        c=report["changes"]
        layer=c["layers"][0]
        canvas=L(".room-history canvas")
        box=canvas.bounding_box()
        pos=layer[0]
        page.mouse.move(box["x"]+box["width"]*(pos%18+.5)/18,box["y"]+box["height"]*(pos//18+.5)/14)
        assert "空 → "+c["after_materials"][str(layer[3])] in L("[data-room-coordinate]").inner_text()
        page.mouse.move(box["x"]+box["width"]*12.5/18,box["y"]+box["height"]*8.5/14)
        assert "新增 主传送门" in L("[data-room-coordinate]").inner_text()
        verify("generation")
        update("export_room_generation",dict(ready,revision="9"*64))
        page.click("[data-room-pair-export]")
        assert "不一致" in L("[data-room-pair-note]").inner_text()
        update("export_room_generation",ready)
        page.click("[data-room-pair-export]")
        assert last("export_room_generation")==dict(revision=report["revision"])
        assert L("[data-room-pair-export]").is_disabled() and "output.json" in L("[data-room-pair-note]").inner_text()
        page.click("[data-room-return]")
        page.click("[data-room-generation]")
        page.evaluate("__defer.compare_room_generation=true")
        L("[data-world-input]").set_input_files(dict(name="world.json",mimeType="application/json",buffer=b"{}"))
        page.wait_for_function("()=>__pending.compare_room_generation?.length===1")
        assert last("compare_room_generation")==dict(review_key=key,token=None,document="{}")
        page.click("[data-room-return]")
        page.evaluate("__pending.compare_room_generation.shift().resolve(__F.compare_room_generation)")
        page.wait_for_selector("[data-room-generation]")
        assert not L(".room-history").count()
        close()
        page.evaluate("async()=>{__F.connection_status={connected:false};await CTWLive.refresh()}")
        calls=page.evaluate("__calls.length")
        update("read_room_generation",dict(report,pid=789))
        upload()
        page.wait_for_function("()=>document.querySelector('#pair-load')?.innerText.includes('不一致')")
        close()
        update("read_room_generation",report)
        upload()
        page.wait_for_selector(".room-history canvas")
        assert "离线重算" in L(".room-history").inner_text()
        assert not L("[data-room-pair-export],[data-room-return]").count()
        assert last("read_room_generation")==dict(document=document)
        assert not set(page.evaluate("__calls.slice("+str(calls)+")")).intersection({
            "export_room_baseline","export_world_baseline","export_room_generation","scan_map_structures","compare_room_generation"})
        assert not set(page.evaluate("__calls")).intersection({
            "delete_structure_complete","delete_special_entities_in_cells","place_structure","spawn_special_entities"})
        verify("generation-offline")
        assert L("[data-rf-choose]").is_visible() and not last("review_room_follow_up")
        for bad in (dict(follow,can_delete=True),dict(follow,distant_limit=-1),
                    dict(follow,revision="7"*64),dict(follow,latest=dict(follow["latest"],sha256="3"*64)),
                    dict(follow,check=dict(follow["check"],retained=20)),
                    dict(follow,check=dict(follow["check"],added_objects=[]))):
            update("review_room_follow_up",bad)
            recheck()
            page.wait_for_function("()=>document.querySelector('[data-room-pair-note]')?.innerText.includes('不一致')")
            assert not L("#room-follow").count()
        update("review_room_follow_up",follow)
        recheck()
        page.wait_for_selector("#room-follow")
        assert last("review_room_follow_up")==dict(document=document,latest=recent)
        assert "1 仍在" in L(".rf-summary").inner_text() and "266 清空" in L(".rf-summary").inner_text()
        assert L("#rf-state").input_value()=="issues" and L("[data-rf-kind]").count()==2
        assert L('[data-rf-kind="remain"]').count()==2
        assert "同名同格仍在" in L(".rf-table").inner_text() and "同材质仍在" in L(".rf-table").inner_text()
        verify("generation-follow")
        L("#rf-type").select_option("object")
        assert L("[data-rf-kind]").count()==1
        L("#rf-state").select_option("all")
        assert L("[data-rf-kind]").count()==2
        L("#rf-search").fill("原位未见")
        assert L("[data-rf-kind]").count()==1
        L("#rf-search").fill("")
        L("#rf-type").select_option("layer")
        assert L("[data-rf-kind]").count()==50 and "267 项" in L("#rf-count").inner_text()
        page.click("#rf-next")
        assert "51–100" in L("#rf-count").inner_text()
        verify("generation-follow-layers")
        L("#rf-state").select_option("gone")
        assert L("#rf-prev").is_disabled() and "266 项" in L("#rf-count").inner_text()
        L("#rf-state").select_option("protected")
        assert L(".rf-empty").is_visible()
        page.click("[data-rf-back]")
        assert L(".room-history").is_visible() and L("[data-rf-choose]").is_enabled()
        page.evaluate("__defer.review_room_follow_up=true")
        recheck()
        page.wait_for_function("()=>__pending.review_room_follow_up?.length===1")
        close()
        page.evaluate("__pending.review_room_follow_up.shift().resolve(__F.review_room_follow_up)")
        assert not L("#room-follow").count()
        assert not set(page.evaluate("__calls.slice("+str(calls)+")")).intersection({
            "export_room_baseline","export_world_baseline","export_room_generation","scan_map_structures","compare_room_generation",
            "delete_structure_complete","delete_special_entities_in_cells","place_structure","spawn_special_entities"})
        assert not errors, errors
        print("OK",w,h,"172 cells, 267 layers, 2 anchors, 2 other layers + 1 tree retained, 1 layer + 1 object in synthetic follow-up")
    except Exception:
        if output:
            page.screenshot(path=str(output/"generation-failed.png"))
        print(errors,str(L(".dialog").all_inner_texts())[:400])
        raise
    finally:
        page.close()


if __name__ == "__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--output",type=Path)
    output=p.parse_args().output
    if output:
        output.mkdir(parents=True,exist_ok=True)
    room,replay,follow,latest,pair=recorded()
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=CHROME,headless=True)
        for width,height in [(1280,760),(1600,1000)]:
            check(browser,output,room,replay,follow,latest,pair,width,height)
        browser.close()
