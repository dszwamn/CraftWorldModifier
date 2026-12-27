"""F012/F019. Exercise the built page with an isolated simulated roster."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright

ONE, ALL = "write_dwarf_fields", "heal_all_dwarves"
CTX = dict(pid=123, world_session="b"*64, roster_key="c"*64)

REPLIES = """
    if (name==='write_dwarf_fields' || name==='heal_all_dwarves') {
      const scan=__F.read_dwarves;
      const bulk=name==='heal_all_dwarves';
      const selected=bulk?scan.dwarves:[scan.dwarves[args.index]];
      const changes=[], skipped=[];
      for (const d of selected) {
        const before={},after={};
        const target=bulk?{[args.mode]:args.mode==='hp'?d.max_hp:10}:args;
        for (const key of ['x','y','hp','sat']) {
          if (!(key in target)) continue;
          const k=key==='sat'?'satiety':key;
          if (d[k]==null || target[key]==null) {skipped.push(d.index);continue;}
          if(d[k]===target[key]) continue;
          before[key]=d[k];after[key]=target[key];d[k]=target[key];
        }
        if(Object.keys(after).length) changes.push({index:d.index,before,after});
      }
      const {pid,world_session,roster_key}=scan;
      return Promise.resolve({ok:true,pid,world_session,roster_key,count:changes.length,
         total:selected.length,unchanged:selected.length-changes.length-skipped.length,changes,skipped,
         confirmed:bulk?{mode:args.mode}:{index:args.index,fields:args},readback_ok:true,...window.__vitalReply});
    }
