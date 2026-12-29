"""Offline UI tests. Only synthetic IPC responses. No live game or saves."""
import json
import unittest

from playwright.sync_api import expect, sync_playwright

from test_live_data import APP, CHROME, INIT, fixtures
from test_pet_lifecycle import catalog

OWNER=dict(pid=123,world_session='a'*64)
TARGET=dict(serial=512,col=15,row=8)
ESCORTS={'scarab_assault':'突击圣甲虫','gorgoyle_mummy':'干尸化石像鬼','scarab_defender':'守卫圣甲虫'}


def sample():
    data=fixtures()
    data['get_pet_houses']=catalog([],**OWNER)
    data['connection_status'].update(pid=123,build=27594712,writable=True,read_only=False)
    for key in ('read_items','read_dwarves','get_creature_list','map_scan'):
        data[key].update(OWNER)
    data['get_creature_list']['creatures'].insert(0,dict(
        TARGET,entry='sphinx-test',name='斯芬克斯',species_name='斯芬克斯',
        species_id='scorpio_sphinx',id='scorpio_sphinx',category='monster',
        hp=450,observation_only=True,editable=False))
    ground=['.'*32]*20
    ground[12]='+'*32
    ground[13]='#'*32
    profiles=[dict(id=k,name=v,kind='monster',enabled=True,height=2,count=0,
                   cross_world=True,source='data/creatures_1.xml') for k,v in ESCORTS.items()]
    profiles.insert(0,dict(id='scorpio_sphinx',name='斯芬克斯',kind='boss',
                           enabled=False,area=[3,3,3],single_only=True,policy='event',
                           sphinx=TARGET,habitat='sphinx',count=1,source='data/creatures_1.xml'))
    data['get_ground_animal_map']=dict(OWNER,ok=True,width=32,height=20,
        terrain=''.join(ground),headroom='6'*640,catalog=profiles,nearby=[],
        fauna_name='原始森林',gate=dict(col=9,row=12))
    data['read_sphinx']=dict(OWNER,ok=True,target=TARGET,phase='idle',hp=450,max_hp=450,
        attack_in=6.4,rally_in=123.4,native_rally=False,targets=0,wave=10,
        block=dict(wake='已经醒来',seek=None,rally='本局缺少原版援军',support=None),
        nearby=dict(radius_x=7,radius_y=7,allies=[],residents=[],residents_known=True,
                    nearest=dict(name='达克',col=3,row=13,distance=13.5,within=False)),
        species=[dict(id=k,local=False,supported=True) for k in ESCORTS])
    return data


HOOKS="""
(() => {
    const invoke=window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke=(name,args)=>{
        const s=__F.read_sphinx;
        if(name==='preview_sphinx_action'){
            __F[name]={...s,action:args.action,ticket:42,...window.badReview};
            if(window.waitReview)return new Promise(resolve=>{
                window.finishReview=()=>resolve(invoke(name,args));
            });
        }
        if(name==='apply_sphinx_action'){
            if(args.action==='wake'){
                s.phase='rising';s.block.wake='正在起身';
            }
            __F[name]=window.fakeAnswer||{...s,submitted:true,action:args.action,
                state:s.phase,message:'已提交本次操作',current:{...s}};
        }
        if(name==='preview_sphinx_support'){
            const {point,species,quantity}=args;
            window.quantity=quantity;
            __F[name]={...s,ok:true,species,ticket:73,...point,cross_world:true,
                points:Array.from({length:quantity},()=>[point.col,point.row]),...window.badReview};
        }
        if(name==='spawn_ground_animal'&&args.ticket===73){
            const i=args.index||0;
            __F[name]={ok:true,submitted:true,state:'verified',species:args.species,serial:1101+i,
                world_session:s.world_session,pid:s.pid,...args.target,completed:i+1,total:window.quantity,generated:1};
            if(i===window.failStep)__F[name]={ok:false,submitted:true,error:'结果待确认'};
        }
        return invoke(name,args);
    };
})();
"""


