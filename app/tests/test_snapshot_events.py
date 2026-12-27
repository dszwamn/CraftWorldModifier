"""Replay verified snapshot data and deliberately invalid responses in a headless UI."""
from pathlib import Path
import argparse
import json
import os

from rust_checks import run_sample
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def sample():
    if not os.environ.get("CTW_CHECK_SNAPSHOT_ID"):
        return None
    text = run_sample("save_snapshots::review::tests::configured_snapshot_review_and_rehearsal",
                      CTW_SNAPSHOT_REPLAY="1")
    raw = next(line for line in text.splitlines() if line.startswith("CTW_SNAPSHOT_REVIEW="))
    data = json.loads(raw.partition("=")[2])
    assert data["detail"]["fields"]["ok"], data["detail"]["fields"]
    # Preserve all results from the real, isolated comparison. Use the test catalog's profile.
    data["profile"] = "x"
    data["snapshot_id"] = "sample"
    return data


def local_samples():
    if not os.environ.get("CTW_CHECK_SAVE_GRIDS"):
        return []
    text = run_sample("save_structures::history::tests::configured_disk_pairs_use_the_exact_same_masks_in_both_files",
                      CTW_LOCAL_ROOM_REPLAY="1")
    return [json.loads(line.partition("=")[2]) for line in text.splitlines()
            if line.startswith("CTW_LOCAL_ROOMS=")]


