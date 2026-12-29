"""Inventory disassembly UI. Only a local test fixture handles write requests."""
import json
import os
import unittest
from pathlib import Path
from playwright.sync_api import sync_playwright, expect
from test_live_data import APP, CHROME, INIT, fixtures, stock_source

PREVIEW = 'preview_inventory_dismantle'
APPLY = 'dismantle_inventory_chunk'
BATCH = '[data-dismantle-open="batch"]'
SINGLE = '[data-dismantle-open="single"]'
MODAL = '#inventory-dismantle'
RUN = MODAL+' [data-ds-confirm]'
QUANTITY = '[data-ds-qty]'
HANDLER = """
window.__pendingDs=[];
window.__ds={};
const oldInvoke=window.__TAURI__.core.invoke;
window.__TAURI__.core.invoke=(name,args)=>{
 if(!['preview_inventory_dismantle','dismantle_inventory_chunk'].includes(name))return oldInvoke(name,args);
 __calls.push(name);__callArgs.push({name,args:structuredClone(args)});
 const echo={pid:args.pid,world_session:args.world_session,catalog_token:args.catalog_token,ok:true};
 const lines={
    ladder:[['wood',1,1]],boot:[['money',3,3]],hammer:[['iron',0,1],['wood',0,1]],set_ladder:[['ladder',1,1]],
    dust:'游戏规则禁止分解该物品',torch:'2 格材料产出 4 件，按原版规则无可返还材料',
    locked:'请先解除物品数量锁定'
 };
 if(name==='preview_inventory_dismantle'){
   const rows=args.rows.map(r=>{
     const value=lines[r.name_en];
     if(!Array.isArray(value))return {...r,allowed:false,reason:value||'当前物品不可分解'};
     return {...r,allowed:true,safe_count:__ds.cap?Math.min(r.before,__ds.cap):r.before,per_item:r.name_en==='boot'?3:1,output_count:1,input_slots:2,revision:'a'.repeat(64),
       materials:value.map(([name_en,min,max])=>({name_en,min,max,limit:__ds.limit||999}))};
   });
   if(__ds.wrongPreview)rows[0].slot='0xBAD';
   return Promise.resolve({...echo,rows,max_step:32});
 }
 const s=args.selection,r=__F.read_items.items.find(o=>o.name_en===s.name_en);
 if(__ds.error)return Promise.resolve({ok:false,error:'配方已变化，请重新预览'});
 if(r.qty!==s.before||s.slot!==r.slot||args.revision!=='a'.repeat(64))return Promise.resolve({ok:false,error:'库存或配方错误'});
 const n=__ds.partial?2:args.count;
 const v=lines[s.name_en][0],m=__F.read_items.items.find(o=>o.name_en===v[0]);
 const qty=n*v[2],before=m.qty;
 r.qty-=n;m.qty+=qty;
 __F.read_items.stocked=__F.read_items.items.filter(i=>i.qty>0).length;
 const res={...echo,verified:true,name_en:s.name_en,slot:s.slot,before:s.before,after:r.qty,requested:args.count,
    processed:n,status:__ds.partial?'stopped':'applied',reason:__ds.partial?'已归还最后一件':'',
    returned:[{name_en:m.name_en,qty,before,after:m.qty}]};
 if(__ds.badReadback)res.returned[0].qty+=1;
 if(__ds.uncertain)return Promise.resolve({...echo,error:'本批数量未确认',status:'uncertain',verified:false});
 if(__ds.defer)return new Promise(resolve=>__pendingDs.push(()=>resolve(res)));
 return Promise.resolve(res);
};
"""

