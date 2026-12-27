"""Offline roster UI fixtures. No process, slot or install access."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, sync_playwright
from test_resident_quests import sample, NAME, STAMP, REV


def examples():
    f=sample()
    f["get_save_manager_catalog"]["slots"]=f["get_save_manager_catalog"]["slots"][:1]
    data=dict(ok=True,slot="slot2",file="game1.sav",sha256=REV,entries=[dict(id="stone",title="石头",quantity=8)])
    f["get_offline_save_data"]=data
    gear=[dict(id="cap" if i==0 else "",title="矿工头盔" if i==0 else "",key=str(i),label=t)
          for i,t in enumerate(["头盔","鞋子","盔甲","镐","斧","武器","饰品 1","饰品 2"])]
    cargo=[dict(id="wood",title="木材"),dict(id="wood",title="木材"),dict(id="iron",title="铁矿石")]
    skills=[dict(id=str(i),title="技能 "+str(i),value=i+1) for i in range(12)]
    first=dict(name="同名 <img src=x>",name_key=NAME,serial=23801,gender="女",row=44,col=129,
               skills=skills,equipment=gear,carried=cargo,capacity=dict(base=3,carried=3,bonus=0,total=3))
    others=[dict(first,name=first["name"] if i==1 else "居民 "+str(i),name_key=f"{i:064x}",
                 serial=23801+i,carried=[],capacity=dict(base=3,carried=0,bonus=0,total=3),skills=skills[:2] if i>1 else []) for i in range(1,21)]
    f["read_saved_residents"]=dict(ok=True,read_only=True,source_sha256=REV,file="game1.sav",rows=[first,*others])
    changes=[dict(serial=23801,kind="skill",key="0",name=first["name"],label="技能 0",before=0,after=1),
             dict(serial=23801,kind="equipment",key="helmet",name=first["name"],label="头盔",before=None,after=dict(id="cap",title="矿工头盔")),
             dict(serial=23802,kind="skill",key="0",name=first["name"],label="技能 0",before=1,after=None)]
    pair=dict(ok=True,read_only=True,live=False,source_sha256=REV,file="game1.sav",backup_sha256="5"*64)
    f["compare_saved_residents"]=dict(pair,same_world_confirmed=False,residents=dict(ok=True,before=21,after=21,matched=21,
          old_only=0,new_only=0,conflicts=0,changes=changes))
    f["draft_saved_resident_fields"]=dict(pair,serial=23801,name_key=NAME,indices=[0],
          document=json.dumps({"changes":{"skills":[["0",0]],"equipment":[]}}))
    live=f["read_resident_plan"]
    live["frame"]["items"]["cap"]=dict(name="矿工头盔",id="cap",**{"class":"0"})
    live["frame"]["slots"][0]["current"]="cap"
    # The live fixture has an unidentified eighth slot. Use a fully identified
    # disk wardrobe for the known-capacity checks and exercise unknowns separately.
    live["frame"]["slots"][7].update(current=None,unavailable=False)
    live["frame"]["unresolved"]=0
    live["frame"]["items"]["ring"]=dict(name="戒指",id="ring",**{"class":"item"})
    live["frame"]["items"]["bag"]=dict(name="背包",id="bag",**{"class":"item"})
    live["frame"]["pack"]=dict(base=3,carried=3,bonuses=dict(bag=2))
    for i in (1,2):
        live["frame"]["slots"][4+i].update(key="item_"+str(i),title="饰品 "+str(i),**{"class":"item"})
    stock={k:0 for k in live["frame"]["items"]}
    stock.update(bag=2,hat=1,ring=None)
    f["read_saved_resident_plan"]=dict(live,pid=None,reserved_slots=["4"],equipment_stock=stock)
    copy=dict(verified_rollback=True,revision="3"*64,document=dict(format="ctw-resident-copy/1",serial=23801,
        file="game1.sav",source_sha256=REV,copy_sha256="9"*64,changes=[dict(id="0",before=1,requested=0,after=0)]))
    result=dict(ok=True,read_only=True,executed=False,pid=None,name_key=NAME,stamp=STAMP,revision="2"*64,
        plan=dict(skills=[["0",0]],equipment=[]),changes=[dict(id="0",section="skill",title="技能 0",before=1,after=0,op="set")],
        rehearsal=dict(scope="resident_copy",restored=True,skills_before=12,skills_after=12,occupied_before=1,
                       occupied_after=1,stock=[]))
    f["preview_saved_resident_plan"]=dict(result,copy=copy)
    f["export_saved_resident_plan"]=dict(result,path="test/resident-plan.json")
    f["export_saved_resident_copy"]=f["verify_saved_resident_copy"]=dict(ok=True,read_only=True,executed=False,
        copy=copy,save_path="test/resident/game1.sav",project_path="test/resident/resident-project.json")
    return f


def hat_change():
    data=examples()["preview_saved_resident_plan"]
    data["plan"]["equipment"]=[["0","hat"]]
    data["changes"].append(dict(section="equipment",id="0",before="cap",after="hat",op="equip",
                                title="头盔",from_name="矿工头盔",to_name="<帽子>"))
    data["rehearsal"]["stock"]=[
        dict(id="cap",available=0,take_off=1,put_on=0,reuse=0,need=0,missing=0,remaining=1),
        dict(id="hat",available=1,take_off=0,put_on=1,reuse=0,need=1,missing=0,remaining=0)]
    data["copy"]["document"].update(format="ctw-resident-copy/2",equipment=[dict(key="0",before="cap",after="hat")],
        inventory=[dict(id="cap",before=0,after=1),dict(id="hat",before=1,after=0)])
    return data


def replay(browser,output,w,h,dpr):
    page=browser.new_page(viewport=dict(width=w,height=h),device_scale_factor=dpr)
    page.set_default_timeout(5500)
    errors=[]
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(examples(),ensure_ascii=False)))
    L=page.locator

    def fit(name):
        if output:
            page.screenshot(path=str(output/(name+"-"+str(w)+".png")),scale="css")
        overflow=page.evaluate("""()=>Array.from(document.querySelectorAll(
            '.offline-layout .inspector,.offline-query,.offline-query button,.dialog,.dialog .btn,.dialog .rp-line,.dialog .copy-keep,.srd-toolbar,.si-line,#srd-details,#resident-plan h4'))
            .filter(e=>e.clientWidth && (e.clientWidth+1<e.scrollWidth||e.clientHeight+1<e.scrollHeight))
            .map(e=>[e.id||e.className,e.clientWidth,e.scrollWidth,e.clientHeight,e.scrollHeight])""")
        assert not overflow,(name,w,overflow)

    def close():
        page.click('.dialog [data-action="close-dialog"]')

    def status(msg):
        page.wait_for_function("s=>document.querySelector('#rp-status')?.textContent.includes(s)",arg=msg)

    def last(key):
        return page.evaluate("k=>__callArgs.filter(c=>c.name===k).at(-1)?.args",key)

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=saves")
        page.evaluate("async()=>{navigate('saves');await CTWLive.refresh();navigate('saves','inventory')}")
        page.wait_for_selector('#offline-residents:enabled')
        assert not last("read_saved_residents")
        fit("residents-entry")
        page.click("#offline-residents")
        page.wait_for_selector("[data-srd-pick]")
        source=last("read_saved_residents")["source"]
        assert source==dict(file="game1.sav",profile="x",slot="slot2",sha256=REV),source
        assert L("#srd-plan").is_disabled() and not L("#srd-details header").count()
        assert L("[data-srd-pick]").count()==21
        assert not last("read_saved_inhabitants")
        assert not last("compare_saved_residents")
        page.click("#srd-history")
        page.wait_for_selector("#rd-kind:enabled")
        assert not L("#rd-list img").count() and L("[data-rd-pick]").count()==3 and L("#rd-use").is_disabled()
        page.click('[data-rd-pick="0"]')
        assert L('[data-rd-pick="2"]').is_disabled() and not L('[data-rd-pick="1"]').is_disabled()
        page.select_option("#rd-kind","equipment")
        page.click('[data-rd-pick="1"]')
        fit("residents-pair")
        page.click("#rd-use")
        assert "不符" in L("#rd-note").inner_text() and not L("#resident-plan").count()
        page.click("#rd-clear")
        page.select_option("#rd-kind","skill")
        page.fill("#rd-search","#23801")
        assert L("[data-rd-pick]").count()==1
        page.click('[data-rd-pick="0"]')
        page.click("#rd-use")
        status("已核对 1 项")
        assert L('[data-rp-skill="0"]').input_value()=="0"
        assert last("draft_saved_resident_fields")==dict(source=source,serial=23801,indices=[0],backup_sha256="5"*64)
        page.click("#rp-back")
        page.wait_for_selector('#srd-search:enabled')
        assert L("#srd-search").input_value()=="#23801"
        L("#srd-search").fill("#2380")
        assert not L("[data-srd-pick]").count()
        L("#srd-search").fill("#23802")
        assert L("[data-srd-pick]").count()==1
        page.click('[data-srd-pick="23802"]')
        assert "没有个人技能" in L("#srd-details").inner_text() and "#23802" in L("#srd-details").inner_text()
        pet=dict(id="imp_pet",serial=100,col=14,row=9,on_map=True)
        house=dict(pet,id="imp_pet_house",serial=25,col=17)
        fixed=dict(pet,id="mportal_s",serial=19,col=3)
        timed=dict(pet,id="mportal",serial=21,col=4)
        cur=dict(pets=[pet,dict(pet,serial=123)],houses=[house],doors=[fixed,timed],objects=5,creatures=30,width=210,height=90)
        prior=dict(cur,pets=[dict(pet,col=25)],houses=[dict(house,serial=35)],doors=[fixed])
        bak=dict(ok=True,data=prior,sha256="7"*64)
        info=dict(ok=True,read_only=True,live=False,same_world_confirmed=False,file=source["file"],
                  source_sha256=REV,backup=bak,data=cur)
        def census(value,expected=True):
            page.evaluate("v=>__F.read_saved_inhabitants=v",value)
            page.click("#srd-world-records")
            page.wait_for_function("""()=>document.querySelector('#si-body:not([hidden]),#si-hint.gold')""")
            assert L("#si-hint").get_attribute("aria-busy")!="true"
            assert L("#si-body").is_visible()==expected,L("#si-hint").inner_text()
        def roster_reads():
            return page.evaluate("()=>__calls.filter(name=>name==='read_saved_residents').length")
        reads=roster_reads()
        def back():
            page.click("#si-back")
            page.wait_for_selector('[data-srd-pick="23802"][aria-pressed=true]')
            assert L("#srd-search").input_value()=="#23802"
            assert roster_reads()==reads
        for wrong in [dict(info,source_sha256="f"*64),dict(info,live=True),dict(info,same_world_confirmed=True),
                      dict(info,data=dict(cur,pets=[pet,pet])),dict(info,data=dict(cur,pets=[house])),
                      dict(info,data=dict(cur,doors=[dict(timed,id="portal")])),
                      dict(info,data=dict(cur,houses=[dict(house,serial=19)])),
                      dict(info,data=dict(cur,pets=[dict(pet,row=-1)])),
                      dict(info,backup=dict(bak,data=dict(prior,height=101))),dict(info,backup=dict(bak,sha256=REV))]:
            census(wrong,False)
            assert "不一致" in L("#si-hint").inner_text()
            back()
        census(info)
        assert last("read_saved_inhabitants")==dict(source=source)
        assert L("[data-si-diff]").count()==5 and L("[data-si-diff=true]").count()==4
        assert L(".si-grid").evaluate("e=>e.scrollHeight<=e.clientHeight+1")
        rows=L("[data-si-diff]").evaluate_all(r"""rows=>rows.map(r=>[
            ...r.cells[0].innerText.split('\n'),r.cells[1].innerText,r.cells[4].innerText])""")
        assert sorted(rows)==sorted([
            ["小鬼宠物","imp_pet","14, 9","仅所选存档"],
            ["小鬼宠物","imp_pet","25, 9","仅备份"],
            ["小鬼宠物屋","imp_pet_house","17, 9","序号不同"],
            ["普通限时门","mportal","4, 9","仅所选存档"],
            ["特殊魔法门","mportal_s","3, 9","记录一致"],
        ]),rows
        fit("census")
        for name in ["小鬼宠物屋","小恶魔宠物屋","小鬼的房子"]:
            L("#si-find").fill(name)
            assert L("[data-si-diff]").count()==1
            assert L("[data-si-diff] td:first-child small").inner_text()=="imp_pet_house"
            assert L("[data-si-diff] td:nth-child(2)").inner_text()=="17, 9"
        L("#si-find").fill("")
        L("#si-only").check()
        L("#si-kind").select_option("doors")
        assert L("[data-si-diff]").count()==1 and "限时门" in L(".si-grid").inner_text()
        L("#si-kind").select_option("pets")
        L("#si-find").fill("小恶魔宠物")
        assert L("[data-si-diff] td:first-child small").all_inner_texts()==["imp_pet","imp_pet"]
        L("#si-find").fill("14，9")
        assert L("[data-si-diff]").count()==1 and "#100、#123" in L(".si-grid").inner_text()
        L("#si-find").fill("#10")
        assert L("[data-si-diff]").count()==0
        L("#si-find").fill("#100")
        assert L("[data-si-diff]").count()==2
        back()
        pair=dict(pet=100,house=25)
        for invalid in [[pair,pair],[dict(pair,house=19)],[dict(pair,pet=101)],"bad"]:
            census(dict(info,data=dict(cur,links=invalid)),False)
            back()
        census(dict(info,data=dict(cur,links=[pair]),backup=dict(bak,data=dict(prior,houses=[house],links=[]))))
        assert "关联不同" in L(".si-grid").inner_text()
        L('[data-si-kind="houses"][data-si-link="25"]').click()
        assert L("#si-find").input_value()=="#25" and L("#si-kind").input_value()=="houses"
        assert "未确认关联" in L(".si-grid").inner_text()
        L('[data-si-kind="pets"][data-si-link="100"]').click()
        assert L("#si-find").input_value()=="#100" and L("#si-kind").input_value()=="pets"
        fit("census-links")
        back()
        missing=dict(ok=False,error="无同名备份 <img src=x>")
        census(dict(info,backup=missing,data=dict(cur,pets=[],houses=[],doors=[])))
        assert L("#si-only").is_disabled() and not L("#saved-inhabitants img").count()
        assert "没有已识别" in L(".si-grid").inner_text()
        fit("census-none")
        back()
        many=[dict(pet,serial=i+1,col=i) for i in range(85)]
        census(dict(info,backup=missing,data=dict(cur,pets=many,houses=[],doors=[],creatures=85)))
        assert L("[data-si-diff]").count()==40
        L("#si-next").click()
        L("#si-next").click()
        assert L("[data-si-diff]").count()==5 and L("#si-next").is_disabled()
        L("#si-prev").click()
        fit("census-page")
        back()
        page.evaluate("__defer.read_saved_inhabitants=true")
        page.click("#srd-world-records")
        page.wait_for_function("()=>__pending.read_saved_inhabitants?.length")
        assert L("#si-body").is_hidden() and L("#si-hint").get_attribute("aria-busy")=="true"
        back()
        page.evaluate("v=>{__defer.read_saved_inhabitants=false;__pending.read_saved_inhabitants.shift().resolve(v)}",info)
        assert not L("#si-body").count() and roster_reads()==reads
        L("#srd-search").fill("铁矿石")
        assert L("[data-srd-pick]").count()==1 and L("#srd-plan").is_disabled()
        page.click("[data-srd-pick]")
        assert L(".srd-gear>div").count()==8 and "木材 × 2" in L("#srd-details").inner_text()
        assert "预计容量 3（基础 3 + 装备 0）" in L("#srd-details").inner_text()
        assert not L("#saved-residents img").count()
        fit("residents-detail")
        page.click("#srd-plan")
        page.wait_for_selector('#rp-refresh:enabled')
        assert last("read_saved_resident_plan")==dict(source=source,serial=23801)
        assert L("#rp-observe").is_hidden() and L("#rp-copy").is_hidden()
        assert L("#rp-keep").is_hidden()
        assert not last("read_resident_plan") and not L("#resident-plan img").count()
        page.fill('[data-rp-skill="0"]',"0")
        page.click("#rp-review")
        status("已核对")
        assert L("#rp-keep").is_visible() and not L("#rp-keep").is_checked()
        assert page.evaluate("()=>new Set(['keep','copy','verify'].map(k=>Math.round(document.querySelector('#rp-'+k).getBoundingClientRect().y+document.querySelector('#rp-'+k).getBoundingClientRect().height/2))).size===1")
        fit("residents-copy")
        page.click("#rp-export")
        status("方案已保存")
        page.click("#rp-copy")
        status("已另存技能副本")
        page.click("#rp-verify")
        status("副本与预览一致")
        assert last("verify_saved_resident_copy")==last("export_saved_resident_copy")
        assert "keep_original" not in last("export_saved_resident_copy")
        assert last("verify_saved_resident_copy")["plan"]==dict(skills=[["0",0]],equipment=[])
        page.click("#rp-reset")
        assert L("#rp-copy").is_hidden() and L("#rp-review").is_disabled()
        page.evaluate("__F.preview_saved_resident_plan.copy.document.serial=23802")
        page.fill('[data-rp-skill="0"]',"0")
        page.click("#rp-review")
        status("不符")
        assert L("#rp-copy").is_hidden() and L("#rp-export").is_disabled()
        assert L("#rp-swap").is_hidden()
        assert "仅方案" in L("#rp-gear").inner_text()
        assert "已带 3 · 预计容量 3" in L("#rp-pack").inner_text()
        assert "容量 +2 · 库存 2" in L('[data-rp-slot="item_1"] option[value="bag"]').inner_text()
        assert "库存 待核对" in L('[data-rp-slot="item_1"] option[value="ring"]').inner_text()
        page.click("#rp-bags")
        assert L('[data-rp-slot="item_1"] option').count()==2
        assert L('[data-rp-slot="0"] option').count()==3
        assert L("#rp-bags").get_attribute("aria-pressed")=="true"
        page.select_option('[data-rp-slot="item_1"]','bag')
        assert "3 → 5" in L("#rp-pack").inner_text()
        fit("residents-bags")
        page.select_option('[data-rp-slot="item_2"]','bag')
        assert "待核对" in L("#rp-pack").inner_text()
        page.select_option('[data-rp-slot="item_2"]','')
        page.click("#rp-bags")
        assert L('[data-rp-slot="item_1"]').input_value()=="bag"
        page.select_option('[data-rp-slot="item_1"]','ring')
        page.click("#rp-swap")
        assert L('[data-rp-slot="item_2"]').input_value()=="ring"
        assert L('[data-rp-slot="item_1"]').input_value()==""
        page.select_option('[data-rp-slot="item_2"]','')
        assert L("#rp-swap").is_hidden()
        assert "同长度" not in L('[data-rp-slot="0"] option[value="hat"]').inner_text()
        page.select_option('[data-rp-slot="0"]','hat')
        page.evaluate("""data=>{
          __F.preview_saved_resident_plan=data;
          __F.verify_saved_resident_copy.copy=data.copy;
          __F.export_saved_resident_copy.copy=data.copy;
        }""",hat_change())
        page.click("#rp-review")
        status("已核对")
        assert L("#rp-copy").inner_text()=="导出居民副本"
        assert "库存净变动 2 种" in L("#rp-help").inner_text()
        page.click("#rp-stock")
        assert "预计余 0" in L('[data-rp-balance="hat"]').inner_text()
        assert "预计余 1" in L('[data-rp-balance="cap"]').inner_text()
        assert not L("#rp-keep").is_checked()
        page.check("#rp-keep")
        fit("residents-gear")
        for path in [None,"another/original/game1.sav","test/resident/game1.sav","test/resident/original/game2.sav"]:
            page.evaluate("v=>__F.export_saved_resident_copy.original_path=v",path)
            page.click("#rp-copy")
            status("不一致")
            assert L("#rp-copy").is_hidden() and not L("#rp-keep").is_checked()
            page.click("#rp-review")
            status("已核对")
            page.check("#rp-keep")
        page.evaluate("__F.export_saved_resident_copy.original_path='test/resident/original/game1.sav'")
        page.click("#rp-copy")
        status("已另存居民副本")
        status("已保留原档")
        assert last("export_saved_resident_copy")["keep_original"] is True
        page.evaluate("__F.verify_saved_resident_copy.original_path='test/resident/original/game1.sav'")
        page.click("#rp-verify")
        status("副本与预览一致")
        status("已保留原档")
        assert "keep_original" not in last("verify_saved_resident_copy")
        assert last("verify_saved_resident_copy")["plan"]==hat_change()["plan"]
        for corrupt in [
            'd.inventory[0].after=10','d.inventory.reverse()','d.equipment[0].before=null',
            'd.format="ctw-resident-copy/1"','delete d.inventory','d.changes=[]',
            'p.rehearsal.stock[1].remaining=9','p.rehearsal.stock.reverse();d.inventory.reverse()',
            'p.rehearsal.stock[1].available=0;p.rehearsal.stock[1].missing=1;'
            'p.rehearsal.stock[1].remaining=null;d.inventory[1].before=0;d.inventory[1].after=null'
        ]:
            page.evaluate("p=>{__F.preview_saved_resident_plan=p;const d=p.copy.document;"+corrupt+"}",hat_change())
            page.click("#rp-review")
            status("不符")
            assert L("#rp-copy").is_hidden() and L("#rp-export").is_disabled(),corrupt
            assert L("#rp-keep").is_hidden() and not L("#rp-keep").is_checked()
        blocked=hat_change()
        del blocked["copy"]
        blocked.update(copy_blocked="换装物品不足，可查看装备估算。")
        blocked["rehearsal"]["stock"][1].update(available=0,missing=1,remaining=None)
        page.evaluate("p=>{__F.preview_saved_resident_plan=p}",blocked)
        page.click("#rp-review")
        status("预计缺 1 件")
        assert "换装物品不足" in L("#rp-help").inner_text()
        assert L("#rp-copy").is_hidden() and L("#rp-export").is_enabled()
        page.click("#rp-reset")
        removed=examples()["preview_saved_resident_plan"]
        removed["plan"]["skills"]=[["0",None]]
        removed["changes"][0].update(op="remove",after=None)
        removed["rehearsal"]["skills_after"]=11
        doc=removed["copy"]["document"]
        doc.update(format="ctw-resident-copy/3",length_delta=-14)
        doc["changes"][0].update(requested=None,after=None)
        L(".rp-skill").first.locator("button").click()
        page.evaluate("v=>__F.preview_saved_resident_plan=v",removed)
        page.click("#rp-review")
        status("已核对")
        assert L("#rp-copy").is_enabled()
        fit("residents-remove")
        for bad in [0,14,-13]:
            doc.update(length_delta=bad)
            page.evaluate("v=>__F.preview_saved_resident_plan=v",removed)
            page.click("#rp-review")
            status("不符")
            assert L("#rp-copy").is_hidden()
        page.evaluate("""()=>{const f=__F.read_saved_resident_plan.frame;
            f.slots[5].current='bag';f.pack.carried=5;}""")
        page.click("#rp-refresh")
        page.wait_for_selector('#rp-refresh:enabled')
        assert L("#rp-bags").get_attribute("aria-pressed")=="false"
        page.select_option('[data-rp-slot="item_1"]','')
        assert "5 → 3 · 差 2 格" in L("#rp-pack").inner_text()
        fit("residents-short")
        page.evaluate("""()=>{const f=__F.read_saved_resident_plan.frame;
            f.slots[7].unavailable=true;f.unresolved=1;}""")
        page.click("#rp-refresh")
        status("未识别")
        assert "待核对" in L("#rp-pack").inner_text()
        page.evaluate("delete __F.read_saved_resident_plan.equipment_stock.bag")
        page.click("#rp-refresh")
        status("装备库存与当前存档不符")
        assert L("#rp-review").is_disabled() and L("#rp-copy").is_hidden()
        page.click("#rp-back")
        page.wait_for_selector('[data-srd-pick][aria-pressed=true]')
        assert L("#srd-search").input_value()=="铁矿石" and L("[data-srd-pick]").count()==1
        close()
        # Real calls are serialized. Reopen while the closed dialog still owns the first request.
        before=roster_reads()
        page.evaluate("__defer.read_saved_residents=true")
        page.click("#offline-residents")
        page.wait_for_function("()=>__pending.read_saved_residents?.length===1")
        close()
        page.click("#offline-residents")
        assert L("#srd-search").is_disabled() and roster_reads()==before+1
        page.evaluate("__pending.read_saved_residents.shift().resolve({ok:false,error:'旧错误'})")
        page.wait_for_function("()=>__pending.read_saved_residents?.length===1")
        assert roster_reads()==before+2 and last("read_saved_residents")==dict(source=source)
        assert L("#srd-search").is_disabled() and "旧错误" not in L("#srd-status").inner_text()
        page.evaluate("""()=>{__defer.read_saved_residents=false;__F.read_saved_residents.rows=[];
            __pending.read_saved_residents.shift().resolve(__F.read_saved_residents)}""")
        page.wait_for_selector("#srd-search:enabled")
        assert L("#srd-plan").is_disabled() and "没有居民" in L("#srd-details").inner_text()
        assert L("#srd-status").get_attribute("aria-busy")!="true"
        assert "旧错误" not in L("#srd-status").inner_text()
        close()
        # Independently deliver a stale component response after the new roster has rendered.
        page.evaluate("""source=>CTWSavedResidents({source,label:'slot2',dialog,escape:String,
            isCurrent:()=>true,invoke:()=>new Promise(resolve=>{window.__lateRoster=resolve})})""",source)
        close()
        page.click("#offline-residents")
        page.wait_for_selector("#srd-search:enabled")
        page.evaluate("__lateRoster({ok:false,error:'旧错误'})")
        assert L("#srd-plan").is_disabled() and "没有居民" in L("#srd-details").inner_text()
        assert "旧错误" not in L("#srd-status").inner_text()
        close()
        page.evaluate("__F.read_saved_residents.source_sha256='0'.repeat(64)")
        page.click("#offline-residents")
        page.wait_for_function("()=>document.querySelector('#srd-status')?.textContent.includes('不完整')")
        assert L("#srd-plan").is_disabled() and not errors,errors
        assert not page.evaluate("window.__CTW_ERRORS||[]")
        print("saved residents ok",w,h,dpr)
    except Exception:
        if output:
            page.screenshot(path=str(output/("residents-failed-"+str(w)+".png")),scale="css")
        print(errors,L(".dialog").all_inner_texts()[:1].__str__()[-400:])
        raise
    finally:
        page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    output=parser.parse_args().output
    if output:
        output.mkdir(exist_ok=True,parents=True)
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=CHROME,headless=True)
        for dims in [(1280,760,1),(1100,680,1.5),(1600,1000,1.25)]:
            replay(browser,output,*dims)
        browser.close()
