"""Bag deposits through the packaged desktop page using offline game replies."""
import json
import unittest
from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT
from test_resident_workflow import workflow_data

PREVIEW='preview_bag_warehouse'
APPLY='apply_bag_warehouse'
UNDO='undo_bag_warehouse'
OPEN='[data-bag-open=roster]'
CONFIRM='[data-bw-apply]'
HOOK="""
(()=>{
 const f=window.__TAURI__.core.invoke;
 const rows=[
  {index:0,name:'雅各布',total:3,items:{21:2,40:1}},
  {index:1,name:'阿尔',total:2,items:{40:1,88:1}},
  {index:2,name:'诺亚',total:3,items:{}}
 ];
 const stock=[
  {id:21,key:'brains',name:'僵尸大脑',before:0},
  {id:40,key:'cabels',name:'铁丝',before:35},
  {id:88,key:'rare',name:'物品',before:17,blocked:'库存已锁定'},
  {id:91,key:'hammer',name:'锤子',before:2,equipment:true}
 ];
 window.__TAURI__.core.invoke=(k,a)=>{
   if(k==='preview_bag_warehouse'){
     const s=a.scope;
     const people=structuredClone(rows).filter(b=>s.all||s.indices.includes(b.index));
     if(s.include_equipment)for(const p of people)if(p.index===2)p.items[91]=1;
     const items=stock.map(x=>({...x,count:people.reduce((n,b)=>n+(b.items[x.id]||0),0)})).filter(x=>x.count);
     __F[k]={...a.owner,...s,people,items,ok:true,ticket:7,skipped:s.all?['英雄']:[],preview:true,...window.badPreview};
   }
   if(k==='apply_bag_warehouse'){
     const v=__F.preview_bag_warehouse;
     const items=v.items.filter(x=>a.ids.includes(x.id)).map(x=>({...x,after:x.before+x.count}));
     const people=v.people.map(p=>{
       const n=a.ids.reduce((n,id)=>n+(p.items[id]||0),0);
       return {index:p.index,name:p.name,count:n,before:p.total,after:p.total-n};
     }).filter(p=>p.count);
     __F[k]={...a.owner,ticket:a.ticket,record:51,people,items,ok:true,verified:true,undo:false,
       total:items.reduce((n,r)=>n+r.count,0),...window.badResult};
   }
   if(k==='undo_bag_warehouse'){
     const r=__F.apply_bag_warehouse;
     const flip=x=>({...x,before:x.after,after:x.before});
     __F[k]={...r,undo:true,items:r.items.map(flip),people:r.people.map(flip),...window.badUndo};
   }
   return f(k,a);
 };
})();
"""

def model():
    f=workflow_data()
    f['read_dwarves'].update(roster_key='c'*64,skipped=0)
    return f

