"""Replay edits to a partial research node and combine isolated projects using mock IPC."""
from pathlib import Path
import argparse
import json
from hashlib import sha256

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def run(browser, width, height, output):
    f=fixtures()
    f["connection_status"]["read_only_build"]=27313933
    source_bytes,copy_bytes=b'a'*8192,b'b'*8192
    original=dict(file="game1.sav",slot="slot2",sha256=sha256(source_bytes).hexdigest())
    tech=[dict(id=f"node_{i}",title=f"科技 {i}",state=i%3,progress=[0,.25,1][i%3]) for i in range(65)]
    tech[0]["title"]="<图纸>"
    tech[64]["progress"]=1.1
    disk=dict(original,size=len(source_bytes),ok=True,entries=[dict(id="wood",title="木材",quantity=1),
              dict(id="cap",title="旧帽",quantity=0),dict(id="hat",title="新帽",quantity=1)],chain_length=3,
              technology_count=len(tech),technology=tech)
    f["get_offline_save_data"]=disk
    common=dict(file=original["file"],source_sha256=original["sha256"])
    inv=dict(common,format="ctw-inventory-copy/1",copy_sha256="d"*64,changed=1,entries=[dict(id="wood",before=1,after=3)])
    chart=dict(common,format="ctw-map-copy/1",candidate_sha256="e"*64,cells=5,front=2,inner=2,water=1,explored=1,blocked=None)
    edit=dict(id="node_1",before=1,progress=.25,after=2)
    plan=dict(technology=[edit],map=None,inventory=None)
    project=dict(common,format="ctw-save-project/1",copy_sha256=sha256(copy_bytes).hexdigest(),plan=plan,total_technology=len(tech),
                 total_inventory=3,quests=4,tiles=23000,changed_bytes=4)
    review=dict(ok=True,read_only=True,revision="c"*64,verified_rollback=True,project=project)
    f.update(preview_save_project=review)
    errors=[]
    page=browser.new_page(viewport={"width":width,"height":height})
    page.set_default_timeout(5700)
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    L=page.locator

    def button(k):
        return L("#sp-"+k)

    def update(k,v):
        page.evaluate("([k,v])=>__F[k]=v",[k,v])

    def last(k):
        return page.evaluate("k=>__callArgs.filter(x=>x.name===k).at(-1)?.args",k)

    def import_doc(value):
        data=value if isinstance(value,bytes) else json.dumps(value).encode()
        button("file").set_input_files(dict(name="project.json",mimeType="application/json",buffer=data))
        page.wait_for_function("()=>!document.querySelector('#sp-import').disabled")

    def verify(raw, expected):
        button("copy-file").set_input_files(dict(name="example.sav",mimeType="application/octet-stream",buffer=raw))
        page.wait_for_function("s=>document.querySelector('#sp-status').textContent.includes(s) && !document.querySelector('#sp-check').disabled",arg=expected)

    def follow(raw, result=None, name="重存档.sav"):
        if result is not None:
            update("review_saved_project",result)
        button("later-file").set_input_files(dict(name=name,mimeType="application/octet-stream",buffer=raw))
        page.wait_for_function("()=>!document.querySelector('#sp-later').hidden||!document.querySelector('#sp-compare').disabled")

    def fit(name):
        if output:
            page.screenshot(path=str(output/(name+"-"+str(width)+".png")))
        issues=page.evaluate("""()=>Array.from(document.querySelectorAll('.dialog,.dialog .btn,.sp-line,.sp-scroll,[data-inv-open]'))
          .filter(e=>e.clientWidth>0&&(e.clientWidth+1<e.scrollWidth||
            !e.classList.contains('sp-scroll')&&e.clientHeight+1<e.scrollHeight))
          .map(e=>[e.id,e.clientWidth,e.scrollWidth,e.clientHeight,e.scrollHeight])""")
        assert not issues,(width,issues)

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=saves")
        page.evaluate("async()=>{navigate('saves','inventory');await CTWLive.refresh()}")
        page.click('[data-offline-tab="tech"]')
        trigger=L('[data-inv-open="disk"]')
        trigger.click()
        assert not last("preview_save_project")
        assert L("[data-sp-row]").count()==65 and L('[data-sp-row="64"]').is_disabled()
        assert "<图纸>" in L(".sp-scroll").inner_text()
        L('[data-sp-row="1"]').check()
        button("apply").click()
        assert "100%" in L(".sp-edited").inner_text() and button("export").is_disabled()
        button("target").select_option("reset")
        button("apply").click()
        assert not L(".sp-edited").count() and button("check").is_disabled()
        button("undo").click()
        button("search").fill("node_21")
        assert "筛选外 1" in button("count").inner_text()
        button("search").fill("")
        button("filter").select_option("partial")
        assert L("[data-sp-row]").count()==21
        button("pick").click()
        assert "已选 21" in button("count").inner_text()
        button("clear").click()
        button("filter").select_option("all")
        button("pick").click()
        assert "已选 64" in button("count").inner_text()
        button("clear").click()
        button("check").click()
        assert button("export").is_enabled()
        assert last("preview_save_project")==dict(source=dict(original,profile="x"),document=None,plan=plan)
        fit("tech-plan")
        assert button("verify").is_enabled()
        verify(copy_bytes[:-1],"文件长度与预览不符")
        verify(source_bytes,"原档内容")
        verify(b'0'+copy_bytes[1:],"文件与预览不一致")
        assert button("export").is_enabled()
        update("preview_save_project",dict(review,revision="9"*64))
        verify(copy_bytes,"原档或方案已变化")
        assert button("export").is_disabled() and button("verify").is_disabled()
        update("preview_save_project",review)
        button("check").click()
        verify(copy_bytes,"SHA-256 与当前方案一致")
        assert not last("export_save_project") and button("export").is_enabled()
        assert "科技 1 项、库存 0 项、地图 0 格" in button("status").inner_text()
        for invalid in [b"invalid",dict(project,file="game2.sav"),dict(chart,blocked="只能保存草稿"),
                        dict(project,plan=dict(plan,technology=[edit,edit])),
                        dict(project,plan=dict(plan,technology=[dict(edit,progress=.1)]))]:
            import_doc(invalid)
            assert button("export").is_disabled() and L(".sp-edited").count()==1
        for wrong in [dict(review,read_only=False),dict(review,verified_rollback=False),
                      dict(review,project=dict(project,plan=dict(plan,technology=[]))),
                      dict(review,project=dict(project,total_inventory=5))]:
            update("preview_save_project",wrong)
            button("check").click()
            assert button("export").is_disabled() and "不一致" in button("status").inner_text()
        combined=dict(project,plan=dict(plan,inventory=inv,map=chart))
        both=dict(review,project=combined)
        # Only an explicit transfer may merge drafts, and only on the same profile,
        # slot, file and hash. Replaying a wrong preview keeps the current plan.
        put="([identity,k,doc])=>CTWProjectPart(identity,k,doc)"
        origin=dict(original,profile="x")
        page.evaluate(put,[dict(origin,profile="other"),"map",chart])
        page.evaluate(put,[dict(origin,slot="slot23"),"map",chart])
        button("search").fill("node")
        assert button("transfer").is_hidden()
        page.evaluate(put,[origin,"inventory",inv])
        page.evaluate(put,[origin,"map",chart])
        button("search").fill("")
        button("transfer").click()
        assert L("[data-sp-part]:checked").count()==2
        fit("transfer-parts")
        update("preview_save_project",review)
        button("transfer-use").click()
        assert "不一致" in button("transfer-hint").inner_text()
        update("preview_save_project",both)
        button("transfer-use").click()
        assert button("export").is_enabled() and last("preview_save_project")["plan"]==combined["plan"]
        button("transfer").click()
        assert button("transfer-use").is_disabled() and L("[data-sp-part]:disabled").count()==2
        button("transfer-clear").click()
        assert button("transfer").is_hidden() and button("export").is_enabled()
        button("undo").click()
        assert button("inventory").is_disabled() and button("map").is_disabled()
        assert L(".sp-edited").count()==1 and button("export").is_disabled()
        update("preview_save_project",dict(review,project=dict(project,plan=dict(plan,inventory=inv))))
        import_doc(inv)
        assert button("inventory").is_enabled()
        update("preview_save_project",both)
        import_doc(chart)
        assert button("map").is_enabled() and button("export").is_enabled()
        assert button("residents").is_hidden()
        skill_doc=dict(common,format="ctw-resident-copy/1",serial=312,copy_sha256="6"*64,
                       changes=[dict(id="miner",before=10,requested=0,after=0)])
        stock=[dict(id="cap",before=0,after=1),dict(id="hat",before=1,after=0)]
        gear_doc=dict(common,format="ctw-resident-copy/2",serial=803,copy_sha256="7"*64,
                      changes=[],equipment=[dict(key="helmet",before="cap",after="hat")],inventory=stock)
        one=dict(combined,plan=dict(combined["plan"],residents=[skill_doc]),resident_stock=[])
        two=dict(combined,plan=dict(combined["plan"],residents=[skill_doc,gear_doc]),resident_stock=stock)
        slots=[dict(key=k,title="头盔" if k=="helmet" else k,**{"class":k})
               for k in ["helmet","axe","pick","boots","weapon","armor","item_1","item_2"]]
        def member(serial,skills,cap):
            return dict(serial=serial,name="<同名>",skills=skills,capacity=dict(base=3,carried=1,bonus=0,total=3),equipment=[
                dict(key=k["key"],id=cap if k["key"]=="helmet" else "",protected=False) for k in slots])
        people=[member(312,[dict(id="miner",value=10)],""),member(803,[],"cap")]
        profiles=[dict(id=k,title=k,skills=[dict(id=k,title="矿工" if k=="miner" else k)])
                  for k in ("miner","cook","smith","hunter","mage")]
        options=dict(common,ok=True,read_only=True,profiles=profiles,slots=slots,people=people,
            items=[dict(id=k,title=n,available=v,bonus=0,**{"class":"helmet"}) for k,n,v in (("cap","旧帽",0),("hat","新帽",1))])
        def st(k):
            return L("#st-"+k)
        update("read_saved_training",dict(options,file="game2.sav"))
        button("training").click()
        assert "所选世界不符" in st("note").inner_text() and st("body").is_hidden()
        st("back").click()
        update("read_saved_training",options)
        button("training").click()
        assert st("check").is_disabled() and not L("[data-st-person]:checked").count()
        st("select").click()
        assert L("[data-st-person]:checked").count()==2
        st("level").fill("-1")
        assert st("check").is_disabled()
        st("level").fill("0")
        req=dict(serials=[312,803],profile="miner",level=0,equipment=[])
        summary=dict(common,request=req,changed=1,skipped=[dict(serial=803,reason="未持有对应技能")])
        valid=dict(review,project=one,training=summary)
        for wrong in [dict(valid,training=dict(summary,request=dict(req,level=1))),
                      dict(valid,training=dict(summary,skipped=[])),dict(valid,verified_rollback=False),
                      dict(valid,project=dict(one,plan=dict(one["plan"],technology=[]))),
                      dict(valid,project=dict(one,plan=dict(one["plan"],residents=[gear_doc])))]:
            update("preview_saved_training",wrong)
            st("check").click()
            assert st("add").is_disabled() and "不一致" in st("note").inner_text()
        update("preview_saved_training",valid)
        st("check").click()
        assert last("preview_saved_training")["request"]==req
        assert st("add").is_enabled() and "未持有" in st("panel").inner_text()
        fit("training-skills")
        # A checked preset must never reuse the previous, lowering preview.
        st("raise").check()
        miner=L('tr:has([data-st-person="312"]) td').last
        assert st("add").is_disabled() and miner.inner_text()=="无需调整"
        raised=dict(req,raise_only=True)
        protected=dict(summary,request=raised,changed=0,
                       skipped=[dict(serial=312,reason="符合预设，无需调整"),*summary["skipped"]],
                       preserved=[dict(serial=312,id="miner",value=10)])
        no_change=dict(ok=True,read_only=True,project=None,training=protected)
        update("preview_saved_training",dict(no_change,training=dict(protected,preserved=[])))
        st("check").click()
        assert last("preview_saved_training")["request"]==raised
        assert st("add").is_disabled() and "不一致" in st("note").inner_text()
        update("preview_saved_training",no_change)
        st("check").click()
        assert "保留 1 项较高技能" in st("note").inner_text() and st("add").is_disabled()
        st("raise").uncheck()
        assert "矿工 → 0" in miner.inner_text() and "保留 1 项" not in st("note").inner_text()
        update("preview_saved_training",valid)
        st("level").fill("7.5")
        assert st("add").is_disabled()
        st("level").fill("0")
        st("check").click()
        assert last("preview_saved_training")["request"]==req
        st("add").click()
        assert button("export").is_enabled() and button("residents").inner_text()=="居民 1 人"
        button("training").click()
        assert L('[data-st-person="312"]').is_disabled()
        st("search").fill("#803")
        st("select").click()
        assert L("[data-st-person]:checked").count()==1
        st("raise").check()
        st("profile").select_option("")
        assert st("raise").is_disabled() and st("level").is_disabled() and st("check").is_disabled()
        st("gear").click()
        L('[data-st-slot="helmet"]').select_option("hat")
        assert "已带 1 · 预计容量 3" in st("panel").inner_text()
        gear_req=dict(serials=[803],profile=None,level=None,equipment=[["helmet","hat"]])
        update("preview_saved_training",dict(review,project=two,training=dict(summary,request=gear_req,skipped=[])))
        st("check").click()
        assert last("preview_saved_training")["request"]==gear_req
        assert st("add").is_enabled() and "新帽 1 → 0" in st("stock").inner_text()
        assert "旧帽 → 新帽" in st("panel").inner_text()
        fit("training-gear")
        st("add").click()
        assert button("residents").inner_text()=="居民 2 人"
        button("undo").click()
        assert button("residents").inner_text()=="居民 1 人"
        button("redo").click()
        assert button("residents").inner_text()=="居民 2 人"
        button("undo").click()
        button("undo").click()
        assert button("residents").is_hidden() and button("export").is_disabled()
        update("preview_save_project",dict(review,project=one))
        import_doc(skill_doc)
        assert button("residents").is_enabled() and "居民 1 人" in button("residents").inner_text()
        import_doc(skill_doc)
        assert "已经导入" in button("status").inner_text() and button("export").is_disabled()
        for damaged in [dict(gear_doc,inventory=[]),dict(gear_doc,inventory=list(reversed(stock))),
                        dict(gear_doc,equipment=[dict(key="helmet",before="hat",after="cap")]),
                        dict(gear_doc,source_sha256="0"*64),dict(gear_doc,format="ctw-resident-copy/1")]:
            import_doc(damaged)
            assert button("export").is_disabled() and "居民 1 人" in button("residents").inner_text()
        update("preview_save_project",dict(review,project=dict(two,resident_stock=[])))
        import_doc(gear_doc)
        assert button("export").is_disabled() and "居民 1 人" in button("residents").inner_text()
        update("preview_save_project",dict(review,project=two,resident_labels=dict(
            names={"312":"金属匠","803":"<同名>"},fields={"miner":"矿工","helmet":"头盔"})))
        import_doc(gear_doc)
        assert button("export").is_enabled() and "居民 2 人" in button("residents").inner_text()
        fit("project-with-residents")
        button("residents").click()
        assert "新帽 1 → 0" in L(".sp-people-stock").inner_text() and L("[data-sp-remove-person]").count()==2
        assert "头盔 · 旧帽 → 新帽" in L(".sp-people").inner_text() and "<同名>" in L(".sp-people").inner_text()
        fit("project-residents")
        button("people-back").click()
        assert button("export").is_enabled()
        import_doc(dict(gear_doc,serial=901))
        assert button("export").is_disabled() and "总库存" in button("status").inner_text()
        button("residents").click()
        L("[data-sp-remove-person]").first.click()
        assert "居民 1 人" in button("residents").inner_text() and button("export").is_disabled()
        button("undo").click()
        assert "居民 2 人" in button("residents").inner_text()
        button("redo").click()
        button("residents").click()
        L("[data-sp-remove-person]").click()
        assert button("residents").is_hidden()
        shorter=copy_bytes[:-18]
        removed_doc=dict(skill_doc,format="ctw-resident-copy/3",length_delta=-18,
                         changes=[dict(id="miner",before=10,requested=None,after=None)])
        resize=dict(combined,copy_sha256=sha256(shorter).hexdigest(),length_delta=-18,
                    plan=dict(combined["plan"],residents=[removed_doc]),resident_stock=[])
        for damaged in [dict(removed_doc,length_delta=18),dict(removed_doc,format="ctw-resident-copy/1")]:
            import_doc(damaged)
            assert button("residents").is_hidden() and button("export").is_disabled()
        update("preview_save_project",dict(review,project=dict(resize,length_delta=18)))
        import_doc(removed_doc)
        assert button("residents").is_hidden() and button("export").is_disabled()
        update("preview_save_project",dict(review,project=resize))
        import_doc(removed_doc)
        assert button("export").is_enabled()
        verify(copy_bytes,"文件长度与预览不符")
        verify(shorter,"SHA-256 与当前方案一致")
        # The same kind can occur three times at the same coordinate. Only
        # two ordinals were picked. An unrelated object in this cell survives.
        anchor=dict(id="pillar",col=4,row=2)
        lamp=dict(anchor,id="<lamp>")
        tower=dict(id="tower",col=6,row=3)
        other=dict(id="box",col=10,row=8)
        projection=dict(area=dict(left=4,top=2,right=6,bottom=3),action=dict(kind="remove"),
                        source=[anchor,anchor,tower],copies=[],expected=[lamp,anchor,other],
                        unselected_inside=2,unselected_outside=1,shared_cells=[lamp,anchor])
        obj_doc=dict(format="ctw-save-object-plan/1",source_sha256=original["sha256"],sha256="9"*64,
                     read_only=True,executed=False,captured_ms=11,width=230,height=100,outside=1,moving=1,
                     before=[anchor,lamp,anchor,anchor,tower,other],selected=[0,2,4],projection=projection)
        proof=dict(removed=3,retained=5,same_cell_kept=2,removed_bytes=450,relocated_links=7,
                   rewritten_bytes=12,ownership_confirmed=False,can_delete=False)
        cut=shorter[:-450]
        joint=dict(resize,plan=dict(resize["plan"],objects=obj_doc),object_removal=proof,changed_bytes=512,
                   length_delta=resize["length_delta"]-450,copy_sha256=sha256(cut).hexdigest())
        assert button("objects").is_hidden()
        for bad in [dict(obj_doc,source_sha256="0"*64),dict(obj_doc,selected=[0,0,4]),
                    dict(obj_doc,selected=[2,0,4]),dict(obj_doc,executed=True),
                    dict(obj_doc,projection=dict(projection,shared_cells=[lamp])),
                    dict(obj_doc,projection=dict(projection,expected=[lamp,tower,other])),
                    dict(obj_doc,projection=dict(projection,action=dict(kind="copy",left=1,top=1)))]:
            import_doc(bad)
            assert button("objects").is_hidden() and button("export").is_disabled()
        for bad in [dict(joint,length_delta=-450),dict(joint,object_removal=dict(proof,removed=1)),
                    dict(joint,object_removal=dict(proof,can_delete=True)),
                    dict(joint,object_removal=dict(proof,rewritten_bytes=0))]:
            update("preview_save_project",dict(review,project=bad))
            import_doc(obj_doc)
            assert button("objects").is_hidden() and button("export").is_disabled()
        update("preview_save_project",dict(review,project=joint))
        import_doc(obj_doc)
        assert "对象 3 项" in button("objects").inner_text() and button("export").is_enabled()
        assert button("objects").bounding_box()["y"]==button("import").bounding_box()["y"]
        verify(cut,"SHA-256 与当前方案一致")
        fit("joint-plan")
        import_doc(obj_doc)
        assert "已有对象清单" in button("status").inner_text()
        button("check").click()
        button("objects").click()
        assert L("[data-sp-object]").count()==2 and "同格保留 2 条" in button("order-view").inner_text()
        assert L("[data-sp-object]").first.locator("td").all_inner_texts()==["pillar","4, 2","3","2","1"]
        fit("joint-objects")
        button("objects-back").click()
        button("objects").click()
        button("objects-drop").click()
        assert button("objects").is_hidden() and button("export").is_disabled()
        button("undo").click()
        assert button("objects").is_visible() and button("export").is_disabled()
        button("redo").click()
        assert button("objects").is_hidden()
        # A room anchor has to be unique in the source. The original pillar
        # list remains useful for testing standalone manual removals only.
        room_doc=dict(obj_doc,selected=[4],projection=dict(projection,source=[tower],
                      expected=[anchor,lamp,anchor,anchor,other],shared_cells=[],
                      area=dict(left=6,right=6,top=3,bottom=3),unselected_inside=0,unselected_outside=5))
        area=dict(left=4,top=2,right=7,bottom=4)
        mark=dict(template_key="2"*64,label="tower.map",scope="both",object_sha256=obj_doc["sha256"],
                  ownership_confirmed=False,can_delete=False,released_layers=1,
                  selection=dict(area=area,front=2,inner=2,registration=1,anchors_kept=1,unselected=0,overlap=2,occupied=1,scope="both"))
        front=dict(layer="front",left=5,right=6,top=3,bottom=3,filter=dict(only=7),target=65535)
        inner=dict(front,layer="inner",right=5,top=2)
        paired_map=dict(chart,picked_room=mark,water=0,explored=0,cells=3,steps=[front,inner],clear_segments=2)
        paired=dict(joint,plan=dict(joint["plan"],map=paired_map,objects=room_doc),
                    object_removal=dict(proof,removed=1,same_cell_kept=0,retained=7))
        old_calls=page.evaluate("__calls.filter(k=>k==='preview_save_project').length")
        for change in [dict(cells=4),dict(picked_room=dict(mark,released_layers=2)),
                       dict(picked_room=dict(mark,selection=dict(mark["selection"],area=dict(area,right=5)))),
                       dict(picked_room=dict(mark,selection=dict(mark["selection"],unselected=1))),
                       dict(steps=[front,dict(inner,layer="front")]),
                       dict(steps=[front,dict(inner,left=4,right=4)]),
                       dict(steps=[dict(front,left=3),inner]),dict(steps=[dict(front,filter="any"),inner]),
                       dict(steps=[dict(front,target=0),inner]),dict(steps=[front,inner,inner],clear_segments=3)]:
            import_doc(dict(paired,plan=dict(paired["plan"],map=dict(paired_map,**change))))
            assert "结构范围" in button("status").inner_text(),change
        import_doc(dict(paired,plan=dict(paired["plan"],objects=obj_doc)))
        assert "结构范围" in button("status").inner_text()
        assert page.evaluate("__calls.filter(k=>k==='preview_save_project').length")==old_calls
        update("preview_save_project",dict(review,project=paired))
        import_doc(paired)
        assert button("export").is_enabled() and "绑定" in button("map").get_attribute("title")
        import_doc(chart)
        assert "已绑定" in button("status").inner_text()
        button("objects").click()
        assert "tower.map" in button("order-view").inner_text()
        button("objects-drop").click()
        assert button("objects").is_hidden() and button("map").is_disabled()
        button("undo").click()
        assert button("objects").is_visible() and button("map").is_enabled()
        button("map").click()
        assert button("objects").is_hidden() and button("map").is_disabled()
        import_doc(paired_map)
        assert "已绑定" in button("status").inner_text()
        update("preview_save_project",dict(review,project=resize))
        import_doc(resize)
        button("residents").click()
        assert "10 → 无" in L(".sp-people").inner_text()
        L("[data-sp-remove-person]").click()
        assert button("residents").is_hidden()
        update("preview_save_project",both)
        button("map").click()
        assert button("map").is_disabled() and button("export").is_disabled()
        button("undo").click()
        assert button("map").is_enabled() and button("export").is_disabled()
        button("redo").click()
        import_doc(combined)
        assert json.loads(last("preview_save_project")["document"])==combined and button("export").is_enabled()
        good=dict(both,project_path="export/save-project.json",save_path="export/game1.sav")
        update("export_save_project",dict(good,revision="3"*64))
        button("export").click()
        assert "不一致" in button("status").inner_text()
        update("export_save_project",good)
        button("check").click()
        button("export").click()
        assert "save-project.json" in button("status").inner_text()
        assert last("export_save_project")==dict(source=dict(original,profile="x"),plan=combined["plan"],revision=both["revision"])
        fit("tech-export")
        assert button("export").is_disabled() and button("verify").is_enabled()
        verify(copy_bytes,"SHA-256 与当前方案一致")
        assert button("export").is_disabled() and "科技 1 项、库存 1 项、地图 5 格" in button("status").inner_text()
        assert last("preview_save_project")==dict(source=dict(original,profile="x"),plan=combined["plan"],document=None)
        fit("tech-verified")
        # The follow-up file has a different size and a different digest.
        # One target cell has two changed fields plus a third, unrelated layer.
        latest=b"later"*3600
        request=dict(ok=True,read_only=True,same_world_confirmed=False,original_sha256=original["sha256"],
             copy_sha256=project["copy_sha256"],revision=both["revision"],sha256=sha256(latest).hexdigest(),
             width=230,height=100,target_cells=5,materials=["","stone","wood"],
             layers=[[0,0,4,1,0,0],[1,1,4,0,2,0],[3,4,4,0,0,1],[2,2,230,0,129,131],
                     [3,0,451,0,1,1],[1,0,511,1,2,2],[0,0,512,0,2,2]],
             records=[dict(kind=4,status=3,id="wood",title="木材",before=[1,0],expected=[3,0],actual=None),
                      dict(kind=5,status=0,id="node_1",title="<科技>",before=[1,.25],expected=[2,1],actual=[2,1])],
             counts=[[2,0,0,0,0],[1,1,0,0,0],[0,0,1,0,0],[1,0,0,0,1],[0,0,0,1,0],[1,0,0,0,0]],
             quests=[dict(id="<任务>",before=dict(listed=True,progress="1/2"),
                          after=dict(listed=True,progress="2/2"))])
        assert button("later").is_hidden() and button("compare").is_enabled()
        exports=page.evaluate("__calls.filter(n=>n==='export_save_project').length")
        follow(b"xx",name="bad.sav")
        assert "64 MB" in button("status").inner_text() and not last("review_saved_project")
        follow(latest,name="bad.zip")
        assert "64 MB" in button("status").inner_text()
        for bad in [dict(request,revision="6"*64),dict(request,sha256="8"*64),
                    dict(request,read_only=False),dict(request,same_world_confirmed=True),dict(request,boundary={}),
                    dict(request,counts=[]),dict(request,records=[]),dict(request,layers=request["layers"]*2),
                    dict(request,target_cells=4),dict(request,original_sha256="9"*64),
                    dict(request,records=[dict(request["records"][0],id="stone"),request["records"][1]]),
                    dict(request,records=[request["records"][0],dict(request["records"][1],before=[1,.35])]),
                    dict(request,copy_sha256="1"*64),dict(request,width=100)]:
            follow(latest,bad)
            assert "不一致" in button("status").inner_text() and button("later").is_hidden()
        follow(latest,request)
        assert L("#sc-zone").count()==0 and L('#sc-kind option[value="boundary"]').count()==0
        assert button("editor").is_hidden() and L("#sc-state").input_value()=="needed"
        assert "3（编码 131）" in button("later").inner_text() and L("[data-sc-state]").count()==3
        assert "缺少记录" in button("later").inner_text()
        fit("tech-compare")
        packet=page.evaluate("""()=>{
          const data=__callArgs.filter(x=>x.name==='review_saved_project').at(-1).args;
          const n=new DataView(data.buffer).getUint32(0,true);
          return [JSON.parse(new TextDecoder().decode(data.slice(4,4+n))),data.length-4-n];
        }""")
        assert packet==[dict(source=dict(original,profile="x"),plan=combined["plan"],revision=both["revision"],sha256=request["sha256"]),len(latest)]
        L("#sc-state").select_option("all")
        assert L("[data-sc-state]").count()==10 and "<科技>" in button("later").inner_text()
        L("#sc-find").fill("4，0")
        assert L("[data-sc-state]").count()==3
        L("#sc-find").fill("")
        L("#sc-kind").select_option("6")
        assert "<任务>" in button("later").inner_text() and "2/2" in button("later").inner_text()
        assert L("[data-sc-state]").count()==1
        L("#sc-back").click()
        assert button("export").is_disabled() and button("compare").is_enabled()
        delta=dict(ok=True,added=1,removed=2,renumbered=1,before_count=4,after_count=3,before_rooms=2,after_rooms=1,rooms_changed=True,
                   rows=[dict(id="portal",name="主传送门",col=5,row=4,on_map=True,moving=False,before=[12,13],after=[]),
                         dict(id="camp",name="营地",col=1,row=-1,on_map=False,moving=False,before=[],after=[9]),
                         dict(id="test",name="<img src=x>",col=6,row=3,on_map=True,moving=False,before=[14],after=[19])])
        for wrong in [dict(delta,added=2),dict(delta,after_count=4),dict(delta,renumbered=2),
                      dict(delta,rows=[dict(delta["rows"][0],moving=True)]+delta["rows"][1:]),
                      dict(delta,rows=[dict(delta["rows"][0],before=[12,12])]+delta["rows"][1:])]:
            follow(latest,dict(request,objects=wrong))
            assert "不一致" in button("status").inner_text() and button("later").is_hidden()
        follow(latest,dict(request,objects=delta))
        L("#sc-kind").select_option("7")
        assert L("#sc-state").input_value()=="4" and L("[data-sc-state]").count()==3
        assert all(s in button("later").inner_text() for s in ["主传送门","#13","图外","<img src=x>"])
        assert not L("#sc-totals img, .sp-scroll img").count()
        L("#sc-find").fill("1，-1")
        assert L("[data-sc-state]").count()==1 and "#9" in L("[data-sc-state]").inner_text()
        L("#sc-find").fill("5,4")
        assert L("[data-sc-state]").count()==1 and "主传送门" in L("[data-sc-state]").inner_text()
        L("#sc-find").fill("")
        fit("tech-compare-objects")
        L("#sc-back").click()
        obj=dict(id="portal",name="主传送门",col=4,row=0,before=[11],after=[11],
                 other_before=0,other_after=0,rooms_before=[0],rooms_after=[0],other_use=None,elsewhere=0,marker="same")
        room=dict(before_index=0,after_index=None,label="portal.map",col=4,row=0,width=2,height=2,
            total=1,cells=1,unchanged=0,emptied=1,filled=0,replaced=0,layers=[[4,0,0,"stone",None]],adjacent_total=0,
            adjacent=[],distant=1,distant_populated=2,comparable=False,objects=[obj],near_lost=0,near_gained=0)
        side=dict(registered=1,matches=1,candidates=0,moving=0,warning=None,outside=[])
        rooms=dict(ok=True,read_only=True,can_delete=False,same_world_confirmed=False,ownership_confirmed=False,
                   width=230,height=100,before=side,after=dict(side,matches=0),rows=[room],local_only=False)
        for wrong in [dict(rooms,same_world_confirmed=True),dict(rooms,rows=[dict(room,layers=[[4,0,0,"wood",None]])]),
                      dict(rooms,rows=[dict(room,layers=[[4,0,1,"stone",None]])])]:
            follow(latest,dict(request,rooms=wrong))
            assert "不一致" in button("status").inner_text() and button("later").is_hidden()
        camp=dict(id="frostling_camp",name="冰蜥营地",col=13,row=-1,on_map=False,moving=False,serial=21)
        off_side=dict(side,outside=[camp])
        local=dict(rooms,before=off_side,after=dict(off_side,matches=0),local_only=True)
        follow(latest,dict(request,rooms=local))
        L("#sc-kind").select_option("rooms")
        assert "仅核对图内" in L("#sc-hint").inner_text()
        L("#sc-find").fill("13，-1")
        assert "#21 → #21" in L(".sd-outside").inner_text() and not L(".sd-room").count()
        fit("project-outside")
        L("#sc-back").click()
        follow(latest,dict(request,rooms=rooms))
        L("#sc-kind").select_option("rooms")
        assert L("#sc-state").is_hidden() and not L(".sd-room[open]").count()
        assert "原档 → 所选文件" in button("later").inner_text()
        L(".sd-room summary").click()
        assert all(text in L(".sd-room").inner_text() for text in ["主传送门","前景","stone → 空"])
        fit("project-rooms")
        L("#sc-find").fill("4，0")
        assert L(".sd-room").count()==1 and not L(".sd-room[open]").count()
        L("#sc-kind").select_option("all")
        assert L("#sc-state").is_visible() and L("[data-sc-state]").count()==3 and not L("#sc-find").input_value()
        assert L("#sp-later th").count()==6
        L("#sc-back").click()
        events=dict(ok=True,before=5,after=5,unresolved=1,changes=[
            dict(key="bloodmoon_active",before=dict(kind="unset"),after=dict(kind="boolean",value=False)),
            dict(key="has_merchant_shop",before=None,after=dict(kind="boolean",value=True)),
            dict(key="some.key",before=dict(kind="integer",value=0),after=dict(kind="float",value=0.0)),
            dict(key="vanished",before=dict(kind="integer",value=-42),after=None)])
        for malformed in [dict(events,after=2),dict(events,unresolved=3),dict(events,changes=events["changes"]*2),
                          dict(events,changes=events["changes"]+[dict(key="other",before=None,after=None)]),
                          dict(events,changes=[dict(events["changes"][0],key="<img src=x>")]+events["changes"][1:])]:
            follow(latest,dict(request,fields=malformed))
            assert "不一致" in button("status").inner_text() and button("later").is_hidden()
        follow(latest,dict(request,fields=events,objects=dict(ok=False,error="图表缺失")))
        L("#sc-kind").select_option("8")
        assert L("#sc-state").input_value()=="4" and L("[data-sc-state]").count()==4
        assert not L('#sc-kind option[value="7"]').count()
        assert all(s in button("later").inner_text() for s in ["未赋值","开关 · 否","无记录","-42","整数 · 0","小数 · 0","另有 1 项"])
        fit("tech-compare-events")
        for term in ("血月","bloodmoon_active","未赋值"):
            L("#sc-find").fill(term)
            assert L("[data-sc-state]").count()==1 and "血月" in L("[data-sc-state]").inner_text()
        L("#sc-back").click()
        follow(latest,dict(request,fields=dict(ok=False,error="无法比较事件"),objects=dict(ok=False,error="对象记录未识别")))
        assert "事件未核对" in button("later").inner_text() and not L('#sc-kind option[value="8"]').count()
        assert "对象未核对" in button("later").inner_text() and not L('#sc-kind option[value="7"]').count()
        L("#sc-back").click()
        many=dict(request,layers=request["layers"]+[[0,4,1000+i,1,1,2] for i in range(106)],
                  counts=[[2,0,0,0,106]]+request["counts"][1:])
        follow(latest,many)
        L("#sc-state").select_option("4")
        assert L("[data-sc-state]").count()==50 and L("#sc-prev").is_disabled()
        L("#sc-next").click()
        L("#sc-next").click()
        assert L("[data-sc-state]").count()==8 and L("#sc-next").is_disabled()
        L("#sc-prev").click()
        fit("tech-compare-many")
        L("#sc-back").click()
        assert page.evaluate("__calls.filter(n=>n==='export_save_project').length")==exports
        assert "已对照" in button("status").inner_text()
        button("undo").click()
        assert button("compare").is_disabled()
        assert button("verify").is_disabled()
        button("redo").click()
        page.evaluate("__defer.preview_save_project=true")
        button("check").click()
        assert button("apply").is_disabled() and button("import").is_disabled()
        page.click('.dialog-head [data-action="close-dialog"]')
        page.evaluate("__pending.preview_save_project.shift().resolve(__F.preview_save_project)")
        trigger.click()
        assert not L(".sp-edited").count() and button("export").is_disabled()
        page.evaluate("__defer.preview_save_project=false")
        update("preview_save_project",both)
        import_doc(combined)
        page.evaluate("__defer.review_saved_project=true")
        button("later-file").set_input_files(dict(name="later.sav",mimeType="application/octet-stream",buffer=latest))
        page.wait_for_function("()=>__pending.review_saved_project?.length")
        assert button("check").is_disabled() and button("undo").is_disabled() and button("compare").is_disabled()
        page.click('.dialog-head [data-action="close-dialog"]')
        page.evaluate("__pending.review_saved_project.shift().resolve(__F.review_saved_project)")
        trigger.click()
        assert button("later").is_hidden() and not button("status").inner_text()
        # Invalid research progress disables bulk operations even when a
        # simulated response tries to list unrelated nodes.
        update("review_technology_order",dict(ok=False,error="科技状态与进度不一致"))
        button("order").click()
        assert "不一致" in button("status").inner_text() and button("order-view").is_hidden()
        assert button("export").is_disabled()
        page.click('.dialog-head [data-action="close-dialog"]')
        tech[64]["progress"]=.72
        tech[0]["id"]="library_craft"
        tech[32]["id"]="library_skill"
        update("get_offline_save_data",disk)
        page.evaluate("async()=>{navigate('saves','maps');await CTWLive.refresh()}")
        page.evaluate("async()=>{navigate('saves','inventory');await CTWLive.refresh()}")
        page.click('[data-offline-tab="tech"]')
        trigger.click()
        assert L('[data-sp-row="64"]').is_enabled()
        L('[data-sp-row="5"]').check()
        button("target").select_option("0")
        button("apply").click()
        button("clear").click()
        L('[data-sp-row="9"]').check()
        def proposed(r):
            return dict(id=r["id"],before=r["state"],progress=r["progress"],after=2)
        entries=[dict(id=r["id"],group=int(i>=32),position=(i if i<32 else i-32+int(i>47)),
                      state=r["state"] if i!=5 else 0,selected=i==9,library=i in (0,32),
                      gap=i==48,column=0<i<=9,overridden=i==5) for i,r in enumerate(tech)]
        group=[proposed(r) for r in tech[1:10] if r["state"]!=2]
        whole=[proposed(r) for r in tech if r["state"]!=2]
        order=dict(ok=True,read_only=True,source_sha256=original["sha256"],file=original["file"],
                   report=dict(rows=entries,columns=group,whole=whole))
        for altered in [dict(order,source_sha256="1"*64),
                        dict(order,report=dict(order["report"],columns=whole)),
                        dict(order,report=dict(order["report"],rows=[dict(entries[0],column=True)]+entries[1:]))]:
            update("review_technology_order",altered)
            button("order").click()
            assert button("order-view").is_hidden() and "不一致" in button("status").inner_text()
            assert L(".sp-edited").count()==1
        defs=dict(matches=1,file="data/techtree.csv",source="local",nodes=[
            dict(id=r["id"],level=2,recipes=[dict(id="ladder",title="<梯子>")]) for r in entries if not r["library"]])
        update("review_technology_order",dict(order,definitions=dict(defs,nodes=defs["nodes"][:-1])))
        button("order").click()
        assert button("order-view").is_hidden() and "来源与原档不一致" in button("status").inner_text()
        update("review_technology_order",dict(order,definitions=dict(matches=2,nodes=[])))
        button("order").click()
        assert button("recipes").is_hidden() and "配方未关联" in button("warning").inner_text()
        button("back").click()
        update("review_technology_order",dict(order,definitions=defs))
        button("order").click()
        assert not L(".sp-links").count()
        button("recipes").check()
        assert L(".sp-links").count()==9 and "等级 2 · <梯子>" in L(".sp-links").first.inner_text()
        assert "data/techtree.csv" in button("warning").inner_text()
        assert button("range").input_value()=="columns" and L("[data-so-id]").count()==9
        assert "1 处跳号" in button("warning").inner_text() and "覆盖草稿 1 项" in button("totals").inner_text()
        assert "library_craft" not in button("order-view").inner_text()
        fit("tech-steps")
        button("show").select_option("overrides")
        assert L("[data-so-id]").count()==1 and L("[data-so-id]").get_attribute("data-so-id")=="node_5"
        button("show").select_option("target")
        button("range").select_option("whole")
        assert L("[data-so-id]").count()==len(tech)
        assert "<图纸>" in button("order-view").inner_text()
        button("show").select_option("changes")
        assert L("[data-so-id]").count()==len(whole)+1
        fit("tech-all")
        button("back").click()
        assert button("order-view").is_hidden() and L(".sp-edited").count()==1
        button("order").click()
        button("stage").click()
        assert L(".sp-edited").count()==len(group) and button("export").is_disabled()
        button("undo").click()
        assert L(".sp-edited").count()==1
        button("redo").click()
        assert L(".sp-edited").count()==len(group)
        button("undo").click()
        button("order").click()
        button("range").select_option("whole")
        button("stage").click()
        assert L(".sp-edited").count()==len(whole)
        button("undo").click()
        page.evaluate("__defer.review_technology_order=true")
        button("order").click()
        page.wait_for_function("__pending.review_technology_order?.length===1")
        page.click('.dialog-head [data-action="close-dialog"]')
        page.evaluate("__pending.review_technology_order.shift().resolve(__F.review_technology_order)")
        trigger.click()
        assert button("order-view").is_hidden() and not L(".sp-edited").count()
        # Retaining the original is opt-in and must be acknowledged by the
        # backend with the path in this very export, never a second folder.
        assert not button("keep").is_checked()
        page.evaluate("__defer.review_saved_project=false")
        update("preview_save_project",both)
        import_doc(combined)
        assert button("apply").bounding_box()["y"]==button("export").bounding_box()["y"]
        button("keep").check()
        for missing in [good,dict(good,original_path="elsewhere/original/game1.sav")]:
            update("export_save_project",missing)
            button("check").click()
            button("export").click()
            assert "不一致" in button("status").inner_text()
        update("export_save_project",dict(good,original_path="export/original/game1.sav"))
        button("check").click()
        button("export").click()
        assert "已保留原档" in button("status").inner_text()
        assert last("export_save_project")==dict(source=dict(original,profile="x"),plan=combined["plan"],
                                                revision=both["revision"],keep_original=True)
        fit("tech-retained")
        page.click('.dialog-head [data-action="close-dialog"]')
        page.evaluate("async()=>{navigate('saves');await CTWLive.refresh()}")
        entry=L("[data-retained-project]")
        entry.click()
        assert button("choose").is_enabled() and button("inspect").is_disabled()
        assert not last("open_retained_project") and not last("review_retained_changes")
        assert button("rehearse").is_disabled() and not last("rehearse_retained_project")
        retained=dict(both,revision="a"*64,bytes=len(source_bytes),retained=True)
        def choose(value):
            update("open_retained_project",value)
            button("choose").click()
            page.wait_for_function("()=>!document.querySelector('#sp-choose').disabled")
        for bad in [dict(retained,retained=False),dict(retained,read_only=False),dict(retained,bytes=0),
                    *[dict(retained,manifest=name) for name in ["unknown.json","map-project.json",
                        "inventory-project.json","resident-project.json","save-object-plan.json"]],
                    dict(retained,project=dict(combined,source_sha256=project["copy_sha256"])),
                    dict(retained,project=dict(combined,file="../game1.sav")),
                    dict(retained,project=dict(combined,plan=dict(plan,technology=[edit,edit]))),
                    dict(retained,project=dict(combined,plan=dict(plan,inventory=dict(inv,changed=3))))]:
            choose(bad)
            assert "不一致" in button("status").inner_text() and button("inspect").is_disabled()
        empty=dict(technology=[],map=None,inventory=None)
        equip=dict(project,plan=dict(empty,residents=[gear_doc]),resident_stock=stock,copy_sha256=gear_doc["copy_sha256"])
        person=dict(retained,manifest="resident-project.json",project=equip)
        for bad in [dict(equip,copy_sha256="e"*64),dict(equip,plan=dict(empty,residents=[gear_doc,skill_doc])),
                    dict(equip,plan=dict(equip["plan"],inventory=inv)),dict(equip,added_room=None)]:
            choose(dict(person,project=bad))
            assert "不一致" in button("status").inner_text() and button("rehearse").is_disabled()
        choose(person)
        assert button("inspect").is_enabled() and "居民 1 人" in button("summary").inner_text()
        assert "库存 2 项" in button("summary").inner_text() and "地图" not in button("summary").inner_text()
        fit("retained-one-resident")
        choose(dict(ok=False,error="保留原档摘要不符"))
        assert "摘要不符" in button("status").inner_text()
        def receipt(p):
            return dict(ok=True,read_only=True,rehearsal_only=True,loaded_in_game=False,
                        revision=retained["revision"],file=p["file"],
                        applied=dict(size=retained["bytes"]+p.get("length_delta",0),sha256=p["copy_sha256"]),
                        returned=dict(size=retained["bytes"],sha256=p["source_sha256"]))
        result=receipt(combined)
        for bad in [dict(result,revision="b"*64),dict(result,file="game2.sav"),dict(result,loaded_in_game=True),
                    dict(result,read_only=False),dict(result,rehearsal_only=False),dict(result,returned=result["applied"]),
                    dict(result,applied=dict(result["applied"],size=0)),dict(result,returned=None)]:
            choose(retained)
            update("rehearse_retained_project",bad)
            button("rehearse").click()
            assert button("rehearse").is_disabled() and button("inspect").is_disabled()
            assert "不一致" in button("status").inner_text() and not button("summary").inner_text()
        choose(retained)
        assert button("inspect").is_enabled() and button("compare").is_enabled()
        update("rehearse_retained_project",result)
        button("rehearse").click()
        assert last("rehearse_retained_project")==dict(revision=retained["revision"])
        assert "逐字节一致" in button("status").inner_text() and button("inspect").is_enabled()
        assert button("rehearse").bounding_box()["y"]==button("inspect").bounding_box()["y"]
        fit("retained-rollback")
        assert original["sha256"] in button("summary").inner_text() and project["copy_sha256"] in button("summary").inner_text()
        assert not L("#sc-back").count()
        fit("retained-summary")
        choose(dict(ok=False,cancelled=True))
        assert "取消" in button("status").inner_text() and not button("summary").inner_text() and button("inspect").is_disabled()
        choose(retained)
        later=dict(request,revision=retained["revision"])
        follow(latest,later)
        assert L("#sc-state").input_value()=="needed" and L("[data-sc-state]").count()==3
        header=page.evaluate("""()=>{
          const data=__callArgs.filter(x=>x.name==='review_saved_project').at(-1).args;
          const n=new DataView(data.buffer).getUint32(0,true);
          return JSON.parse(new TextDecoder().decode(data.slice(4,4+n)));
        }""")
        assert header==dict(source=dict(retained=True),plan=combined["plan"],revision=retained["revision"],sha256=request["sha256"])
        L("#sc-back").click()
        carried=dict(serial=3121,name="<姓名>",kind="carried",key="rock",label="石块",before=2,after=0)
        old_person=dict(name="<同名>",female=False,index=7,custom="")
        changed_person=dict(kind="identity",serial=425,before=old_person,after=dict(old_person,female=True))
        unplanned=dict(ok=True,before=4,after=4,matched=3,old_only=0,new_only=0,conflicts=1,
                       changes=[carried,changed_person])
        follow(latest,dict(later,roster=unplanned))
        L("#sc-kind").select_option("9")
        assert L("#sc-state").input_value()=="4" and L('[data-sc-state="4"]').count()==2
        assert "资料不同" in button("later").inner_text() and "2 件" in button("later").inner_text()
        L("#sc-find").fill("rock")
        assert L("[data-sc-state]").count()==1
        L("#sc-back").click()
        follow(latest,dict(later,roster=dict(ok=False,error="未识别名单")))
        assert "未识别名单" in L("#sc-hint").inner_text() and not L('#sc-kind option[value="9"]').count()
        L("#sc-back").click()
        inspect=dict(later,sha256=project["copy_sha256"],quests=[],
                     records=[dict(row,status=0,actual=row["expected"]) for row in later["records"]],
                     layers=[[k,0,i,a,b,b] for k,s,i,a,b,c in later["layers"] if s!=4],
                     counts=[[n,0,0,0,0] for n in [2,2,1,1,1,1]])
        for invalid in [later,dict(inspect,revision=both["revision"]),dict(inspect,quests=later["quests"]),dict(inspect,roster=unplanned),
                        dict(inspect,fields=events),dict(inspect,layers=inspect["layers"][:-1])]:
            update("review_retained_changes",invalid)
            button("inspect").click()
            assert "不一致" in button("status").inner_text() and button("inspect").is_disabled()
            assert button("later").is_hidden()
            choose(retained)
        update("review_retained_changes",dict(inspect,rooms=rooms))
        button("inspect").click()
        assert last("review_retained_changes")==dict(revision=retained["revision"])
        assert L("[data-sc-state]").count()==8 and L("#sc-state").is_hidden()
        assert L(".sp-direct th").count()==5 and "所选文件" not in button("later").inner_text()
        fit("retained-fields")
        L("#sc-kind").select_option("rooms")
        assert "原档 → 导出副本" in button("later").inner_text()
        L(".sd-room summary").click()
        assert L("#sp-later td").get_attribute("colspan")=="5"
        fit("retained-rooms")
        L("#sc-kind").select_option("all")
        assert L("#sc-state").is_hidden() and L(".sp-direct th").count()==5
        L("#sc-find").fill("4，0")
        assert L("[data-sc-state]").count()==2
        L("#sc-back").click()
        choose(dict(retained,project=dict(two,resident_stock=stock[:1])))
        assert button("inspect").is_disabled()
        extended=dict(retained,project=two)
        choose(extended)
        assert button("inspect").is_enabled() and "居民 2 人" in button("summary").inner_text()
        people=[dict(name="<同名>",serial=312,kind="skill",key="miner",status=0,before=10,expected=0,actual=0),
                dict(name="<同名>",serial=803,kind="equipment",key="helmet",status=0,before="cap",expected="hat",actual="hat")]
        extra=[dict(kind=4,status=0,id=x["id"],title=x["id"],before=[x["before"],0],expected=[x["after"],0],
                    actual=[x["after"],0]) for x in stock]
        expanded=dict(inspect,residents=people,records=inspect["records"]+extra,counts=[[n,0,0,0,0] for n in [2,2,1,1,3,1]])
        for bad in [dict(expanded,residents=people[:1]),dict(expanded,residents=[people[0],people[0]]),
                    dict(expanded,residents=[people[0],dict(people[1],actual="cap",status=1)]),
                    dict(expanded,records=inspect["records"])]:
            update("review_retained_changes",bad)
            button("inspect").click()
            assert button("later").is_hidden() and button("inspect").is_disabled()
            choose(extended)
        update("review_retained_changes",expanded)
        button("inspect").click()
        assert L("[data-sc-state]").count()==12
        L("#sc-kind").select_option("9")
        assert L("[data-sc-state]").count()==2 and "#803" in button("later").inner_text()
        fit("project-people-verified")
        L("#sc-back").click()
        trained=dict(serial=312,name="<同名>",kind="skill",key="miner",label="矿工",before=10,after=0)
        hat=dict(serial=803,name="<同名>",kind="equipment",key="helmet",label="头盔",
                 before=dict(id="cap",title="旧帽"),after=dict(id="hat",title="新帽"))
        changed=[trained,hat,carried,changed_person,dict(trained,key="mage",label="法师",before=0,after=None)]
        mixed=dict(expanded,sha256=request["sha256"],roster=dict(unplanned,changes=changed))
        for bad in [changed[1:],changed+[trained],[dict(trained,before=3),*changed[1:]],
                    [trained,dict(hat,after=None),*changed[2:]],
                    [*changed[:3],dict(changed_person,serial=312),changed[-1]]]:
            follow(latest,dict(mixed,roster=dict(unplanned,changes=bad)))
            assert button("later").is_hidden() and "不一致" in button("status").inner_text()
        follow(latest,mixed)
        assert "居民清单外变化 3 项" in L("#sc-hint").inner_text()
        L("#sc-kind").select_option("9")
        assert L('[data-sc-state="0"]').count()==2
        L("#sc-state").select_option("all")
        assert L("[data-sc-state]").count()==5 and L('[data-sc-state="4"]').count()==3
        assert "无此技能" in button("later").inner_text() and not L("#sp-later img").count()
        fit("project-people-other")
        L("#sc-find").fill("#312")
        assert L("[data-sc-state]").count()==2 and "#3121" not in L("#sp-later tbody").inner_text()
        L("#sc-back").click()
        missing_person=dict(changed_person,serial=803)
        conflicted=dict(expanded,sha256=request["sha256"],roster=dict(unplanned,changes=[trained,missing_person]),
                        residents=[people[0],dict(people[1],actual=None,status=3)])
        follow(latest,conflicted)
        assert L('[data-sc-state="3"]').count()==1
        L("#sc-state").select_option("4")
        L("#sc-kind").select_option("9")
        assert "资料不同" in button("later").inner_text() and L("[data-sc-state]").count()==1
        L("#sc-back").click()
        follow(latest,dict(expanded,sha256=request["sha256"],residents=[
            dict(people[0],actual=3,status=2),dict(people[1],actual=None,status=3)]))
        assert L("#sc-state").input_value()=="needed" and L("[data-sc-state]").count()==2
        L("#sc-find").fill("803")
        assert L("[data-sc-state]").count()==1 and "未确认" in button("later").inner_text()
        L("#sc-back").click()
        # A verified exported copy must have exactly the selected serials gone.
        # Later saves are compared by multiplicity, not by the file-local serial.
        direct=dict(combined,plan=dict(combined["plan"],objects=obj_doc),object_removal=proof,
                    changed_bytes=510,length_delta=-450)
        retained_objects=dict(retained,project=direct)
        first=dict(anchor,name="柱子",before=3,expected=1,actual=1,status=0,original_serials=[11,12,13],kept_serials=[13])
        second=dict(tower,name="塔",before=1,expected=0,actual=0,status=0,original_serials=[24],kept_serials=[])
        row1=dict(anchor,name="柱子",before=[11,12,13],after=[13],on_map=True,moving=False)
        row2=dict(tower,name="塔",before=[24],after=[],on_map=True,moving=False)
        changes=dict(ok=True,before_count=8,after_count=5,before_rooms=2,after_rooms=2,rooms_changed=False,
                     added=0,removed=3,renumbered=0,rows=[row1,row2])
        complete=dict(inspect,objects=changes,object_targets=[first,second])
        native=dict(direct,plan=dict(empty,objects=obj_doc))
        solo=dict(retained,manifest="save-object-plan.json",project=native)
        for bad in [dict(native,object_removal=None),dict(native,plan=dict(native["plan"],map=chart)),
                    dict(native,plan=dict(native["plan"],residents=[gear_doc]),resident_stock=stock)]:
            choose(dict(solo,project=bad))
            assert button("inspect").is_disabled() and button("rehearse").is_disabled()
        choose(solo)
        assert button("inspect").is_enabled() and "手选对象 3 条" in button("summary").inner_text()
        assert all(label not in button("summary").inner_text() for label in ("库存","地图","科技","居民"))
        update("rehearse_retained_project",receipt(native))
        button("rehearse").click()
        assert "逐字节一致" in button("status").inner_text()
        fit("retained-objects-only")
        update("review_retained_changes",dict(complete,target_cells=0,layers=[],records=[],counts=[[0]*5 for _ in range(6)]))
        button("inspect").click()
        assert L("[data-sc-state='0']").count()==2 and L("[data-sc-state]").count()==2
        L("#sc-back").click()
        # Same number of cells on both sides is insufficient. Compare the
        # exact layer mask even when later natural changes occur next door.
        paired_archive=dict(retained,project=dict(direct,plan=dict(direct["plan"],map=paired_map,objects=room_doc),
                             object_removal=paired["object_removal"]))
        pair_layers=[[0,0,695,1,0,0],[0,0,696,1,0,0],[1,0,465,1,0,0],[1,0,695,1,0,0]]
        def boundary(targets,same=0,inside=0,edge=0,other=0,overridden=0):
            return dict(template_key=mark["template_key"],label=mark["label"],area=area,
                        counts=[targets,same,inside,edge,other],overridden=overridden,
                        can_delete=False,ownership_confirmed=False)
        pair_report=dict(complete,objects=dict(changes,rows=[row2],after_count=7,removed=1),
                         object_targets=[second],target_cells=3,layers=pair_layers,boundary=boundary(5),
                         counts=[[n,0,0,0,0] for n in [2,2,0,0,1,1]])
        for bad in [None,dict(boundary(5),template_key="a"*64),boundary(4),boundary(5,1),
                    dict(boundary(5),area=dict(area,right=9)),dict(boundary(5),can_delete=True),
                    dict(boundary(5),ownership_confirmed=True),boundary(5,overridden=1)]:
            choose(paired_archive)
            update("review_retained_changes",dict(pair_report,boundary=bad))
            button("inspect").click()
            assert button("later").is_hidden() and button("inspect").is_disabled()
        for wrong in [pair_layers[:1]+[[0,0,697,1,0,0]]+pair_layers[2:],
                      [[0,0,695,1,2,2]]+pair_layers[1:],
                      [pair_layers[0],[1,0,696,1,0,0],[0,0,465,1,0,0],pair_layers[-1]]]:
            choose(paired_archive)
            assert button("inspect").is_enabled(),button("status").inner_text()
            update("review_retained_changes",dict(pair_report,layers=wrong))
            button("inspect").click()
            assert button("later").is_hidden() and button("inspect").is_disabled()
        choose(paired_archive)
        update("review_retained_changes",pair_report)
        button("inspect").click()
        assert L('[data-sc-state="0"]').count()==7,button("status").inner_text()
        L("#sc-kind").select_option("boundary")
        assert L("#sc-state").is_hidden() and L("#sc-zone").is_visible()
        assert L('[data-sc-state="0"]').count()==5 and "未确认归属" in L("#sc-hint").inner_text()
        L("#sc-find").fill("#24")
        assert L("[data-sc-state]").count()==1 and "塔" in L("#sp-later tbody").inner_text()
        L("#sc-find").fill("#2")
        assert not L("[data-sc-state]").count()
        L("#sc-kind").select_option("all")
        assert L("#sc-zone").is_hidden() and L("#sc-find").input_value()=="" and L("[data-sc-state]").count()==7
        L("#sc-back").click()
        follow(latest,dict(pair_report,sha256=request["sha256"],layers=pair_layers+[[1,4,696,2,2,0]],boundary=boundary(5,1),
                           counts=[pair_report["counts"][0],[2,0,0,0,1]]+pair_report["counts"][2:]))
        L("#sc-state").select_option("4")
        assert L('[data-sc-state="4"]').count()==1
        L("#sc-back").click()
        # One suspect target, another layer in its cell, an unrelated object,
        # a change inside the rectangle but off its mask, a diagonal perimeter
        # and one more change just beyond the perimeter. Only the full report
        # is allowed to include the distant changes.
        lamp_row=dict(row2,id="lamp",name="灯",before=[27],after=[])
        corner=dict(row2,id="chest",name="箱子",col=8,row=5,before=[],after=[92])
        distant=dict(corner,col=9,after=[93])
        warning=dict(second,actual=1,status=5)
        moved=dict(row2,after=[241])
        nearby=dict(pair_report,sha256=request["sha256"],object_targets=[warning],
             layers=pair_layers+[[1,4,696,2,2,0],[0,4,464,1,1,0],[2,4,1158,0,0,128],[3,4,1159,0,0,1]],
             counts=[[2,0,0,0,1],[2,0,0,0,1],[0,0,0,0,1],[0,0,0,0,1],*pair_report["counts"][4:]],
             objects=dict(changes,rows=[moved,lamp_row,corner,distant],added=2,removed=1,renumbered=1,after_count=9),
             boundary=boundary(5,2,1,2))
        follow(latest,nearby)
        assert L("#sc-state").input_value()=="needed" and L('[data-sc-state="5"]').count()==1
        L("#sc-kind").select_option("boundary")
        assert L("#sc-zone").input_value()=="review" and L("[data-sc-state]").count()==6
        assert "记录有异" in L("[data-sc-state]").first.inner_text()
        assert L("#sc-totals b").all_text_contents()==["5","2","1","2"]
        fit("room-nearby")
        for k,n in [("all",10),("0",5),("1",2),("2",1),("3",2)]:
            L("#sc-zone").select_option(k)
            assert L("[data-sc-state]").count()==n
        assert "#92" in L("#sp-later tbody").inner_text() and "#93" not in L("#sp-later tbody").inner_text()
        L("#sc-find").fill("8，5")
        assert L("[data-sc-state]").count()==2
        L("#sc-zone").select_option("all")
        L("#sc-find").fill("6,3")
        assert L("[data-sc-state]").count()==4
        L("#sc-find").fill("#24")
        assert L("[data-sc-state]").count()==1 and L('[data-sc-state="5"]').count()==1
        L("#sc-find").fill("#241")
        assert L("[data-sc-state]").count()==1
        L("#sc-kind").select_option("all")
        assert L("#sc-state").input_value()=="needed" and L("#sc-zone").is_hidden()
        L("#sc-state").select_option("4")
        assert L("[data-sc-state]").count()==7 and "#93" in L("#sp-later tbody").inner_text()
        L("#sc-back").click()
        # Re-open a two-source rollback independently of the live save slot.
        origin=dict(mark,source_ms=11,earlier_ms=3,earlier_sha256="8"*64,same_world_confirmed=False,
                    mode="joint",width=230,height=100)
        new_map={k:v for k,v in paired_map.items() if k!="picked_room"}
        added_project=dict(paired_archive["project"],added_room=origin,
                           plan=dict(technology=[],inventory=None,map=new_map,objects=room_doc))
        added_folder=dict(retained,project=added_project)
        added_report=dict(pair_report,records=[],counts=[[n,0,0,0,0] for n in [2,2,0,0,0,0]])
        for invalid in [dict(earlier_ms=11),dict(earlier_sha256=added_project["source_sha256"]),
                        dict(source_ms=13),dict(same_world_confirmed=True),dict(ownership_confirmed=True),
                        dict(object_sha256="d"*64),dict(released_layers=0),dict(mode="layers"),dict(mode="objects"),
                        dict(mode="unexpected"),dict(width=100,height=230),dict(width=231)]:
            choose(dict(added_folder,project=dict(added_project,added_room=dict(origin,**invalid))))
            assert button("inspect").is_disabled() and button("compare").is_disabled(),invalid
        choose(added_folder)
        assert "已核对两份来源" in button("status").inner_text(),button("status").inner_text()
        assert L("#sp-summary code").count()==3
        assert L("#sp-summary code").first.inner_text()==origin["earlier_sha256"]
        assert L("#sp-summary strong").inner_text()=="game1.sav · tower.map · 地图 3 格 · 手选对象 1 条"
        fit("retained-added")
        update("review_retained_changes",added_report)
        button("inspect").click()
        assert L('[data-sc-state="0"]').count()==5,button("status").inner_text()
        L("#sc-back").click()
        follow(latest,dict(added_report,sha256=request["sha256"],
               layers=pair_layers[:-1]+[[1,1,695,1,0,1],[1,4,696,2,2,0]],
               boundary=boundary(5,1),
               counts=[[2,0,0,0,0],[1,1,0,0,1]]+added_report["counts"][2:],
               objects=dict(changes,rows=[],removed=0,after_count=8),
               object_targets=[dict(second,actual=1,status=1)]))
        assert L('[data-sc-state="1"]').count()==2,button("status").inner_text()
        L("#sc-kind").select_option("boundary")
        assert L("#sc-zone").input_value()=="review" and L("[data-sc-state]").count()==3
        assert L('[data-sc-state="4"]').count()==1 and "同格其他" in L('[data-sc-state="4"]').inner_text()
        L("#sc-zone").select_option("0")
        assert L("[data-sc-state]").count()==5
        L("#sc-kind").select_option("all")
        L("#sc-state").select_option("4")
        assert L('[data-sc-state="4"]').count()==1
        L("#sc-back").click()
        # A layers-only rollback has no object plan. A records-only rollback
        # has no map and may only show subsequent terrain changes as extras.
        only_map=dict(new_map,cells=2,front=1,steps=[dict(front,right=5),inner],
                      candidate_sha256=project["copy_sha256"])
        layer_origin=dict(origin,mode="layers",object_sha256=None,released_layers=0,
                          selection=dict(mark["selection"],anchors_kept=2,front=1,occupied=2))
        layer_project=dict(project,added_room=layer_origin,plan=dict(technology=[],inventory=None,map=only_map))
        unchanged_objects=dict(changes,rows=[],after_count=8,removed=0)
        layer_report=dict(inspect,records=[],objects=unchanged_objects,target_cells=2,boundary=boundary(3),
                          layers=[pair_layers[0],*pair_layers[2:]],counts=[[n,0,0,0,0] for n in [1,2,0,0,0,0]])
        obj_origin=dict(origin,mode="objects",released_layers=0,
                        selection=dict(mark["selection"],front=0,inner=0,occupied=0,overlap=0,unselected=4))
        obj_project=dict(added_project,added_room=obj_origin,plan=dict(added_project["plan"],map=None))
        obj_report=dict(added_report,layers=[],target_cells=0,boundary=boundary(1),counts=[[0]*5 for _ in range(6)])
        # Keys and scope stay portable. When a later map stroke replaces a
        # cleared layer, it remains an independent target in the room window.
        room_source=dict(template_key=mark["template_key"],scope="both")
        extra_step=dict(front,right=5,target=2,filter="any")
        simple_map=dict(only_map,room_source=room_source,steps=[*only_map["steps"],extra_step])
        simple=dict(retained,manifest="map-project.json",project=dict(project,plan=dict(empty,map=simple_map)))
        edited_report=dict(layer_report,layers=[[0,0,695,1,2,2],*pair_layers[2:]],
                           boundary=boundary(2,other=1,overridden=1))
        for bad in [None,dict(edited_report["boundary"],template_key="3"*64),
                    boundary(3),boundary(2,inside=1,overridden=1)]:
            choose(simple)
            assert button("inspect").is_enabled()
            update("review_retained_changes",dict(edited_report,boundary=bad))
            button("inspect").click()
            assert button("later").is_hidden() and button("inspect").is_disabled()
        choose(simple)
        update("review_retained_changes",edited_report)
        button("inspect").click()
        L("#sc-kind").select_option("boundary")
        assert "覆盖了原清空组的 1 层" in L("#sc-hint").inner_text()
        L("#sc-zone").select_option("4")
        assert L("[data-sc-state]").count()==1 and "wood" in L("[data-sc-state]").inner_text()
        fit("room-other-edits")
        L("#sc-back").click()
        for invalid in [dict(layer_project,object_removal=proof),
                        dict(layer_project,added_room=dict(layer_origin,object_sha256=obj_doc["sha256"])),
                        dict(layer_project,added_room=dict(layer_origin,released_layers=1)),
                        dict(layer_project,plan=dict(layer_project["plan"],objects=room_doc)),
                        dict(layer_project,plan=dict(layer_project["plan"],map=new_map)),
                        dict(obj_project,plan=dict(added_project["plan"])),
                        dict(obj_project,added_room=dict(obj_origin,scope="inner",selection=dict(obj_origin["selection"],scope="inner"))),
                        dict(obj_project,added_room=dict(obj_origin,selection=dict(obj_origin["selection"],front=1))),
                        dict(obj_project,added_room=dict(obj_origin,selection=dict(obj_origin["selection"],unselected=25)))]:
            choose(dict(retained,project=invalid))
            assert button("inspect").is_disabled() and button("compare").is_disabled(),invalid
        for proj,report,corrupt,label,absent,rows_n in [
            (layer_project,layer_report,dict(layer_report,objects=changes),"全部对象保留","手选对象",3),
            (obj_project,obj_report,dict(obj_report,layers=[[0,0,695,1,0,0]]),"全部图层保留","地图 0 格",1)]:
            choose(dict(retained,project=proj))
            assert label in button("status").inner_text(),button("status").inner_text()
            assert absent not in button("summary").inner_text()
            fit("retained-"+proj["added_room"]["mode"])
            update("rehearse_retained_project",receipt(proj))
            button("rehearse").click()
            assert "逐字节一致" in button("status").inner_text() and button("inspect").is_enabled()
            update("review_retained_changes",corrupt)
            button("inspect").click()
            assert button("later").is_hidden() and button("inspect").is_disabled()
            choose(dict(retained,project=proj))
            update("review_retained_changes",report)
            button("inspect").click()
            assert L('[data-sc-state="0"]').count()==rows_n,button("status").inner_text()
            L("#sc-back").click()
            extra_counts=[report["counts"][0][:4]+[1],*report["counts"][1:]]
            proof_at=boundary(3,inside=1) if proj is layer_project else boundary(1,same=1)
            follow(latest,dict(report,sha256=request["sha256"],layers=report["layers"]+[[0,4,696,1,1,0]],
                          counts=extra_counts,boundary=proof_at))
            L("#sc-kind").select_option("boundary")
            assert L("[data-sc-state]").count()==1
            assert ("区内其他" if proj is layer_project else "同格其他") in L("[data-sc-state]").inner_text()
            L("#sc-kind").select_option("all")
            L("#sc-state").select_option("4")
            assert L('[data-sc-state="4"]').count()==1
            L("#sc-back").click()
        for bad in [dict(complete,object_targets=[]),dict(complete,object_targets=[first,first]),
                    dict(complete,object_targets=[dict(first,actual=3,status=1),second]),
                    dict(complete,objects=dict(changes,rows=[dict(row1,after=[12]),row2])),
                    dict(complete,objects=dict(changes,rooms_changed=True)),
                    dict(complete,objects=dict(changes,rows=[dict(row1,changed_markers=[13]),row2],marker_changes=1))]:
            choose(retained_objects)
            update("review_retained_changes",bad)
            button("inspect").click()
            assert button("later").is_hidden() and button("inspect").is_disabled()
        choose(retained_objects)
        assert "手选对象 3 条" in button("summary").inner_text()
        update("review_retained_changes",complete)
        button("inspect").click()
        assert L('[data-sc-state="0"]').count()==10
        L("#sc-kind").select_option("7")
        assert L("[data-sc-state]").count()==2 and "手选" in button("later").inner_text()
        L("#sc-find").fill("4,2")
        assert L("[data-sc-state]").count()==1 and "1 条" in button("later").inner_text()
        fit("joint-inspect")
        L("#sc-back").click()
        miss=dict(complete,sha256=request["sha256"],objects=dict(ok=False,error="无法读取对象"),
                  object_targets=[dict(x,actual=None,status=3) for x in [first,second]])
        follow(latest,miss)
        L("#sc-kind").select_option("7")
        assert L('[data-sc-state="3"]').count()==2 and "未确认" in button("later").inner_text()
        L("#sc-back").click()
        extra=dict(other,name="箱子",before=[99],after=[],on_map=True,moving=False)
        follow(latest,dict(complete,sha256=request["sha256"],objects=dict(changes,rows=[dict(row1,after=[32]),extra],
                    removed=3),object_targets=[dict(first,status=5),dict(second,actual=1,status=1)]))
        assert L("#sc-state").input_value()=="needed" and L("[data-sc-state]").count()==2
        assert "记录有异" in L("#sc-totals").inner_text()
        L("#sc-kind").select_option("7")
        assert L('[data-sc-state="1"]').count()==1
        L("#sc-state").select_option("5")
        assert L("[data-sc-state]").count()==1
        assert all(v in L('[data-sc-state="5"]').inner_text() for v in ("#13","#32","保留序号变化"))
        L("#sc-state").select_option("all")
        assert L("[data-sc-state]").count()==3 and "保留序号变化" in button("later").inner_text()
        assert L('[data-sc-state="4"]').count()==1 and "箱子" in L('[data-sc-state="4"]').inner_text()
        fit("joint-follow")
        L("#sc-back").click()
        # A later file can contain one record in the right place but retain
        # the wrong ordinal, or change only the opaque marker of that record.
        flagged=dict(first,status=5)
        for delta,reason in [(dict(row1,after=[12]),"保留序号变化"),
                             (dict(row1,changed_markers=[13]),"同号标记变化")]:
            response=dict(complete,sha256=request["sha256"],objects=dict(changes,
                rows=[delta,row2],marker_changes=len(delta.get("changed_markers",[]))))
            follow(latest,response)
            assert button("later").is_hidden() and "不一致" in button("status").inner_text()
            follow(latest,dict(response,object_targets=[flagged,second]))
            assert L("#sc-state").input_value()=="needed" and L("[data-sc-state]").count()==1
            assert reason in L('[data-sc-state="5"]').inner_text()
            L("#sc-find").fill("#13")
            assert L("[data-sc-state]").count()==1
            L("#sc-back").click()
        alerts=dict(reused=[11],elsewhere=[12],repeated=[13])
        moved=dict(extra,before=[],after=[11,34])
        distant=dict(complete,sha256=request["sha256"],objects=dict(changes,rows=[row1,row2,moved],
                     added=2,after_count=7))
        for bad in [None,dict(alerts,reused=[]),dict(alerts,elsewhere=[13]),dict(alerts,repeated=[12]),
                    dict(alerts,repeated=[99]),dict(alerts,repeated=[11,11]),dict(alerts,raw=3)]:
            follow(latest,dict(distant,object_targets=[dict(flagged,record_alerts=bad),second]))
            assert button("later").is_hidden() and "不一致" in button("status").inner_text()
        follow(latest,dict(distant,object_targets=[dict(flagged,record_alerts=alerts),second]))
        assert L("#sc-state").input_value()=="needed" and L("[data-sc-state]").count()==1
        assert all(v in L('[data-sc-state="5"]').inner_text() for v in
                   ("原序号在别处 #11","原标记在别处 #12","原标记重复 #13"))
        fit("joint-record-alerts")
        L("#sc-back").click()
        page.evaluate("__defer.rehearse_retained_project=true")
        button("rehearse").click()
        page.wait_for_function("__pending.rehearse_retained_project?.length===1")
        assert all(button(k).is_disabled() for k in ["choose","compare","inspect","rehearse"])
        page.click('.dialog-head [data-action="close-dialog"]')
        entry.click()
        page.evaluate("__pending.rehearse_retained_project.shift().resolve(__F.rehearse_retained_project)")
        assert button("rehearse").is_disabled() and not button("status").inner_text()
        page.evaluate("__defer.open_retained_project=true")
        button("choose").click()
        page.wait_for_function("__pending.open_retained_project?.length===1")
        assert button("inspect").is_disabled() and button("compare").is_disabled()
        page.click('.dialog-head [data-action="close-dialog"]')
        entry.click()
        page.evaluate("__pending.open_retained_project.shift().resolve(__F.open_retained_project)")
        assert button("inspect").is_disabled() and not button("summary").inner_text()
        assert not set(page.evaluate("__calls")).intersection({
            "prepare_offline_technology_edit","confirm_offline_save_edit","complete_tech_node",
            "prepare_offline_inventory_edit","restore_save_snapshot"})
        assert not errors,errors
        print("OK",width,height,"mixed projects, original progress, schema, stale, source, three-way comparison, retained baseline after rotation, paging, no slot write")
    except Exception:
        print(errors,str(L(".dialog").all_inner_texts())[-420:])
        if output:
            page.screenshot(path=str(output/"tech-failure.png"))
        raise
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
        for w,h in [(1280,760),(1600,1000)]:
            run(browser,w,h,output)
        browser.close()
