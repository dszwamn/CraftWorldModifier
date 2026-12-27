"""Isolated renderer. Check typed targets, selection, grouping and stale IPC."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def run(browser, width, height, output):
    f = fixtures()
    source = dict(profile="x", slot="slot2", file="game1.sav", sha256="a"*64)
    f["connection_status"]["read_only_build"] = 27408575
    f["get_offline_save_data"] = dict(source, ok=True, size=8192,
        chain_length=1, entries=[dict(id="money",quantity=999,title="金币")],
        technology_count=1, technology=[dict(id="node_1",title="科技",state=0,progress=0)])
    frame = dict(ok=True,read_only=True,source=source,changes=[],gold=999,mana=100.5,maximum=201,
        time=577.3125,day=864,cycle=620,size=[230,100],
        people=[dict(name="同号居民",serial=11,x=410,y=330,hp=7.25,max_hp=10,satiety=2.5,can_move=True)])
    f["plan_save_basics"] = frame

    def row(serial,field="pet_hp",hp=1,on_map=True):
        name,kind={"pet_hp":("小恶魔","imp_pet"),"monster_hp":("老鼠","rat"),"animal_hp":("绵羊","sheep")}[field]
        return dict(serial=serial,field=field,name=name,id=kind,hp=hp,max_hp=4 if hp is not None else None,
                    col=serial if on_map else -1,row=17,on_map=on_map)
    pets = [row(11),row(12,hp=3),row(13,hp=4),row(14,hp=None),row(15,hp=None,on_map=False),row(16,hp=0)]
    monsters = [row(i,"monster_hp") for i in range(41,121)]
    others = [row(122,"animal_hp"),row(123,"animal_hp",hp=0),row(124,"animal_hp",hp=None),row(125,"animal_hp")]
    rows = pets+monsters+others
    roster = dict(total=len(rows)+2,unclassified=2,rows=rows)
    complete = dict(frame,animals=roster)
    f["plan_saved_health"] = complete
    page = browser.new_page(viewport={"width":width,"height":height})
    page.set_default_timeout(6000)
    errors = []
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    L = page.locator

    def response(edits,n=1,same=0,skip=(),**extra):
        result = dict(changed=n,unchanged=same,skipped=[dict(serial=i,reason="不可用") for i in skip])
        page.evaluate("r=>__F.plan_saved_health=r",dict(complete,changes=edits,result=result,**extra))

    def action():
        return page.evaluate("__callArgs.filter(c=>c.name==='plan_saved_health').at(-1).args.action")

    def fit(name):
        if output:
            page.screenshot(path=str(output/f"health-{name}-{width}.png"))
        problems = page.evaluate("""()=>[...document.querySelectorAll('.dialog,.sb-row,.sp-line,.dialog .btn,#sv-scroll,.segmented')]
          .filter(n=>n.clientWidth>0&&(n.scrollWidth>n.clientWidth+1||(n.id!=='sv-scroll'&&n.scrollHeight>n.clientHeight+1)))
          .map(n=>[n.id||n.className,n.clientWidth,n.scrollWidth,n.clientHeight,n.scrollHeight])""")
        assert not problems, problems
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=creatures")
        page.evaluate("async()=>{navigate('creatures');await CTWLive.refresh()}")
        L('[data-action=basic-copy]').click()
        L('#sb-source').select_option("0")
        L('#sb-choose .primary').click()
        L('#sb-person').wait_for()
        assert not page.evaluate("__calls.includes('plan_saved_health')")
        L('#sb-animals').click()
        L('#sv-panel').wait_for()
        assert action() is None and L('#sv-apply').is_disabled() and L('#sv-scope').input_value()=='picked'
        assert L('#sv-scroll input:enabled').count()==2 and L('#sv-scroll input:disabled').count()==4
        assert "未分类保留 2" in L('#sv-summary').inner_text()
        L('[data-sv-id="11"]').check()
        for n in ["0","1.5","101","25"]:
            L('#sv-percent').fill(n)
            assert L('#sv-apply').is_disabled()
        L('#sv-percent').fill("75")
        assert L('#sv-apply').is_enabled()
        fit("pets")
        edit=dict(field="pet_hp",serial=11,before=1,after=3)
        for part in [
            dict(edits=[dict(edit,after=4)]),dict(edits=[dict(edit,serial=12,before=3,after=4)]),
            dict(edits=[dict(edit,field="hp",before=7.25,after=8)]),dict(edits=[edit],n=2),
            dict(edits=[edit],animals=dict(roster,rows=[dict(pets[0],name="替换")]+rows[1:])),
            dict(edits=[edit],animals=dict(roster,rows=[dict(pets[0],id=None)]+rows[1:])),
            dict(edits=[edit],source=dict(source,sha256="0"*64))]:
            response(**part)
            L('#sv-apply').click()
            assert L('#sp-status.gold').count() and L('#sp-undo').is_disabled()
        response([edit])
        L('#sv-apply').click()
        assert action()==dict(field="pet_hp",serials=[11],percent=75,all=False)
        assert '1 项' in L('#sb-list').inner_text() and L('#sv-apply').is_disabled()
        L('#sb-list').click()
        assert "小恶魔 #11" in L('#sp-basic-view tbody').inner_text()
        assert "同号居民" not in L('#sp-basic-view tbody').inner_text()
        L('#sb-list').click()
        L('#sv-scope').select_option("all")
        assert L('#sv-apply').is_disabled()
        L('#sv-percent').fill("100")
        assert "调整 2 条" in L('#sv-goal').inner_text()
        pets_full = [dict(edit,after=4),dict(edit,serial=12,before=3,after=4)]
        response(pets_full,n=2,same=1,skip=(14,15,16))
        L('#sv-apply').click()
        assert '跳过 3 项' in L('#sp-status').inner_text() and action()['serials'] is None
        assert '2 项' in L('#sb-list').inner_text() and L('#sv-scope').input_value()=='picked'
        L('#sp-undo').click()
        assert '1 项' in L('#sb-list').inner_text()
        L('#sp-redo').click()
        assert '2 项' in L('#sb-list').inner_text()
        L('[data-sv-kind="monster_hp"]').click()
        assert L('#sv-page').inner_text()=='1 / 3 · 80 条'
        L('#sv-visible').click()
        L('#sv-next').click()
        L('[data-sv-id="80"]').check()
        assert '已选 37 条' in L('#sv-summary').inner_text()
        fit("monsters")
        L('#sv-query').fill('#80')
        assert "筛选外 36" in L('#sv-summary').inner_text()
        L('#sv-clear').click()
        L('[data-sv-id="80"]').check()
        partial = pets_full+[dict(field="monster_hp",serial=80,before=1,after=0)]
        response(partial)
        L('#sv-apply').click()
        assert action()==dict(field="monster_hp",serials=[80],percent=None,all=False)
        assert '3 项' in L('#sb-list').inner_text()
        L('#sv-filter').select_option("changed")
        assert L('#sv-scroll input').count()==1 and L('#sv-scroll input').is_disabled()
        L('[data-sv-kind="animal_hp"]').click()
        assert not L('#sv-query').input_value() and L('#sv-filter').input_value()=='all'
        L('#sv-query').fill('#122')
        L('#sv-scope').select_option("all")
        assert "调整 2 条" in L('#sv-goal').inner_text()
        both = partial+[dict(field="animal_hp",serial=i,before=1,after=0) for i in [122,125]]
        response(both,n=2,skip=[123,124])
        L('#sv-apply').click()
        assert action()==dict(field="animal_hp",serials=None,percent=None,all=True)
        assert '5 项' in L('#sb-list').inner_text()
        L('#sb-growth').click()
        assert L('#sb-maximum-op').is_visible()
        L('#sb-animals').click()
        L('#sv-panel').wait_for()
        L('#sp-tech').click()
        L('#sp-basics').click()
        assert L('#sv-apply').is_disabled() and L('#sv-scroll input').is_disabled()
        L('#sb-animals').click()
        assert "同号居民" in L('#sb-person').inner_text()
        page.evaluate("__defer.plan_saved_health=true")
        L('#sb-animals').click()
        assert L('#sp-tech').is_disabled()
        L('.dialog [data-action=close-dialog]').click()
        page.evaluate("()=>{__pending.plan_saved_health.shift().resolve(__F.plan_saved_health);navigate('basics')}")
        assert not L('#sv-panel').count()
        assert not page.evaluate("__calls.some(c=>['preview_save_project','export_save_project','create_slot_session'].includes(c))")
        assert not errors,errors
        print("OK",width,height,"HP, 7 mismatches, protected records, 80 across pages, filtered and full categories, undo, stale replies")
    except Exception:
        print(errors,page.locator('#sp-status').all_inner_texts())
        if output:
            page.screenshot(path=str(output/f"health-fail-{width}.png"))
        raise
    finally:
        page.close()


if __name__=="__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    output = parser.parse_args().output
    if output:
        output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME,headless=True)
        for wh in [(1100,680),(1280,760),(1600,1000)]:
            run(browser,*wh,output)
        browser.close()