class WarehousePanel(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        p=self.page=self.browser.new_page(offline=True,viewport=dict(width=1280,height=760))
        self.addCleanup(p.close)
        self.errors=[]
        p.on('pageerror',lambda e:self.errors.append(str(e)))
        p.set_default_timeout(3500)
        p.add_init_script(INIT.replace('FIXTURE',json.dumps(model(),ensure_ascii=False))+HOOK)
        self.q=p.locator
        p.goto((APP/'dist/index.html').as_uri()+'?page=creatures')
        expect(self.q(OPEN)).to_be_enabled()

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertEqual(self.page.evaluate('window.__CTW_ERRORS||[]'),[])

    def calls(self,key):
        return self.page.evaluate("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)",key)
    def test_money_is_checked_by_default_can_be_excluded_and_undone(self):
        self.page.evaluate("""window.badPreview={
          people:[{index:0,name:'雅各布',total:3,items:{29:2,21:1}},
                  {index:1,name:'阿尔',total:1,items:{29:1}}],
          items:[{id:29,key:'money',name:'金币',before:300,count:3,equipment:false},
                 {id:21,key:'brains',name:'僵尸大脑',before:12,count:1,equipment:false}]
        }""")
        self.q(OPEN).click()
        coins=self.q('[data-bw-id="29"]')
        expect(coins).to_be_checked()
        expect(self.q('[data-bw-row="29"]')).to_contain_text('300 → 303')
        coins.uncheck()
        expect(self.q(CONFIRM)).to_have_text('确认回仓 1 件')
        coins.check()
        self.q('[data-bw-id="21"]').uncheck()
        self.q(CONFIRM).click()
        expect(self.q('[data-bw-info]')).to_contain_text('已回仓 · 2 人，3 件')
        self.assertEqual(self.calls(APPLY)[0]['ids'],[29])
        self.q('[data-bw-undo]').click()
        expect(self.q('[data-bw-row="29"]')).to_contain_text('303 → 300')
        self.q(CONFIRM).click()
        expect(self.q('[data-bw-info]')).to_contain_text('已撤销')

    def test_locked_money_does_not_block_other_items(self):
        self.page.evaluate("""window.badPreview={
          people:[{index:0,name:'雅各布',total:2,items:{29:1,21:1}}],
          items:[{id:29,key:'money',name:'金币',before:300,count:1,blocked:'金币已锁定'},
                 {id:21,key:'brains',name:'僵尸大脑',before:12,count:1}]
        }""")
        self.q(OPEN).click()
        expect(self.q('[data-bw-id="29"]')).to_be_disabled()
        self.q(CONFIRM).click()
        expect(self.q('[data-bw-info]')).to_contain_text('已回仓 · 1 人，1 件')
        self.assertEqual(self.calls(APPLY)[0]['ids'],[21])

    def test_all_default_protects_and_requires_explicit_submit_then_undo(self):
        self.q(OPEN).click()
        expect(self.q('[data-bw-total]')).to_have_text("2 种 · 4 件")
        expect(self.q('[data-bw-id="88"]')).to_be_disabled()
        self.assertEqual(self.calls(APPLY),[])
        self.q('[data-bw-id="40"]').uncheck()
        self.q(CONFIRM).evaluate('b=>{b.click();b.click()}')
        expect(self.q('[data-bw-info]')).to_contain_text("已回仓 · 1 人，2 件")
        r=self.calls(APPLY)
        self.assertEqual(len(r),1)
        self.assertEqual(r[0]['ids'],[21])
        self.assertEqual(set(r[0]),{'owner','ticket','ids'})
        self.q('[data-bw-undo]').click()
        self.assertEqual(self.calls(UNDO),[])
        expect(self.q(CONFIRM)).to_have_text("确认撤销")
        self.q(CONFIRM).click()
        expect(self.q('[data-bw-info]')).to_contain_text('已撤销')
        self.assertEqual(self.calls(UNDO),[dict(owner=r[0]['owner'],record_id=51)])
        expect(self.q('[data-bw-undo]')).to_be_hidden()

    def test_checked_residents_are_the_default_even_when_names_match(self):
        self.q('[data-creature-check]').nth(1).check()
        self.q(OPEN).click()
        expect(self.q('[data-bw-scope=selected]')).to_have_attribute('aria-pressed','true')
        self.assertEqual(self.calls(PREVIEW)[-1]['scope'],dict(all=False,indices=[1],include_equipment=False))
        expect(self.q(CONFIRM)).to_contain_text('1 件')
        self.q('[data-bw-all]').uncheck()
        expect(self.q(CONFIRM)).to_be_disabled()
        self.q('[data-bw-scope=all]').click()
        self.q('[data-bw-gear]').check()
        expect(self.q('[data-bw-total]')).to_have_text('3 种 · 5 件')
        self.assertEqual(self.calls(APPLY),[])

    def test_malformed_previews_cannot_be_applied(self):
        self.page.evaluate('window.badPreview={items:[]}')
        self.q(OPEN).click()
        expect(self.q(CONFIRM)).to_be_disabled()
        expect(self.q('[data-bw-info]')).to_contain_text('不完整')
        self.assertFalse(self.calls(APPLY))

    def test_mismatched_receipt_does_not_unlock_undo_or_retry(self):
        self.page.evaluate('window.badResult={total:12}')
        self.q(OPEN).click()
        self.q(CONFIRM).click()
        expect(self.q('[data-bw-info]')).to_contain_text('回执与预览不符')
        expect(self.q(CONFIRM)).to_be_disabled()
        expect(self.q('[data-bw-undo]')).to_be_hidden()
        self.q('[data-bw-refresh]').click()
        self.assertEqual(len(self.calls(APPLY)),1)
        expect(self.q(CONFIRM)).to_be_enabled()

    def test_actor_change_rejects_preview(self):
        self.page.evaluate("window.badPreview={roster_key:'d'.repeat(64)}")
        self.q(OPEN).click()
        expect(self.q('[data-bw-info]')).to_contain_text('改变')
        expect(self.q(CONFIRM)).to_be_disabled()
        self.assertEqual(self.calls(APPLY),[])

    def test_undo_does_not_forge_success_when_inventory_has_changed(self):
        self.q(OPEN).click()
        self.q(CONFIRM).click()
        self.page.evaluate("window.badUndo={ok:false,error:'相关物品的库存已变化'}")
        self.q('[data-bw-undo]').click()
        self.q(CONFIRM).click()
        expect(self.q('[data-bw-info]')).to_contain_text('库存已变化')
        expect(self.q(CONFIRM)).to_be_disabled()
        self.assertEqual(len(self.calls(UNDO)),1)

    def test_training_opens_only_its_current_backpack(self):
        self.page.evaluate("navigate('creatures','training')")
        self.q('[data-bag-open=training]').click()
        expect(self.q('[data-bw-scope=one]')).to_have_attribute('aria-pressed','true')
        scope=self.calls(PREVIEW)[-1]['scope']
        self.assertFalse(scope['all'])
        self.assertEqual(len(scope['indices']),1)
        self.assertEqual(self.calls(APPLY),[])
