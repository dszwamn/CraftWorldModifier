"""Offline desktop regression. Uses only fixture responses, no game or saved data."""
import json
import os
import unittest
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


class GroundAnimalPicker(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        owner=dict(pid=123,world_session="a"*64)
        from test_pet_lifecycle import catalog
        data=fixtures()
        data['get_pet_houses']=catalog([],**owner)
        data['read_items'].update(owner)
        data["connection_status"].update(pid=123,build=27594712,writable=True,read_only=False)
        for name in ["read_dwarves","get_creature_list","map_scan"]:
            data[name].update(owner)
        terrain=["."*32 for _ in range(12)]
        terrain[6]="+"*17+"-"+"+"*14
        terrain[7]="#"*32
        data["get_ground_animal_map"]=dict(owner,ok=True,width=32,height=12,available=31,nearby=[[16,6],[5,6]],
            counts=dict(sheep=2,chicken=1,yak=0),gate=dict(col=5,row=6),terrain="".join(terrain))
        data["preview_ground_animal"]=dict(ok=True,species="sheep",col=12,row=6,ticket=55,before=2)
        data["spawn_ground_animal"]=dict(owner,ok=True,submitted=True,state="verified",
            species="sheep",serial=3456,col=12,row=6,generated=1,before=2,after=3)
        profiles=[
            dict(id=identifier,name=name,count=n,kind=group,enabled=ok,reason="" if ok else "依赖专属场景",
                 wide=False,height=2,water=group=="water",source="data/creatures.xml")
            for identifier,name,n,group,ok in [
            ("sheep","绵羊",2,"animal",True),("chicken","鸡",1,"animal",True),("yak","野猪",0,"animal",False),
            ("zombie","僵尸",0,"monster",True),("fish_red","红鱼",1,"water",True),("kraken","海妖",0,"water",False)]]
        pool=["."*32]*12
        pool[4]="+"*32
        data["get_ground_animal_map"].update(catalog=profiles,headroom="6"*(32*12),water_terrain="".join(pool))
        data["preview_ground_animal"]["points"]=[[12,6]]
        data["spawn_ground_animal"].update(total=1,completed=1)
        self.owner=owner
        self.page=self.browser.new_page(offline=True,viewport={"width":1280,"height":760})
        self.addCleanup(self.page.close)
        self.errors=[]
        self.page.on("pageerror",lambda e:self.errors.append(str(e)))
        self.page.set_default_timeout(4000)
        self.page.add_init_script(INIT.replace("FIXTURE",json.dumps(data,ensure_ascii=False))+"""
(() => {
            const f=window.__TAURI__.core.invoke;
            window.__TAURI__.core.invoke=(name,args)=>{
              if(name==='set_map_write_enabled' && __F.hero_owner)
                __F[name]={ok:true,...__F.hero_owner,write_enabled:args.enabled};
              if(name==='preview_ground_animal'&&args.points){
                window.requestedCount=args.points.length;
                __F[name]={ok:true,species:args.species,ticket:123,before:0,...args.target,
                    points:args.points.map(p=>[p.col,p.row])};
              }
              if(name==='spawn_ground_animal'&&Number.isInteger(args.index)){
                __F[name]={...__F[name],ok:true,submitted:true,state:'verified',species:args.species,
                  ...args.target,serial:8100+(window.repeatSerial?0:args.index),completed:args.index+1,total:window.requestedCount,generated:1};
                if(window.failStep===args.index)__F[name]={ok:false,submitted:true,error:'结果待确认'};
              }
              return f(name,args);
            };
        })();
        """)
        self.q=self.page.locator
        self.page.goto((APP/"dist/index.html").as_uri()+"?page=creatures")
        expect(self.q("#ground-animal-picker")).to_be_enabled()
        self.q("#ground-animal-picker").click()
        expect(self.q("#animal-species")).to_be_visible()

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertEqual(self.page.evaluate("window.__CTW_ERRORS||[]"),[])

    def move(self,x=12,y=6):
        self.q("#pet-point-x").fill(str(x))
        self.q("#pet-point-y").fill(str(y))

    def prepare(self):
        self.move()
        self.q("#pet-point-use").click()
        expect(self.q("#animal-submit")).to_be_visible()

    def calls(self):
        return self.page.evaluate("__callArgs.filter(c=>c.name==='spawn_ground_animal').map(c=>c.args)")

    def test_only_current_animals_no_gate_default_and_blocked_cells(self):
        self.assertEqual(self.q("#animal-species .cm-option").evaluate_all("es=>es.map(e=>e.dataset.species)"),["sheep","chicken","zombie","fish_red"])
        use=self.q("#pet-point-use")
        expect(use).to_be_disabled()
        for x,y in [(17,6),(-1,6),(12,7),(12,5),(12.1,6),(32,6)]:
            self.move(x,y)
            expect(use).to_be_disabled()
        self.assertEqual(self.calls(),[])

    def test_selection_and_species_changes_retire_the_receipt(self):
        self.prepare()
        self.move(13)
        expect(self.q("#animal-submit")).to_have_count(0)
        self.prepare()
        self.select('chicken')
        expect(self.q("#animal-submit")).to_have_count(0)
        self.assertEqual(self.calls(),[])

    def test_explicit_receipt_only_and_no_repeat(self):
        self.prepare()
        out=os.environ.get("CTW_ANIMAL_UI_CAPTURE_DIR")
        if out:
            self.page.screenshot(path=str(Path(out)/"animal-fixture.png"))
        self.q("#animal-submit").evaluate("button=>{button.click();button.click()}")
        expect(self.q('#animal-receipt[data-status="verified"]')).to_contain_text("#3456")
        self.assertEqual(self.calls(),[dict(self.owner,species='sheep',ticket=55,target=dict(col=12,row=6))])
        expect(self.q('#animal-submit')).to_have_count(0)
        self.assert_unlocked()

    def test_unconfirmed_is_not_retried(self):
        self.page.evaluate("__F.spawn_ground_animal={ok:false,submitted:true,error:'结果未确认'}")
        self.prepare()
        self.q("#animal-submit").click()
        expect(self.q('#animal-receipt[data-status="error"]')).to_contain_text("未确认")
        self.assert_unlocked()
        self.assertEqual(len(self.calls()),1)

    def test_wrong_species_is_not_accepted(self):
        self.page.evaluate("__F.spawn_ground_animal.species='chicken'")
        self.prepare()
        self.q("#animal-submit").click()
        expect(self.q('#animal-receipt[data-status="error"]')).to_contain_text("未能核实")
        self.assertEqual(len(self.calls()),1)

    def test_rejected_preview_does_not_commit(self):
        self.page.evaluate("__F.preview_ground_animal={ok:false,error:'落点已占用'}")
        self.move()
        self.q("#pet-point-use").click()
        expect(self.q('#animal-receipt[data-status="error"]')).to_contain_text("落点已占用")
        self.assertEqual(self.calls(),[])


    def select(self,species):
        self.q(f'.cm-option[data-species="{species}"]').click()

    def batch(self,points=((9,6),(11,6),(13,6))):
        self.q('[data-animal-mode=many]').click()
        for x,y in points:
            self.q('#entity-col').fill(str(x))
            self.q('#entity-row').fill(str(y))
            self.q('[data-batch-add]').click()
        expect(self.q('.bp-chips button')).to_have_count(len(points))

    def confirm_batch(self):
        self.q('#animal-plan').click()
        expect(self.q('#animal-submit')).to_contain_text('3 只')

    def test_navigation_search_disabled_reason_and_water(self):
        self.assertTrue(self.q('#ground-animal-picker').evaluate(
            """b=>b.nextElementSibling.dataset.action==='spawn-dwarf'&&!b.closest('.creature-toolbar')"""))
        self.q('#animal-search').fill('海妖')
        self.q('#animal-ready').uncheck()
        self.select('kraken')
        expect(self.q('.cm-reason')).to_contain_text('场景')
        expect(self.q('#pet-point-use')).to_have_count(0)
        self.q('#animal-search').fill('fish_red')
        self.select('fish_red')
        self.move(12,6)
        expect(self.q('#pet-point-use')).to_be_disabled()
        self.move(7,4)
        expect(self.q('#pet-point-use')).to_be_enabled()
        self.assertEqual(self.calls(),[])

    def test_batch_ordered_receipts_and_single_submit(self):
        self.select('zombie')
        self.batch()
        self.confirm_batch()
        self.q("#animal-submit").evaluate("b=>{b.click();b.click()}")
        expect(self.q('#animal-receipt[data-status=verified]')).to_contain_text('已确认 3 / 3')
        calls=self.calls()
        self.assertEqual([a['index'] for a in calls],[0,1,2])
        self.assertEqual([a['target']['col'] for a in calls],[9,11,13])
        self.assertEqual({a['species']for a in calls},{'zombie'})
        self.assertEqual({a['ticket']for a in calls},{123})
        self.q('#animal-receipt details summary').click()
        expect(self.q('#animal-receipt details')).to_contain_text('#8102')

    def test_failure_on_second_no_third_and_no_retry(self):
        self.select('zombie')
        self.batch()
        self.page.evaluate("window.failStep=1")
        self.confirm_batch()
        self.q("#animal-submit").click()
        expect(self.q('#animal-receipt[data-status=error]')).to_contain_text('第 2 点未确认')
        expect(self.q('#animal-receipt')).to_contain_text('1 点未提交')
        self.assertEqual([a['index'] for a in self.calls()],[0,1])
        expect(self.q('#animal-submit')).to_have_count(0)

    def test_batch_stop_during_first_keeps_first_receipt(self):
        self.batch()
        self.confirm_batch()
        self.page.evaluate("__defer.spawn_ground_animal=true")
        self.q("#animal-submit").click()
        self.q('#animal-stop').click()
        self.page.evaluate("__pending.spawn_ground_animal[0].resolve(__F.spawn_ground_animal)")
        expect(self.q('#animal-receipt[data-status=stopped]')).to_contain_text('已确认 1 / 3')
        self.assertEqual(len(self.calls()),1)

    def test_all_layouts_and_conflict_guard(self):
        self.batch(((5,6),(9,6)))
        self.q('[data-batch-undo]').click()
        expect(self.q('.bp-chips button')).to_have_count(1)
        for mode in ['horizontal','vertical','grid','diagonal']:
            self.q('[data-batch-mode="'+mode+'"]').click()
            expect(self.q('[data-batch-direction]')).to_be_visible()
            self.q('#entity-count').fill('3')
            self.q('#entity-spacing').fill('2')
            if mode=="horizontal":
                expect(self.q('#animal-plan')).to_be_enabled()
            else:
                expect(self.q('#animal-plan')).to_be_disabled()
        self.q('[data-batch-mode=horizontal]').click()
        self.q('[data-batch-convert]').click()
        expect(self.q('.bp-chips button')).to_have_count(3)
        self.q('[data-batch-clear]').click()
        expect(self.q('#animal-plan')).to_be_disabled()
        self.assertEqual(self.calls(),[])

    def test_change_drops_batch_confirmation(self):
        self.batch()
        self.confirm_batch()
        self.q('[data-batch-undo]').click()
        expect(self.q('#animal-submit')).to_have_count(0)
        self.assertEqual(self.calls(),[])


    def test_empty_search_clears_old_ticket_and_restores_picker(self):
        self.prepare()
        self.q('#animal-search').fill('not-a-known-creature')
        expect(self.q('#animal-submit')).to_have_count(0)
        expect(self.q('#pet-point-use')).to_have_count(0)
        self.q('#animal-search').fill('僵尸')
        expect(self.q('#cm-id')).to_contain_text('zombie')
        expect(self.q('#pet-point-use')).to_be_enabled()
        expect(self.q('#pet-point-x')).to_have_value('12')
        expect(self.q('#pet-point-y')).to_have_value('6')
        expect(self.q('#animal-submit')).to_have_count(0)
        self.assertEqual(self.calls(),[])

    def test_real_pointer_zoom_drag_undo_and_remove(self):
        self.q('[data-animal-mode=many]').click()
        view=self.q('[data-placement-map]')
        def xy(col,row):
            box=view.bounding_box()
            k=min(box['width']/32,box['height']/12)
            return (box['x']+box['width']/2+(col+.5-16)*k,
                    box['y']+box['height']/2+(row+.5-6)*k)
        mouse=self.page.mouse
        mouse.click(*xy(7,6))
        expect(self.q('#entity-col')).to_have_value('7')
        mouse.click(*xy(11,6))
        expect(self.q('.bp-chips button')).to_have_count(2)
        mouse.move(*xy(7,6))
        mouse.down()
        mouse.move(*xy(8,6),steps=3)
        mouse.up()
        expect(self.q('#entity-col')).to_have_value('8')
        expect(self.q('.bp-chips button')).to_have_count(2)
        self.q('[data-batch-undo]').click()
        expect(self.q('.bp-chips button').first).to_have_attribute('aria-label','第 1 点 · (7, 6)')
        mouse.click(*xy(7,6),button="right")
        expect(self.q('.bp-chips button')).to_have_count(1)
        mouse.click(*xy(12,6),button="right")
        mouse.wheel(0,-250)
        expect(self.q('.bp-chips button')).to_have_count(1)
        view.focus()
        self.page.keyboard.press('ArrowRight')
        expect(self.q('#entity-col')).to_have_value('12')
        self.assertEqual(self.calls(),[])

    def test_readonly_catalog_filter_and_no_implicit_action_after_close(self):
        self.q('#animal-group').select_option('monster')
        self.assertEqual(self.q('.cm-option').count(),1)
        expect(self.q('#cm-id')).to_contain_text('zombie')
        self.batch()
        self.confirm_batch()
        self.page.evaluate("__defer.spawn_ground_animal=true")
        self.q('#animal-submit').click()
        self.q('.cm-dialog .dialog-head [data-action="close-dialog"]').click()
        self.page.evaluate("__pending.spawn_ground_animal[0].resolve(__F.spawn_ground_animal)")
        self.page.wait_for_timeout(300)
        self.assertEqual(len(self.calls()),1)

    def test_batches_use_no_implicit_default_when_there_are_no_eligible_cells(self):
        self.q('[data-animal-mode=many]').click()
        expect(self.q('#animal-plan')).to_be_disabled()
        self.q('#entity-col').fill('17')
        self.q('#entity-row').fill('6')
        self.q('[data-batch-add]').click()
        expect(self.q('[data-placement-note]')).to_contain_text('地面')
        expect(self.q('.bp-chips button')).to_have_count(0)
        expect(self.q('#animal-plan')).to_be_disabled()
        self.assertEqual(self.calls(),[])

    def xy(self,col,row):
        view=self.q('[data-placement-map]')
        box=view.bounding_box()
        center,zoom=view.evaluate("c=>[c.dataset.center.split(',').map(Number),Number(c.dataset.zoom)]")
        k=min(box["width"]/32,box["height"]/12)*zoom
        return (box["x"]+box["width"]/2+(col+.5-center[0])*k,
                box["y"]+box["height"]/2+(row+.5-center[1])*k)

    def preview(self):
        return self.page.evaluate("__callArgs.filter(c=>c.name==='preview_ground_animal').map(c=>c.args)")

    def camera(self):
        return self.q('[data-placement-map]').evaluate('el=>[el.dataset.zoom,el.dataset.center]')

    def test_pan_zoom_persist_on_species_mode_filter_and_refresh(self):
        self.move(12,6)
        self.q('[data-zoom="in"]').click()
        self.q('[data-zoom="in"]').click()
        mouse=self.page.mouse
        x,y=self.xy(16,6)
        mouse.move(x,y)
        mouse.down(button='right')
        mouse.move(x+85,y-37,steps=8)
        mouse.up(button='right')
        self.page.wait_for_timeout(60)
        before=self.camera()
        self.assertNotEqual(before[1],"16,6")
        self.assertGreater(float(before[0]),1.5)
        self.page.evaluate("window.__ownCanvas=document.querySelector('[data-placement-map]')")
        self.select("zombie")
        self.q('[data-animal-mode="many"]').click()
        self.q('[data-batch-mode="same"]').click()
        self.select("chicken")
        self.q('#entity-count').fill('5')
        self.q('#animal-search').fill('不存在这个生物')
        expect(self.q('[data-placement-map]')).to_have_count(0)
        self.q('#animal-search').fill('fish_red')
        expect(self.q('#animal-plan')).to_be_disabled()
        self.q('#animal-search').fill('zombie')
        self.assertTrue(self.page.evaluate("window.__ownCanvas===document.querySelector('[data-placement-map]')"))
        self.assertEqual(self.camera(),before)
        expect(self.q('#entity-count')).to_have_value('5')
        self.q('#cm-reload').click()
        expect(self.q('#cm-id')).to_contain_text('zombie')
        expect(self.q('#entity-col')).to_have_value('12')
        expect(self.q('#entity-row')).to_have_value('6')
        expect(self.q('#entity-count')).to_have_value('5')
        self.page.wait_for_timeout(60)
        self.assertEqual(self.camera(),before)
        expect(self.q('#animal-plan')).to_be_enabled()
        self.assertEqual(self.calls(),[])

    def test_snap_air_floor_and_typed_exact(self):
        self.page.mouse.move(*self.xy(12,3))
        expect(self.q('[data-placement-hover]')).to_contain_text('(12, 3) → (12, 6)')
        self.page.mouse.click(*self.xy(12,3))
        expect(self.q('#pet-point-y')).to_have_value('6')
        self.move(12,3)
        expect(self.q('#pet-point-use')).to_be_disabled()
        self.q('[data-floor]').click()
        expect(self.q('#pet-point-use')).to_be_enabled()
        self.q('#cm-snap').uncheck()
        self.page.mouse.click(*self.xy(11,4))
        expect(self.q('#pet-point-y')).to_have_value('4')
        expect(self.q('#pet-point-use')).to_be_disabled()
        self.q('#cm-snap').check()
        self.page.mouse.click(*self.xy(12,7))
        self.q('#pet-point-use').click()
        expect(self.q('#animal-submit')).to_be_visible()
        self.assertEqual(self.preview()[-1]['target'],dict(col=12,row=6))
        self.assertEqual(self.calls(),[])

    def test_sweep_selects_intervening_columns_undo_and_limit(self):
        self.q('[data-animal-mode="many"]').click()
        mouse=self.page.mouse
        mouse.move(*self.xy(2,3));mouse.down()
        mouse.move(*self.xy(13,3),steps=2);mouse.up()
        expect(self.q('.bp-chips button')).to_have_count(12)
        self.q('#animal-plan').click()
        expect(self.q('#animal-submit')).to_be_visible()
        self.assertEqual(self.preview()[-1]['points'],[dict(col=n,row=6) for n in range(2,14)])
        self.q('[data-batch-undo]').click()
        expect(self.q('.bp-chips button')).to_have_count(0)
        expect(self.q('#animal-submit')).to_have_count(0)
        mouse.move(*self.xy(2,3));mouse.down()
        mouse.move(*self.xy(25,3),steps=3);mouse.up()
        expect(self.q('.bp-chips button')).to_have_count(16)
        self.assertEqual(self.calls(),[])

    def test_same_cell_count_on_gate_uses_unique_step_numbers(self):
        self.q('[data-animal-mode="many"]').click()
        self.q('[data-batch-mode="same"]').click()
        self.q('#entity-count').fill('3')
        self.page.mouse.click(*self.xy(5,3))
        expect(self.q('[data-placement-note]')).to_contain_text('靠近主门')
        expect(self.q('[data-placement-note]')).to_contain_text('附近有生物')
        self.confirm_batch()
        expect(self.q('#animal-receipt')).to_contain_text('(5, 6) × 3')
        self.assertEqual(self.preview()[-1]['points'],[dict(col=5,row=6)]*3)
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt[data-status=verified]')).to_contain_text('已确认 3 / 3')
        self.assertEqual([a['index'] for a in self.calls()],[0,1,2])
        self.assertEqual([a['target'] for a in self.calls()],[dict(col=5,row=6)]*3)

    def test_existing_actor_and_repeated_free_clicks_dont_erase(self):
        self.q('[data-animal-mode=many]').click()
        for _ in range(3):
            self.page.mouse.click(*self.xy(16,6))
        expect(self.q('[data-placement-note]')).to_contain_text('附近有生物')
        expect(self.q('.bp-chips button')).to_have_count(3)
        self.confirm_batch()
        self.page.evaluate('window.repeatSerial=true')
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt[data-status=error]')).to_contain_text('第 2 点未确认')
        self.assertEqual(len(self.calls()),2)

    def test_same_mode_bounds_and_draft_change_require_new_preview(self):
        self.batch(((8,6),))
        self.q('[data-batch-mode=same]').click()
        for value in ["","0","17","2.5"]:
            self.q('#entity-count').fill(value)
            expect(self.q('#animal-plan')).to_be_disabled()
        self.q('#entity-count').fill('16')
        self.q('#animal-plan').click()
        expect(self.q('#animal-submit')).to_contain_text('16 只')
        self.assertEqual(len(self.preview()[-1]['points']),16)
        self.q('[data-count="-1"]').click()
        expect(self.q('#animal-submit')).to_have_count(0)
        self.select("zombie")
        expect(self.q('#entity-count')).to_have_value('15')
        self.q('[data-batch-convert]').click()
        expect(self.q('.bp-chips button')).to_have_count(15)
        self.q('#entity-col').fill('12')
        expect(self.q('#animal-plan')).to_be_disabled()
        self.q('[data-batch-move]').click()
        expect(self.q('#animal-plan')).to_be_enabled()
        self.assertEqual(self.calls(),[])

    def test_stale_preview_does_not_block_a_new_species(self):
        self.page.evaluate("__defer.preview_ground_animal=true")
        self.move()
        self.q('#pet-point-use').click()
        self.select('zombie')
        self.page.evaluate("__defer.preview_ground_animal=false; __F.preview_ground_animal.species='zombie'")
        self.q('#pet-point-use').click()
        # The application queues all IPC, including previews. The new choice
        # must already be queued and must be the only actionable result.
        expect(self.q('#animal-receipt[data-status="notice"]')).to_be_visible()
        expect(self.q('#cm-id')).to_contain_text('zombie')
        expect(self.q('#animal-submit')).to_have_count(0)
        self.page.evaluate("__pending.preview_ground_animal[0].resolve({...__F.preview_ground_animal,species:'sheep'})")
        expect(self.q('#animal-submit')).to_contain_text('僵尸')
        self.assertEqual(self.page.evaluate("__callArgs.filter(a=>a.name==='preview_ground_animal').map(a=>a.args.species)"),['sheep','zombie'])
        self.assertEqual(self.calls(),[])

    def test_stale_pending_preview_cannot_reappear_after_switch(self):
        self.page.evaluate("__defer.preview_ground_animal=true")
        self.move(12,6)
        self.q('#pet-point-use').click()
        self.select('zombie')
        self.page.evaluate("__pending.preview_ground_animal[0].resolve(__F.preview_ground_animal)")
        self.page.wait_for_timeout(80)
        expect(self.q('#animal-submit')).to_have_count(0)
        expect(self.q('#pet-point-x')).to_have_value('12')
        self.assertEqual(self.calls(),[])

    def test_water_keeps_camera_and_rechecks_previous_ground_location(self):
        self.batch(((5,6),))
        self.q('.cm-jump').click()
        self.page.wait_for_timeout(60)
        before=self.camera()
        self.select("fish_red")
        self.assertEqual(self.camera(),before)
        expect(self.q('#animal-plan')).to_be_disabled()
        expect(self.q('[data-batch-count]')).to_contain_text('1 / 16')
        self.select("sheep")
        expect(self.q('#animal-plan')).to_be_enabled()
        self.assertEqual(self.calls(),[])

    def test_along_ground_can_skip_or_keep_obstacles_with_explicit_preview(self):
        self.batch(((15,6),))
        self.q('[data-batch-mode=horizontal]').click()
        self.q('#entity-count').fill("3")
        expect(self.q('#cm-skip')).to_be_checked()
        self.confirm_batch()
        self.assertEqual([p["col"]for p in self.preview()[-1]["points"]],[15,16,18])
        self.q('#animal-back').click()
        expect(self.q('#animal-submit')).to_have_count(0)
        self.q('#cm-skip').uncheck()
        expect(self.q('#animal-plan')).to_be_disabled()
        expect(self.q('[data-placement-note]')).to_contain_text('(17, 6)')
        self.assertEqual(self.calls(),[])

    def test_switch_species_preserves_free_sweep_and_revokes_confirmation(self):
        self.batch()
        self.confirm_batch()
        self.select('chicken')
        self.assertEqual(self.calls(),[])
        expect(self.q('#animal-submit')).to_have_count(0)
        expect(self.q('.bp-chips button')).to_have_count(3)
        self.confirm_batch()
        self.assertEqual(self.preview()[-1]['species'],'chicken')
        self.assertEqual(self.preview()[0]['points'],self.preview()[-1]['points'])
        self.assertEqual(self.calls(),[])

    def test_selecting_blocked_species_keeps_the_camera_and_plan_for_return(self):
        self.batch()
        self.q('[data-zoom="in"]').click()
        self.page.wait_for_timeout(60)
        before=self.camera()
        self.q('#animal-ready').uncheck()
        self.select("kraken")
        expect(self.q('[data-placement-map]')).to_have_count(0)
        self.select("zombie")
        expect(self.q('.bp-chips button')).to_have_count(3)
        self.assertEqual(before,self.camera())
        self.assertEqual(self.calls(),[])

    def assert_unlocked(self):
        for selector in ['.cm-side','.cm-tabs','#cm-editor']:
            self.assertFalse(self.q(selector).evaluate("e=>e.inert"),selector)

    def test_success_is_not_a_terminal_dialog_and_uses_a_new_ticket(self):
        self.prepare()
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('#3456')
        self.assert_unlocked()
        expect(self.q('#cm-id')).to_contain_text('本局 3 只')
        self.q('[data-zoom="in"]').click()
        self.select('zombie')
        expect(self.q('#animal-receipt')).to_be_hidden()
        self.q('[data-animal-mode="many"]').click()
        self.q('[data-batch-mode="same"]').click()
        self.q('#entity-count').fill('3')
        self.confirm_batch()
        self.assertEqual(len(self.calls()),1)
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('已确认 3 / 3')
        self.assert_unlocked()
        self.assertEqual([x['ticket'] for x in self.calls()],[55,123,123,123])
        self.q('#animal-continue').click()
        expect(self.q('#animal-submit')).to_have_count(0)
        expect(self.q('#entity-count')).to_have_value('3')
        self.assertEqual(len(self.calls()),4)

    def test_change_selection_after_unknown_never_replays(self):
        self.page.evaluate("__F.spawn_ground_animal={ok:false,submitted:true,error:'结果未确认，请勿重复生成'}")
        self.prepare()
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt[data-status=error]')).to_contain_text('未确认')
        self.assert_unlocked()
        self.q('#animal-search').fill('僵尸')
        expect(self.q('#cm-id')).to_contain_text('zombie')
        expect(self.q('#animal-submit')).to_have_count(0)
        self.q('#cm-reload').click()
        expect(self.q('#cm-id')).to_contain_text('zombie')
        self.assert_unlocked()
        self.assertEqual(len(self.calls()),1)

    def test_partial_keeps_only_steps_that_were_not_sent(self):
        self.batch()
        self.confirm_batch()
        self.page.evaluate('window.failStep=1')
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt[data-status=error]')).to_contain_text('第 2 点未确认')
        self.assert_unlocked()
        expect(self.q('.cm-chips button')).to_have_count(1)
        expect(self.q('.cm-chips button')).to_contain_text('(13, 6)')
        self.assertEqual(len(self.calls()),2)
        self.select('chicken')
        expect(self.q('#animal-submit')).to_have_count(0)
        self.assertEqual(len(self.calls()),2)

    def test_only_an_active_submission_holds_input(self):
        self.prepare()
        self.page.evaluate("__defer.spawn_ground_animal=true")
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt[data-status=pending]')).to_be_visible()
        self.assertTrue(self.q('#cm-editor').evaluate('e=>e.inert'))
        self.page.evaluate("__pending.spawn_ground_animal[0].resolve(__F.spawn_ground_animal)")
        expect(self.q('#animal-receipt[data-status=verified]')).to_be_visible()
        self.assert_unlocked()
        self.q('#animal-continue').click()
        self.move(11,6)
        self.assertEqual(len(self.calls()),1)


    def add_profiles(self,*rows):
        self.page.evaluate("""rows=>{
          const map=__F.get_ground_animal_map;
          map.fauna_name='原始森林';map.fauna='normal';
          map.catalog.push(...rows.map(row=>({kind:'resident',enabled:false,water:false,height:2,
            policy:'dedicated',count:0,source:'data/creatures_6.xml',...row})));
        }""",list(rows))
        self.q('#cm-reload').click()
        expect(self.q('#cm-id')).to_contain_text('原始森林')


    def hero_fixture(self):
        self.page.evaluate("""()=>{
          const map=__F.get_ground_animal_map;
          map.hero_terrain=map.terrain;
          const owner={pid:map.pid,world_session:map.world_session,signature:'demo_hero'};
          __F.map_scan={...__F.map_scan,...owner,ok:true,write_enabled:false};
          __F.preview_ground_animal={...__F.preview_ground_animal,...owner,
            species:'hero_barry',mode:'statue',statue:'hero_barry_statue'};
          __F.spawn_ground_animal={...owner,ok:true,species:'hero_barry',state:'statue_verified',submitted:true,
            generated:0,col:12,row:6,statue:'hero_barry_statue',statue_serial:151};
          __F.hero_owner=owner;
        }""")
        self.add_profiles(dict(id='hero_barry',kind='hero',policy='dependent',source='data/creatures_5.xml',
            name='矮迪生',single_only=True,enabled=True,hero=dict(type='hero',statue='hero_barry_statue',state='ready')))
        self.q('#animal-group').select_option('hero')
        expect(self.q('#cm-name')).to_contain_text('矮迪生')
        expect(self.q('[data-animal-mode=many]')).to_be_disabled()
        expect(self.q('#pet-point-use')).to_have_text('核对雕像位置')
        self.prepare()
        expect(self.q('#animal-submit')).to_have_text('放置雕像并招募')

    def test_hero_placement_is_not_worker_confirmation_and_arrival_is_read_only(self):
        self.hero_fixture()
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('雕像已放')
        expect(self.q('#animal-receipt')).not_to_contain_text('已生成')
        expect(self.q('#pet-point-use')).not_to_be_visible()
        expect(self.q('.cm-hero-bar')).to_contain_text('雕像 (12, 6)')
        self.assertEqual(len(self.calls()),1)
        self.assertEqual(self.page.evaluate("__callArgs.filter(c=>c.name==='set_map_write_enabled').map(c=>c.args.enabled)"),[True,False])
        self.page.evaluate("""()=>{
          const row=__F.get_ground_animal_map.catalog.find(c=>c.id==='hero_barry');
          row.enabled=false;row.count=1;
          row.hero={...row.hero,state:'recruited',message:'已在居民名单中',resident_serial:152,
            site:{col:12,row:6,serial:151},location:{col:6,row:6}};
        }""")
        expect(self.q('#animal-receipt')).to_contain_text('已加入居民名单 #152',timeout=6000)
        expect(self.q('.cm-hero-bar')).to_contain_text('英雄 (6, 6)')
        self.q('.cm-hero-bar button').nth(1).click()
        self.assertEqual(len(self.calls()),1)
        self.q('#animal-group').select_option('animal')
        expect(self.q('#pet-point-use')).to_be_visible()
        expect(self.q('.cm-hero-bar')).to_have_count(0)
        expect(self.q('[data-animal-mode=many]')).to_be_enabled()

    def test_hero_does_not_submit_after_map_signature_changes(self):
        self.hero_fixture()
        self.page.evaluate("__F.map_scan.signature='changed'")
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('世界已变化')
        self.assertEqual(self.calls(),[])
        self.assertFalse(self.page.evaluate("__callArgs.some(c=>c.name==='set_map_write_enabled')"))
        expect(self.q('#animal-search')).to_be_enabled()

    def test_hero_wrong_statue_is_not_reported_as_success_or_repeated(self):
        self.hero_fixture()
        self.page.evaluate("__F.spawn_ground_animal.statue='hero_frog_statue'")
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('勿重复')
        expect(self.q('#animal-submit')).to_have_count(0)
        self.assertEqual(len(self.calls()),1)
        self.q('#animal-group').select_option('monster')
        expect(self.q('#cm-name')).to_contain_text('僵尸')

    def encounter_fixture(self):
        self.page.evaluate("""() => {
          const map=__F.get_ground_animal_map;
          const mask=(col,row)=>{const v=Array(384).fill('.');v[row*32+col]='+';return v.join('')};
          map.sites={lake:mask(12,5),sphinx:mask(15,5),captain:mask(16,6)};
          map.catalog=map.catalog.filter(x=>x.id!=='kraken');
          map.headroom='0'.repeat(384);
        }""")
        self.add_profiles(*[
            dict(id=k,name=n,kind='boss',enabled=True,policy='event',single_only=True,
                 habitat=m,area=area,site_hint='请核对场地',notice=notice,cross_world=guest)
            for k,n,m,area,notice,guest in [
                ('kraken','海妖','lake',[4,3,3],'本体不会建造水池',True),
                ('scorpio_sphinx','斯芬克斯','sphinx',[3,3,3],'本体可能沉睡',True),
                ('pirate_boss','章鱼海盗船长','captain',[0,1,0],'船长会影响灯塔',False),
            ]
        ])

    def test_only_one_authoritative_site_and_no_auto_commit(self):
        self.encounter_fixture()
        self.select('kraken')
        expect(self.q('#cm-environment')).to_contain_text('9 × 7')
        self.assertTrue(self.q('[data-animal-mode=many]').is_disabled())
        self.assertFalse(self.q('.cm-snap').is_visible())
        self.move(12,6)
        self.assertFalse(self.q('[data-review]').is_enabled())
        self.page.mouse.click(*self.xy(12,5))
        self.assertTrue(self.q('[data-review]').is_enabled())
        self.assertEqual(self.q('#pet-point-y').input_value(),'5')
        self.q('.cm-find-site').click()
        self.page.wait_for_timeout(50)
        old=self.camera()
        self.select('scorpio_sphinx')
        self.page.wait_for_timeout(50)
        self.assertEqual(self.camera(),old)
        self.assertFalse(self.q('[data-review]').is_enabled())
        self.q('.cm-find-site').click()
        self.assertEqual(self.q('#pet-point-x').input_value(),'15')
        self.assertEqual(self.calls(),[])
        self.assertEqual(self.preview(),[])
        self.select('pirate_boss')
        expect(self.q('#cm-ship')).to_be_visible()
        expect(self.q('.cm-snap')).to_be_visible()
        self.q('.cm-find-site').click()
        self.assertEqual(self.q('#pet-point-x').input_value(),'16')
        self.assertEqual(self.preview(),[])

    def test_captain_warning_is_rechecked_before_a_single_explicit_submit(self):
        self.encounter_fixture()
        self.select('pirate_boss')
        self.page.evaluate("""() => {
          __F.preview_ground_animal={ok:true,species:'pirate_boss',col:16,row:6,points:[[16,6]],ticket:93,
            before:0,caution:'复查时发现已有灯塔，击杀可能使灯塔关闭。'};
          Object.assign(__F.spawn_ground_animal,{species:'pirate_boss',col:16,row:6,serial:711,after:1});
        }""")
        self.q('.cm-find-site').click()
        self.q('[data-review]').click()
        expect(self.q('#animal-receipt')).to_contain_text('复查时发现已有灯塔')
        self.assertEqual(self.calls(),[])
        self.select('kraken')
        self.assertFalse(self.q('#animal-submit').count())
        self.select('pirate_boss')
        self.move(16,6)
        self.q('[data-review]').click()
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('已核实本体')
        self.assertEqual(len(self.calls()),1)
        self.assertEqual(self.calls()[0]['target'],dict(col=16,row=6))
        self.assertEqual(self.calls()[0]['ticket'],93)
        self.assert_unlocked()
        self.select('scorpio_sphinx')
        expect(self.q('#cm-rule')).to_contain_text('沉睡')
        self.assertEqual(len(self.calls()),1)

    def test_sphinx_refuses_changed_world_route_and_releases_editor(self):
        self.encounter_fixture()
        self.select('scorpio_sphinx')
        self.page.evaluate("""() => {
          __F.preview_ground_animal={ok:true,species:'scorpio_sphinx',col:15,row:5,points:[[15,5]],
            ticket:101,before:0,cross_world:false};
        }""")
        self.q('.cm-find-site').click()
        self.q('[data-review]').click()
        expect(self.q('#animal-receipt')).to_contain_text('配置已变化')
        self.assertFalse(self.q('#animal-submit').count())
        self.select('kraken')
        expect(self.q('.cm-find-site')).to_be_enabled()
        self.assertEqual(self.calls(),[])

    def test_timed_ally_and_boss_settings_are_isolated(self):
        self.add_profiles(dict(id='dwarf_tick',kind='ally',name='矮人蜱虫',enabled=True,policy='event',
            notice='临时友军 · 游戏内约 30 秒后消失。'),
            dict(id='level_boss_orc',kind='boss',name='兽人首领',enabled=True,policy='event',wide=True,
                 height=5,single_only=True,notice='首领可能召唤援军或影响关卡进度，请先备份。'))
        self.q('[data-animal-mode=many]').click()
        self.q('#animal-group').select_option('boss')
        expect(self.q('[data-animal-mode=one]')).to_have_attribute('aria-pressed','true')
        expect(self.q('[data-animal-mode=many]')).to_be_disabled()
        expect(self.q('#cm-rule')).to_contain_text('关卡进度')
        self.q('#animal-group').select_option('ally')
        expect(self.q('[data-animal-mode=many]')).to_be_enabled()
        expect(self.q('#cm-rule')).to_contain_text('30 秒')
        self.assertEqual(self.calls(),[])

    def open_inactive(self,identifier):
        self.q('#animal-search').fill(identifier)
        self.q('#animal-ready').uncheck()
        self.q('[data-species="'+identifier+'"]').click()
        expect(self.q('#animal-submit')).to_have_count(0)

    def test_chamber_bow_is_a_friendly_actor_and_does_not_open_player_dwarf_spawn(self):
        self.add_profiles(dict(id="dwarf_fortress_bow",name="要塞弓箭手",enabled=True,policy="fortress",listed_here=True))
        self.q('#animal-group').select_option('resident')
        expect(self.q('#cm-id')).to_contain_text('dwarf_fortress_bow')
        expect(self.q('#cm-rule')).to_contain_text('不计入玩家矮人')
        expect(self.q('#cm-open-dedicated')).to_have_count(0)
        self.page.evaluate("__F.preview_ground_animal.species='dwarf_fortress_bow'")
        self.prepare()
        expect(self.q('#animal-receipt')).to_contain_text('不占用玩家矮人名额')
        self.assertEqual(self.calls(),[])

    def test_guest_is_selectable_but_the_world_route_must_match_preview(self):
        self.add_profiles(dict(id='ww_lizard_worker',name='工人蜥蜴人',kind='monster',policy='ordinary',
            cross_world=True,enabled=True,listed_here=False))
        self.q('#animal-search').fill('ww_lizard_worker')
        expect(self.q('.cm-amount')).to_have_text('跨世界')
        self.page.evaluate("__F.preview_ground_animal.species='ww_lizard_worker'")
        self.move()
        self.q('#pet-point-use').click()
        expect(self.q('#animal-receipt')).to_contain_text('配置已变化')
        expect(self.q('#animal-submit')).to_have_count(0)
        self.page.evaluate("__F.preview_ground_animal.cross_world=true")
        self.prepare()
        expect(self.q('#animal-receipt')).to_contain_text('跨世界')
        self.page.evaluate("__F.spawn_ground_animal.species='ww_lizard_worker'")
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('已生成 1 只工人蜥蜴人')
        expect(self.q('.cm-amount')).to_have_text('跨世界')
        self.assert_unlocked()
        self.assertEqual(len(self.calls()),1)

    def test_world_mismatch_has_a_specific_route_even_with_ready_filter(self):
        self.add_profiles(dict(id='ww_lizard_worker',name='工人蜥蜴人',kind='animal',policy='ordinary',
            world_limited=True,reason='「原始森林」未启用此物种。可在奇妙的森林中重新选点。'))
        self.prepare()
        self.q('#animal-search').fill("工人蜥蜴人")
        self.q('#animal-species .cm-empty button').click()
        expect(self.q('.cm-reason')).to_contain_text('奇妙的森林')
        expect(self.q('.cm-amount')).to_have_text('其他世界')
        expect(self.q('#animal-submit')).to_have_count(0)
        expect(self.q('#cm-open-dedicated')).to_have_count(0)
        self.assertEqual(self.calls(),[])

    def test_player_shortcut_preselects_gender_without_submitting(self):
        self.add_profiles(dict(id='worker_female',name='女矮人'))
        self.open_inactive('worker_female')
        self.q('#cm-open-dedicated').click()
        expect(self.q('#dwarf-spawn-gender')).to_have_value('female')
        expect(self.q('#dwarf-spawn-name')).to_contain_text('贝拉')
        self.assertFalse(self.page.evaluate("__callArgs.some(x=>x.name==='spawn_native_dwarf')"))
        self.assertEqual(self.calls(),[])

    def test_pet_shortcut_keeps_the_species_and_never_submits(self):
        self.add_profiles(dict(id='catowl_pet',name='猫头鹰',kind='pet'))
        self.open_inactive('catowl_pet')
        self.q('#cm-open-dedicated').click()
        expect(self.q('#pet-kind')).to_have_value('catowl_pet')
        self.assertEqual(self.calls(),[])
        self.assertFalse(self.page.evaluate("__callArgs.some(x=>x.name.startsWith('spawn_'))"))


    def test_werewolf_switches_to_original_hero_site_and_only_reviews_the_statue(self):
        self.page.evaluate("""()=>{
           const m=__F.get_ground_animal_map;m.hero_terrain=m.terrain;
           Object.assign(__F.preview_ground_animal,{pid:m.pid,world_session:m.world_session,signature:'wolf',
            species:'hero_skjall',mode:'statue',statue:'hero_werewolf_statue'});
        }""")
        self.add_profiles(dict(id='hero_skjall',kind='hero',name='狼人沃尔夫',single_only=True,enabled=True,
                      hero=dict(type='hero',statue='hero_werewolf_statue',state='ready')),
                     dict(id='hero_werewolf',kind='hero',name='狼人',policy='dependent'))
        self.select('hero_werewolf')
        expect(self.q('#cm-rule')).to_contain_text('变身')
        expect(self.q('#cm-id')).to_contain_text('hero_skjall')
        self.prepare()
        expect(self.q('#animal-submit')).to_have_text('放置雕像并招募')
        self.assertEqual(self.page.evaluate("__callArgs.filter(c=>c.name==='preview_ground_animal').at(-1).args.species"),'hero_skjall')
        self.assertFalse(self.calls())

    def test_tail_selector_only_submits_body_and_checks_tail_observation(self):
        self.add_profiles(dict(id='ww_shield_beetle',kind='monster',name='持盾者',single_only=True,enabled=True,policy='event'),
                          dict(id='ww_shield_beetle_tail',kind='monster',name='尾部',policy='event'))
        self.page.evaluate("""() =>{
          __F.preview_ground_animal.species='ww_shield_beetle';
          Object.assign(__F.spawn_ground_animal,{species:'ww_shield_beetle',nearby_tail:8899});
        }""")
        self.select('ww_shield_beetle_tail')
        expect(self.q('#cm-rule')).to_contain_text('尾部')
        expect(self.q('[data-animal-mode=many]')).to_be_disabled()
        self.prepare()
        expect(self.q('#animal-submit')).to_contain_text('持盾者')
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('新尾部 #8899')
        self.assertEqual([x['species'] for x in self.calls()],['ww_shield_beetle'])
        self.assert_unlocked()

    def test_pickup_hint_is_not_a_delivery_and_cancels_stale_watch(self):
        self.page.evaluate("""()=>{
            __F.get_ground_animal_map.helpers=[{id:'imp_cargo',serial:718,col:9,row:6}];
            __F.read_imp_hauling={pid:123,world_session:'a'.repeat(64),ok:true,
                 drops:[[12,6,3],[24,6,1],[-1,3,1]]};
        }""")
        self.add_profiles(dict(id='imp_cargo',kind='animal',enabled=True,single_only=True,policy='event'))
        self.select('imp_cargo')
        self.q('#cm-drops').click()
        expect(self.q('#animal-receipt')).to_contain_text('3 件候选')
        expect(self.q('[data-x]')).to_have_value('12')
        self.q('#cm-drops').click()
        expect(self.q('[data-x]')).to_have_value('24')
        self.page.evaluate("""()=>{__F.read_imp_hauling={...__F.read_imp_hauling,serial:718,local:true,
           state:'carrying',col:10,row:6,item:{id:0,name:'泥土',qty:19,loaded:true}}}""")
        self.q('#cm-watch').click()
        expect(self.q('#animal-receipt')).to_contain_text('正在搬运 泥土')
        expect(self.q('[data-review]')).to_be_disabled()
        self.page.evaluate("""()=>{__F.read_imp_hauling={...__F.read_imp_hauling,state:'idle',
           item:{id:0,name:'泥土',qty:20,loaded:false}}}""")
        expect(self.q('#animal-receipt')).to_contain_text('19 → 20')
        self.q('#cm-stop-watch').click()
        self.page.evaluate("__F.read_imp_hauling.serial=902")
        self.q('#cm-watch').click()
        expect(self.q('#animal-receipt')).to_contain_text('个体变化')
        self.assertFalse(self.calls())

    def test_shaman_alternate_preview_vs_read_only_occupant(self):
        self.page.evaluate("""()=>{
            const m=__F.get_ground_animal_map;
            m.helpers=[{id:'altar_shaman_mods',serial:919,col:21,row:6}];
            m.sites={shaman:m.terrain};
            __F.preview_ground_animal.species='altar_shaman';
        }""")
        base=dict(kind='boss',single_only=True,policy='event',site_hint='干燥地面',habitat='shaman',area=[0,1,0])
        self.add_profiles(dict(id='altar_shaman',name='圣坛萨满',enabled=True,**base),
            dict(id='altar_shaman_mods',name='祭坛萨满',reason='已有同类',count=1,**base))
        self.select('altar_shaman_mods')
        expect(self.q('.cm-hero-bar')).to_be_visible()
        expect(self.q('#cm-rule')).to_contain_text('#919')
        expect(self.q('[data-review]')).not_to_be_visible()
        self.select('altar_shaman')
        self.q('#cm-shaman').click()
        expect(self.q('[data-animal-mode=many]')).to_be_disabled()
        self.prepare()
        expect(self.q('#animal-receipt')).to_contain_text('另一种萨满')
        self.q('#animal-back').click()
        self.assertFalse(self.calls())

    def test_bound_and_unbound_imps_are_not_substitutes(self):
        self.add_profiles(dict(id='imp',kind='animal',name='小精灵',enabled=True,policy='ordinary'),
                          dict(id='imp_cargo',kind='animal',name='搬运小精灵',enabled=True,single_only=True,policy='event',
                               notice='不分派货单'))
        self.select('imp_cargo')
        self.page.evaluate("__F.preview_ground_animal.species='imp_cargo';__F.spawn_ground_animal.species='imp_cargo'")
        expect(self.q('[data-animal-mode=many]')).to_be_disabled()
        self.prepare()
        expect(self.q('#animal-receipt')).to_contain_text('货单')
        self.q('#animal-submit').click()
        expect(self.q('#animal-receipt')).to_contain_text('未绑定货单')
        self.assertEqual([x['species'] for x in self.calls()],['imp_cargo'])

    def test_hero_routes_use_exact_statue_ids_and_allow_zero_stock(self):
        self.add_profiles(dict(id='hero_scientist',name='科学家',policy='dependent'),
            dict(id='hero_werewolf',name='狼人',policy='dependent'))
        self.page.evaluate("""()=>{
          const items=__F.read_items.items;
          items.push({name_cn:'科学家雕像',name_en:'hero_scientist_satue',qty:0,slot:'0x343450'});
          __F.read_items.slots=items.length;
          __F.read_items.stocked=items.filter(v=>v.qty>0).length;
        }""")
        self.open_inactive("hero_werewolf")
        expect(self.q('.cm-reason code')).to_have_text("hero_werewolf_statue")
        self.q('#animal-search').fill('hero_scientist')
        expect(self.q('.cm-reason code')).to_have_text("hero_scientist_satue")
        self.q('#cm-open-dedicated').click()
        expect(self.q('#main')).to_contain_text('科学家雕像')
        self.assertEqual(self.page.evaluate("designState.itemSearch"),'hero_scientist_satue')
        self.assertFalse(self.page.evaluate("__callArgs.some(x=>x.name==='modify_item_qty')"))
        self.assertEqual(self.calls(),[])

if __name__=="__main__":
    unittest.main()
