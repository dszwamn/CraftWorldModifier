"""Version 2 public UI and fail-closed loadout protocol. No real game writes."""
import json
import unittest
from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures

BRIDGE = """
const prev=window.__TAURI__.core.invoke;
window.__TAURI__.core.invoke=async(name,args={})=>{
  if(['native_skill_upgrade','apply_skill_targets'].includes(name)){
     const reply=await prev(name,args);
     if(reply.verified){
       const data=__F.get_skills;
       ['prod','harden','mana','educ'].forEach((k,j)=>{
          data[k]=reply.levels[j];__F.get_tech_tree.nodes[j].library_level=data[k];
       });
       data.expected.levels=reply.levels;
     }
     return reply;
  }
  if(!['preview_equipment_loadout','apply_equipment_loadout'].includes(name))return prev(name,args);
  __calls.push(name);__callArgs.push({name,args:structuredClone(args)});
  const common={pid:123,ok:true,profile:{id:'equipment_only'},revision:'a'.repeat(64),changed:args.indices.length};
  if(name==='apply_equipment_loadout')return {...common,readback_ok:!window.wrongReadback};
  const rows=args.indices.map(idx=>{
    const d=__F.read_dwarves.dwarves.find(r=>r.index===idx);
    return {idx,address:d.address,name:d.name,
      skill_changes:window.skillLeak?[{id:'miner'}]:[],
      equipment_changes:Object.entries(args.equipment).map(([key,id])=>{
        const item=__F.get_dwarf_training_profiles.equipment_slots.find(e=>e.key===key);
        const after=id===null?-1:item.options.find(e=>e.id===id)?.value;
        return {key,name:item.title,before:-1,after};
      })};
  });
  if(window.holdPreview)await new Promise(resolve=>window.finishPreview=resolve);
  return {...common,rows,skipped:[]};
};
"""
PREVIEW='preview_equipment_loadout'
APPLY='apply_equipment_loadout'

