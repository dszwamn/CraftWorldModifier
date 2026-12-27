"""Check explicit slot selection, complete-file proofs and stale UI responses."""
from pathlib import Path
import argparse
import hashlib
import json
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def run(browser, width, height, output):
    page=browser.new_page(viewport=dict(width=width,height=height))
    errors=[]
    page.on("pageerror",lambda err:errors.append(str(err)))
    page.set_default_timeout(5000)
    L=page.locator
    b=lambda k:L("#sp-"+k)
    rev="1"*64
    original=dict(name="game2.sav",size=8262,sha256="2"*64)
    applied=dict(original,sha256="3"*64)
    project=dict(file=original["name"],source_sha256=original["sha256"],copy_sha256=applied["sha256"],
                 format="ctw-save-project/1",plan=dict(map=None,inventory=None,
                 technology=[dict(id="stone",before=1,after=2,progress=.25)]),total_inventory=3,
                 total_technology=10,changed_bytes=2,tiles=23000,quests=7)
    preview=dict(ok=True,retained=True,read_only=True,verified_rollback=True,
                 project=project,revision=rev,bytes=original["size"])
    files=[dict(name=s,size=1000+i,sha256=str(i+4)*64)
           for i,s in enumerate(["game1.sav","game1.sav.bak","game2.sav.bak","info","info.bak"])]
    files.insert(2,original)
    whole=dict(files=files,slot="slot2",applied=applied,sha256="9"*64,
               loaded_in_game=False,rehearsal_only=True)
    a=dict(whole_slot=whole,stamp="b"*64,profile="D:/本地/世界")
    c=dict(whole_slot=whole,stamp="c"*64,profile="D:/Steam/备份/很长的存档目录"+"资料"*38)
    sample=dict(ok=True,read_only=True,revision=rev,file=project["file"],choices=[a],skipped=0)
    answer=dict(ok=True,read_only=True,revision=rev,file=project["file"],rehearsal_only=True,
                loaded_in_game=False,applied=applied,returned=original,unchanged=5,whole_slot=whole)
    f=fixtures()
    f.update(open_retained_project=preview,preview_project_slots=sample,rehearse_project_slot=answer)
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))

    def update(cmd,r):
        page.evaluate("([k,r])=>__F[k]=r",[cmd,r])

    def last(cmd):
        return page.evaluate("cmd=>__callArgs.filter(r=>r.name===cmd).at(-1)?.args",cmd)

    def open_panel():
        L("[data-retained-project]").click()
        b("choose").click()

    def fit(name):
        if output:
            page.screenshot(path=str(output/(name+"-"+str(width)+".png")))
        assert page.evaluate("""()=>[...document.querySelectorAll('.dialog,.sp-scroll,.dialog button,.sp-line')]
            .filter(e=>e.clientWidth>0).every(e=>e.clientWidth+1>=e.scrollWidth&&
              (e.classList.contains('sp-scroll')||e.clientHeight+1>=e.scrollHeight))"""),name

    def sessions():
        ss=lambda k:L("#ss-"+k)
        identity=dict(id="trial-"+"a"*24,created_ms=1797475930000,slot="slot2",file=original["name"],
            count=len(files),total=2,source_sha256=original["sha256"],copy_sha256=applied["sha256"],
            layout=None,layout_revision=None)
        start=dict(identity,ok=True,isolated=True,read_only=True,loaded_in_game=False,layout_path=None,
            working="D:/独立测试/"+"工作"*55+"/working/slot2",backup="D:/独立测试/backup/slot2",files=files,unchanged=5,
            steps=[dict(title="科技 · 1 项",sha256="f"*64,size=8262),dict(title="地图 11 格 · 取出对象 2 条",size=8262,sha256=applied["sha256"])],
            step=0,through=0,actual=0,sequence=0,pending=None,stamp="d"*64,size=8262,sha256=original["sha256"])
        intermediate=dict(start,step=1,through=1,actual=1,sequence=2,stamp="a"*64,sha256="f"*64)
        update("create_slot_session",start)
        b("slot-trial").click()
        assert last("create_slot_session")==dict(origin=dict(kind="retained",revision=rev,profile=c["profile"],slot=whole["slot"],stamp=c["stamp"]))
        assert ss("undo").is_disabled() and ss("apply").is_enabled() and ss("next").is_enabled()
        assert ss("export").is_disabled() and not last("export_slot_session")
        assert not last("change_slot_session")
        fit("slot-session")
        update("change_slot_session",intermediate)
        page.evaluate("__defer.change_slot_session=true")
        ss("next").click()
        assert last("change_slot_session")==dict(id=start["id"],stamp=start["stamp"],action="next")
        assert ss("next").is_disabled() and ss("message").get_attribute("aria-busy")=="true"
        page.evaluate("""()=>{__defer.change_slot_session=false;
            __pending.change_slot_session.shift().resolve(__F.change_slot_session)}""")
        page.wait_for_selector("#ss-undo:enabled")
        assert ss("message").get_attribute("aria-busy")!="true"
        assert ss("undo").is_enabled() and ss("apply").is_hidden() and "第 1 / 2 步" in ss("count").inner_text()
        ss("files").click()
        assert L("#ss-table tr").count()==6 and L("#ss-table [data-focus] code").last.get_attribute("title")=="f"*64
        fit("slot-session-files")
        step_file=dict(original,sha256=intermediate["sha256"])
        directory=dict(id=start["id"],stamp=intermediate["stamp"],step=1,isolated=True,ok=True,
            file=original["name"],folder="D:/对照/"+"长名称"*45+"/slot5",read_only=True,loaded_in_game=False,
            files=[files[0],files[1],dict(files[3],size=22),files[4],files[5],dict(original,name="game3.sav")],
            matches_backup=False,matches_goal=False,matches_working=False,other=["备忘.txt"],
            detail=None,reason="game2.sav 文件缺失，无法逐项对照")
        def compare_dir(data):
            update("compare_session_directory",data)
            ss("directory").click()
            assert last("compare_session_directory")==dict(id=start["id"],stamp=intermediate["stamp"])
        compare_dir(dict(ok=False,cancelled=True,read_only=True))
        assert "取消" in ss("message").inner_text() and ss("undo").is_enabled()
        for bad in (dict(stamp="1"*64),dict(step=0),dict(loaded_in_game=True),dict(matches_backup=True),
                    dict(matches_working=True),dict(matches_goal=True),dict(other=["info"]),dict(other=["../info"]),
                    dict(files=[*files,dict(original,name="GAME2.SAV")]),dict(reason=None)):
            compare_dir(dict(directory,**bad))
            assert "不一致" in ss("message").inner_text() and not L("#sd-path").count() and ss("next").is_enabled()
        compare_dir(directory)
        assert "缺失 1" in L("#sd-summary").inner_text() and "多出 2" in L("#sd-summary").inner_text()
        assert L("[data-comparison=missing]").count()==1 and L("[data-comparison=changed]").count()==1
        assert L("[data-comparison=unknown]").count()==1 and L("#sd-detail").is_hidden()
        assert page.evaluate("""()=>{const el=document.querySelector('#sd-table');
          return el.rows[0].cells[0].clientWidth>138&&el.parentElement.scrollHeight<=el.parentElement.clientHeight+1}""")
        fit("slot-directory-missing")
        L("#sc-back").click()
        assert L("#ss-table tr").count()==6 and ss("files").get_attribute("aria-pressed")=="true"
        saved=dict(answer,step=1,id=start["id"],stamp=intermediate["stamp"],isolated=True,applied=step_file,
            path="D:/测试/"+"目录"*150+"/save_projects/slot-project-1",earlier=None,whole_slot=dict(whole,applied=step_file))
        update("export_slot_session",saved)
        ss("export").click()
        assert last("export_slot_session")==dict(id=start["id"],stamp=intermediate["stamp"])
        assert ss("saved").text_content()==saved["path"] and ss("undo").is_enabled()
        assert "第 1 步" in ss("message").text_content() and "复制路径" in ss("message").text_content()
        fit("slot-session-saved")
        assert ss("saved").get_attribute("title")==saved["path"]
        assert ss("message").evaluate("""e=>{
            const button=e.querySelector('button').getBoundingClientRect(),box=e.getBoundingClientRect();
            return e.clientWidth+1>=e.scrollWidth && e.clientHeight+1>=e.scrollHeight &&
                button.width>0 && button.left>=box.left-1 && button.right<=box.right+1 &&
                button.top>=box.top-1 && button.bottom<=box.bottom+1;
        }""")
        page.evaluate("""()=>{Object.defineProperty(navigator,'clipboard',
            {configurable:true,value:{writeText:async text=>{window.__copiedPath=text}}})}""")
        ss("message").get_by_role("button",name="复制路径").click()
        assert page.evaluate("window.__copiedPath")==saved["path"]
        assert ss("message").locator("button").inner_text()=="已复制"
        update("export_slot_session",dict(saved,path="D:/加载中备份/slot-project-1"))
        ss("export").click()
        assert ss("saved").inner_text()=="D:/加载中备份/slot-project-1"
        page.evaluate("""()=>{navigator.clipboard.writeText=async()=>{throw Error('clipboard unavailable')}}""")
        ss("message").get_by_role("button",name="复制路径").click()
        assert ss("message").locator("button").inner_text()=="按 Ctrl+C"
        assert page.evaluate("getSelection().toString()")=="D:/加载中备份/slot-project-1"
        update("export_slot_session",dict(saved,applied=applied,whole_slot=whole))
        ss("export").click()
        assert "不一致" in ss("message").inner_text() and ss("undo").is_disabled() and ss("saved").count()==0
        update("open_slot_session",intermediate)
        ss("refresh").click()
        update("change_slot_session",dict(start,sequence=4,through=1,stamp="c"*64,unchanged=4))
        ss("undo").click()
        assert "不一致" in ss("message").inner_text() and ss("next").is_disabled()
        assert ss("refresh").is_enabled() and ss("undo").is_disabled()
        interrupted=dict(intermediate,sequence=3,pending=0,actual=0,stamp="e"*64,sha256=start["sha256"])
        update("open_slot_session",interrupted)
        ss("refresh").click()
        assert ss("recover").is_enabled() and ss("undo").is_hidden() and "中断" in ss("message").inner_text()
        assert ss("compare").is_disabled() and ss("directory").is_disabled() and ss("file").is_disabled() and ss("export").is_hidden()
        fit("slot-session-interrupted")
        update("change_slot_session",dict(intermediate,sequence=4,stamp="9"*64))
        ss("recover").click()
        assert last("change_slot_session")==dict(id=start["id"],stamp="e"*64,action="recover")
        assert ss("recover").is_hidden() and ss("undo").is_enabled()
        update("list_slot_sessions",dict(ok=True,isolated=True,read_only=True,rows=[dict(identity,step=1,interrupted=False)],skipped=1))
        ss("list").click()
        assert "已跳过" in ss("message").inner_text()
        update("open_slot_session",dict(start,files=[dict(files[0],name="../info"),*files[1:]]))
        L("[data-session]").click()
        assert "不一致" in ss("message").inner_text() and ss("review").is_hidden()
        # Layout comparisons share the table with the JSON archive. Use an
        # independent source, two identical origins, a neighbour and 102 more.
        base=dict(name="objects.json",size=5432,sha256="e"*64)
        layout=dict(start,layout=base,layout_revision="b"*64,total=1,unchanged=6,
            layout_path="D:/独立测试/working/objects.json",steps=start["steps"][1:],size=base["size"],sha256=base["sha256"])
        update("list_slot_sessions",dict(ok=True,isolated=True,read_only=True,rows=[dict(layout,interrupted=False)],skipped=0))
        ss("list").click()
        update("open_slot_session",layout)
        L("[data-session]").click()
        assert ss("compare").is_enabled() and ss("file").is_hidden() and ss("export").is_hidden()
        payload=b"archived file bytes"
        digest=hashlib.sha256(payload).hexdigest()
        a=dict(id="door",col=1,row=1)
        c0=dict(a,id="lamp")
        to=dict(a,col=0,row=0)
        rest=[dict(id="chest",col=i%17,row=2+i//17) for i in range(102)]
        def row(anchor,role,n,m,k):
            return dict(anchor=anchor,role=role,before=n,expected=m,actual=k)
        rows=[row(to,"target",0,1,1),row(a,"origin",2,2,1),row(c0,"shared",1,1,1)]
        rows.extend(row(v,"outside",1,1,1) for v in rest)
        tally=dict(targets=1,matched=1,unchanged=0,repeated=0,protected_loss=1,protected_gain=0,rows=rows)
        earlier=[a,a,c0,*rest]
        seen=[to,a,c0,*rest]
        frame=dict(width=35,height=25,total=107,moving=1,outside=1)
        ids=list(range(100,202))
        def group(a,before,after,markers=None):
            return dict(a,name=a["id"],moving=False,on_map=True,before=before,after=after,changed_markers=markers or [])
        deltas=[group(a,[76,77],[76]),group(to,[],[91]),group(rest[0],[100],[100],[100]),group(rest[1],[101],[999])]
        changes=dict(ok=True,rows=deltas,added=1,removed=1,renumbered=1,marker_changes=1,
            before_count=107,after_count=107,before_rooms=5,after_rooms=5,rooms_changed=False)
        position=dict(serial=77,col=0,row=0,front=0,other_anchors=0,same_batch=0,clipped=False)
        picked={"id":"door","name":"门","record":1,"position":position,"from":[1,1],"to":[0,0]}
        info=dict(frame,fixed=len(earlier),shared=2,linked=0,quests=10,residents=3,rows=[picked])
        r=dict(frame,sha256=digest,same_instances_confirmed=False,same_world_confirmed=False,check=tally,
            area=dict(left=1,right=1,top=1,bottom=1),original_anchors=earlier,actual_anchors=seen,
            original_serials=[76,77,78,*ids],actual_serials=[91,76,78,100,999,*ids[2:]],changes=changes,
            names=dict(door="门",lamp="灯",chest="宝箱"),before=len(earlier),projected=len(earlier)+1,actual=len(seen))
        result=dict(ok=True,id=start["id"],step=0,stamp=start["stamp"],isolated=True,read_only=True,
            revision=layout["layout_revision"],source_sha256=start["source_sha256"],sha256=base["sha256"],layout=info)
        observed=[dict(f,size=len(payload),sha256=digest) if f==original else f for f in files]
        update("compare_session_directory",dict(directory,stamp=start["stamp"],step=0,files=observed,
            other=[],matches_goal=None,detail=dict(result,observation=r),reason=None))
        ss("directory").click()
        assert "布局" in L("#sd-note").inner_text() and L("[data-comparison=same]").count()==5
        L("#sd-detail").click()
        assert "未选对象减少 1" in L("#oa-totals").inner_text() and "返回整槽对照"==L("#sc-back").inner_text()
        L("#sc-back").click()
        assert L("#sd-path").inner_text()==directory["folder"]
        L("#sc-back").click()
        assert ss("next").is_enabled()
        def choose(response):
            update("compare_slot_session",response)
            ss("file").set_input_files(dict(name="对照"+"很长"*45+".sav",mimeType="application/octet-stream",buffer=payload))
            page.wait_for_function("()=>!document.querySelector('#ss-back').disabled")
        for bad in [dict(result,stamp="0"*64,observation=r),dict(result,observation=dict(r,sha256="1"*64)),
                    dict(result,observation=dict(r,check=dict(tally,protected_loss=0))),
                    dict(result,observation=dict(r,original_serials=[77,76,78,*ids])),
                    dict(result,observation=dict(r,actual_serials=[91,76,78,100,998,*ids[2:]])),
                    dict(result,observation=dict(r,changes=dict(changes,marker_changes=0))),
                    dict(result,observation=dict(r,same_instances_confirmed=True))]:
            choose(bad)
            assert ss("compare").is_enabled() and ss("next").is_enabled() and not L("#sc-back").count()
        choose(dict(result,observation=r))
        assert L("#sc-back").is_visible(),ss("message").inner_text()
        header=page.evaluate("""()=>{const p=__callArgs.filter(c=>c.name==='compare_slot_session').at(-1).args;
            return JSON.parse(new TextDecoder().decode(p.slice(4,4+new DataView(p.buffer).getUint32(0,true))))}""")
        assert header==dict(id=start["id"],stamp=start["stamp"],sha256=digest)
        assert "落点有 1 个" in L("#oa-body").inner_text() and "未选对象减少 1" in L("#oa-totals").inner_text()
        assert "数量相同但记录有异 2 组" in L("#oa-totals").inner_text()
        assert "同号标记变化" in L("#oa-body").inner_text() and "同格序号变化" in L("#oa-body").inner_text()
        L("#oa-search").fill("#77")
        assert L("[data-oa-role]").count()==1
        L('[data-oa-role="origin"] summary').click()
        assert "选中来源 #77" in L("#oa-body").inner_text() and "所选文件 #76" in L("#oa-body").inner_text()
        L("#oa-search").fill("#999")
        assert L("[data-oa-role]").count()==1 and "同格序号变化" in L("#oa-body").inner_text()
        L("#oa-search").fill("")
        L("#oa-role").select_option("shared")
        assert L('[data-oa-role="shared"]').count()==1
        L("#oa-role").select_option("all")
        assert L("[data-oa-role]").count()==50
        assert page.evaluate("""()=>{const one=document.querySelector('[data-oa-role="origin"] td:last-child');
          const same=document.querySelector('[data-oa-role="shared"] td:last-child');
          return getComputedStyle(one).color!==getComputedStyle(same).color&&
            [...document.querySelectorAll('[data-oa-role] td:first-child')].every(t=>t.scrollWidth<=t.clientWidth+1&&
              getComputedStyle(t).whiteSpace==='nowrap');}""")
        fit("slot-layout-file")
        L("#oa-next").click()
        L("#oa-next").click()
        assert L("[data-oa-role]").count()==5 and L("#oa-next").is_disabled()
        L("#sc-back").click()
        assert ss("compare").is_enabled() and ss("next").is_enabled()
        # A batch keeps one fixed prototype at many distinct coordinates.
        # Reject a changed request even if the number of accepted points fits.
        batch=dict(layout,layout_kind="batch")
        update("list_slot_sessions",dict(ok=True,isolated=True,read_only=True,rows=[dict(batch,interrupted=False)],skipped=0))
        ss("list").click()
        update("open_slot_session",dict(batch,layout_kind="copy"))
        L("[data-session]").click()
        assert ss("review").is_hidden() and "不一致" in ss("message").inner_text()
        update("open_slot_session",batch)
        L("[data-session]").click()
        assert "批量排布" in ss("heading").inner_text() and ss("export").is_hidden()
        def at(x,y):
            return dict(picked,to=[x,y],position=dict(position,col=x,row=y))
        ask=dict(id="door",col=34,row=0,count=4,spacing=2)
        skipped=[dict(id="door",col=36,row=y,examples=2,existing=0,reason="越界") for y in (0,2)]
        accepted=[at(34,0),at(34,2)]
        details=dict(info,kind="batch",reference_sha256=start["source_sha256"],batch=ask,
                     rows=accepted,skipped=skipped)
        for change in (dict(kind="copy"),dict(reference_sha256="0"*64),
                       dict(rows=[accepted[0],dict(accepted[1],record=0)]),
                       dict(rows=[accepted[0],dict(accepted[1],position=dict(accepted[1]["position"],serial=76))]),
                       dict(batch=dict(ask,spacing=1)),dict(rows=accepted[:1]*2),
                       dict(skipped=skipped[:1]*2),dict(skipped=[dict(skipped[0],reason="已有对象"),skipped[1]])):
            choose(dict(result,layout=dict(details,**change),observation=r))
            assert "批量排布与当前" in ss("message").inner_text() and not L("#sc-back").count()
        update("inspect_slot_session",dict(result,layout=details))
        ss("inspect").click()
        assert L("[data-layout-record]").count()==2 and L("[data-layout-skipped]").count()==2
        assert "计划 4 个" in L(".ss-compare p").inner_text() and "跳过 2" in L(".ss-compare strong").inner_text()
        fit("slot-batch-detail")
        L("#sc-back").click()
        assert ss("placement").is_hidden()
        applied_layout=dict(batch,step=1,actual=1,through=1,sequence=2,
            sha256=batch["copy_sha256"],size=batch["steps"][0]["size"],stamp="9"*64)
        update("change_slot_session",applied_layout)
        ss("next").click()
        assert ss("placement").is_enabled()
        selection=dict(batch=dict(id="dragon_egg",col=0,row=0,count=16,spacing=1))
        doc=dict(format="ctw-object-layout/1",file=batch["file"],source_sha256=batch["source_sha256"],
            copy_sha256=batch["copy_sha256"],revision=batch["layout_revision"],selection=selection)
        added=[dict(id="dragon_egg",col=i%4,row=i//4,source=77,serial=310000+i) for i in range(16)]
        proof=dict(first=310000,next=310016,rows=added,original=107,added_bytes=144*16,links=720,
            rooms=5,residents=3,creatures=122,globals=70,ground=7,quests=29,restored_sha256=batch["source_sha256"])
        plan=dict(format="ctw-object-placement/1",file=batch["file"],layout=doc,kind="batch",
            width=35,height=25,stock=1800,technologies=260,original_bytes=8262,result_bytes=8262+144*16,
            result_sha256="5"*64,proof=proof,loaded_in_game=False,marker_origin="copy",origins=[[10,15]]*16)
        placement=dict(id=batch["id"],stamp=applied_layout["stamp"],ok=True,isolated=True,read_only=True,
            loaded_in_game=False,revision="a"*64,project=plan)
        for change in (dict(stamp=batch["stamp"]),dict(loaded_in_game=True),dict(project=dict(plan,marker_origin="game")),
           dict(project=dict(plan,origins=[[0,0]]*16)),dict(project=dict(plan,proof=dict(proof,next=310017))),
           dict(project=dict(plan,proof=dict(proof,rows=added[:1]*16))),
           dict(project=dict(plan,proof=dict(proof,rows=[dict(added[0],id="portal"),*added[1:]]))),
           dict(project=dict(plan,layout=dict(doc,revision="0"*64)))):
            update("preview_slot_placement",dict(placement,**change))
            ss("placement").click()
            assert not L("#slp-export").count() and ss("undo").is_enabled()
        update("preview_slot_placement",placement)
        ss("placement").click()
        assert last("preview_slot_placement")==dict(id=batch["id"],stamp=applied_layout["stamp"])
        assert L("[data-added-object]").count()==16 and not last("export_slot_placement")
        fit("slot-placement")
        folder="D:/独立副本/"+"长目录"*35
        saved=dict(placement,path=folder,save_path=folder+"/applied/game2.sav",original_path=folder+"/original/game2.sav",
            project_path=folder+"/placement.json")
        for changed in (dict(revision="b"*64),dict(save_path=saved["original_path"]),dict(project=dict(plan,result_sha256="6"*64))):
            update("export_slot_placement",dict(saved,**changed))
            L("#slp-export").click()
            assert "不符" in L("#slp-note").inner_text() and not L("#slp-path").count()
        update("export_slot_placement",saved)
        L("#slp-export").click()
        assert last("export_slot_placement")==dict(id=batch["id"],stamp=applied_layout["stamp"],revision=placement["revision"])
        assert L("#slp-path").inner_text()==saved["save_path"] and L("#slp-export").is_hidden()
        fit("slot-placement-saved")
        L("#sc-back").click()
        ss("list").click()
        update("open_saved_placement",dict(saved,id=None,stamp=None))
        ss("reopen-placement").click()
        assert L("#slp-export").is_hidden() and "复核通过" in L("#slp-note").inner_text()
        L("#sc-back").click()
        ss("back").click()
        assert b("slot-view").is_visible() and b("slot-run").is_enabled()

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=saves")
        page.evaluate("async()=>{navigate('saves');await CTWLive.refresh()}")
        open_panel()
        assert b("slot").is_visible() and b("slot-view").is_hidden()
        assert not last("preview_project_slots") and not last("rehearse_project_slot")
        assert b("choose").bounding_box()["y"]==b("inspect").bounding_box()["y"]
        fit("slot-archive")
        for choice in [dict(sample,choices=[]),dict(sample,choices=[],skipped=1)]:
            update("preview_project_slots",choice)
            b("slot").click()
            assert b("slot-view").is_hidden() and b("rehearse").is_enabled()
            assert "单独演练" in b("status").inner_text()
        bad_whole=[
            dict(whole,loaded_in_game=True),dict(whole,rehearsal_only=False),
            dict(whole,files=[]),dict(whole,slot="../slot2"),dict(whole,applied=original),
            dict(whole,files=files+[dict(files[0],name="GAME1.SAV")]),
            dict(whole,files=[dict(files[0],name="game1.sav.bak.bak"),*files[1:]]),
            dict(whole,files=[*files[:2],dict(original,size=8261),*files[3:]]),
            dict(whole,files=files[:4]),dict(whole,files=[dict(x,size=63000000) for x in files]),
        ]
        for bad in bad_whole:
            update("preview_project_slots",dict(sample,choices=[dict(a,whole_slot=bad)]))
            b("slot").click()
            assert b("slot-view").is_hidden() and "不一致" in b("status").inner_text()
        for bad in [dict(sample,revision="f"*64),dict(sample,choices=[a,a]),
                    dict(sample,choices=[a,dict(c,stamp=a["stamp"])]),dict(sample,file="game1.sav")]:
            update("preview_project_slots",bad)
            b("slot").click()
            assert b("slot-view").is_hidden() and "不一致" in b("status").inner_text()
        assert not last("rehearse_project_slot")
        update("preview_project_slots",dict(sample,choices=[a,c]))
        b("slot").click()
        assert last("preview_project_slots")==dict(revision=rev)
        assert b("slot-select").is_enabled() and b("slot-select").input_value()==""
        assert b("slot-run").is_disabled() and b("slot-keep").is_disabled()
        assert b("slot-trial").is_disabled()
        b("slot-select").select_option(a["stamp"])
        b("slot-keep").check()
        b("slot-select").select_option(c["stamp"])
        assert not b("slot-keep").is_checked() and b("slot-run").is_enabled()
        assert L("#sp-slot-table tr").count()==6 and L("#sp-slot-table tr[data-target]").count()==1
        assert "game2.sav" in L("#sp-slot-table tr[data-target]").inner_text()
        fit("slot-matches")
        sessions()
        b("slot-run").click()
        args=dict(revision=rev,slot=whole["slot"],profile=c["profile"],stamp=c["stamp"],retain=False)
        assert last("rehearse_project_slot")==args
        assert "逐字节一致" in b("status").inner_text() and "未保留" in b("status").inner_text()
        b("slot-back").click()
        assert b("slot").is_enabled() and b("inspect").is_enabled() and b("slot-view").is_hidden()
        update("preview_project_slots",sample)
        for bad in [dict(answer,unchanged=4),dict(answer,revision="0"*64),
                    dict(answer,path="unexpected"),dict(answer,whole_slot=dict(whole,files=[
                        dict(files[0],sha256="a"*64),*files[1:]])),
                    dict(answer,returned=applied),dict(answer,whole_slot=None)]:
            update("rehearse_project_slot",bad)
            b("slot").click()
            assert b("slot-select").is_disabled() and b("slot-run").is_enabled()
            b("slot-run").click()
            assert b("slot-view").is_hidden() and b("slot").is_enabled()
            assert "不一致" in b("status").inner_text()
        b("slot").click()
        b("slot-keep").check()
        update("rehearse_project_slot",dict(answer,path="D:/reports/slot-project-2"))
        b("slot-run").click()
        assert last("rehearse_project_slot")==dict(args,profile=a["profile"],stamp=a["stamp"],retain=True)
        assert "slot-project-2" in b("status").inner_text()
        assert b("slot-run").is_hidden() and b("slot-select").is_hidden()
        fit("slot-kept")
        b("slot-back").click()
        assert "slot-project-2" in b("status").inner_text()
        for bad in bad_whole:
            update("open_retained_project",dict(preview,whole_slot=bad))
            b("choose").click()
            assert b("slot").is_hidden() and b("inspect").is_disabled()
        update("open_retained_project",dict(preview,whole_slot=whole))
        b("choose").click()
        count=page.evaluate("__calls.length")
        assert "整槽文件" in b("slot").inner_text()
        b("slot").click()
        assert b("slot-options").is_hidden() and b("slot-actions").is_hidden()
        assert L("#sp-slot-table tr").count()==6
        assert not page.evaluate("__calls.slice("+str(count)+").includes('preview_project_slots')")
        fit("slot-reopened")
        b("slot-back").click()
        update("rehearse_retained_project",answer)
        b("rehearse").click()
        assert "还原整槽" in b("status").inner_text() and "6 份文件" in b("status").inner_text()
        update("rehearse_retained_project",dict(answer,unchanged=4))
        b("rehearse").click()
        assert b("inspect").is_disabled() and "不一致" in b("status").inner_text()
        update("open_retained_project",preview)
        b("choose").click()
        page.evaluate("__defer.preview_project_slots=true")
        b("slot").click()
        assert b("choose").is_disabled() and b("rehearse").is_disabled()
        page.click('.dialog-head [data-action="close-dialog"]')
        open_panel()
        page.evaluate("__pending.preview_project_slots.shift().resolve(__F.preview_project_slots)")
        assert b("slot-view").is_hidden() and b("choose").is_enabled()
        assert not errors and not page.evaluate("window.__CTW_ERRORS||[]")
        print("OK",width,height,"whole-slot selection, archive, source conflicts, stale response")
    except Exception:
        print(errors,L(".dialog").all_inner_texts()[-1:]);raise
    finally:
        page.close()


if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--output",type=Path)
    output=p.parse_args().output
    if output:
        output.mkdir(parents=True,exist_ok=True)
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        for dims in [(1100,700),(1280,760),(1600,1000)]:
            run(browser,*dims,output)
        browser.close()
