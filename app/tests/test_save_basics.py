"""Read-only build: check the compact editor, source selection and stale replies."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def run(browser, width, height, output):
    f = fixtures()
    source = dict(profile="x", slot="slot2", file="game1.sav", sha256="a"*64)
    f["connection_status"]["read_only_build"] = 27408575
    f["read_time"].update(pid=123, world_session="b"*64, speed=2, active_speed=2)
    f["get_offline_save_data"] = dict(source, ok=True, size=8192,
        chain_length=1,entries=[dict(id="money",quantity=999,title="金币")],
        technology_count=1,technology=[dict(id="node_1",title="科技",state=0,progress=0)])
    frame = dict(ok=True,read_only=True,source=source,changes=[],gold=999,mana=100.5,maximum=201,
        time=577.3125,day=864,cycle=620,size=[230,100],level=3,xp=230,thresholds=[i*100 for i in range(40)],
        production=1,hardening=2,magic=3,education=1000001,additional_dwarfs=1,people_error=None,population_error=None,
        people=[dict(name="同名<人物>",serial=i,x=410.0,y=330.0,hp=7.25,max_hp=10,satiety=2.5,can_move=i==10)
                for i in [10,11]])
    f["plan_save_basics"] = frame
    page = browser.new_page(viewport={"width":width,"height":height})
    page.set_default_timeout(6500)
    errors = []
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    L = page.locator
    def update(row):
        page.evaluate("r=>__F.plan_save_basics=r",row)

    def fit(name):
        if output:
            page.screenshot(path=str(output/f"{name}-{width}.png"))
        overflow=page.evaluate("""()=>[...document.querySelectorAll('.dialog,.sb-row,.sb-stat,.sb-grid,.sb-group,.sp-line,.dialog button,.heading-actions,.offline-query')]
          .filter(e=>e.clientWidth>0&&(e.scrollWidth>e.clientWidth+1||e.scrollHeight>e.clientHeight+1))
          .map(e=>[e.id||e.className,e.clientWidth,e.scrollWidth,e.clientHeight,e.scrollHeight])""")
        assert not overflow,overflow
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=basics")
        page.evaluate("async()=>{navigate('basics');await CTWLive.refresh()}")
        assert L('[data-speed]').first.is_disabled()
        assert L('#speed-preview').is_disabled()
        L('#speed-preview').evaluate("b=>b.click()")
        assert not L('#speed-draft,[data-trial]').count()
        assert not page.evaluate("__calls.includes('preview_game_speed')")
        L('[data-action=basic-copy]').click()
        L('#sb-source').select_option("0")
        assert not page.evaluate("__calls.includes('plan_save_basics')")
        L('#sb-choose button').click()
        L('#sb-person').wait_for()
        assert L('#sb-person option').count()==2 and L('#sp-check').is_disabled()
        assert not L('#sb-list').count() and L('#sp-tech-view').is_hidden()
        fit("daily")
        L('#sb-growth').click()
        assert not L('#sb-education').count() and '保留原值' in L('.sb-person').inner_text()
        assert not L("#sb-population,#sb-additional_dwarfs,[data-sb=additional_dwarfs]").count()
        fit("no-population-editor")
        L('#sb-maximum-op').select_option("sync")
        L('#sb-maximum').fill("320")
        pair=[dict(serial=0,field=k,before=frame[k],after=320) for k in ('maximum','mana')]
        update(dict(frame,changes=pair,result=dict(changed=2,skipped=[])))
        L('[data-sb=maximum][data-op=input]').click()
        assert '2 项' in L('#sb-list').inner_text() and '当前法力 320' in L('#sp-basic-view').inner_text()
        fit("growth")
        update(dict(frame,changes=pair+[dict(serial=0,field='production',before=1,after=3)],result=dict(changed=1,skipped=[])))
        L('[data-sb=level][data-op=next]').click()
        assert '未选字段' in L('#sp-status').inner_text()
        L('#sp-undo').click()
        L('#sb-growth').click()
        assert not L('#sb-list').count()
        L('#sb-person').select_option("11")
        assert not L('#sb-x').count() and '行动格' in L('.sb-person').inner_text()
        changes=[dict(serial=11,field="hp",before=7.25,after=10)]
        response=dict(frame,changes=changes,result=dict(changed=1,unchanged=0,skipped=[]))
        update(response)
        L('[data-sb=hp][data-op=fill]').click()
        page.wait_for_selector('#sb-list')
        assert page.evaluate("__callArgs.filter(c=>c.name==='plan_save_basics').at(-1).args.action.serial")==11
        assert L('#sp-export').is_disabled() and not L('#sp-check').is_disabled()
        L('#sp-undo').click()
        assert L('#sp-check').is_disabled()
        L('#sp-redo').click()
        L('#sb-list').click()
        assert '#11' in L('#sp-basic-view tbody').inner_text()
        L('#sb-list').click()
        update(dict(response,changes=changes+[dict(serial=10,field="hp",before=7.25,after=10)]))
        L('[data-sb=mana][data-op=fill]').click()
        assert '未选字段' in L('#sp-status').inner_text()
        assert '1 项' in L('#sb-list').inner_text()
        update(dict(response,source=dict(source,sha256='b'*64)))
        L('[data-sb=gold][data-op=multiply]').click()
        assert '世界不符' in L('#sp-status').inner_text()
        L('#sp-tech').click()
        assert L('#sp-tech-view').is_visible() and not L('#sp-check').is_disabled()
        L('#sp-basics').click()
        assert L('#sb-person').input_value()=="11"
        fit("daily-draft")
        page.evaluate("__defer.plan_save_basics=true")
        L('[data-sb=gold][data-op=multiply]').click()
        assert L('#sp-tech').is_disabled()
        L('.dialog [data-action=close-dialog]').click()
        page.evaluate("()=>{__pending.plan_save_basics.shift().resolve(__F.plan_save_basics);navigate('creatures')}")
        assert not L('#sp-basic-view').count()
        assert L('[data-action=basic-copy]').count()==1
        assert not page.evaluate("__calls.some(k=>['write_time','write_speed','mana_apply_operation','gold_apply_operation','write_dwarf_fields','export_save_project'].includes(k))")
        assert not errors,errors
        print("OK",width,height,"speed trial removed, slot choice, identity, unselected fields, stale replies, layout")
    except Exception:
        print(errors,L('.dialog').all_inner_texts()[:1])
        if output:
            page.screenshot(path=str(output/f"daily-fail-{width}.png"))
        raise
    finally:
        page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    output=parser.parse_args().output
    if output:
        output.mkdir(parents=True,exist_ok=True)
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        for wh in [(1100,680),(1280,760),(1600,1000)]:
            run(browser,*wh,output)
        browser.close()