class DismantleUI(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def open(self, build=27594712):
        f=fixtures()
        f['connection_status'].update(connected=True, pid=123, build=build, writable=True)
        rows=[('ladder','梯子',75), ('boot','旧靴子',8), ('dust','煤炭',5), ('torch','火把',4),
              ('locked','数量锁定的物品',3), ('hammer','生锈的重锤',10), ('wood','木头',3),
              ('iron','铁矿',5),('money','金币',10)]
        rows += [('empty'+str(i),'测试物品'+str(i),1) for i in range(41)]
        rows += [('set_ladder','梯子套件',3)]
        stock=[dict(name_en=k,name_cn=c,qty=n,slot=hex(0x19000+i*0x298),category='工具') for i,(k,c,n) in enumerate(rows)]
        f['read_items'].update(stock_source(123),ok=True,slots=len(stock),stocked=len(stock),items=stock)
        f['get_locked_items'].update(stock_source(123),ok=True,locked=[dict(name='locked',qty=3)])
        self.page=self.browser.new_page(offline=True,viewport={'width':1280,'height':680})
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(5000)
        self.errors=[]
        self.page.on('pageerror', lambda e:self.errors.append(str(e)))
        self.page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False))+HANDLER)
        self.loc=self.page.locator
        self.js=self.page.evaluate
        self.page.goto((APP/'dist/index.html').as_uri()+'?page=items')
        expect(self.loc('[data-item="0"]')).to_be_visible()
        expect(self.loc('#bulk-label')).to_be_visible()
        self.assertEqual(self.js("window.__CTW_LIVE_VERSION"),"2.2.0")

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertEqual(self.js("window.__CTW_ERRORS||[]"),[])

    def choose(self,*indices):
        for i in indices:
            self.loc(f'#items-body tr[data-item="{i}"] input[type="checkbox"]').check()

    def batch(self,*indices):
        self.choose(*indices)
        self.loc(BATCH).click()
        expect(self.loc(MODAL)).to_be_visible()
        expect(self.loc(MODAL+' .ds-footer')).to_be_visible()

    def calls(self):
        return self.js("__callArgs.filter(a=>a.name==='dismantle_inventory_chunk').map(a=>a.args)")

    def capture(self,name):
        dst=os.environ.get('CTW_DS_SHOTS')
        if dst:self.page.screenshot(path=str(Path(dst)/('ds-'+name+'.png')))

    def test_preview_quantities_rewards_and_skips(self):
        self.open()
        expect(self.loc(BATCH)).to_be_disabled()
        self.batch(0,1,2,3,4,5)
        expect(self.loc(QUANTITY)).to_have_count(3)
        expect(self.loc(RUN)).to_have_text('确认分解 3 件')
        expect(self.loc(MODAL)).to_contain_text('随机 1 件')
        self.loc('[data-ds-set="keep"]').click()
        expect(self.loc(RUN)).to_have_text('确认分解 90 件')
        self.loc('[data-ds-set="all"]').click()
        expect(self.loc(RUN)).to_have_text('确认分解 93 件')
        self.loc('#ds-each').fill('11')
        self.loc('[data-ds-set="each"]').click()
        expect(self.loc('[data-ds-qty="1"]')).to_have_value('8')
        expect(self.loc(RUN)).to_have_text('确认分解 29 件')
        self.loc(QUANTITY).first.fill('76')
        expect(self.loc(RUN)).to_be_disabled()
        self.loc(QUANTITY).first.fill('2.5')
        expect(self.loc(RUN)).to_be_disabled()
        self.loc(QUANTITY).first.fill('5')
        self.loc(MODAL+' summary').click()
        expect(self.loc(MODAL)).to_contain_text('请先解除物品数量锁定')
        self.assertTrue(self.js("document.querySelector('#inventory-dismantle').scrollWidth<=document.querySelector('#inventory-dismantle').clientWidth"))
        self.capture('preview')
        self.page.keyboard.press('Escape')
        expect(self.loc(MODAL)).to_have_count(0)
        self.assertEqual(self.calls(),[])

    def test_batch_readback_and_chunking(self):
        self.open()
        self.batch(0,1,2)
        self.loc('[data-ds-set="all"]').click()
        self.loc(RUN).click()
        expect(self.loc('#ds-title')).to_have_text('分解完成')
        expect(self.loc('.ds-result')).to_contain_text('实际返还')
        expect(self.loc('.ds-result')).to_contain_text('× 24')
        self.capture('applied')
        self.assertEqual([(a['selection']['name_en'],a['selection']['before'],a['count']) for a in self.calls()],
                         [('ladder',75,32),('ladder',43,32),('ladder',11,11),('boot',8,8)])
        self.loc('.ds-footer [data-ds-close]').click()
        expect(self.loc('#bulk-label')).to_contain_text('1')
        self.assertNotIn('modify_item_qty',self.js('__calls'))

    def test_current_only_zero_and_blocked(self):
        self.open()
        self.choose(1)
        self.loc('[data-item="0"] b').first.click()
        self.loc(SINGLE).click()
        expect(self.loc(QUANTITY)).to_have_count(1)
        self.loc(QUANTITY).fill('0')
        expect(self.loc(RUN)).to_be_disabled()
        self.loc('.ds-footer [data-ds-close]').click()
        self.loc('[data-item="2"] b').first.click()
        self.loc(SINGLE).click()
        expect(self.loc(MODAL)).to_contain_text('游戏规则禁止分解')
        expect(self.loc(RUN)).to_have_count(0)
        self.assertEqual(self.calls(),[])

    def test_pages_and_cross_return_never_increase_requested_qty(self):
        self.open()
        self.loc('[data-item-page="next"]').click()
        self.choose(50)
        self.loc('[data-item-page="prev"]').click()
        self.batch(0)
        expect(self.loc(RUN)).to_have_text('确认分解 2 件')
        self.loc(RUN).click()
        expect(self.loc('#ds-title')).to_have_text('分解完成')
        self.assertEqual(len(self.calls()),2)
        self.assertEqual(self.js('__F.read_items.items[0].qty'),75)

    def test_stop_inflight_no_duplicate(self):
        self.open()
        self.batch(0,1)
        self.js("__ds.defer=true")
        self.loc('[data-ds-set="all"]').click()
        self.js("""() => {const b=document.querySelector('[data-ds-confirm]');b.click();b.click();}""")
        self.page.wait_for_function("__pendingDs.length===1")
        self.page.keyboard.press('Escape')
        expect(self.loc(MODAL)).to_be_visible()
        self.loc('[data-ds-stop]').click()
        self.js("__pendingDs.shift()()")
        expect(self.loc('#ds-title')).to_have_text("已停止分解")
        expect(self.loc('#ds-note')).to_contain_text('32 / 83')
        self.assertEqual(len(self.calls()),1)

    def test_unconfirmed_or_inconsistent_receipts_stop(self):
        self.open()
        for k in ['uncertain','badReadback','partial','error']:
            self.js("k=>window.__ds={[k]:true}",k)
            self.js("window.__callArgs=[]")
            self.loc('[data-item="0"] b').first.click()
            self.loc(SINGLE).click()
            self.loc(QUANTITY).fill('10')
            self.loc(RUN).click()
            expect(self.loc('#ds-title')).to_have_text('已停止分解' if k in ('partial','error') else '本批结果未确认')
            if k=='partial':expect(self.loc('#ds-note')).to_contain_text('2 / 10')
            self.assertEqual(len(self.calls()),1)
            self.loc('.ds-footer [data-ds-close]').click()

    def test_changed_source_and_bad_preview(self):
        self.open()
        self.js('__ds.wrongPreview=true')
        self.batch(0)
        expect(self.loc(MODAL)).to_contain_text('与所选内容不符')
        self.loc('.ds-footer [data-ds-close]').click()
        self.js('__ds.wrongPreview=false')
        self.loc(BATCH).click()
        expect(self.loc(RUN)).to_be_enabled()
        self.js("()=>{__F.read_items.items[0].qty=3;return CTWLive.refresh()}")
        self.loc(RUN).click()
        expect(self.loc(MODAL)).to_contain_text('已变化')
        self.assertEqual(self.calls(),[])

    def test_shared_materials_are_checked_before_confirm(self):
        self.open()
        self.js("__ds.limit=80")
        self.batch(0,5)
        self.loc('[data-ds-set="all"]').click()
        expect(self.loc('[data-ds-qty="0"]')).to_have_value('75')
        expect(self.loc('[data-ds-qty="1"]')).to_have_value('2')
        self.loc('[data-ds-qty="1"]').fill('3')
        expect(self.loc(RUN)).to_be_disabled()
        expect(self.loc('.ds-grid')).to_contain_text('共享容量')
        self.loc('[data-ds-qty="0"]').fill('50')
        expect(self.loc(RUN)).to_be_enabled()
        self.assertEqual(self.calls(),[])

    def test_capacity_restricts_all_and_manual_entries(self):
        self.open()
        self.js("__ds.cap=3")
        self.batch(0)
        self.loc('[data-ds-set="all"]').click()
        expect(self.loc(QUANTITY)).to_have_value('3')
        expect(self.loc('[data-ds-left]')).to_have_text('72')
        expect(self.loc('.ds-cap')).to_contain_text('3 件')
        self.loc(QUANTITY).fill('4')
        expect(self.loc(RUN)).to_be_disabled()
        self.assertEqual(self.calls(),[])

    def test_other_game_build(self):
        self.open(27501645)
        expect(self.loc(BATCH)).to_be_hidden()
        expect(self.loc(SINGLE)).to_be_hidden()
        self.assertEqual(self.calls(),[])

if __name__=='__main__':unittest.main()
