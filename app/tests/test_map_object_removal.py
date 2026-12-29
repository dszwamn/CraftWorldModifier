"""在内存替身里点选物件。整个套件不连接游戏，也不调用方块写入。"""
import json
import unittest

from playwright.sync_api import sync_playwright, expect
from test_live_data import APP, CHROME, INIT, fixtures

PREVIEW="preview_object_selection"
VERIFY="recheck_object_selection"
APPLY="apply_object_selection"
TARGET=286380
GATE=259374


def sample():
    data=fixtures()
    board=data["map_scan"]
    board.update(world_width=2400,world_height=1200,explored=[1]*800,front_edits=[],inner_edits=[])
    owner={k:board[k] for k in ("pid","signature","world_session")}
    data["connection_status"].update(pid=owner["pid"],world_session=owner["world_session"],build=27594712,writable=True)
    def row(id,name,x,y,n,allowed=True,single=False):
        return dict(id=id,name=name,col=x,row=y,world_width=60,world_height=120,
            registered=True,serial=n,address=hex(0x20000+n),item_id=id,
            map_removable=allowed,removable=allowed and not single,map_single=single)
    entries=[row("hero_barry_statue","矮迪生雕像",14,10,TARGET,single=True),
             row("portal","主传送门",24,11,GATE,single=True),
             row("home","主仓库",21,8,259425,False),row("dragon_egg","龙蛋",18,8,81)]
    entries[0]["map_warning"]="移除雕像可能影响关联英雄的复活或招募。"
    entries[1]["map_warning"]="移除关卡传送门可能影响通关和已装部件。"
    entries[2]["map_remove_reason"]="主门同时是主仓库，关系到库存和居民到达，已保留。"
    data["map_scenery"]=dict(ok=True,**owner,objects=entries)
    data["scan_map_world_objects"]=dict(ok=True,state="verified",read_only=True,build=27594712,
        precise=False,transient_failures=0,unreadable_objects=0,**owner,count=len(entries),entities=entries)
    data["map_block_catalog"]=dict(ok=True,blocks=[dict(id=0,name='dirt',title='泥土',simple=True,group='earth')],**owner)
    data["map_block_tiles"]=dict(ok=True,tiles=[])
    board["front"][10*40+14]=65535
    board["w2"][10*40+14]=65535
    return data


STUB="""
(()=>{
 const old=__TAURI__.core.invoke;
 const view=()=>__F.scan_map_world_objects;
 __TAURI__.core.invoke=(k,a)=>{
   if(k==='map_block_tiles'){
     const png='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=';
     __F[k]={ok:true,tiles:a.names.filter(n=>n.startsWith('@object_')).map(name=>
       ({name,src:png,model:true,size:[60,120],pivot:[.5,1],cutout:true,down:true}))};
   }
   if(k==='preview_object_selection'){
     const t=a.selected[0];
     __F[k]={...a,ok:true,read_only:true,executed:false,can_apply:true,key:'one-instance',
       source:[{id:t.id,col:t.col,row:t.row}],source_serials:[t.serial],copies:[],shared:[],before:view().count,after:view().count-1,
       ...window.previewChange};
   }
   if(k==='recheck_object_selection')
     __F[k]={...__F.preview_object_selection,same_instances:true,...window.recheckChange};
   if(k==='apply_object_selection'){
     const v=__F.preview_object_selection;
     __F[k]={ok:true,key:a.key,pid:v.pid,world_session:v.world_session,signature:v.signature,
       action:a.action,verified:1,attempted:1,requested:1,objects:[{...v.source[0],serial:a.confirmed_serial}],
       ...window.changeReceipt};
     if(!window.changeReceipt){
       view().entities=view().entities.filter(o=>o.serial!==a.confirmed_serial);
       view().count=view().entities.length;
       __F.map_scenery.objects=view().entities;
     }
   }
   return old(k,a);
 };
})()
"""