class Toolbox(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.errors=[]
        f=self.data=fixtures()
        f['connection_status'].update(connected=True,build=27594712,writable=True,world_session='b'*64)
        f['read_dwarves'].update(pid=123,world_session='b'*64)
        names=[('item_1','饰品 1'),('helmet','头盔'),('pick','镐'),('armor','盔甲'),
               ('weapon','武器'),('boots','鞋子'),('item_2','饰品 2'),('axe','斧')]
        f['get_dwarf_training_profiles']=dict(ok=True,pid=123,equipment_slots=[
            dict(key=k,title=n,options=[dict(value=42+i,id='gear_'+k,name='精制'+n)]) for i,(k,n) in enumerate(names)])
        self.p=self.browser.new_page(viewport={'width':1280,'height':760},offline=True)
        self.p.set_default_timeout(4900)
        self.p.on("pageerror",lambda err:self.errors.append(str(err)))
        self.addCleanup(self.p.close)
        self.js,self.q=self.p.evaluate,self.p.locator

    def open(self,page='creatures',view='training'):
        self.p.add_init_script(INIT.replace('FIXTURE',json.dumps(self.data,ensure_ascii=False))+BRIDGE)
        self.p.goto((APP/'dist/index.html').as_uri()+'?page='+page+'&view='+view)
        self.js('()=>CTWLive.refresh()')

    def go(self,page,view=''):
        self.js('([p,v])=>{navigate(p,v);return CTWLive.refresh()}',[page,view])

    def calls(self,name):
        return self.js('n=>__callArgs.filter(c=>c.name===n).map(c=>c.args)',name)

    def tearDown(self):
        self.assertFalse(self.errors)
        self.assertFalse(self.js('window.__CTW_ERRORS||[]'))

    def save(self):
        self.q('[data-live-training-equip=helmet]').select_option('43')
        self.q('[data-live-training-equip=weapon]').select_option('-1')
        self.q('#outfit-name').fill('远征 <一队>')
        self.q('[data-outfit-save]').click()
        expect(self.q('#outfit-select')).to_have_value('远征 <一队>')

    def test_save_rebind_and_apply_only_selected_dwarves(self):
        self.open()
        expect(self.q('[data-live-training-equip]')).to_have_count(8)
        expect(self.q('#training-level,[data-live-training-profile],[data-v2=edit-skills]')).to_have_count(0)
        self.save()
        self.assertFalse(self.calls(PREVIEW)+self.calls(APPLY))
        saved=self.js("JSON.parse(localStorage.getItem('ctw.equipment.outfits.v1'))")
        self.assertEqual(saved,[dict(name='远征 <一队>',slots=dict(helmet='gear_helmet',weapon=None))])
        self.p.reload()
        expect(self.q('[data-live-training-target]:checked')).to_have_count(0)
        self.js("__F.get_dwarf_training_profiles.equipment_slots[1].options[0].value=923")
        self.q('[data-action=refresh]').first.click()
        self.q('#outfit-select').select_option('远征 <一队>')
        expect(self.q('[data-live-training-equip=helmet]')).to_have_value('923')
        expect(self.q('[data-live-training-equip=weapon]')).to_have_value('-1')
        expect(self.q('[data-live-training-equip=armor]')).to_have_value('')
        for i in (0,3):self.q('[data-live-training-target]').nth(i).check()
        self.q('[data-v2=apply-training]').click()
        expect(self.q('.preview-pane')).to_contain_text('已为 2 位矮人换装')
        self.assertEqual(self.calls(PREVIEW),[dict(indices=[0,3],equipment=saved[0]['slots'])])
        self.assertEqual(self.calls(APPLY),[dict(indices=[0,3],equipment=saved[0]['slots'],expected_revision='a'*64)])
        for cmd in ('apply_dwarf_training_preset','apply_skill_targets','save_dwarf_skills'):
            self.assertFalse(self.calls(cmd))
        expect(self.q('[data-live-training-target]:checked')).to_have_count(0)
        self.q('[data-outfit-remove]').click()
        self.assertEqual(self.q('[data-outfit-remove]').inner_text(),'确认删除')
        self.q('[data-outfit-remove]').click()
        expect(self.q('#outfit-select option')).to_have_count(1)
        self.assertEqual(len(self.calls(APPLY)),1)

    def test_missing_resource_and_unexpected_skill_change_do_not_apply(self):
        self.open()
        self.save()
        self.q('[data-live-training-target]').first.check()
        self.js("window.skillLeak=true")
        self.q('[data-v2=apply-training]').click()
        expect(self.q('#shell-error')).to_contain_text('目标已变化')
        self.js("__F.get_dwarf_training_profiles.equipment_slots[1].options[0].id='other_item'")
        self.q('[data-action=refresh]').first.click()
        expect(self.q('.outfit-missing')).to_have_count(1)
        expect(self.q('[data-v2=apply-training]')).to_be_disabled()
        self.assertFalse(self.calls(APPLY))

    def test_leave_during_preflight_cancels_one_click_apply(self):
        self.open()
        self.save()
        self.q('[data-live-training-target]').nth(2).check()
        self.js("window.holdPreview=true")
        self.q('[data-v2=apply-training]').click()
        self.p.wait_for_function('()=>!!window.finishPreview')
        self.go('creatures')
        self.js("window.finishPreview()")
        self.go('creatures','training')
        expect(self.q('[data-live-training-target]:checked')).to_have_count(0)
        self.assertFalse(self.calls(APPLY))

    def mock_library(self):
        catalog=self.data['get_tech_tree']
        ids=['library_craft','library_healt','library_mana','library_skill']
        ctx=dict(pid=123,world_session='b'*64)
        catalog.update(**ctx,count=5,completed=0,graph_known=True,nodes=[
            dict(id=key,x=0,y=i,group=i,index=0,title=title,library_level=i+1,
                 state_text='可研究',state=1,progress=0,children=[],parents=[])
            for i,(key,title) in enumerate(zip(ids,['生产率','硬化','法力','可教育性']))]+[
            dict(id='wood',title='基本木工',x=1,y=0,group=0,index=1,state=1,progress=0,
                state_text='可研究',children=[],parents=[])])
        self.data['get_skills'].update(**ctx,prod=1,harden=2,mana=3,educ=4,
                                       expected=dict(**ctx,address=512,levels=[1,2,3,4]))
        self.data['native_skill_upgrade']=dict(**ctx,ok=True,verified=True,levels=[1,3,3,4])
        self.data['apply_skill_targets']=dict(**ctx,ok=True,verified=True,levels=[1,2,3,44])

    def test_library_node_ids_and_direct_level_control(self):
        self.mock_library()
        self.open('items','tech')
        for i in range(4):
            self.q('[data-tech-node="'+str(i)+'"]').click()
            expect(self.q('#library-target')).to_have_value(str(i+1))
            expect(self.q('[data-tech-editor]')).to_be_hidden()
        self.q('#library-target').fill('44')
        self.q('[data-library-node=save]').click()
        self.p.wait_for_function("()=>__callArgs.some(c=>c.name==='apply_skill_targets')")
        args=self.calls('apply_skill_targets')[0]
        self.assertEqual([args[k] for k in ['prod','harden','mana','educ']],[1,2,3,44])
        self.assertEqual(args['expected']['levels'],[1,2,3,4])
        expect(self.q('[data-tech-node="3"] .tb-library')).to_contain_text('Lv.44')
        self.assertFalse(self.calls('set_tech_node_state'))
        self.q('[data-tech-node="4"]').click()
        expect(self.q('[data-library-editor]')).to_be_hidden()
        expect(self.q('[data-tech-editor]')).to_be_visible()

    def test_library_upgrade_and_batch_dialog_on_tech_tree(self):
        self.mock_library()
        self.open('items','tech')
        self.q('[data-tech-node="1"]').click()
        self.q('[data-library-node=up]').click()
        self.p.wait_for_function("()=>__callArgs.some(c=>c.name==='native_skill_upgrade')")
        self.assertEqual(self.calls('native_skill_upgrade')[0]['skill_key'],'harden')
        expect(self.q('#library-target')).to_have_value('3')
        self.q('[data-v2=edit-skills]').click()
        expect(self.q('[data-library-fields] input')).to_have_count(4)
        self.assertFalse(self.calls('set_tech_node_state'))

    def test_brand_and_project_contact_no_browser_commands(self):
        self.open('tools','')
        expect(self.q('.brand b')).to_have_text('打造世界工具箱')
        expect(self.q('[data-author-qq]')).to_have_text('2941791497')
        for selector in ['[data-project-home]','[data-author-qq]','.tool-tile [data-view=updates]']:
            expect(self.q(selector)).to_be_in_viewport()
        expect(self.q('[data-project-home]')).to_have_attribute('href','https://github.com/dszwamn/CraftWorldModifier')
        self.q('[data-project-home]').click()
        self.assertEqual(len(self.calls('open_project_repository')),1)
        self.js("Object.defineProperty(navigator,'clipboard',{value:{writeText:async text=>window.copied=text},configurable:true})")
        self.q('[data-copy-project=qq]').click()
        self.assertEqual(self.js('window.copied'),'2941791497')
        self.q('[data-copy-project=url]').click()
        self.assertEqual(self.js('window.copied'),'https://github.com/dszwamn/CraftWorldModifier')
        self.assertTrue(self.js("()=>!document.querySelector('#main').dispatchEvent(new MouseEvent('contextmenu',{cancelable:true,bubbles:true}))"))
        expect(self.q('.toolbox-edit-menu')).to_have_count(0)
        self.go('creatures')
        expect(self.q('[data-population-plan],[data-action=edit-skills]')).to_have_count(0)
        self.go('items')
        self.q('#item-search').fill('铁')
        self.q('#item-search').click(button='right')
        expect(self.q('.toolbox-edit-menu')).to_be_visible()
        self.p.keyboard.press('Escape')
        expect(self.q('.toolbox-edit-menu')).to_have_count(0)
        self.assertFalse(self.calls('get_dwarf_population_cap_state')+self.calls('get_population_plan'))

if __name__=='__main__':
    unittest.main()
