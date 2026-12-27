"""Offline browser checks for the planning and disk quest dialogs. No real game I/O."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright

NAME = "d"*64
REV = "a"*64
STAMP = "b"*64
BUILD = 27594712
LEGACY = 27408575


class LayoutFailure(AssertionError):
    """布局问题保留非零退出状态，同时让后面的独立功能继续完成回归。"""


def sample():
    f = fixtures()
    f["connection_status"].update(build=BUILD, writable=True, read_only_build=None)
    row = f["read_dwarves"]["dwarves"][0]
    row.update(name_key=NAME, native_name=row["name"])
    base = dict(ok=True, pid=123, read_only=True)
    slots = [dict(key=str(i), title=name, current=None, unavailable=i == 7, **{"class":str(i)})
             for i, name in enumerate("头盔 护甲 鞋子 主手 副手 饰品 工具 背包".split())]
    items = {"hat":dict(id="hat", name="<帽子>", **{"class":"0"}),
             "armor":dict(id="armor", name="衣服", **{"class":"1"})}
    options = [[str(i), "技能 "+str(i)] for i in range(14)]
    frame = dict(slots=slots, items=items, skills={str(i): i+1 for i in range(12)}, unresolved=1)
    f["read_resident_plan"] = dict(base, name_key=NAME, stamp=STAMP, frame=frame, skill_options=options)
    changes = [dict(id="0", section="skill", op="remove", before=1, after=None, title="技能 0"),
               dict(id="12", section="skill", op="add", before=None, after=0, title="技能 12"),
               dict(id="0", section="equipment", op="equip", title="头盔", before=None, after="hat", to_name="<帽子>")]
    plan = dict(skills=[["0", None],["12", 0]], equipment=[["0","hat"]])
    hat = dict(id="hat",available=0,take_off=0,put_on=1,reuse=0,need=1,missing=1,remaining=None)
    rehearsal = dict(scope="resident_copy",restored=True,skills_before=12,skills_after=12,
                     occupied_before=0,occupied_after=1,stock=[hat])
    review = dict(base, name_key=NAME, stamp=STAMP, executed=False, revision=REV, plan=plan,
                  changes=changes,rehearsal=rehearsal)
    f.update(preview_resident_plan=review, export_resident_plan=dict(review, path="test/plan.json"))
    slot=f["get_save_manager_catalog"]["slots"][0]
    first=slot["files"][0]
    slot["files"].extend([dict(first,name="game1.sav.bak"),dict(first,name="game2.sav")])
    f["get_save_manager_catalog"]["slots"].append(dict(slot,profile="y"))
    r=dict(title="采集 <img src=a>",description="任务说明",tech="basic",source="matched",
           requirements=[dict(kind="collect")],experience=20,rewards=[dict(id="wood",name="木材",count=2)],
           listed=True, progress="0 / 1")
    rows=[dict(r,id="quest_"+str(i),position=i+1) for i in range(20)]
    rows.append(dict(r,id="t",title="研究",listed=False,position=None,source="technology",progress=""))
    rows[1].update(title="隧道",requirements=[dict(kind="dig_tunnel",points=4,goal=3,
       tunnel=dict(unique=3,horizontal=2,vertical=2,first_points=[[1,0],[1,1],[2,1]],digest=STAMP))],progress="记录 4 个坐标，连续目标 3")
    rows[2].update(title="保卫家园",requirements=[dict(kind="kill",targets=[35850])],progress="3 / 10",
                   definition=dict(source="<本体>",targets=[dict(kind="kill",index=0,field="creatures",items=[
                       dict(id="skeleton",title="骷髅"),dict(id="x",title="<img src=x>")])]))
    rows[7].update(definition=dict(source="演练",targets=[dict(kind="collect",index=0,field="resources",
                     items=[dict(id="wood",title="木材")])]))
    rows[8].update(definition=dict(source="错误",targets=[dict(kind="kill",index=0,field="creatures",
                     items=[dict(id="wrong",title="不可直接套用")])]))
    rows[3].update(title="研究 · 照明",source="technology",requirements=[dict(kind="technology",research=[1,2])],
                   research=dict(status="matched",state=1,progress=.4125,id="basic"),progress="")
    aligned = dict(source="data/<img src=a>_techtree.csv",id="basic",csv=[0,2],slot=[1,2],library="library_mana",
                   ordinary_nodes=58,task_count=2,named_state=1)
    rows[-1].update(requirements=[dict(kind="technology",research=[0,2])],research=dict(status="mismatch",other="<img src=a>",named_position=[1,2],alignment=aligned))
    journal=dict(rows=rows, known=19, count=21, listed=20, technology=2, conflicts=0, definitions=21,
                 evidence=dict(linked=1,unresolved=1,kills=1,tunnels=1),
                 missing=[dict(id="absent",title="未发现")], catalog_errors=[])
    backup=dict(ok=True, changes=[dict(id="quest_0",before=dict(rows[0],position=3),after=rows[0]),
                                  dict(id="t",before=None,after=rows[-1])])
    fields=dict(ok=True,count=5,unset=1,unsupported=0,rows=[
        dict(key="has_pandora_chest",entry=dict(kind="boolean",value=True)),
        dict(key="has_pandora_event",entry=dict(kind="boolean",value=False)),
        dict(key="additional_dwarfs",entry=dict(kind="integer",value=0)),
        dict(key="bloodmoon_active",entry=dict(kind="unset")),
        dict(key="plant_growth_ratio",entry=dict(kind="float",value=0.3))])
    backup["fields"]=dict(fields,rows=fields["rows"][:3]+[dict(key="removed",entry=dict(kind="unset"))]+
                          [dict(key="plant_growth_ratio",entry=dict(kind="float",value=1))])
    f["get_live_world_fields"]=dict(base,live=True,build=BUILD,signature="FED:230x100:13800.0x6000.0",
        width=230,height=100,captured_ms=1797385400000,fields=fields)
    f["get_save_quest_log"]=dict(ok=True,read_only=True,live=False,profile="x",slot=slot["slot"],fields=fields,
                                 file=first["name"],size=first["size"],modified_ms=first["modified_ms"],
                                 sha256=REV,journal=journal,backup=backup)
    live_rows=[dict(r,marked_read=False,marked_done=False,pending_position=None) for r in rows]
    live_rows[0].update(marked_read=True,marked_done=True)
    live_rows[-1]["pending_position"]=1
    live_rows.append(dict(live_rows[2],id="other",listed=False,position=None,title="未激活"))
    f["get_live_quest_log"]=dict(base,live=True,build=BUILD,signature="FED:230x100:13800.0x6000.0",
        width=230,height=100,captured_ms=1797385400000,reward_claimed=None,
        journal=dict(journal,count=22,known=20,pending=1,rows=live_rows,evidence=dict(journal["evidence"],kills=2)))
    f["get_world_diagnostics"]=dict(ok=True,tasks=dict(definitions=[dict(id="a",title="本地任务",
                                     source="本体",description="说明",requirements=[],rewards=[])],errors=[]))
    return f


def replay(browser, output, w, h, scale):
    f = sample()
    errors = []
    layout_errors = []
    page=browser.new_page(offline=True, viewport={"width":w,"height":h}, device_scale_factor=scale)
    page.set_default_timeout(5500)
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    L=page.locator

    def set_result(key, value):
        page.evaluate("([k,v])=>__F[k]=v",[key,value])

    def last(key):
        return page.evaluate("k=>__callArgs.filter(r=>r.name===k).at(-1)?.args",key)

    def population_calls():
        return page.evaluate("""()=>__calls.filter(k=>['set_dwarf_population_cap',
            'release_dwarf_population_cap','change_population_plan'].includes(k))""")

    def fit(name):
        if output:
            page.screenshot(path=str(output/(name+"-"+str(w)+".png")),scale="css")
        overflow=page.evaluate("""()=>Array.from(document.querySelectorAll(
            '.dialog,.dialog .btn,.dialog .rp-line,.dialog .ql-actions,.dialog .pp-actions,.worker-actions,.worker-actions .btn'))
            .filter(e=>e.clientWidth && (e.clientWidth+1<e.scrollWidth||e.clientHeight+1<e.scrollHeight))
            .map(e=>[e.id||e.className,e.clientWidth,e.scrollWidth,e.clientHeight,e.scrollHeight])""")
        if overflow:
            layout_errors.append((name, overflow))

    def close():
        page.click('.dialog-head [data-action="close-dialog"]')

    def wait(prefix, text):
        page.wait_for_function("([p,t])=>document.querySelector('#'+p+'-status')?.textContent.includes(t)",arg=[prefix,text])

    def defer(key):
        page.evaluate("k=>__defer[k]=true",key)

    def release(key):
        page.wait_for_function("k=>__pending[k]?.length===1",arg=key)
        page.evaluate("k=>{__defer[k]=false;__pending[k].shift().resolve(__F[k]);}", key)

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=creatures")
        page.evaluate("async()=>{navigate('creatures');await CTWLive.refresh()}")
        page.click('tr[data-dwarf="0"]')
        assert not L("#population-plan,#resident-plan").count()
        assert not L('[data-population-plan]').count() and not population_calls()
        expected_population_calls=[]

        page.click("[data-resident-plan]")
        wait("rp","未识别")
        assert L("[data-rp-slot]").count()==8 and L('[data-rp-slot="7"]').is_disabled()
        assert L('[data-rp-slot="0"] option').count()==2
        assert L("#rp-export").is_disabled() and L("#rp-tabs").is_hidden()
        page.click('[data-rp-toggle="0"]')
        page.click("#rp-add")
        page.fill('[data-rp-skill="12"]',"0")
        L('[data-rp-slot="0"]').select_option("hat")
        review=f["preview_resident_plan"]
        trial=review["rehearsal"]
        hat=trial["stock"][0]
        for bad in [dict(review,rehearsal=None),dict(review,rehearsal=dict(trial,restored=False)),
                    dict(review,rehearsal=dict(trial,occupied_after=0)),
                    dict(review,rehearsal=dict(trial,skills_after=11)),
                    dict(review,rehearsal=dict(trial,stock=[])),
                    dict(review,rehearsal=dict(trial,stock=[hat,hat])),
                    *[dict(review,rehearsal=dict(trial,stock=[dict(hat,**field)]))
                      for field in (dict(id="armor"),dict(need=2),dict(missing=0),dict(remaining=0),
                                    dict(available=-1),dict(reuse=1),dict(take_off=1))],
                    dict(review,changes=review["changes"][::-1]),
                    dict(review,executed=True),
                    dict(review,plan=dict(review["plan"],equipment=[["7","hat"]]))]:
            set_result("preview_resident_plan",bad)
            page.click("#rp-review")
            assert L("#rp-export").is_disabled() and L("#rp-diff").is_hidden()
        set_result("preview_resident_plan",review)
        page.click("#rp-review")
        wait("rp","已核对 3 项")
        assert last("preview_resident_plan")==dict(name_key=NAME,stamp=STAMP,plan=review["plan"],document=None)
        assert "<帽子>" in L("#rp-diff").inner_text()
        assert "副本已回退" in L("#rp-help").inner_text() and "预计缺 1 件" in L("#rp-status").inner_text()
        fit("resident")
        page.click("#rp-stock")
        assert all(s in L("#rp-diff").inner_text() for s in ("<帽子>","库存 0","需取 1","缺 1 件"))
        assert not L("#rp-diff img").count()
        fit("resident-stock")
        page.click("#rp-observe")
        wait("rp","仍为原值 3")
        assert L("[data-rp-result='1']").count()==3 and L("#rp-export").is_enabled()
        fit("resident-observe")
        page.click("#rp-changes")
        assert L("[data-rp-result]").count()==0 and "移除" in L("#rp-diff").inner_text()
        assert L("#rp-gear").evaluate("e=>e.scrollHeight===e.clientHeight")
        assert L("#rp-skills").evaluate("e=>e.clientHeight===e.firstElementChild.offsetHeight*7")
        page.click("#rp-export")
        wait("rp","plan.json")
        assert last("export_resident_plan")==dict(name_key=NAME,stamp=STAMP,plan=review["plan"],revision=REV)
        page.click("#rp-reset")
        assert L("#rp-review").is_disabled()
        upload=L("#rp-file")
        upload.set_input_files(dict(name="too-long.json",mimeType="application/json",buffer=b"X"*65537))
        wait("rp","64 KB")
        assert L("#rp-export").is_disabled()
        upload.set_input_files(dict(name="plan.json",mimeType="application/json",buffer=b"{}"))
        wait("rp","已核对 3 项")
        assert last("preview_resident_plan")["document"]=="{}"
        original=f["read_resident_plan"]
        old=original["frame"]
        other=dict(original,stamp=REV,frame=dict(old,skills={"12":1},unresolved=2,
                   slots=[dict(old["slots"][0],unavailable=True)]+old["slots"][1:]))
        set_result("read_resident_plan",other)
        page.click("#rp-observe")
        wait("rp","未确认 1")
        assert all(L(f'[data-rp-result="{i}"]').count()==1 for i in (0,2,3))
        assert L("#rp-export").is_disabled() and "已有变化" in L("#rp-help").inner_text()
        assert L('[data-rp-skill="12"]').input_value()=="0"
        fit("resident-observe-changed")
        set_result("read_resident_plan",original)
        for qty,missing,rem,label in [(None,None,None,"库存未知"),(1,0,0,"预计余 0"),(3,0,2,"预计余 2")]:
            balance=dict(hat,available=qty,missing=missing,remaining=rem)
            data=dict(review,rehearsal=dict(trial,stock=[balance]))
            set_result("preview_resident_plan",data)
            page.click("#rp-review")
            page.click("#rp-stock")
            assert label in L("#rp-diff").inner_text()
        page.click("#rp-export")
        wait("rp","不一致")
        assert L("#rp-tabs").is_hidden()
        set_result("preview_resident_plan",review)
        page.click("#rp-review")
        wait("rp","已核对 3 项")
        page.fill('[data-rp-skill="12"]',"2")
        assert L("#rp-export").is_disabled() and L("#rp-diff").is_hidden() and L("#rp-tabs").is_hidden()
        bad_slots=old["slots"][:7]+[old["slots"][0]]
        for bad in [dict(ok=False,error="名单不可用"),dict(original,name_key=REV),
                    dict(original,frame=dict(old,slots=bad_slots))]:
            set_result("read_resident_plan",bad)
            page.click("#rp-refresh")
            assert L("#rp-import").is_disabled() and not L("[data-rp-slot]").count()
            assert not L("#rp-count").inner_text() and L("#rp-export").is_disabled()
        set_result("read_resident_plan",original)
        defer("read_resident_plan")
        page.click("#rp-refresh")
        close()
        page.evaluate("()=>navigate('creatures','training')")
        release("read_resident_plan")
        assert L(".training-layout").count() and not L("#resident-plan").count()
        page.evaluate("async()=>{navigate('creatures');await CTWLive.refresh()}")

        # 未适配构建只允许打开磁盘记录，不能启动本局对照。
        status=f["connection_status"]
        set_result("connection_status",dict(status,build=27313933,read_only_build=27313933,writable=False))
        page.evaluate("async()=>{navigate('saves');await CTWLive.refresh()}")
        page.click('[data-live-slot="0"]')
        assert not L("#quest-log").count()
        page.click('[data-quest-log="slot"]')
        wait("ql","共 21 条")
        assert L("#ql-match").is_hidden() and "compare_live_save_quests" not in page.evaluate("__calls")
        page.click("#ql-pair")
        wait("ql","需要连接")
        assert L("#ql-match").is_hidden() and "compare_live_save_quests" not in page.evaluate("__calls")
        assert L("#ql-world option").count()==2 and L("#ql-list summary").count()==20
        assert not L("#ql-list [open],#ql-list img").count()
        L("#ql-list summary").first.click()
        assert "木材 × 2" in L("#ql-list details[open]").inner_text()
        fit("quest")
        assert L("#world-fields").is_hidden()
        page.click("#ql-fields")
        assert L(".ql-views").is_hidden()
        assert L(".wf-row").count()==5 and "与备份不同 3 项" in L("#wf-status").inner_text()
        assert "未赋值" in L('[data-wf-key="bloodmoon_active"] strong').inner_text()
        assert L('[data-wf-key="has_pandora_event"] strong').inner_text()=="否"
        assert L('[data-wf-key="additional_dwarfs"] strong').inner_text()=="0"
        page.click('[data-wf-group="changed"]')
        assert L(".wf-row").count()==3 and "无记录" in L('[data-wf-key="removed"]').inner_text()
        fit("world-disk")
        page.click("#ql-fields")
        assert L(".ql-views").is_visible() and L("#ql-list details[open]").count()==1
        assert "get_live_world_fields" not in page.evaluate("__calls")
        page.fill("#ql-find","quest_13 采集")
        assert L("#ql-list summary").count()==1
        page.click('[data-ql-tab="compare"]')
        assert all(s in L("#ql-list").inner_text() for s in ["第 3 项","第 1 项","无记录"])
        page.click('[data-ql-tab="details"]')
        assert L("#ql-list summary").count()==5 and not L("#ql-list [open]").count()
        assert "研究待核对 1" in L("#ql-status").inner_text()
        for summary in L("#ql-list summary").all():
            summary.click()
        detail=L("#ql-list").inner_text()
        assert all(x in detail for x in ["41.25%","去重 3 个","纵向最长 2 格","横向最长 2 格","(1, 0)","35850","第 3 列","<img src=a>"])
        assert not L("#ql-list img").count()
        assert all(t in detail for t in ["同名科技在第 3 列，序号 1","骷髅（skeleton）","<本体>","木材（wood）","<img src=x>"])
        assert all(k in detail for k in ["文件行号吻合","同名研究任务共 2 条","未计入任务进度","library_mana","整树 58 个"])
        assert "不可直接套用" not in detail
        fit("quest-evidence")
        page.fill("#ql-find","骷髅 skeleton")
        assert L("#ql-list details").count()==1 and "35850" in L("#ql-list").text_content()
        page.fill("#ql-find","研究待核对")
        assert L("#ql-list details").count()==1 and "%" not in L("#ql-list").text_content()
        page.fill("#ql-find","library_mana 行号吻合")
        assert L("#ql-list details").count()==1
        page.click("#ql-list summary")
        assert "同名节点后移一位" in L("#ql-list").inner_text() and not L("#ql-list img").count()
        fit("quest-alignment")
        page.click('[data-ql-tab="missing"]')
        assert L("#ql-list .ql-missing").count()==1
        data=f["get_save_quest_log"]
        tasks=data["journal"]["rows"]
        research=tasks[-1]["research"]
        for mutation in [dict(task_count=1),dict(ordinary_nodes=0),dict(csv=[0,1]),dict(slot=[2,2]),
                         dict(named_state=3),dict(progress=0.5),dict(library="library_skill"),dict(id="other")]:
            bad_info=dict(research,alignment=dict(research["alignment"],**mutation))
            wrong=tasks[:-1]+[dict(tasks[-1],research=bad_info)]
            set_result("get_save_quest_log",dict(data,journal=dict(data["journal"],rows=wrong)))
            page.click("#ql-load")
            wait("ql","核对数量不符")
            assert L(".ql-views").is_hidden()
        for bad in [dict(data,profile="y"),dict(data,live=True),dict(data,modified_ms=3),
                    dict(data,journal=dict(data["journal"],listed=1)),
                    dict(data,journal=dict(data["journal"],evidence=dict(linked=2,unresolved=0)))]:
            set_result("get_save_quest_log",bad)
            page.click("#ql-load")
            wait("ql","核对数量不符" if bad.get("journal",{}).get("evidence",{}).get("linked")==2 else "不一致")
            assert L(".ql-views").is_hidden() and not L("#ql-status").get_attribute("title")
        set_result("get_save_quest_log",data)
        defer("get_save_quest_log")
        page.click("#ql-load")
        assert L("#ql-world").is_disabled()
        L("#ql-world").evaluate("e=>{e.value='2';e.dispatchEvent(new Event('change'));}")
        release("get_save_quest_log")
        wait("ql","已切换")
        assert L(".ql-views").is_hidden()
        L("#ql-slot").select_option("2")
        set_result("get_save_quest_log",dict(data,profile="y",backup=dict(ok=False,error="没有备份")))
        page.click("#ql-load")
        wait("ql","共 21 条")
        page.click('[data-ql-tab="compare"]')
        assert last("get_save_quest_log")["profile"]=="y" and "没有备份" in L("#ql-list").inner_text()
        close()
        page.evaluate("()=>navigate('tools','data')")
        page.click("#main [data-world-diag]")
        page.click('[data-quest-log="definitions"]')
        page.wait_for_selector("#ql-slot:enabled")
        assert not L("#ql-slot").input_value() and L("#ql-load").is_disabled()
        L("#ql-slot").select_option("2")
        page.click("#ql-load")
        wait("ql","共 21 条")
        fit("quest-definitions")
        page.click("#ql-back")
        page.wait_for_selector("#quest-browser")
        assert not L("#quest-log").count()
        assert "get_live_quest_log" not in page.evaluate("__calls")
        live=f["get_live_quest_log"]
        page.click('[data-quest-log="live"]')
        wait("ql","版本或地图不一致")
        assert L(".ql-views").is_hidden()
        page.click("#ql-back")
        close()
        set_result("connection_status",status)
        page.evaluate("async()=>{await CTWLive.refresh()}")
        page.click("#main [data-world-diag]")
        page.wait_for_selector('[data-quest-log="live"]')
        fit("quest-home")
        page.click('[data-quest-log="live"]')
        wait("ql","共 22 条")
        assert f"Steam {BUILD} · PID 123" in L("#ql-status").get_attribute("title")
        assert not L("#ql-slot,#ql-world,#ql-list [open],#ql-list img").count()
        assert "230 × 100" in L("#ql-world-info").inner_text()
        assert L("#ql-list details").count()==20 and "41.25%" in L("#ql-list").inner_text()
        L("#ql-list summary").first.click()
        assert "完成标记 有" in L("#ql-list details[open]").inner_text()
        fit("quest-live")
        page.click('[data-ql-tab="pending"]')
        assert L("#ql-list details").count()==1 and "研究待核对" in L("#ql-list").inner_text()
        L("#ql-list summary").first.click()
        assert "待激活第 1 项" in L("#ql-list").inner_text()
        page.click('[data-ql-tab="other"]')
        assert L("#ql-list details").count()==1 and "未激活" in L("#ql-list").inner_text()
        assert "奖励是否领取未知" in L("#quest-log").inner_text()
        page.click('[data-ql-tab="details"]')
        page.fill("#ql-find","隧道 连续")
        assert L("#ql-list details").count()==1
        L("#ql-list summary").first.click()
        assert "去重 3 个" in L("#ql-list").inner_text()
        j=live["journal"]
        for bad in [dict(live,live=False),dict(live,pid=999),dict(live,width=42),dict(live,build=LEGACY),
                    dict(live,read_only=False),dict(live,reward_claimed=True),
                    dict(live,journal=dict(j,pending=0)),
                    dict(live,journal=dict(j,rows=[dict(j["rows"][0],marked_done=1)]+j["rows"][1:])),
                    dict(live,journal=dict(j,rows=[dict(j["rows"][0],pending_position=1)]+j["rows"][1:]))]:
            set_result("get_live_quest_log",bad)
            page.click("#ql-load")
            wait("ql","不一致")
            assert L(".ql-views").is_hidden() and not L("#ql-list").text_content()
        set_result("get_live_quest_log",dict(ok=False,error="未连接游戏"))
        page.click("#ql-load")
        wait("ql","未连接游戏")
        set_result("get_live_quest_log",live)
        page.click("#ql-load")
        wait("ql","共 22 条")
        defer("get_live_quest_log")
        page.click("#ql-load")
        assert L("#ql-load").is_disabled() and not L("#ql-list").text_content()
        page.click("#ql-back")
        release("get_live_quest_log")
        page.wait_for_selector("#quest-browser")
        assert not L("#quest-log").count()
        close()
        # The comparison explicitly binds the selected journal and the current PID.
        page.evaluate("async()=>{navigate('saves');await CTWLive.refresh()}")
        page.click('[data-live-slot="0"]')
        set_result("get_save_quest_log",data)
        page.click('[data-quest-log="slot"]')
        wait("ql","共 21 条")
        source={k:data[k] for k in ["profile","slot","file","size","modified_ms","sha256"]}
        row=dict(listed=True,position=1,requirements=[dict(kind="collect")],xp=20,rewards=[["wood",2]],progress="0 / 1")
        tasks=dict(ok=True,before=20,after=20,changes=[
            dict(id="quest_0",before=row,after=dict(row,progress="1 / 1",requirements=[dict(kind="collect",current=1,goal=1)])),
            dict(id="<img src=x>",before=None,after=dict(row,listed=False,position=None,xp=0,rewards=[]))])
        tech=dict(compared=1,changes=[dict(id="quest_3",tech="basic",before=data["journal"]["rows"][3]["research"],
            after=dict(status="matched",id="basic",state=2,progress=1))],unresolved=["t"])
        fields=dict(ok=True,before=5,after=4,changes=[
            dict(key="bloodmoon_active",before=dict(kind="unset"),after=dict(kind="boolean",value=False)),
            dict(key="additional_dwarfs",before=dict(kind="integer",value=0),after=None)],unresolved=0)
        pair=dict(ok=True,read_only=True,live=True,same_world_confirmed=False,reward_claimed=None,source=source,
             build=BUILD,pid=123,signature=live["signature"],width=230,height=100,captured_ms=live["captured_ms"],
             before_count=21,after_count=22,quests=tasks,research=tech,fields=fields)
        pairkey="compare_live_save_quests"
        set_result(pairkey,pair)
        page.click("#ql-fields")
        assert L("#ql-pair").is_hidden()
        page.click("#ql-fields")
        page.fill("#ql-find","quest_13")
        page.click("#ql-pair")
        wait("ql","→ 本局")
        assert last(pairkey)==dict(source=source,pid=123,build=BUILD)
        assert L("#ql-fields").is_hidden() and L(".ql-views").is_hidden() and L("#ql-pair").inner_text()=="返回存档"
        assert L(".qc-item").count()==2 and not L(".qc-item img").count()
        assert all(x in L("#qc-rows").inner_text() for x in ["0 / 1","1 / 1","<img src=x>","无记录"])
        assert "不能确认来源" in L("#ql-hint").inner_text()
        fit("quest-compare-now")
        page.click('[data-qc="tech"]')
        assert "41.25%" in L("#qc-rows").inner_text() and "100%" in L("#qc-rows").inner_text()
        assert L(".qc-item").count()==2 and "待核对" in L(".qc-item").last.inner_text()
        assert "%" not in L(".qc-item").last.inner_text()
        fit("quest-compare-research")
        page.click('[data-qc="fields"]')
        assert "无记录" in L("#qc-rows").inner_text() and "整数 · 0" in L("#qc-rows").inner_text()
        page.fill("#qc-find","血月 未赋值")
        assert L(".qc-item").count()==1 and "开关 · 否" in L("#qc-rows").inner_text()
        fit("quest-compare-events")
        page.click("#ql-pair")
        assert L("#ql-match").is_hidden() and not L(".qc-item").count() and L("#ql-find").input_value()=="quest_13"
        assert L("#ql-list summary").count()==1 and "共 21 条" in L("#ql-status").inner_text()
        for bad in [dict(pair,read_only=False),dict(pair,reward_claimed=True),dict(pair,same_world_confirmed=True),
                    dict(pair,build=LEGACY),
                    dict(pair,signature="wrong"),dict(pair,pid=999),dict(pair,source=dict(source,sha256="d"*64)),
                    dict(pair,source=dict(source,profile="y")),dict(pair,source=dict(source,file="game2.sav")),
                    dict(pair,before_count=2),dict(pair,after_count=36),dict(pair,fields=dict(fields,after=5)),
                    dict(pair,quests=dict(tasks,after=2)),dict(pair,research=dict(tech,unresolved=["quest_3"])),
                    dict(pair,quests=dict(tasks,changes=tasks["changes"]*2)),
                    dict(pair,quests=dict(tasks,changes=[dict(tasks["changes"][0],before=dict(row,xp=22)),tasks["changes"][1]])),
                    dict(pair,fields=dict(fields,changes=[fields["changes"][0],dict(fields["changes"][1],before=dict(kind="integer",value=1))]))]:
            set_result(pairkey,bad)
            page.click("#ql-pair")
            wait("ql","不一致")
            assert L("#ql-match").is_hidden() and L(".ql-views").is_visible()
            assert not L(".qc-item").count() and L("#ql-list summary").count()==1
        set_result(pairkey,dict(pair,fields=dict(ok=False,error="未读到事件记录")))
        page.click("#ql-pair")
        wait("ql","→ 本局")
        page.click('[data-qc="fields"]')
        assert "未读到事件记录" in L("#qc-note").inner_text()
        page.click('[data-qc="tasks"]')
        assert L(".qc-item").count()==2
        page.click("#ql-pair")
        set_result(pairkey,pair)
        defer(pairkey)
        page.click("#ql-pair")
        assert L("#ql-world").is_disabled() and L("#ql-pair").is_disabled() and L("#ql-fields").is_disabled()
        L("#ql-world").evaluate("e=>{e.value='2';e.dispatchEvent(new Event('change'));}")
        release(pairkey)
        wait("ql","已切换")
        assert L("#ql-match").is_hidden() and L(".ql-views").is_hidden() and not L(".qc-item").count()
        close()
        page.evaluate("async()=>{navigate('world'); await CTWLive.refresh()}")
        assert not L("#world-fields").count()
        page.click("[data-world-fields]")
        wait("wf","共 5 项")
        assert not L('[data-wf-group="changed"]').count() and L(".wf-row").count()==5
        page.click('[data-wf-group="value"]')
        assert L(".wf-row").count()==4
        page.fill("#wf-search","潘多拉 event")
        assert L(".wf-row").count()==1 and L(".wf-row strong").inner_text()=="否"
        page.click('[data-wf-group="unset"]')
        assert L(".wf-row").count()==1 and "血月" in L("#wf-rows").inner_text()
        page.click('[data-wf-group="all"]')
        fit("world-live")
        original=f["get_live_world_fields"]
        events=original["fields"]
        flagged=dict(events,rows=[dict(r,is_changed=i==1) for i,r in enumerate(events["rows"])],changed_count=1)
        set_result("get_live_world_fields",dict(original,fields=flagged))
        page.click("#wf-refresh")
        wait("wf","游戏标记变更 1 项")
        assert L("[data-wf-native]").count()==1
        page.fill("#wf-search","本局变更")
        assert L(".wf-row").count()==1 and L(".wf-row").get_attribute("data-wf-key")==events["rows"][1]["key"]
        for bad in [dict(original,fields=dict(flagged,changed_count=0)),dict(original,pid=999),dict(original,width=0),dict(original,live=False),dict(original,build=LEGACY),
                    dict(original,fields=dict(events,count=3)),
                    dict(original,fields=dict(events,rows=events["rows"][:-1]+[events["rows"][1]])),
                    dict(original,fields=dict(events,rows=events["rows"][:-1]+[
                        dict(key="number",entry=dict(kind="integer",value=False))]))]:
            set_result("get_live_world_fields",bad)
            page.click("#wf-refresh")
            wait("wf","不一致")
            assert L("#wf-view").is_hidden() and not L("#wf-rows").text_content()
        set_result("get_live_world_fields",original)
        defer("get_live_world_fields")
        page.click("#wf-refresh")
        close()
        release("get_live_world_fields")
        assert not L("#world-fields").count()
        # 同一进程切换构建，分别验证可编辑连接的 build 和旧连接的 read_only_build。
        for build in (27501645, LEGACY):
            connection=dict(status,build=build)
            if build==LEGACY:
                connection.pop("build")
                connection.update(read_only_build=build,writable=False)
            set_result("connection_status",connection)
            set_result("get_live_quest_log",dict(live,build=build))
            set_result("get_live_world_fields",dict(original,build=build))
            set_result(pairkey,dict(pair,build=build))
            page.evaluate("async()=>{navigate('tools','data');await CTWLive.refresh()}")
            page.click("#main [data-world-diag]")
            page.click('[data-quest-log="live"]')
            wait("ql","共 22 条")
            assert f"Steam {build} · PID 123" in L("#ql-status").get_attribute("title")
            assert L("#ql-list details").count()==20 and "41.25%" in L("#ql-list").inner_text()
            close()
            page.evaluate("async()=>{navigate('saves');await CTWLive.refresh()}")
            page.click('[data-live-slot="0"]')
            page.click('[data-quest-log="slot"]')
            wait("ql","共 21 条")
            page.click("#ql-pair")
            wait("ql","→ 本局")
            assert last(pairkey)==dict(source=source,pid=123,build=build)
            assert L("#ql-match").is_visible() and L(".qc-item").count()==2
            page.click('[data-qc="fields"]')
            assert "整数 · 0" in L("#qc-rows").inner_text()
            close()
            page.evaluate("async()=>{navigate('world');await CTWLive.refresh()}")
            page.click("[data-world-fields]")
            wait("wf","共 5 项")
            assert L(".wf-row").count()==5 and not L('[data-wf-group="changed"]').count()
            close()
        wave=dict(ok=True,read_only=True,pid=123,world_session=STAMP,state="进行中",detail=dict(
            build=LEGACY,enabled=1,state=1,countdown=145.5,wave_count=51,portal_count=2,spawn_tasks=49,
            counters=dict(workers_recorded=14,monsters_recorded=51,workers_killed=0,monsters_killed=0),
            sites=[dict(col=110,row=42,pending=24),dict(col=169,row=41,pending=25)]))
        set_result("get_monster_portal_event_state",wave)
        page.evaluate("async()=>{navigate('world','director');await CTWLive.refresh()}")
        assert L("#director-event-state").inner_text()=="进行中"
        assert L("#director-enabled").inner_text()=="已启用"
        assert L("#director-stats").is_visible() and not L("#director-end").is_visible()
        assert L("#director-canvas").is_hidden() and L('[data-v2="generate-director"]').is_disabled()
        assert "(110, 42) 待生成 24" in L("#director-sites").inner_text()
        assert "(169, 41) 待生成 25" in L("#director-sites").inner_text()
        assert "生成任务 49" in L("#director-event-detail").inner_text()
        assert L('[data-wave-stat="workers_killed"]').inner_text()=="0"
        time_controls=L("#director-time-controls")
        generate=L('[data-v2="generate-director"]')
        if L("#director-mode").inner_text()=="本局只读":
            assert time_controls.is_hidden() and generate.is_hidden()
        else:
            # 当前桌面默认展示编辑界面。旧构建的计时写入由后端拒绝，页面须明确显示失败。
            badge=L(".top-mode")
            assert badge.inner_text()=="编辑模式" and f"Steam {LEGACY}" in badge.get_attribute("title")
            assert "后端校验" in badge.get_attribute("title")
            assert time_controls.is_visible() and generate.is_visible() and generate.is_disabled()
            assert "write_timer" not in page.evaluate("__calls")
            set_result("get_wave_countdown_state",dict(ok=True,pid=wave["pid"],world_session=STAMP,
                       read_only=True,countdown_seconds=wave["detail"]["countdown"]))
            refusal="当前游戏版本仅支持读取红门倒计时"
            set_result("write_timer",dict(ok=False,read_only=True,error=refusal))
            page.click('[data-v2="wave-plus"]')
            page.wait_for_function("msg=>document.querySelector('#shell-error')?.textContent.includes(msg)",arg=refusal)
            assert last("write_timer")==dict(seconds=175.5,expected_pid=123,expected_world_session=STAMP)
            assert page.evaluate("__calls.filter(k=>k==='write_timer').length")==1
            assert L("#shell-error").get_attribute("data-command")=="write_timer"
            L("#shell-error button").click()
        assert L("#director-timer-label").inner_text()=="阶段剩余"
        assert L("#director-countdown").get_attribute("title")=="阶段剩余 145.5 秒"
        fit("world-wave")
        assert L("#main").evaluate("""m=>m.scrollHeight<=m.clientHeight+1 && m.scrollWidth<=m.clientWidth+1 &&
            ['.director-map-panel','#director-hint','#director-sites'].every(s=>
                m.querySelector(s).getBoundingClientRect().bottom<=m.getBoundingClientRect().bottom)"""),w
        assert L("#director-event-detail").evaluate("e=>e.clientHeight<=Math.ceil(parseFloat(getComputedStyle(e).lineHeight))"),w
        set_result("get_monster_portal_event_state",dict(wave,detail=dict(wave["detail"],spawn_tasks=47)))
        page.evaluate("async()=>{await CTWLive.refresh()}")
        assert "待生成" not in L("#director-sites").inner_text()
        set_result("get_monster_portal_event_state",dict(wave,pid=999))
        page.evaluate("async()=>{await CTWLive.refresh()}")
        assert "110" not in L("#director-sites").inner_text()
        assert L('[data-wave-stat="workers_killed"]').inner_text()=="—"
        assert generate.is_disabled() and not time_controls.locator("button:enabled").count()
        assert population_calls()==expected_population_calls
        assert not set(page.evaluate("__calls")).intersection({
            "save_dwarf_skills","write_dwarf_equipment","set_population_limit","apply_dwarf_training_preset",
            "apply_population_target","spawn_native_dwarf","apply_resident_plan",
            "set_timer_lock","spawn_monster_portal","end_current_monster_portal_event",
            "save_offline_save_data","restore_save_snapshot","hook_personal_skill_add","hook_personal_skill_remove"
        })
        assert not errors, errors
        print(f"功能通过 {w}x{h} scale {scale}  人口、居民、任务、存档对比、世界记录、迟到回包和红门")
        if layout_errors:
            raise LayoutFailure(f"{w}x{h} scale {scale}: {layout_errors}")
        print(f"布局通过 {w}x{h} scale {scale}")
    except LayoutFailure:
        raise
    except Exception:
        if output:
            page.screenshot(path=str(output/"resident-quests-failure.png"))
        print(errors,page.locator(".dialog").all_inner_texts()[:1].__str__()[:400])
        raise
    finally:
        page.close()


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    output=parser.parse_args().output
    if output:
        output.mkdir(parents=True,exist_ok=True)
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=CHROME,headless=True)
        overflows=[]
        try:
            for width,height,dpr in [(1280,760,1),(1100,680,1.5),(1600,1000,1.25)]:
                try:
                    replay(browser,output,width,height,dpr)
                except LayoutFailure as error:
                    overflows.append(str(error))
        finally:
            browser.close()
        if overflows:
            raise LayoutFailure("\n".join(overflows))