"""


def exercise(browser, width, height, output):
    f=fixtures()
    roster=f["read_dwarves"]
    roster.update(CTX, skipped=0)
    residents=roster["dwarves"]
    residents[1]["name"]=residents[0]["name"]
    residents[2].update(hp=10, satiety=10)
    residents[3].update(hp=None, max_hp=None, satiety=None)
    residents[4].update(hp=0, satiety=0)
    for d in residents:
        d["native_name"]=d["name"]
    page=browser.new_page(viewport=dict(width=width, height=height))
    page.set_default_timeout(4800)
    errors=[]
    page.on("pageerror",lambda e:errors.append(str(e)))
    marker="    if (name==='get_tech_node_detail'"
    init=INIT.replace(marker, REPLIES+marker)
    page.add_init_script(init.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    ev, loc=page.evaluate, page.locator
    action=lambda a:loc(f'[data-action="{a}"]').first
    calls=lambda k:ev("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)",k)
    val=lambda k:loc(f'[data-vital="{k}"]')
    row=lambda i:loc(f'tr[data-dwarf="{i}"]')
    refresh=lambda:ev("()=>CTWLive.refresh()")
    choose=action("edit-dwarf")
    submit=action("edit-dwarf-confirm")
    heal,feed=action("heal-one"),action("feed-one")
    group,food=action("heal"),action("feed")
    close=loc('.dialog-head [data-action="close-dialog"]')
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=creatures")
        page.wait_for_function("document.querySelectorAll('tr[data-dwarf]').length===6")
        row(1).click()
        choose.click()
        assert submit.is_disabled() and val("hp").input_value()=="2.25"
        assert "名单第 2 位" in loc("#worker-vitals b").inner_text()
        val("x").fill("0")
        val("hp").fill("11")
        assert submit.is_disabled()
        val("hp").fill("2.25")
        val("sat").fill("0")
        assert submit.is_enabled() and "生命" not in loc("#worker-vitals output").inner_text()
        assert ev("""()=>[...document.querySelectorAll('#worker-vitals,.dialog,.dialog button')].every(
          el=>!el.clientWidth||el.scrollWidth<=el.clientWidth+1)""")
        if output:
            page.screenshot(path=str(output/f"vitals-{width}.png"))
        submit.click()
        assert calls(ONE)==[dict(CTX,index=1,x=0,sat=0)] and not calls("set_dwarf_name")
        assert ev("__F.read_dwarves.dwarves[0].x")==111
        assert not loc("#worker-vitals").count()
        heal.click()
        assert calls(ONE)[-1]==dict(CTX,index=1,hp=10) and heal.is_disabled()
        feed.click()
        assert calls(ONE)[-1]==dict(CTX,index=1,sat=10) and feed.is_disabled()
        row(3).click()
        assert heal.is_disabled() and feed.is_disabled()
        choose.click()
        assert val("hp").is_disabled() and val("sat").is_disabled()
        val("y").fill("32")
        ev("__F.read_dwarves.roster_key='f'.repeat(64)")
        refresh()
        assert submit.is_disabled() and "变化" in loc("#worker-vitals output").inner_text()
        close.click()
        ev("__F.read_dwarves.roster_key='c'.repeat(64)")
        refresh()
        row(4).click()
        assert heal.is_enabled()
        ev("__defer.write_dwarf_fields=true")
        heal.click()
        assert heal.is_disabled() and group.is_disabled() and choose.is_disabled()
        ev("""()=>{document.querySelector('[data-action="heal-one"]').click();
           __F.read_dwarves.world_session='d'.repeat(64);return CTWLive.refresh()}""")
        ev("""()=>{__defer.write_dwarf_fields=false;__pending.write_dwarf_fields.shift().resolve({
             ok:false,error:'迟到的旧世界操作'})}""")
        page.wait_for_function("""()=>!document.querySelector('[data-action="heal-one"]').disabled""")
        assert not loc("#shell-error").count() and len(calls(ONE))==4
        ev("__F.read_dwarves.world_session='b'.repeat(64)")
        refresh()
        group.click()
        assert calls(ALL)==[dict(CTX,mode="hp")]
        assert ev("__F.read_dwarves.dwarves.map(d=>d.hp)")==[10,10,10,None,10,10]
        assert ev("__F.read_dwarves.dwarves.map(d=>d.satiety)")==[7.5,10,10,None,0,7.5]
        assert group.is_disabled() and food.is_enabled()
        food.click()
        assert calls(ALL)[-1]==dict(CTX,mode="sat") and food.is_disabled()
        assert ev("__F.read_dwarves.dwarves.map(d=>d.satiety)")==[10,10,10,None,10,10]
        ev("__F.read_dwarves.dwarves[4].hp=3;__vitalReply={readback_ok:false}")
        refresh()
        heal.click()
        assert "读回不符" in loc("#shell-error").inner_text()
        ev("__F.read_dwarves.dwarves[4].hp=4;__vitalReply={confirmed:{index:4,fields:{sat:10}}}")
        refresh()
        heal.click()
        assert "读回不符" in loc("#shell-error").inner_text()
        ev("__F.read_dwarves.dwarves[4].hp=4;__F.read_dwarves.skipped=1;__vitalReply=null")
        refresh()
        assert group.is_disabled() and choose.is_disabled()
        ev("__F.read_dwarves.skipped=0;__F.read_dwarves.roster_key=null")
        refresh()
        assert group.is_disabled() and heal.is_disabled()
        ev("__F.read_dwarves.roster_key='c'.repeat(64);__F.connection_status.read_only_build=27408575")
        refresh()
        assert group.is_disabled() and food.is_disabled() and choose.is_hidden()
        assert len(calls(ONE))==6 and len(calls(ALL))==2 and not errors,errors
        print(f"OK {width}x{height}: single, fields, same name, partial, bulk, stale, mismatch, read-only")
    except Exception:
        print(errors,calls(ONE)[-2:],calls(ALL)[-2:])
        if output:
            page.screenshot(path=str(output/f"vital-failed-{width}.png"))
        raise
    finally:
        page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    folder=parser.parse_args().output
    if folder:
        folder.mkdir(parents=True,exist_ok=True)
    with sync_playwright() as playwright:
        chrome=playwright.chromium.launch(executable_path=CHROME,headless=True)
        for size in [(1100,680),(1280,760),(1600,1000)]:
            exercise(chrome,*size,folder)
        chrome.close()