class SphinxPanel(unittest.TestCase):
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
        p.on("pageerror",lambda e:self.errors.append(str(e)))
        p.set_default_timeout(4000)
        p.add_init_script(INIT.replace("FIXTURE",json.dumps(sample(),ensure_ascii=False))+HOOKS)
        self.q=p.locator
        p.goto((APP/'dist/index.html').as_uri()+'?page=creatures')
        expect(self.q('#ground-animal-picker')).to_be_enabled()

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertEqual(self.page.evaluate('window.__CTW_ERRORS||[]'),[])

    def open(self):
        self.q('#ground-animal-picker').click()
        expect(self.q('[data-species=scorpio_sphinx] .cm-amount')).to_have_text('管理')
        self.q('[data-species=scorpio_sphinx]').click()
        expect(self.q('#sp-map')).to_be_visible()

    def actions(self):
        return self.page.evaluate("__callArgs.filter(c=>['apply_sphinx_action','spawn_ground_animal'].includes(c.name)).map(c=>c.args)")

    def test_special_monsters_selection_survives_refresh_and_excludes_unverified(self):
        self.page.evaluate("""()=>{
          const a=__F.get_creature_list.creatures;
          for(const [id,hp,col,row] of [['altar_shaman_mods',900,152,30],['big_plant',121.5,140,53],['scorpio_sphinx',450,150,26]]){
            const serial=10000+a.length;
            a.push({id,species_id:id,name:id,serial,col,row,hp,category:'monster',
              editable:true,observation_only:false,entry:'observed-'+id+'-'+serial,
              object:'actor-'+serial,creature_token:'t'+serial,vtable:id==='altar_shaman_mods'?'registry':'scene'});
          }
        }""")
        self.q('[data-creature-tab="怪物"]').click()
        refresh=self.q('#main .heading-actions [data-action="refresh"]')
        refresh.click()
        for kind in ('altar_shaman_mods','big_plant','scorpio_sphinx'):
            self.q('[data-creature-entry-check^="observed-'+kind+'-"]').check()
        expect(self.q('[data-creature-entry-check="sphinx-test"]')).to_be_disabled()
        expect(self.q('[data-creature-entry=sphinx-test]')).to_contain_text('仅查看')
        refresh.click()
        expect(self.q('[data-creature-entry-check]:checked')).to_have_count(3)
        self.q('[data-v2="creature-operations"]').click()
        expect(self.q('#overlay-root')).to_contain_text('包含 3 个特殊生物')
        expect(self.q('#overlay-root')).to_contain_text('121.5 → 0')
        self.assertFalse(self.page.evaluate("__calls.includes('set_creature_health_batch')"))

    def test_idle_map_is_read_only_and_not_another_placement(self):
        self.open()
        expect(self.q('#sp-seek')).to_be_enabled()
        expect(self.q('#sp-wake')).to_be_disabled()
        expect(self.q('#sp-rally')).to_be_disabled()
        expect(self.q('#sp-destination')).to_contain_text('(15, 12)')
        expect(self.q('#sp-near')).to_contain_text('范围外')
        expect(self.q('#sp-rally-in')).to_have_text('2:04')
        self.q('#sp-refresh').click()
        self.assertEqual(self.actions(),[])

    def test_sleep_requires_review_and_double_click_is_single_action(self):
        self.page.evaluate("""Object.assign(__F.read_sphinx,{phase:'sleeping',
            block:{wake:null,seek:'先唤醒',rally:'先唤醒',support:'先唤醒'}})""")
        self.open()
        expect(self.q('#sp-seek')).to_be_disabled()
        expect(self.q('#sp-support')).to_be_disabled()
        self.q('#sp-wake').click()
        expect(self.q('#animal-receipt')).to_contain_text('#512')
        self.assertEqual(self.actions(),[])
        self.q('#sp-confirm').evaluate('e=>{e.click(); e.click()}')
        expect(self.q('#cm-environment')).to_have_text('正在苏醒')
        expect(self.q('#sp-wake')).to_be_disabled()
        self.assertEqual(self.actions(),[dict(OWNER,target=TARGET,ticket=42,action='wake')])

    def test_support_single_repeated_cells_stop_on_unknown(self):
        self.open()
        self.q('#sp-species').select_option('scarab_defender')
        self.q('#sp-count').fill('3')
        self.page.evaluate('window.failStep=1')
        self.q('#sp-support').click()
        expect(self.q('#animal-receipt')).to_contain_text('守卫圣甲虫 × 3')
        self.assertEqual(self.actions(),[])
        self.q('#sp-confirm').click()
        expect(self.q('#animal-receipt')).to_contain_text('已确认 1 / 3')
        expect(self.q('#animal-receipt')).to_contain_text('勿重复')
        expect(self.q('#sp-support')).to_be_enabled()
        self.assertEqual(self.actions(),[dict(OWNER,target=dict(col=15,row=12),species='scarab_defender',index=i,ticket=73) for i in range(2)])

    def test_new_point_or_quantity_discards_review(self):
        self.open()
        self.q('#sp-support').click()
        expect(self.q('#sp-confirm')).to_be_visible()
        self.q('#sp-map').press('ArrowRight')
        expect(self.q('#sp-destination')).to_contain_text('(16, 12)')
        expect(self.q('#sp-confirm')).to_have_count(0)
        self.q('#sp-support').click()
        expect(self.q('#sp-confirm')).to_be_visible()
        self.q('#sp-count').fill('11')
        expect(self.q('#sp-confirm')).to_have_count(0)
        expect(self.q('#sp-support')).to_be_disabled()
        self.assertEqual(self.actions(),[])

    def test_pending_review_cannot_survive_navigation(self):
        self.open()
        self.page.evaluate('window.waitReview=true')
        self.q('#sp-seek').click()
        self.page.wait_for_function("typeof window.finishReview==='function'")
        self.q('[data-species=scarab_assault]').click()
        self.page.evaluate('window.finishReview()')
        expect(self.q('#cm-name')).to_contain_text('突击圣甲虫')
        expect(self.q('#sp-confirm')).to_have_count(0)
        self.assertEqual(self.actions(),[])

    def test_world_change_rejects_ticket_and_unblocks_input(self):
        self.open()
        self.page.evaluate("window.badReview={world_session:'z'.repeat(64)}")
        self.q('#sp-seek').click()
        expect(self.q('#animal-receipt')).to_contain_text('变化')
        expect(self.q('#sp-confirm')).to_have_count(0)
        expect(self.q('#sp-seek')).to_be_enabled()
        self.assertEqual(self.actions(),[])

    def test_uncertain_commit_never_retries_or_holds_input(self):
        self.open()
        self.page.evaluate("window.fakeAnswer={ok:false,submitted:true}")
        self.q('#sp-seek').click()
        self.q('#sp-confirm').click()
        expect(self.q('#animal-receipt')).to_contain_text('勿重复')
        expect(self.q('#sp-seek')).to_be_enabled()
        self.q('#sp-refresh').click()
        self.assertEqual(len(self.actions()),1)

    def test_native_assault_requires_enabled_roster_and_confirmation(self):
        self.page.evaluate("__F.read_sphinx.native_rally=true;__F.read_sphinx.block.rally=null")
        self.open()
        self.q('#sp-rally').click()
        expect(self.q('#animal-receipt')).to_contain_text('预计 10 只')
        self.q('#sp-cancel').click()
        self.assertEqual(self.actions(),[])
        self.q('#sp-rally').click()
        self.q('#sp-confirm').click()
        expect(self.q('#animal-receipt')).to_contain_text('已提交')
        self.assertEqual(self.actions(),[dict(OWNER,target=TARGET,ticket=42,action='rally')])

    def test_existing_monster_can_be_managed_from_inspector(self):
        self.q('[data-creature-tab="怪物"]').click()
        self.q('[data-creature-entry=sphinx-test] td').nth(1).click()
        self.q('[data-sphinx-manage]').click()
        expect(self.q('#sp-life')).to_contain_text('450')
        expect(self.q('#cm-id')).to_contain_text('#512')
        self.assertEqual(self.actions(),[])

    def test_inspector_rejects_replaced_actor_instead_of_switching_target(self):
        self.q('[data-creature-tab="怪物"]').click()
        self.q('[data-creature-entry=sphinx-test] td').nth(1).click()
        self.page.evaluate('__F.get_ground_animal_map.catalog[0].sphinx.serial=513')
        self.q('[data-sphinx-manage]').click()
        expect(self.q('.dialog')).to_contain_text('未能确认原来的斯芬克斯')
        expect(self.q('#sp-seek')).to_have_count(0)
        self.assertEqual(self.actions(),[])

    def test_receipt_can_open_same_actor_without_second_spawn(self):
        self.page.evaluate("""() => {
          const map=__F.get_ground_animal_map,s=map.catalog[0];
          s.sphinx=null;s.enabled=true;s.count=0;s.cross_world=true;s.site_hint='净空';
          const tiles=Array(map.width*map.height).fill('.');
          tiles[8*map.width+15]='+';
          map.sites={sphinx:tiles.join('')};
          __F.preview_ground_animal={ok:true,species:s.id,col:15,row:8,points:[[15,8]],ticket:21,before:0,cross_world:true};
          __F.spawn_ground_animal={ok:true,submitted:true,state:'verified',species:s.id,
              pid:map.pid,world_session:map.world_session,col:15,row:8,serial:512,total:1,completed:1,generated:1,after:1};
        }""")
        self.q('#ground-animal-picker').click()
        self.q('[data-species=scorpio_sphinx]').click()
        self.q('.cm-find-site').click()
        self.q('[data-review]').click()
        self.q('#animal-submit').click()
        self.page.evaluate("""() => {
          Object.assign(__F.get_ground_animal_map.catalog[0],{sphinx:__F.read_sphinx.target,enabled:false,count:1});
        }""")
        self.q('#animal-sphinx').click()
        expect(self.q('#sp-life')).to_contain_text('450')
        self.assertEqual(len(self.actions()),1)

    def test_supplement_mouse_selection_verified_per_unit(self):
        self.open()
        m=self.q('#sp-map')
        box=m.bounding_box()
        u=min(box['width']/17,box['height']/17)
        m.click(position=dict(x=box['width']/2+u*2,y=box['height']/2+u*4))
        expect(self.q('#sp-destination')).to_contain_text('(17, 12)')
        self.q('#sp-count').fill('2')
        self.q('#sp-support').click()
        self.q('#sp-confirm').click()
        expect(self.q('#animal-receipt')).to_contain_text('已确认 2 / 2')
        self.assertEqual(self.actions(),[dict(OWNER,target=dict(col=17,row=12),species='scarab_assault',index=i,ticket=73) for i in range(2)])
        self.q('[data-species=scarab_defender]').click()
        expect(self.q('#sp-map')).to_have_count(0)
        expect(self.q('[data-animal-mode=many]')).to_be_enabled()

    def test_no_targets_is_not_a_hit_and_refresh_observes_only(self):
        self.open()
        self.page.evaluate("""() => {
          const s=__F.read_sphinx;
          window.fakeAnswer={...s,submitted:true,action:'seek',state:'searched',
              message:'索敌冷却已重置，未观察到攻击。',current:s};
        }""")
        self.q('#sp-seek').click()
        self.q('#sp-confirm').click()
        expect(self.q('#animal-receipt[data-status=notice]')).to_contain_text('未观察到攻击')
        self.page.evaluate("__F.read_sphinx.phase='attacking';__F.read_sphinx.targets=2")
        self.q('#sp-refresh').click()
        expect(self.q('#sp-events')).to_contain_text('攻击动作 · 2 个目标')
        self.assertEqual(len(self.actions()),1)
