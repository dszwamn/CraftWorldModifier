"""Browser regression for in-place locks, item artwork and navigation. IPC is simulated."""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures

WORLD = dict(pid=123, world_session="b"*64)
LOCK = "set_vital_lock"
# A transparent test pixel lets Chromium test the exact image loading path.
PIXEL = ("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lE"
         "QVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")


def data():
    f=fixtures()
    f["connection_status"].update(build=27594712,connected=True,writable=True)
    for key in ["read_basics","get_timer_locks","read_time","get_xp_control_state","read_dwarves",
                "read_items","get_item_states","get_locked_items","get_monster_portal_event_state"]:
        f[key].update(WORLD,ok=True)
    f["read_time"].update(speed=2,active_speed=2)
    f["read_basics"].update(errors=[],gold=876,level=2,xp=150,level_start_xp=100,xp_next=200,timer_seconds=267)
    f["read_dwarves"].update(roster_key="c"*64,skipped=0)
    f["get_vital_locks"]=dict(WORLD,ok=True,hp=dict(enabled=False),satiety=dict(enabled=False))
    f["get_timer_locks"].update(pandora_supported=True)
    f["get_locked_items"]["locked"]=[]
    for k in ["game_speed","game_time","pandora","countdown","gold","mana","mana_max","xp"]:
        f["get_timer_locks"]["locks"][k]=dict(enabled=False)
    f["read_items"].update(catalog_token="e"*64)
    f["item_icons"]=dict(ok=True,icons={"live_item_0":PIXEL,"live_item_2":"data:text/html;base64,abcd"})
    return f


class GameControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.page=self.browser.new_page(viewport=dict(width=1280,height=760),offline=True)
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4400)
        self.errors=[]
        self.page.on("pageerror",lambda e:self.errors.append(str(e)))
        self.page.add_init_script(INIT.replace('FIXTURE',json.dumps(data(),ensure_ascii=False))+"""
        window.__fakeEnabled=true;
        const prevGameControl=window.__TAURI__.core.invoke;
        window.__TAURI__.core.invoke=async(k,args)=>{
          if(!window.__fakeEnabled||__defer[k])return prevGameControl(k,args);
          if(k==='set_vital_lock'){
            __F.get_vital_locks[args.kind]={enabled:args.enabled,error:null};
            __F[k]=structuredClone(__F.get_vital_locks);
          }
          if(k==='set_timer_lock'){
            __F.get_timer_locks.locks[args.kind]={enabled:args.enabled,target:args.target};
            __F[k]={ok:true,...args};
          }
          return prevGameControl(k,args);
        };""")
        self.page.goto((APP/'dist/index.html').as_uri()+'?page=basics')
        self.l=self.page.locator
        self.ev=self.page.evaluate

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertFalse(self.ev("window.__CTW_ERRORS?.length"))

    def page_at(self,p,v=''):
        self.ev('([p,v])=>{navigate(p,v);return CTWLive.refresh()}',[p,v])

    def calls(self,k):
        return self.ev("k=>__callArgs.filter(a=>a.name===k).map(a=>a.args)",k)

    def test_inline_locks_do_not_mix_clock_and_speed(self):
        self.page_at("basics")
        l=self.l
        self.assertFalse(l('.secondary-nav [data-view="rules"]').count())
        self.assertEqual(l('.resource-card .inline-lock').count(),4)
        self.assertEqual(l('.session-readings .inline-lock').count(),2)
        clock=l('.basics-bottom [aria-label="锁定游戏时刻"]')
        speed=l('.speed-row [aria-label="锁定游戏速度"]')
        for enabled in (True,False):
            for field,btn,target in [('game_time',clock,310),('game_speed',speed,2)]:
                btn.click()
                expect(btn).to_have_attribute('aria-checked',str(enabled).lower())
                self.assertEqual(self.calls("set_timer_lock")[-1],dict(WORLD,kind=field,enabled=enabled,
                                 target=target if enabled else None))
                self.assertEqual(l('[data-time]').first.is_disabled(),enabled)
                self.assertEqual(l('#speed-preview').is_disabled(),enabled if field=='game_speed' else not enabled)
        self.assertFalse(self.calls('write_time') or self.calls('write_speed'))
        l("#gold-target").fill("383")
        l("[data-xp-detail]").click()
        expect(l(".xp-quick-form #v2-xp-progress")).to_be_visible()
        l('.dialog [data-action="close-dialog"]').click()
        expect(l("#gold-target")).to_have_value("383")

    def test_vital_locks_are_independent_and_do_not_replay(self):
        self.page_at("creatures")
        hp=self.l('[data-vital-lock="hp"]')
        sat=self.l('[data-vital-lock="satiety"]')
        self.assertFalse(self.calls(LOCK))
        for key,b,h,s in [('hp',hp,True,False),('satiety',sat,True,True),
                          ('hp',hp,False,True),('satiety',sat,False,False)]:
            b.click()
            expect(hp).to_be_enabled()
            expect(hp).to_have_attribute("aria-checked",str(h).lower())
            expect(sat).to_have_attribute("aria-checked",str(s).lower())
            self.assertEqual(self.calls(LOCK)[-1],dict(kind=key,enabled=h if key=="hp" else s,
                 expected_pid=WORLD['pid'],expected_world_session=WORLD['world_session']))
            if h and s:
                self.page_at("items")
                self.page_at("creatures")
                expect(hp).to_have_attribute("aria-checked","true")
                expect(sat).to_have_attribute("aria-checked","true")
                self.assertEqual(len(self.calls(LOCK)),2)
        self.assertEqual(len(self.calls(LOCK)),4)
        self.assertFalse(self.calls("heal_all_dwarves") or self.calls("write_dwarf_fields"))

    def test_switching_world_rejects_late_locks_and_incomplete_roster(self):
        self.page_at("creatures")
        hp=self.l('[data-vital-lock="hp"]')
        self.ev("__defer.set_vital_lock=true")
        hp.evaluate("b=>{b.click();b.click()}")
        self.page.wait_for_function("()=>__pending.set_vital_lock?.length===1")
        expect(hp).to_be_disabled()
        self.ev("""async()=>{
          __F.read_dwarves.world_session='d'.repeat(64);
          await CTWLive.refresh();
          __pending.set_vital_lock.shift().resolve({...__F.get_vital_locks,hp:{enabled:true}});
          __defer.set_vital_lock=false;
        }""")
        expect(hp).to_have_attribute("aria-checked","false")
        expect(hp).to_be_disabled()
        self.ev("""async()=>{
          __F.get_vital_locks.world_session='d'.repeat(64);
          __F.read_dwarves.skipped=1;
          await CTWLive.refresh();
        }""")
        expect(hp).to_be_disabled()
        self.assertEqual(len(self.calls(LOCK)),1)

    def test_pet_shortcut_and_tab_are_the_same_route(self):
        self.page_at("creatures")
        for entry in ('[data-creature-tab="宠物"]','[data-go=creatures][data-view=pets]'):
            self.l(entry).click()
            expect(self.l('[data-pet-panel]')).to_be_visible()
            expect(self.l('[data-go=creatures][data-view=pets]')).to_have_attribute('aria-current','page')
            self.assertEqual(self.ev("new URL(location.href).searchParams.get('view')"),'pets')
            self.assertFalse(self.l('[data-v2=creature-operations],[data-vital-lock],[data-creature-tab]').count())
            self.l('[data-go="creatures"][data-view=""]').first.click()
            expect(self.l('[data-creature-tab="矮人"].active')).to_be_visible()
            expect(self.l('.resident-locks')).to_be_visible()
        self.l('[data-creature-tab="怪物"]').click()
        expect(self.l('.resident-locks')).to_be_hidden()

    def test_inventory_zoom_and_fallback_do_not_change_selection(self):
        self.page_at('items')
        self.page.wait_for_function("""()=>[...document.querySelectorAll('#items-body [data-item-art]')]
                 .some(n=>n.shadowRoot?.querySelector('img')?.naturalWidth>0)""")
        sel=lambda:self.l('#items-body [aria-selected="true"]').get_attribute("data-item")
        chosen=sel()
        self.assertTrue(self.calls('item_icons'))
        self.assertTrue(all(0<len(a["names"])<=48 for a in self.calls('item_icons')))
        for i in [0,1,2]:
            art=self.l(f'#items-body [data-item-art="live_item_{i}"]')
            if i==0:art.click()
            else:art.press("Enter")
            modal=self.l('dialog.item-image-dialog[open]')
            expect(modal).to_be_visible()
            expect(modal.locator('p')).to_have_text(f"live_item_{i}")
            if i==0:
                self.page.wait_for_function("""()=>document.querySelector('.large-art .item-art')
                            ?.shadowRoot?.querySelector('img')?.naturalWidth>0""")
            else:
                expect(modal.locator('svg')).to_be_visible()
                expect(modal.locator('img')).to_have_count(0)
            self.page.keyboard.press('Escape')
            expect(modal).to_have_count(0)
            self.assertEqual(chosen,sel())
        self.l('#item-inspector .item-art').click()
        expect(self.l('dialog.item-image-dialog')).to_be_visible()
        self.l('dialog.item-image-dialog button').click()
        self.assertFalse(self.l('[data-check]:checked').count())

    def test_no_standalone_simulators(self):
        for p,v in [('basics',''),('world',''),('world','rates'),('world','director'),
                    ('world','pandora'),('creatures','pets'),('magic',''),('magic','portals')]:
            self.page_at(p,v)
            self.assertNotIn('试算',self.l('#main').inner_text())
            self.assertFalse(self.l('[data-rule-trial],[data-trial],#pt-track').count())
        self.assertFalse(self.ev("""__calls.some(k=>['preview_game_speed','run_rule_trial','replay_timer_readings',
                     'rule_trial_catalog','preview_save_rules','compare_shop_copy_budget'].includes(k))"""))
        self.assertTrue(self.ev("typeof window.CTWRuleTrial==='undefined'"))


if __name__=='__main__':
    unittest.main()