class MapObjectRemoval(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def open(self,editing=True,data=None):
        p=self.page=self.browser.new_page(offline=True,viewport=dict(width=1280,height=760))
        self.addCleanup(p.close)
        p.set_default_timeout(3500)
        self.errors=[]
        p.on("pageerror",lambda e:self.errors.append(str(e)))
        p.add_init_script(INIT.replace('FIXTURE',json.dumps(data or sample()))+STUB)
        self.q=p.locator
        self.js=p.evaluate
        p.goto((APP/'dist/index.html').as_uri()+'?page=map')
        toggle=self.q('[data-map-write-toggle]')
        expect(toggle).to_be_enabled()
        if editing:
            toggle.click()
            expect(toggle).to_have_attribute("aria-checked","true")
        p.wait_for_function("()=>__calls.includes('map_scenery')")
        self.canvas=self.q('#map-canvas')
        expect(self.canvas).to_be_visible()

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertEqual(self.js('window.__CTW_ERRORS||[]'),[])
        self.assertFalse(self.js("""__calls.some(n=>/^map_(replace|apply|undo)/.test(n)||
           ['delete_special_entities_in_cells','spawn_special_entity','apply_structure_deletion'].includes(n))"""))

    def calls(self,name):
        return self.js("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)",name)

    def point(self,col,row):
        b=self.canvas.bounding_box()
        s=min(b["width"]/40,b["height"]/20)*float(self.q("#zoom-label").inner_text().rstrip("%"))/100
        return dict(x=b["width"]/2+(col+.5-20)*s,y=b["height"]/2+(row+.5-10)*s)

    def select(self,col=14,row=10):
        self.canvas.click(position=self.point(col,row))
        expect(self.q('#coordinate-text')).to_contain_text(f'坐标 {col}, {row}')
        expect(self.q('[data-map-items]')).to_be_visible()

    def show(self,col=14,row=10):
        self.select(col,row)
        self.q('[data-map-items]').click()
        expect(self.q('.mo-scope')).to_be_visible()

    def confirm(self):
        self.q('[data-mo-ack]').check()
        self.q('[data-mo-delete]').evaluate("b=>{b.click();b.click()}")

    def test_statue_empty_foreground_and_inner(self):
        self.open()
        self.show()
        expect(self.q('#coordinate-text')).to_contain_text('前景 空 · 内层 空')
        expect(self.q('[data-mo-delete]')).to_be_disabled()
        expect(self.q('.mo-target')).to_contain_text('矮迪生雕像')
        self.assertEqual(self.calls(APPLY),[])
        self.confirm()
        expect(self.q('.mo-note.good')).to_contain_text('已确认删除')
        self.assertEqual(self.calls(APPLY),[dict(key='one-instance',count=1,action={'kind':'remove'},confirmed_serial=TARGET)])
        self.assertEqual(len(self.calls(VERIFY)),1)
        self.assertEqual(self.js('__F.scan_map_world_objects.entities.map(o=>o.id)'),['portal','home','dragon_egg'])
        expect(self.q('[data-map-items]')).not_to_contain_text('矮迪生雕像')

    def test_click_top_of_statue_reviews_only_its_anchor(self):
        self.open()
        self.select(14,9)
        expect(self.q('[data-map-items]')).to_contain_text('矮迪生雕像')
        self.q('[data-map-items]').click()
        expect(self.q('[data-mo-delete]')).to_be_visible()
        self.assertEqual(self.calls(PREVIEW)[0]['area'],dict(left=14,right=14,top=10,bottom=10))
        self.q('.mo-actions [data-action=close-dialog]').click()
        self.assertEqual(self.calls(APPLY),[])

    def test_gate_is_single_target_and_home_stays_protected(self):
        self.open()
        self.show(21,8)
        expect(self.q('.mo-row')).to_contain_text('主仓库')
        expect(self.q('[data-mo-review]')).to_have_count(0)
        self.q('.mo-actions [data-action=close-dialog]').click()
        self.show(24,11)
        expect(self.q('.mo-note')).to_contain_text('只读到这一座')
        expect(self.q('[data-mo-delete]')).to_be_disabled()
        self.assertEqual(len(self.calls(PREVIEW)),1)
        self.confirm()
        expect(self.q('.mo-note.good')).to_contain_text('世界传送门')
        self.assertEqual(self.calls(APPLY)[0]['confirmed_serial'],GATE)
        self.assertEqual(self.js('__F.scan_map_world_objects.entities.map(o=>o.id)'),['hero_barry_statue','home','dragon_egg'])

    def test_no_edits_in_read_only(self):
        self.open(False)
        self.show()
        expect(self.q('.mo-row')).to_contain_text('矮迪生雕像')
        expect(self.q('[data-mo-delete]')).to_have_count(0)
        self.assertFalse(self.calls(PREVIEW) or self.calls(APPLY))

    def test_same_cell_never_selects_both(self):
        d=sample()
        sc=d['scan_map_world_objects']
        sc['entities'][-1].update(col=14,row=10)
        self.open(data=d)
        self.show()
        expect(self.q('.mo-row')).to_have_count(2)
        self.assertEqual(self.calls(PREVIEW),[])
        self.q('[data-mo-review]').first.click()
        expect(self.q('.mo-scope')).to_contain_text('同格另有 1 件')
        self.confirm()
        expect(self.q('.mo-note.good')).to_be_visible()
        self.assertEqual(self.calls(APPLY)[0]['confirmed_serial'],TARGET)
        self.assertEqual(self.js('__F.scan_map_world_objects.entities.at(-1).serial'),81)

    def test_changed_instance_blocks_confirmation(self):
        self.open()
        self.show()
        expect(self.q('[data-mo-delete]')).to_be_visible()
        self.js('window.recheckChange={same_instances:false,source_serials:[52]}')
        self.confirm()
        expect(self.q('.mo-note')).to_contain_text('已变化')
        self.assertEqual(self.calls(APPLY),[])

    def test_missing_instance_registration(self):
        d=sample()
        d['scan_map_world_objects']['entities'][0]['registered']=False
        self.open(data=d)
        self.show()
        expect(self.q('.mo-row')).to_contain_text('仅查看')
        self.assertEqual(self.calls(PREVIEW),[])

    def test_mismatched_response_fails_closed(self):
        self.open()
        self.show()
        self.js('window.changeReceipt={objects:[{id:"hero_barry_statue",col:14,row:10,serial:99}]}')
        self.confirm()
        expect(self.q('.mo-note')).to_contain_text('勿重复提交')
        expect(self.q('.mo-note.good')).to_have_count(0)
        self.assertEqual(len(self.calls(APPLY)),1)

    def test_two_selected_cells_do_not_include_the_gap(self):
        d=sample()
        sc=d["scan_map_world_objects"]
        sc["entities"][2].update(col=20,row=10)
        sc["entities"][-1].update(col=19,row=11)
        self.open(data=d)
        self.q('[data-map-tool="select"]').click()
        self.canvas.click(position=self.point(14,10))
        self.canvas.click(position=self.point(24,11),modifiers=["Shift"])
        expect(self.q('[data-map-items]')).to_contain_text('2 个物件')
        self.q('[data-map-items]').click()
        expect(self.q('.mo-row')).to_have_count(2)
        expect(self.q('.mo-list')).not_to_contain_text("主仓库")
        expect(self.q('.mo-list')).not_to_contain_text("龙蛋")
        self.assertEqual(self.calls(PREVIEW),[])
        self.q('.mo-row').filter(has_text="矮迪生").locator('button').click()
        expect(self.q('[data-mo-ack]')).not_to_be_checked()
        self.q('[data-mo-back]').click()
        self.q('.mo-row').filter(has_text="世界传送门").locator('button').click()
        expect(self.q('[data-mo-delete]')).to_be_disabled()
        self.assertEqual(self.calls(PREVIEW)[-1]['area'],dict(left=24,right=24,top=11,bottom=11))
        self.assertEqual(self.calls(APPLY),[])

    def test_switched_world_cancels_confirmation(self):
        self.open()
        self.show()
        self.js('window.recheckChange={world_session:"f".repeat(64)}')
        self.confirm()
        expect(self.q('.mo-note')).to_contain_text('已变化')
        self.assertEqual(self.calls(APPLY),[])

    def test_unreadable_neighbors_stop_the_entire_preview(self):
        d=sample()
        d['scan_map_world_objects']['unreadable_objects']=1
        self.open(data=d)
        self.show()
        expect(self.q('.mo-note')).to_contain_text('无法完整读取')
        self.assertFalse(self.calls(PREVIEW) or self.calls(APPLY))

    def test_ordinary_single_egg_keeps_its_original_review(self):
        self.open()
        self.show(18,8)
        expect(self.q('[data-mo-delete]')).to_be_enabled()
        expect(self.q('[data-mo-ack]')).to_have_count(0)
        self.assertEqual(self.calls(APPLY),[])
        self.q('[data-mo-delete]').click()
        expect(self.q('.mo-note.good')).to_contain_text('龙蛋')
        self.assertEqual(self.calls(APPLY)[0]['confirmed_serial'],81)

    def test_preview_must_match_the_anchor_and_number(self):
        self.open()
        self.js("window.previewChange={area:{left:14,right:14,top:9,bottom:9},source_serials:[88]}")
        self.show()
        expect(self.q('.mo-note')).to_contain_text('已变化')
        expect(self.q('[data-mo-delete]')).to_have_count(0)
        self.assertFalse(self.calls(VERIFY) or self.calls(APPLY))

    def test_locate_non_catalog_statue_by_number_in_read_only(self):
        from test_live_object_mod import catalog
        d=sample()
        d["get_special_entity_catalog"]=catalog()
        self.open(editing=False,data=d)
        self.page.get_by_role('button',name='特殊实体',exact=True).click()
        self.q('[data-object-manage]').click()
        filt=self.q('[data-object-live-only]')
        expect(filt).to_have_attribute('aria-pressed','true')
        filt.click()
        self.q('[data-object-search]').fill(f'#{TARGET}')
        link=self.q('[data-object-focus]')
        expect(link).to_have_text(f'14, 10 · #{TARGET}')
        link.click()
        expect(self.q('[data-map-items]')).to_contain_text('矮迪生雕像')
        expect(self.q('#coordinate-text')).to_contain_text('坐标 14, 10')
        expect(self.q('[data-map-write-toggle]')).to_have_attribute('aria-checked','false')
        self.q('[data-map-items]').click()
        expect(self.q('.mo-row')).to_contain_text('仅查看')
        self.assertFalse(self.calls('set_map_write_enabled') or self.calls(PREVIEW) or self.calls(APPLY))

    def test_closing_delayed_recheck_prevents_submission(self):
        self.open()
        self.show()
        self.js('__defer.recheck_object_selection=true')
        self.confirm()
        self.page.wait_for_function('()=>__pending.recheck_object_selection?.length===1')
        self.q('.dialog [data-action=close-dialog]').first.click()
        expect(self.q('.mo-scope')).to_have_count(0)
        self.js("()=>__pending.recheck_object_selection.shift().resolve(__F.recheck_object_selection)")
        self.show(24,11)
        expect(self.q('.mo-target')).to_contain_text('世界传送门')
        expect(self.q('[data-mo-delete]')).to_be_disabled()
        self.assertEqual(self.calls(APPLY),[])

    def test_empty_cell_cannot_delete_a_block_or_another_item(self):
        self.open()
        self.show(11,11)
        expect(self.q('.mo-note')).to_contain_text('没有读到独立物件')
        expect(self.q('[data-mo-delete],[data-mo-review]')).to_have_count(0)
        self.assertFalse(self.calls(PREVIEW) or self.calls(APPLY))


if __name__=="__main__":
    unittest.main()
