"""F031. Drive the actual hidden resources view with no live game."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, stock_source, sync_playwright

STATE="get_resource_tech_control_state"
SHOW="unlock_selected_resources"
RESTORE="restore_map_resource_visibility"
CTX=stock_source(123)

SIM="""
    if (name === 'unlock_selected_resources' || name === 'restore_map_resource_visibility') {
        const source = __F.get_resource_tech_control_state;
        const show=name==='unlock_selected_resources', indices=show?args.resource_ids:args.indices;
        const shown=new Set(source.shown);
        if(window.__rejectVisibility)return Promise.resolve({ok:false,error:'原始状态核对失败'});
        if(!window.__wrongVisibility){
            indices.forEach(i=>show?shown.add(i):shown.delete(i));
            source.shown=[...shown].sort((a,b)=>a-b);
            source.rows=window.__rows.filter(r=>!shown.has(r.index));
            source.hidden_count=source.rows.length;
            source.inventory_summary={stocked:source.rows.filter(r=>r.stock>0).length,
              empty:source.rows.filter(r=>r.stock===0).length, unknown:0,priced:source.rows.length};
        }
        return Promise.resolve({...args.source,ok:true,readback_ok:true,visible:show,indices,
           requested:indices.length,changed:indices.length,shown:source.shown});
    }
"""


def exercise(browser, width, height, folder):
    f=fixtures()
    rows=[dict(index=i,id="sample_"+str(i),name="测试物资 "+str(i),stock=n,price=10,shop_count=3)
          for i,n in [(1,2),(2,0),(12,0),(14,10)]]
    f[STATE]=dict(CTX,ok=True,total=2314,hidden_count=4,rows=rows,shown=[],
                  inventory_summary=dict(stocked=2,empty=2,unknown=0,priced=4))
    f["read_items"].update(CTX)
    marker="    if (name==='get_tech_node_detail'"
    init=INIT.replace(marker,SIM+marker).replace("FIXTURE",json.dumps(f,ensure_ascii=False))
    page=browser.new_page(viewport={"width":width,"height":height})
    page.set_default_timeout(4400)
    errors=[]
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(init+";window.__rows=structuredClone(__F.get_resource_tech_control_state.rows);")
    ev,loc=page.evaluate,page.locator
    calls=lambda command:ev("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)",command)
    refresh=lambda:ev("()=>CTWLive.refresh()")
    box=lambda i:loc(f'[data-hidden-check="{i}"]')
    search=loc("#hidden-filter")
    show=loc('[data-v2="show-hidden"]')
    restore=loc('[data-v2="restore-hidden"]')
    confirm=loc("[data-confirm-visibility]")
    close=loc('.dialog-head [data-action="close-dialog"]')
    count=loc("#hidden-selected")
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=items")
        ev("async()=>{navigate('items','hidden');await CTWLive.refresh()}")
        assert restore.is_disabled() and show.is_disabled()
        box(1).check()
        assert box(1).is_checked() and count.inner_text()=="1"
        assert not calls('get_hidden_resources') and not calls('unlock_map_resources') and not calls(SHOW)
        search.fill("#12")
        loc('[data-v2="hidden-select-all"]').click()
        assert count.inner_text()=="2"
        show.click()
        assert "测试物资 1" in loc("#visibility-review").inner_text()
        assert loc("#visibility-review .detail-key").count()==2
        close.click()
        assert not calls(SHOW)
        show.click()
        if folder:page.screenshot(path=str(folder/f"visibility-{width}.png"))
        confirm.click()
        assert calls(SHOW)==[dict(source=CTX,resource_ids=[1,12])]
        search.fill("")
        assert not box(1).count() and not box(12).count() and restore.is_enabled()
        box(2).check()
        show.click()
        confirm.click()
        assert calls(SHOW)[1]==dict(source=CTX,resource_ids=[2])
        assert "3 项" in restore.inner_text() and not box(2).count()
        ev("__rejectVisibility=true")
        restore.click()
        confirm.click()
        assert "原始状态核对失败" in loc("#shell-error").inner_text() and restore.is_enabled()
        ev("__rejectVisibility=false")
        restore.click()
        confirm.click()
        assert calls(RESTORE)==[dict(source=CTX,indices=[1,2,12])]*2
        assert loc("[data-hidden-check]").count()==4 and restore.is_disabled()
        box(14).check()
        ev("__wrongVisibility=true")
        show.click()
        confirm.click()
        assert "读回不符" in loc("#shell-error").inner_text() and box(14).is_checked()
        # An error must leave both the action and the footer available for a retry.
        for selector in ['[data-v2="show-hidden"]', '.footer']:
            assert loc(selector).evaluate("""el=>el.getBoundingClientRect().bottom <=
                document.getElementById('shell-error').getBoundingClientRect().top + 1""")
        ev("__wrongVisibility=false")
        show.click()
        ev("__F.get_resource_tech_control_state.world_session='f'.repeat(64)")
        refresh()
        confirm.click()
        assert len(calls(SHOW))==3 and loc("[data-hidden-check]:checked").count()==0
        box(1).check()
        show.click()
        ev("__defer.unlock_selected_resources=true")
        confirm.click()
        assert show.is_disabled()
        ev("""async()=>{__F.get_resource_tech_control_state.world_session='b'.repeat(64);
             await CTWLive.refresh();__pending.unlock_selected_resources[0].resolve({ok:false,error:'旧世界失败'})}""")
        page.wait_for_function("""()=>!document.querySelector('[data-v2="hidden-select-all"]').disabled""")
        assert "旧世界失败" not in loc("body").inner_text()
        ev("__F.connection_status.read_only_build=27408575")
        refresh()
        assert show.is_hidden() and restore.is_hidden() and not loc("[data-hidden-check]").count()
        loc('[data-local-pick="2"]').check()
        loc("#hl-show").click()
        assert "1" in loc("#hl-restore").inner_text() or loc("#hl-restore").is_enabled()
        ev("__F.get_resource_tech_control_state.world_session='e'.repeat(64)")
        refresh()
        assert loc("#hl-restore").is_disabled()
        assert len(calls(SHOW))==4 and len(calls(RESTORE))==2
        assert not calls("unlock_map_resources") and not calls("set_resource_visibility") and not errors,errors
        print(f"OK {width}x{height} check-only, filter, show, merge, retry, restore, stale, read-only")
    except Exception:
        print(errors,ev("__callArgs.slice(-6).map(c=>c.name)"),loc("#toast-root").inner_text())
        if folder:page.screenshot(path=str(folder/f"visibility-error-{width}.png"))
        raise
    finally:
        page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path)
    dest=parser.parse_args().output
    if dest:dest.mkdir(exist_ok=True,parents=True)
    with sync_playwright() as pw:
        chrome=pw.chromium.launch(executable_path=CHROME,headless=True)
        for size in [(1100,680),(1280,760),(1600,1000)]:
            exercise(chrome,*size,dest)
        chrome.close()