def replay(browser, actual, local, width, height, scale, output):
    page = browser.new_page(viewport=dict(width=width, height=height), device_scale_factor=scale)
    page.set_default_timeout(6000)
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    f = fixtures()
    f["connection_status"].update(connected=True, pid=4077, read_only_build=27408575)
    f["list_save_snapshots"] = dict(ok=True, snapshots=[dict(
        snapshot_id="sample", kind="manual", created_at_ms=1700000010000, file_count=2, total_bytes=400000,
        names=["game1.sav", "info"])])
    events = dict(ok=True, before=5, after=5, unresolved=1, changes=[
        dict(key="bloodmoon_active", before=dict(kind="unset"), after=dict(kind="boolean", value=False)),
        dict(key="library_mana", before=None, after=dict(kind="integer", value=0)),
        dict(key="plant_growth_ratio", before=dict(kind="integer", value=1), after=dict(kind="float", value=1.0)),
        dict(key="lost", before=dict(kind="unsupported", value=5), after=None)])
    entry = dict(name="game1.sav", before="a"*64, after="b"*64,
                 before_size=105, after_size=95, state="changed")
    empty = dict(ok=True, before=1, after=1, changes=[])
    side = dict(registered=2, matches=1, candidates=0, moving=1, warning=None, outside=[])
    now = dict(side, registered=1, matches=0)
    obj = dict(id="portal", name="主传送门", col=1, row=1, before=[17], after=[],
               other_before=1, other_after=1, rooms_before=[0,1], rooms_after=[0],
               marker="unseen", elsewhere=1, other_use=dict(id="tree",col=3,row=1,serial=17,on_map=True))
    room = dict(label="portal.map · 组合 18",before_index=0,after_index=None,col=1,row=1,width=3,height=2,
                cells=2,total=3,unchanged=1,emptied=1,filled=0,replaced=1,
                layers=[[1,1,1,"rock",None],[2,1,0,"wood","rock"]],
                adjacent=[[1,1,0,"wood",None]],adjacent_total=1,objects=[obj],near_lost=0,near_gained=1,
                comparable=False,distant=1,distant_populated=12)
    rooms = dict(ok=True,read_only=True,can_delete=False,same_world_confirmed=False,ownership_confirmed=False,
                 before=side,after=now,width=230,height=100,rows=[room],local_only=False)
    diff = dict(id="portal",name="主传送门",col=1,row=1,on_map=True,moving=False,before=[17],after=[])
    add = dict(id="portal",name="主传送门",col=3,row=1,on_map=True,moving=False,before=[],after=[25])
    reuse = dict(id="tree",name="树",col=3,row=1,on_map=True,moving=False,before=[],after=[17])
    objects = dict(ok=True,before_count=3,after_count=4,added=2,removed=1,renumbered=0,
                   before_rooms=2,after_rooms=1,rooms_changed=True,rows=[diff,add,reuse])
    names=[dict(id="",title="空"),dict(id="rock",title="岩石"),dict(id="wood",title="木材")]
    grid = dict(ok=True,width=230,height=100,cells=[[231,2,1,0,0],[232,2,1,1,1],[2200,0,2,0,0]],names=names,front=2,inner=2)
    person=dict(serial=12,name="小麦")
    old=dict(name="林",female=False,index=5,custom="")
    other=dict(old,female=True,name="花")
    residents=dict(ok=True,before=3,after=3,matched=1,old_only=1,new_only=1,conflicts=1,changes=[
        dict(**person,kind="skill",key="miner",label="采矿",before=None,after=0),
        dict(**person,kind="skill",key="cook",label="烹饪",before=0,after=None),
        dict(**person,kind="equipment",key="helmet",label="头盔",before=dict(id="cap",title="铜帽"),after=None),
        dict(**person,kind="carried",key="ore",label="矿石",before=2,after=1),
        dict(kind="identity",serial=120,before=old,after=None),
        dict(kind="identity",serial=121,before=None,after=other),
        dict(kind="identity",serial=145,before=old,after=dict(other,custom="<b>花</b>",name="<b>花</b>"))])
    detail = dict(fields=events, inventory=empty, tech=empty, quests=empty,grid=grid,objects=objects,rooms=rooms,residents=residents)
    data = dict(ok=True, read_only=True, verified=True, origin_known=True, can_rehearse=True, same=False,
                profile="x", slot="slot2", snapshot_id="sample", revision="d"*64, files=[entry],
                file=entry["name"], maps=[entry["name"]], detail=detail)
    detail["basics"]=dict(ok=True,checked=16,unknown=1,matched=1,unmatched=0,changes=[
        dict(serial=0,name="",field="additional_dwarfs",before=0,after=3),
        dict(serial=0,name="",field="xp",before=20,after=30)])
    f["compare_save_snapshot"] = data
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    L = page.locator

    def load(report, bad=False):
        page.evaluate("r=>__F.compare_save_snapshot=r",report)
        if not L("#snapshot-review").count():
            L('[data-v2="compare-snapshot"]').click()
        else:
            L("#sr-refresh").click()
        page.wait_for_selector("#sr-refresh:enabled")
        if bad:
            assert L("#sr-rehearse").is_disabled()
            assert L("#sr-message").get_attribute("data-tone") == "error"
            assert not L("#sr-scroll td").count()
        else:
            assert not L("#sr-rehearse").is_disabled(), L("#sr-message").inner_text()
            L('[data-sr="fields"]').click()

    def check_layout(label):
        issues = page.evaluate("""()=>Array.from(document.querySelectorAll(
              '.dialog,#snapshot-review,#snapshot-review .sr-row,#snapshot-review .segmented,#snapshot-review button,#sr-scroll'))
            .filter(e=>e.clientWidth && (e.scrollWidth>e.clientWidth+1 ||
              (e.id!=='sr-scroll' && e.scrollHeight>e.clientHeight+1)))
            .map(e=>[e.id||e.className,e.scrollWidth,e.clientWidth,e.scrollHeight,e.clientHeight])""")
        if output:
            page.screenshot(path=str(output / f"snapshot-{label}-{width}.png"))
        assert not issues, (width, label, issues)
        assert not errors, errors

    try:
        page.goto((APP / "dist/index.html").as_uri()+"?page=saves")
        page.evaluate("()=>CTWLive.refresh()")
        L('[data-live-slot="0"]').click()
        L('[data-snapshot-id="sample"]').click()
        if actual:
            load(actual)
            count=len(actual["detail"]["fields"]["changes"])
            assert L('[data-sr="fields"]').inner_text()==f"事件 {count}"
            if count:
                assert L("#sr-scroll tbody tr").count()==min(count,80)
                for entry_actual in actual["detail"]["fields"]["changes"][:80]:
                    assert entry_actual["key"] in L("#sr-scroll").inner_text()
            check_layout("world")
            reference = actual["detail"]["rooms"]
            assert reference["ok"] and reference["rows"], reference.get("error")
            L('[data-sr="rooms"]').click()
            assert L(".sd-room").count()==len(reference["rows"]) and not L(".sd-room[open]").count()
            for i,desc in enumerate(reference["rows"]):
                card=L(".sd-room").nth(i)
                assert desc["label"] in card.inner_text()
                card.locator("summary").click()
                for anchor in desc["objects"]:
                    assert anchor["id"] in card.inner_text()
                if i==0:
                    check_layout("disk-structure")
                card.locator("summary").click()
        for i,partial in enumerate(local):
            load(dict(data,detail=dict(detail,**partial)))
            L('[data-sr="rooms"]').click()
            view=partial["rooms"]
            assert view["local_only"] and all(not r["comparable"] for r in view["rows"])
            assert "仅核对图内" in L("#sr-summary").inner_text()
            assert L(".sd-room").count()==min(len(view["rows"]),80)
            for side_name in ("before","after"):
                for off in view[side_name]["outside"]:
                    L("#sr-query").fill(f'{off["col"]}，-1')
                    assert off["id"] in L(".sd-outside").first.inner_text()
                    assert "#"+str(off["serial"]) in L("#sr-scroll").inner_text()
            L("#sr-query").fill("")
            check_layout(f"local-disk-{i}")
        load(data)
        assert L('#sr-scroll tbody tr').count()==4
        assert all(s in L("#sr-scroll").inner_text() for s in
                   ["未赋值","开关 · 否","整数 · 0","无记录","整数 · 1","小数 · 1","未解析 · 类型 5"])
        assert "另有 1 项" in L("#sr-summary").inner_text()
        check_layout("changes")
        L('[data-sr="basics"]').click()
        assert all(s in L("#sr-scroll").inner_text() for s in ["额外人口","累计经验"])
        L('[data-sr="residents"]').click()
        assert "资料相符 1 人" in L("#sr-summary").inner_text()
        assert "同号资料不同 1 人" in L("#sr-summary").inner_text()
        assert all(s in L("#sr-scroll").inner_text() for s in
                   ["无此技能","铜帽","空槽","2 件","仅快照","仅当前存档","<b>花</b>","资料不同，未逐项比较"])
        assert L("#sr-scroll tbody b").count()==0
        assert L("#sr-scroll tbody tr").nth(0).locator("td").all_inner_texts()[2:]==["无此技能","0"]
        assert L("#sr-scroll tbody tr").nth(1).locator("td").all_inner_texts()[2:]==["0","无此技能"]
        check_layout("residents")
        for term,total in [("#12",4),("小麦",4),("CAP",1),("随身物品",1),("采矿",1),("林",2),("无此技能",2)]:
            L("#sr-query").fill(term)
            assert L("#sr-scroll tbody tr").count()==total,term
        for problem in [dict(residents,matched=3),dict(residents,changes=residents["changes"]*2),
                        dict(residents,changes=[dict(residents["changes"][0],serial=145)]+residents["changes"][1:]),
                        dict(residents,changes=[dict(residents["changes"][0],before=0)]+residents["changes"][1:])]:
            load(dict(data,detail=dict(detail,residents=problem)),bad=True)
        load(dict(data,detail=dict(detail,residents=dict(ok=False,error="前一份存档的居民表不可读"))))
        L('[data-sr="residents"]').click()
        assert "不可读" in L("#sr-summary").inner_text() and not L("#sr-scroll tbody tr").count()
        load(data)
        for term in ["未赋值","血月","BLOODMOON_ACTIVE"]:
            L("#sr-query").fill(term)
            assert L("#sr-scroll tbody tr").count()==1 and "血月" in L("#sr-scroll").inner_text()
        L('[data-sr="inventory"]').click()
        assert not L("#sr-query").input_value()
        L('[data-sr="rooms"]').click()
        assert L(".sd-room").count()==1 and not L(".sd-room[open]").count()
        assert "未确认归属" in L("#sr-summary").inner_text()
        L(".sd-room summary").click()
        assert all(k in L(".sd-room").inner_text() for k in
                   ["变空 1","替换 1","原位同号 0","主传送门","#17 → 无","同格其他 1 → 1",
                    "岩石 → 空","登记重叠","木材 → 岩石","异位同类增加","未计入模板","另侧同号"])
        assert not L(".sd-room button").count()
        check_layout("room-residual")
        for query in ("主传送门","1，1 内层","portal.map","岩石","#17"):
            L("#sr-query").fill(query)
            assert L(".sd-room").count()==1 and not L(".sd-room[open]").count()
        L("#sr-query").fill("no_match_here")
        assert L(".sd-room").count()==0
        for wrong in [dict(rooms,can_delete=True),dict(rooms,ownership_confirmed=True),
               dict(rooms,rows=[room,room]),dict(rooms,before=dict(side,matches=2)),
               dict(rooms,rows=[dict(room,total=4)]),dict(rooms,rows=[dict(room,after_index=0)]),
               dict(rooms,rows=[dict(room,objects=[dict(obj,before=[42])])]),
               dict(rooms,rows=[dict(room,layers=[[1,1,1,"wood",None],room["layers"][1]])]),
               dict(rooms,rows=[dict(room,adjacent=[[1,1,1,"rock",None]])]),
               dict(rooms,rows=[dict(room,objects=[dict(obj,rooms_before=[1])])])]:
            load(dict(data,detail=dict(detail,rooms=wrong)),True)
        camp=dict(id="frostling_camp",name="冰蜥营地",col=3,row=-1,on_map=False,moving=False,serial=17)
        last_camp=dict(camp,before=[],after=[17])
        last_camp.pop("serial")
        side_camp=dict(now,outside=[camp])
        room_camp=dict(room,distant=0,objects=[dict(obj,other_use=camp)])
        local_view=dict(rooms,local_only=True,after=side_camp,rows=[room_camp])
        obj_view=dict(objects,rows=[diff,add,last_camp])
        def view_camp(v,bad=False,delta=obj_view):
            load(dict(data,detail=dict(detail,rooms=v,objects=delta)),bad)
        view_camp(local_view)
        L('[data-sr="rooms"]').click()
        assert "仅核对图内" in L("#sr-summary").inner_text() and "图外记录 0 → 1" in L("#sr-summary").inner_text()
        assert "冰蜥营地 (3, -1)" in L(".sd-outside").inner_text()
        L(".sd-room summary").click()
        assert "另侧同号 图外" in L(".sd-room").inner_text()
        assert "不判断全图可比性" in L(".sd-room").inner_text()
        check_layout("local-rooms")
        for query in ("冰蜥营地","3，-1","图外","#17"):
            L("#sr-query").fill(query)
            assert L(".sd-outside").count()==1
        for wrong in [dict(local_view,local_only=False),dict(local_view,rows=[dict(room_camp,comparable=True)]),
                      dict(local_view,rows=[room]),dict(local_view,after=now),
                      dict(local_view,after=dict(now,outside=[camp,camp])),
                      dict(local_view,rows=[dict(room_camp,objects=[dict(obj,other_use=None)])])]:
            view_camp(wrong,True)
        for change in [dict(row=0),dict(row=-2),dict(col=-1),dict(col=230),dict(on_map=True),
                       dict(id="portal"),dict(serial=25),dict(serial=0),dict(moving=True)]:
            view_camp(dict(local_view,after=dict(now,outside=[dict(camp,**change)])),True)
        view_camp(local_view,True,objects)
        # An unchanged record must remain visible even if neither side has a matched room.
        no_rooms=dict(local_view,rows=[],before=dict(side_camp,registered=2))
        view_camp(no_rooms,False,dict(objects,after_count=3,removed=0,added=0,rows=[]))
        L('[data-sr="rooms"]').click()
        assert not L(".sd-room").count() and "#17 → #17" in L(".sd-outside").inner_text()
        load(dict(data,detail=dict(detail,rooms=dict(ok=False,error="未找到模板"))))
        L('[data-sr="rooms"]').click()
        assert "未找到模板" in L("#sr-summary").inner_text()
        L('[data-sr="fields"]').click()
        assert "世界事件" in L("#sr-summary").inner_text()
        for item in [dict(data,profile="other"),dict(data,origin_known=None),dict(data,files=[entry,entry]),
                     dict(data,files=[dict(entry,before="bad")]),dict(data,can_rehearse=False),
                     dict(data,files=[dict(entry,state="same")]),dict(data,maps=["game2.sav"]),
                     dict(data,files=[dict(entry,name="wrong.sav")]),dict(data,files=[dict(entry,after_size=-1)])]:
            load(item,True)
        for fields in [None,dict(events,unresolved=3),dict(events,after=4),dict(events,changes=events["changes"]*2),
                       dict(events,changes=[dict(key="test",before=None,after=None)]),
                       dict(events,changes=[dict(key="bad key",before=dict(kind="unset"),after=dict(kind="integer",value=0))])]:
            load(dict(data,detail=dict(detail,fields=fields)),True)
        load(dict(data,detail=dict(detail,fields=dict(ok=False,error="缺少世界字段"))))
        assert "缺少世界字段" in L("#sr-summary").inner_text()
        assert not L("#sr-scroll tbody tr").count()
        L('[data-sr="files"]').click()
        assert "game1.sav" in L("#sr-scroll").inner_text()
        page.evaluate("__defer.compare_save_snapshot=true")
        L("#sr-refresh").click()
        page.wait_for_function("__pending.compare_save_snapshot?.length===1")
        assert L("#sr-rehearse").is_disabled() and not L("#sr-scroll tbody tr").count()
        L('.dialog-head [data-action="close-dialog"]').click()
        page.evaluate("()=>{__defer.compare_save_snapshot=false;__pending.compare_save_snapshot.shift().resolve(__F.compare_save_snapshot)}")
        assert not L("#snapshot-review").count()
        assert not page.evaluate("__calls.some(n=>/restore_save|prepare_save_restore|rehearse_save_snapshot|backup_save_slot/.test(n))")
        load(data)
        keep=dict(slot="slot2",snapshot_id="sample",ok=True,read_only=True,origin_known=True,retained=True,
                  rehearsal_only=True,loaded_in_game=False,format="ctw-snapshot-pair/1",revision="a"*64,restored=1,returned=1,bytes=200)
        status=dict(ok=True,read_only=True,profile="x",slot="slot2",snapshot_id="sample",revision=data["revision"],
                    rehearsal_only=True,restored=1,returned=1)
        def attempt(value, opt=True):
            page.evaluate("v=>__F.rehearse_save_snapshot=v",value)
            assert not L("#sr-retain").is_checked()
            if opt:
                L("#sr-retain").check()
            L("#sr-rehearse").click()
            page.wait_for_function("()=>!document.querySelector('#sr-refresh').disabled")
            assert page.evaluate("__callArgs.filter(c=>c.name==='rehearse_save_snapshot').at(-1).args")==dict(
                profile="x",slot="slot2",snapshot_id="sample",revision=data["revision"],retain=opt)
        attempt(status,False)
        assert "临时副本恢复" in L("#sr-message").inner_text()
        for bad in [dict(keep,loaded_in_game=True),dict(keep,revision="x"),dict(keep,bytes=199),dict(keep,returned=2),
                    dict(keep,slot="slot3"),dict(keep,origin_known=False),dict(keep,rehearsal_only=False)]:
            attempt(dict(status,archive=dict(bad,path="test")))
            assert L("#sr-message").get_attribute("data-tone")=="error" and L("#sr-rehearse").is_disabled()
            load(data)
        attempt(dict(status,archive=dict(keep,path="D:/long/path/"+"文件夹"*28+"/save_projects/snapshot-pair-001")))
        assert "snapshot-pair-001" in L("#sr-message").inner_text() and not L("#sr-retain").is_checked()
        check_layout("retained")
        L('.dialog-head [data-action="close-dialog"]').click()
        L('[data-retained-project]').click()
        page.evaluate("v=>__F.open_retained_project=v",keep)
        archived=dict(data,**keep,profile=None,can_rehearse=False)
        page.evaluate("v=>__F.review_retained_snapshot=v",archived)
        active_count=page.evaluate("__calls.filter(n=>n==='compare_save_snapshot').length")
        L("#sp-choose").click()
        page.wait_for_selector("#sr-refresh:enabled")
        assert "恢复副本" in L("#sr-scroll").inner_text() and "回退副本" in L("#sr-scroll").inner_text()
        assert not L("#sr-retain, #sr-rehearse, #restore-phrase, [data-save-confirm]").count()
        L('[data-sr="grid"]').click()
        assert "回退前景" in L("#sr-scroll").inner_text()
        check_layout("reopened")
        for bad in [dict(archived,profile="x"),dict(archived,can_rehearse=True),dict(archived,bytes=185),
                    dict(archived,revision="b"*64),dict(archived,restored=2),dict(archived,loaded_in_game=True)]:
            page.evaluate("v=>__F.review_retained_snapshot=v",bad)
            L("#sr-refresh").click()
            page.wait_for_selector("#sr-refresh:enabled")
            assert L("#sr-message").get_attribute("data-tone")=="error" and not L("#sr-scroll td").count()
        assert active_count==page.evaluate("__calls.filter(n=>n==='compare_save_snapshot').length")
        assert not page.evaluate("__calls.some(n=>/restore_save|prepare_save_restore|backup_save_slot/.test(n))")
        assert not errors, errors
        print("OK",width,height,scale,"snapshot field checks", "disk replay",actual is not None)
    finally:
        page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    out=parser.parse_args().output
    if out:
        out.mkdir(exist_ok=True,parents=True)
    actual=sample()
    local=local_samples()
    print("Local room comparisons from disk:",len(local))
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        for w,h,scale in [(1280,760,1),(1100,680,1.5),(1600,1000,1.25)]:
            replay(browser,actual,local,w,h,scale,out)
        browser.close()
