"""Independent renderer fixtures for saved ground resources, never a live cast."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def run(browser, width, height, output):
    f = fixtures()
    f["connection_status"]["read_only_build"] = 27408575
    src = dict(profile="x",slot="slot2",file="game1.sav",sha256="3"*64)
    items = {"coal":dict(before=100,title="煤炭"), "wood":dict(before=12,title="木材 <i>")}
    rows = [dict(id="coal" if i%2 else "wood", serial=1000+i, col=10+i, row=10,
                 reason="附加状态未确认" if i==2 else None) for i in range(100)]
    rows[1].update(col=13,row=14)
    rows[2].update(col=13,row=14)
    data = dict(width=230,height=100,rows=rows,stock=items,ready=99)
    size = 1048576
    live = dict(ok=True,read_only=True,source=src,data=data,radius=5,size=size)
    f["get_offline_save_data"] = dict(src,ok=True,size=size,chain_length=2,
        entries=[dict(id=k,quantity=v["before"],title=v["title"]) for k,v in items.items()])
    f["read_saved_drops"] = live
    diffs = [dict(id=k,title=v["title"],current=50,previous=52,paired=46,moved=1,different=1,
                  after=v["before"],before=v["before"]-1) for k,v in items.items()]
    adjacent = dict(ok=True,read_only=True,same_world_confirmed=False,source_sha256=src["sha256"],
        backup_sha256="2"*64,width=230,height=100,current=100,previous=104,conflicts=2,items=diffs)
    f["compare_saved_drops"] = adjacent

    def result(area,selected,protected=0,overlap=0):
        stock=[]
        for k,v in items.items():
            amount=sum(rows[i-1000]["id"]==k for i in selected)
            if amount:
                stock.append(dict(id=k,amount=amount,before=v["before"],after=v["before"]+amount))
        project = dict(format="ctw-ground-collection/1",file=src["file"],source_sha256=src["sha256"],
            copy_sha256="5"*64,scope=area,serials=selected,stock=stock,kept=100-len(selected),protected=protected,
            same_cell_kept=overlap,objects=26,residents=14,creatures=51,quests=29,moved_links=380,
            source_bytes=size,copy_bytes=size-169*len(selected))
        return dict(ok=True,read_only=True,verified_rollback=True,project=project,revision="6"*64)

    page = browser.new_page(viewport={"width":width,"height":height})
    page.set_default_timeout(5500)
    errors = []
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    L = page.locator

    def update(key,value):
        page.evaluate("([key,v])=>__F[key]=v",[key,value])

    def last(key):
        return page.evaluate("k=>__callArgs.filter(c=>c.name===k).at(-1)?.args",key)

    def fit(name):
        if output:
            page.screenshot(path=str(output/f"drops-{name}-{width}.png"))
        bad=page.evaluate("""()=>[...document.querySelectorAll('.dialog,.gd-row,.dialog .btn,#gd-scroll,.offline-query,.spell-toolbar')]
        .filter(n=>n.clientWidth&&(n.scrollWidth>n.clientWidth+1||n.id!=='gd-scroll'&&n.scrollHeight>n.clientHeight+1))
        .map(n=>[n.id||n.className,n.clientWidth,n.scrollWidth,n.clientHeight,n.scrollHeight])""")
        assert not bad,bad

    def enter():
        L('#saved-collect-open').click()
        L('#sb-source').select_option('0')
        L('#sb-choose .primary').click()
        L('#saved-drops:not([inert])').wait_for()

    def close():
        L('.dialog [data-action=close-dialog]').click()

    def review(r,ok=True):
        update('preview_saved_collection',r)
        L('#gd-check').click()
        assert L('#gd-export').is_visible()==ok,L('#gd-note').inner_text()
        if not ok:
            assert L('#gd-note.gold').count()

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=magic")
        page.evaluate("async()=>{navigate('magic');await CTWLive.refresh()}")
        L('#saved-collect-open').wait_for()
        assert not last('read_saved_drops')
        fit("entry")
        for bad in [dict(live,source=dict(src,sha256="9"*64)),dict(live,data=dict(data,ready=100)),
                    dict(live,data=dict(data,rows=[rows[1]]+rows[1:])),
                    dict(live,data=dict(data,stock=dict(items,coal=dict(items["coal"],before=99))))]:
            update("read_saved_drops",bad)
            enter()
            assert L('#gd-panel').is_hidden() and L('#gd-note.gold').count()
            close()
        update("read_saved_drops",live)
        enter()
        assert L('#gd-check').is_disabled() and not last('preview_saved_collection')
        assert L('#gd-scroll i').count()==0
        assert L('[data-gd-id="1002"]').is_disabled()
        L('[data-gd-id="1001"]').check()
        L('#gd-next').click()
        L('[data-gd-id="1050"]').check()
        L('#gd-query').fill('#1001')
        assert '筛选外 1' in L('#gd-selected').inner_text()
        fit("picked")
        L('#gd-backup').click()
        assert "同号冲突 2" in L('#gd-overview').inner_text()
        assert "52 → 50" in L('#gd-scroll').inner_text()
        fit("backup")
        L('#gd-return').click()
        update('compare_saved_drops',dict(adjacent,current=101))
        L('#gd-backup').click()
        assert L('#gd-note.gold').count() and L('#gd-filter').is_visible()
        picked=result(dict(kind='picked',serials=[1001,1050]),[1001,1050],overlap=1)
        p=picked["project"]
        for overrides in [dict(serials=[1000,1050]),dict(serials=[1001,1001]),dict(kept=97),
                          dict(copy_bytes=size),dict(protected=1),dict(same_cell_kept=0),
                          dict(stock=[dict(p['stock'][0],after=99),p['stock'][1]]),
                          dict(scope=dict(kind='world')),dict(source_sha256='8'*64)]:
            review(dict(picked,project=dict(p,**overrides)),False)
        review(picked)
        assert last('preview_saved_collection')==dict(source=src,scope=p['scope'])
        L('#gd-return').click()
        assert L('[data-gd-id="1001"]').is_checked()
        L('#gd-query').fill('#1000')
        L('[data-gd-pos="1000"]').click()
        assert L('#gd-mode').input_value()=='circle'
        for k,v in [('x','230'),('y','-1'),('radius','513'),('radius','0'),('radius','1.1')]:
            field=L('#gd-'+k)
            original=field.input_value()
            field.fill(v)
            assert L('#gd-check').is_disabled()
            field.fill(original)
        L('#gd-query').fill('')
        assert '预计入库 5 件' in L('#gd-goal').inner_text()
        fit("circle")
        circle=result(dict(kind='circle',col=10,row=10,radius=5),[1000,1001,1003,1004,1005],1,1)
        review(circle)
        assert '同格 1 条' in L('#gd-overview').inner_text()
        fit("stock")
        L('#gd-return').click()
        L('#gd-query').fill('#1000')
        L('#gd-mode').select_option('world')
        assert '筛选外 98' in L('#gd-selected').inner_text()
        all_items=result(dict(kind="world"),[r["serial"] for r in rows if not r["reason"]],1,1)
        review(all_items)
        paths = dict(project_path='collection.json',original_path='original/game1.sav',save_path='applied/game1.sav')
        exported = dict(all_items,**paths)
        update("export_saved_collection",dict(exported,revision="9"*64))
        L('#gd-export').click()
        assert L('#gd-note.gold').count()
        update("export_saved_collection",exported)
        L('#gd-export').click()
        assert 'applied/game1.sav' in L('#gd-note').inner_text()
        assert L('#gd-export').is_hidden()
        update("open_saved_collection",dict(exported,data=dict(data,ready=8)))
        L('#gd-open').click()
        assert L('#gd-note.gold').count() and L('#gd-return').is_visible()
        update("open_saved_collection",dict(exported,data=data))
        L("#gd-open").click()
        assert L("#gd-return").is_hidden() and "已留存" in L('#gd-world').inner_text()
        close()
        L('#saved-collect-open').click()
        L('#sb-return').click()
        assert L('#gd-goal').inner_text().startswith('已复核')
        close()
        page.evaluate("async()=>{navigate('saves');await CTWLive.refresh();navigate('saves','inventory')}")
        L('#offline-drops:enabled').wait_for()
        fit("offline")
        page.evaluate("__defer.read_saved_drops=true")
        L('#offline-drops').click()
        page.wait_for_function("()=>__pending.read_saved_drops?.length===1")
        close()
        page.evaluate("()=>{__pending.read_saved_drops.shift().resolve(__F.read_saved_drops);__defer.read_saved_drops=false}")
        assert not L('#saved-drops').count()
        update("read_saved_drops",dict(live,data=dict(data,rows=[],stock={},ready=0),radius=None))
        L('#offline-drops').click()
        assert L("#gd-check").is_disabled() and '没有地面物品' in L('#gd-goal').inner_text()
        assert not page.evaluate("__calls.some(n=>['cast_magic_collect','cast_magic_collect_full_map','write_items'].includes(n))")
        assert not errors,errors
        print('OK',width,height,'manual across pages, same-cell, circle, full, compare, reopen, empty and stale checks')
    except Exception:
        if output:
            page.screenshot(path=str(output/f"drops-fail-{width}.png"))
        print(errors,L('#gd-note').all_inner_texts(),L('#sb-choose').all_inner_texts()[:1])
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
