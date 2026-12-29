"""End-to-end forge controls with an isolated in-memory IPC simulation."""
import json
import unittest
from playwright.sync_api import sync_playwright, expect
from test_live_data import APP, CHROME, INIT, fixtures

SESSION=dict(pid=789,world_session="b"*64)
READ="read_creature_forge"
PREVIEW="preview_creature_forge"
START="start_creature_forge"
STOP="stop_creature_forge"
STATE="creature_forge_status"

def data():
    f=fixtures()
    f["connection_status"].update(**SESSION,build=27594712,writable=True,read_only_build=27594712)
    f["map_scan"].update(SESSION)
    names=[
        ("小毛虫","slug2","animal",0.9,0.7),("哥布林","goblin","monster",20.,1.),
        ("绵羊","sheep","animal",9.,1.),("牦牛","yak","animal",9.,1.),("深水食人鱼","piranha_deep","water",4.5,1.),
        ("骷髅弓箭手","skeleton_archer","monster",8.7,1.1),("眼魔","beholder","monster",27.,1.),
        ("骷髅建筑工","skeleton_builder","monster",12.,1.),("鸡","chicken","animal",2.,.9),
        ("熊","medved","monster",121.5,None)]
    rows=[]
    for index in range(113):
        name,id,kind,cap,scale=names[index%len(names)]
        serial=259391+index
        ok=index!=112
        rows.append(dict(key=f'{serial:064x}' if ok else 'view-99',serial=serial,id=id,name=name,kind=kind,
            col=(8+index)%40,row=(9+index//5)%20,hp=round(cap*(.7 if index%3 else 1),3),max_hp=cap,
            scale=scale,editable=ok,reason=None if ok else '未确认生物数据。',health_only=scale is None))
    f[READ]=dict(**SESSION,ok=True,read_only=True,build=27594712,rows=rows,width=40,height=20,skipped=1,sequence=0)
    f["get_creature_list"].update(SESSION)
    f["get_creature_list"]["creatures"]=[dict(id=r['id'],species_id=r['id'],name=r['name'],serial=r['serial'],editable=True,category='monster',
        hp=r['hp'],col=r['col'],row=r['row'],object=hex(100000+i),entry=hex(200000+i),vtable='0x91',creature_token='serial'+str(i))
        for i,r in enumerate(rows[:10]) if r['kind']=='monster']
    return f

HOOK="""
(()=>{
 const orig=__TAURI__.core.invoke;
 __TAURI__.core.invoke=(k,a)=>{
    const s=__F.read_creature_forge;
    const p=__F.preview_creature_forge;
    if(k==='preview_creature_forge'){
      const c=a.changes;
      const rows=a.keys.map(key=>{
        const t=s.rows.find(r=>r.key===key);
        const before={scale:t.scale??1,hp:t.hp,max_hp:t.max_hp};
        const cap=c.max_hp??t.max_hp;
        const after={scale:c.scale===null?before.scale:c.relative?c.scale*t.scale:c.scale,
          hp:c.fill?cap:c.hp??t.hp,max_hp:cap};
        return {key,id:t.id,serial:t.serial,before,after};
      });
      __F[k]={...a,rows,ok:true,read_only:true,executed:false,key:'c'.repeat(64),...(window.previewChange||{})};
    }else if(k==='start_creature_forge'){
      const task={id:++s.sequence,pid:s.pid,world_session:s.world_session,changes:p.changes,count:p.rows.length,applied:p.rows.length,
        keys:p.keys,running:true,remaining:p.changes.seconds||null,starting:false,stopping:false,lost:[],failed:false,message:'已核对'};
      s.task=task;
      __F[k]={ok:true,task,sequence:s.sequence};
    }else if(k==='stop_creature_forge'){
      Object.assign(s.task,{running:false,restored:s.task.count,message:'改造结束，原属性已恢复。'});
      __F[k]={ok:true,task:s.task,sequence:s.sequence};
    }else if(k==='creature_forge_status'){
      __F[k]={ok:true,task:s.task,sequence:s.sequence};
    }
    return orig(k,a);
 };
})();
"""



class CreatureForge(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def open(self,fixture=None,route='creatures&view=forge',width=1280,height=760):
        p=self.page=self.browser.new_page(offline=True,viewport=dict(width=width,height=height))
        self.addCleanup(p.close)
        self.errors=[]
        p.set_default_timeout(4100)
        p.on("pageerror",lambda e:self.errors.append(str(e)))
        p.add_init_script(INIT.replace('FIXTURE',json.dumps(fixture or data(),ensure_ascii=False))+HOOK)
        self.q=p.locator
        self.js=p.evaluate
        p.goto((APP/"dist/index.html").as_uri()+'?page='+route)
        if route.startswith('creatures&view=forge') and fixture is None:
            expect(self.q('[data-cf-check]')).to_have_count(50)

    def tearDown(self):
        self.assertFalse(self.errors,self.errors)
        self.assertEqual(self.js('window.__CTW_ERRORS||[]'),[])
        self.assertFalse(self.js("""__calls.some(k=>['set_creature_health_batch','spawn_ground_animal',
            'set_map_write_enabled','map_apply_selection','set_pet_health'].includes(k))"""))

    def calls(self,name):
        return self.js("n=>__callArgs.filter(v=>v.name===n).map(v=>v.args)",name)

    def choose(self,idx=0):
        self.q('[data-cf-check]').nth(idx).click()

    def preview(self):
        self.q('#cf-preview').click()
        expect(self.q('[data-cf-confirm]')).to_be_enabled()

    def confirm(self):
        self.q('[data-cf-confirm]').evaluate('b=>{b.click();b.click()}')
        expect(self.q('#cf-stop')).to_be_visible()

    def test_roster_starts_empty_and_selection_is_cross_page(self):
        self.open()
        expect(self.q('#cf-preview')).to_be_disabled()
        expect(self.q('#cf-count')).to_contain_text('0 只')
        self.choose()
        self.q('#cf-next').click()
        self.choose(1)
        expect(self.q('#cf-count')).to_contain_text('2 只')
        self.q('#cf-next').click()
        expect(self.q('[data-cf-check]')).to_have_count(13)
        expect(self.q('[data-cf-check]').last).to_be_disabled()
        self.preview()
        expect(self.q('.cf-review')).to_contain_text('2 只')
        self.assertEqual(self.calls(PREVIEW)[0]['keys'],[f'{259391:064x}',f'{259442:064x}'])
        self.q('.cf-review [data-action=close-dialog]').click()
        self.assertFalse(self.calls(START))

    def test_defaults_relative_mode_and_hold_until_stop(self):
        self.open()
        self.choose()
        self.q('#cf-relative').select_option('yes')
        self.q('#cf-manual').check()
        self.preview()
        expect(self.q('.cf-review')).to_contain_text('1.4×')
        self.assertEqual(self.calls(PREVIEW)[0]['changes'],dict(scale=2,relative=True,hp=None,max_hp=None,fill=False,seconds=0))
        self.confirm()
        expect(self.q('#cf-remaining')).to_contain_text('手动停止')
        self.assertEqual(self.calls(START),[dict(**SESSION,key='c'*64,count=1,confirmed=True)])
        self.q('#cf-stop').click()
        expect(self.q('#cf-stop')).to_be_hidden()
        expect(self.q('#cf-task')).to_contain_text('已恢复')
        self.assertEqual(self.calls(STOP),[dict(id=1)])

    def test_rejects_invalid_and_explicitly_allows_fill(self):
        self.open()
        self.choose(1)
        self.q('#cf-hp').fill('200')
        expect(self.q('#cf-preview')).to_be_disabled()
        self.q('#cf-max').fill('250')
        expect(self.q('#cf-preview')).to_be_enabled()
        self.q('#cf-scale').fill('25')
        expect(self.q('#cf-preview')).to_be_disabled()
        self.q('#cf-scale').fill('0.3')
        self.q('#cf-fill').check()
        self.q('#cf-minutes').fill('0')
        expect(self.q('#cf-preview')).to_be_disabled()
        self.q('#cf-seconds').fill('63')
        expect(self.q('#cf-preview')).to_be_disabled()
        self.q('#cf-seconds').fill('3')
        self.preview()
        self.assertEqual(self.calls(PREVIEW)[0]['changes'],dict(scale=0.3,relative=False,hp=None,max_hp=250,fill=True,seconds=3))
        expect(self.q('.cf-review')).to_contain_text('250')
        self.assertFalse(self.calls(START))

    def test_life_only_actor_never_gets_a_model_target(self):
        self.open()
        self.choose(9)
        expect(self.q('#cf-preview')).to_be_disabled()
        expect(self.q('#cf-note')).to_contain_text('仅支持当前生命')
        self.q('#cf-heal-only').click()
        self.preview()
        self.assertEqual(self.calls(PREVIEW)[0]['changes'],dict(scale=None,relative=False,hp=None,max_hp=None,fill=True,seconds=60))
        self.assertFalse(self.calls(START))

    def test_user_can_drop_partial_members_without_converting_the_others(self):
        self.open()
        self.q('#cf-all').check()
        expect(self.q('#cf-count')).to_contain_text('50 只')
        self.q('#cf-drop-limited').click()
        expect(self.q('#cf-count')).to_contain_text('45 只')
        self.preview()
        self.assertEqual(len(self.calls(PREVIEW)[0]['keys']),45)

    def test_listing_can_transfer_selected_monsters(self):
        self.open(route="creatures")
        self.q('[data-creature-tab="怪物"]').click()
        self.q('[data-creature-entry] input[type=checkbox]').first.click()
        t=self.q('[data-forge-selected]')
        expect(t).to_be_enabled()
        t.click()
        expect(self.q('#cf-count')).to_contain_text('1 只')
        expect(self.q('#cf-body tr')).to_have_count(1)
        expect(self.q('#cf-body')).to_contain_text('哥布林')
        self.preview()
        self.assertEqual(self.calls(PREVIEW)[0]['keys'],[f'{259392:064x}'])

    def test_map_radius_and_zoom_only_select_matching_actors(self):
        self.open()
        self.q('#cf-kind').select_option('animal')
        self.q('#cf-map-open').click()
        canvas=self.q('#cf-canvas')
        expect(canvas).to_be_visible()
        self.q('#cf-zoom-in').click()
        expect(self.q('#cf-zoom')).not_to_have_text('100%')
        canvas.click()
        self.q('#cf-x').fill("10")
        self.q('#cf-y').fill("9")
        self.q('#cf-radius').fill("2")
        self.q('#cf-take-area').click()
        expect(self.q('.cf-map')).to_have_count(0)
        expected=[a for a in data()[READ]['rows'] if a['kind']=='animal' and abs(a['col']-10)<=2 and abs(a['row']-9)<=2 and a['editable']]
        self.assertTrue(expected)
        expect(self.q('#cf-count')).to_have_text(f'已选 {len(expected)} 只')
        self.assertFalse(self.calls(START) or self.calls(PREVIEW))
        self.preview()
        self.assertEqual(self.calls(PREVIEW)[0]['keys'],[a['key'] for a in expected])

    def test_coordinate_filters_without_auto_selecting(self):
        self.open()
        self.q('[data-cf-locate]').first.click()
        expect(self.q('#cf-x')).to_have_value('8')
        expect(self.q('#cf-y')).to_have_value('9')
        expect(self.q('#cf-radius')).to_have_value('0')
        self.q('#cf-filter-area').click()
        expect(self.q('#cf-body tr')).to_have_count(1)
        expect(self.q('#cf-count')).to_have_text('已选 0 只')
        self.q('#cf-scope').click()
        expect(self.q('[data-cf-check]')).to_have_count(50)

    def test_read_only_build_never_opens_an_editor(self):
        f=data()
        f['connection_status'].update(build=27501645,read_only_build=27501645)
        self.open(fixture=f)
        expect(self.q('#cf-note')).to_contain_text("27594712")
        expect(self.q('#cf-preview')).to_be_disabled()
        self.assertFalse(self.calls(READ) or self.calls(START))

    def test_changed_actor_invalidates_preview(self):
        self.open()
        self.choose()
        self.js("window.previewChange={rows:[]}")
        self.q('#cf-preview').click()
        expect(self.q('#cf-note')).to_contain_text("不一致")
        expect(self.q('[data-cf-confirm]')).to_have_count(0)
        self.assertFalse(self.calls(START))



    def test_status_survives_page_switch_and_stop_targets_exact_task(self):
        self.open()
        self.choose()
        self.preview()
        self.confirm()
        self.q('#cf-track').click()
        expect(self.q('#cf-body tr')).to_have_count(1)
        expect(self.q('#cf-body')).to_contain_text('改造中')
        self.q('[data-page="items"]').click()
        expect(self.q('#cf-shortcut')).to_be_visible()
        self.q('#cf-shortcut').click()
        expect(self.q('#cf-stop')).to_be_enabled()
        self.q('#cf-stop').click()
        expect(self.q('#cf-task')).to_contain_text('已恢复')
        self.assertEqual(self.calls(STOP),[dict(id=1)])
        self.assertEqual(len(self.calls(START)),1)

    def test_finished_worker_refreshes_view_and_displays_skips(self):
        self.open()
        self.choose()
        self.choose(1)
        self.preview()
        self.confirm()
        self.js("""() => Object.assign(__F.read_creature_forge.task,
         {running:false,restored:1,failed:true,message:'已恢复 1 / 2 只。',lost:[259391]})""")
        expect(self.q('#cf-stop')).to_be_hidden()
        expect(self.q('#cf-outcome')).to_contain_text('1 / 2')
        expect(self.q('#cf-outcome')).to_contain_text('#259391')
        self.assertFalse(self.calls(STOP))
        self.assertEqual(len(self.calls(START)),1)

    def test_each_new_world_clears_previous_approval(self):
        self.open()
        self.choose()
        self.preview()
        self.js("""async()=>{
           const next='d'.repeat(64);
           __F.connection_status.world_session=next;
           __F.read_creature_forge.world_session=next;
           await CTWLive.refresh()
        }""")
        expect(self.q('[data-cf-confirm]')).to_have_count(0)
        expect(self.q('#cf-count')).to_have_text('已选 0 只')
        self.assertFalse(self.calls(START))

    def test_saved_plan_has_no_actor_and_never_auto_applies(self):
        self.open()
        self.choose()
        self.q('#cf-preset').select_option('b2')
        self.q('#cf-save').click()
        self.q('#cf-title').fill('巨兽 <自定义>')
        self.q('[data-cf-store]').click()
        plans=self.js("JSON.parse(localStorage.getItem('ctw.creature-forge.presets.v1'))")
        self.assertEqual(set(plans[0]),{'name','form'})
        self.assertEqual(set(plans[0]['form']),{'scale','max','hp','seconds','minutes','manual','relative','fill'})
        self.page.reload()
        self.q('#cf-preset').select_option('s0')
        expect(self.q('#cf-max')).to_have_value('200')
        expect(self.q('#cf-count')).to_have_text('已选 0 只')
        self.q('#cf-remove').click()
        self.q('[data-cf-store]').click()
        self.assertEqual(self.js("JSON.parse(localStorage.getItem('ctw.creature-forge.presets.v1'))"),[])
        self.assertFalse(self.calls(PREVIEW) or self.calls(START))

    def test_stale_world_and_duplicate_display_numbers_do_not_authorize(self):
        f=data()
        f[READ]['rows'][2]['serial']=f[READ]['rows'][0]['serial']
        self.open(fixture=f)
        expect(self.q('#cf-note')).to_contain_text('未能核实')
        expect(self.q('[data-cf-check]')).to_have_count(0)
        self.assertFalse(self.calls(PREVIEW) or self.calls(START))

    def test_queued_preview_cannot_reappear_when_navigating_away(self):
        self.open()
        self.choose()
        self.js('__defer.preview_creature_forge=true')
        self.q('#cf-preview').click()
        self.page.wait_for_function("()=>__pending.preview_creature_forge?.length===1")
        self.q('[data-page="items"]').click()
        self.js("()=>__pending.preview_creature_forge.shift().resolve(__F.preview_creature_forge)")
        expect(self.q('.cf-review')).to_have_count(0)
        self.assertFalse(self.calls(START))

    def test_search_for_id_and_serial_and_keep_existing_selection(self):
        self.open(width=1280,height=720)
        self.q('#cf-search').fill('yak')
        self.q('#cf-match').click()
        expect(self.q('#cf-count')).to_have_text('已选 11 只')
        self.q('#cf-search').fill('#259391')
        expect(self.q('#cf-body tr')).to_have_count(1)
        self.choose()
        self.preview()
        expect(self.q('.cf-caution').first).to_contain_text('范围外的 11 只')
        self.assertEqual(len(self.calls(PREVIEW)[0]['keys']),12)
        self.q('.cf-review [data-action=close-dialog]').click()
        self.q('#cf-picked').click()
        expect(self.q('#cf-body tr')).to_have_count(12)
        self.q('#cf-clear').click()
        expect(self.q('#cf-count')).to_have_text('已选 0 只')

    def test_light_and_small_layout(self):
        self.open(route='creatures&view=forge&theme=light',width=1152,height=720)
        expect(self.q('[data-cf-check]')).to_have_count(50)
        self.assertTrue(self.js("""()=>['.cf-list','.cf-side','.cf-table','.cf-config','.main'].every(k=>{
            const el=document.querySelector(k);return el.scrollWidth<=el.clientWidth+2;
        })"""))
        self.assertLess(self.q('#cf-preview').bounding_box()["y"]+35,720)
        self.q('#cf-map-open').click()
        expect(self.q('#cf-canvas')).to_be_visible()
        self.assertLess(self.q('#cf-take-area').bounding_box()["y"]+35,720)

if __name__=="__main__":
    unittest.main()
