"""Desktop browser regression. All game operations use in-memory IPC data."""
import json
import unittest
from playwright.sync_api import sync_playwright, expect

from test_live_data import APP, CHROME, INIT, fixtures

WORLD=dict(pid=123,world_session='b'*64)
LEVELS=[1,2,3,4]
FRAME=dict(WORLD,address=512,levels=LEVELS)
NATIVE_GRID=dict(can_grow=True,slot_storage=False,growth_mode="native")
LIMITED_GRID=dict(can_grow=False,slot_storage=False,growth_error="当前版本尚未适配更多材料格。")


class NonMap(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pw=sync_playwright().start()
        cls.addClassCleanup(cls.pw.stop)
        cls.browser=cls.pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data=fixtures()
        data['connection_status'].update(pid=WORLD['pid'],build=27594712,read_only_build=27594712,writable=True)
        for cmd in ('read_gold','read_basics','get_timer_locks','read_time','get_xp_control_state','read_dwarves'):
            data[cmd].update(WORLD)
        data['get_skills']=dict(WORLD,ok=True,expected=FRAME,prod=1,harden=2,mana=3,educ=4)
        self.page=self.browser.new_page(viewport=dict(width=1100,height=680),offline=True)
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4500)
        self.errors=[]
        self.page.on('pageerror',lambda err:self.errors.append(str(err)))
        self.page.add_init_script(INIT.replace('FIXTURE',json.dumps(data,ensure_ascii=False)))
        self.loc=self.page.locator
        self.js=self.page.evaluate
        self.page.goto((APP/'dist/index.html').as_uri()+'?page=basics')
        self.js("()=>CTWLive.refresh()")

    def tearDown(self):
        self.assertEqual(self.errors,[])

    def calls(self,key):
        return self.js("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)",key)

    def output_recipe(self, *, source_amount=4, live_amount=4):
        grid=["", "wood", "", "", "wood", "", "", "", ""]
        item=dict(id="wood",slot=2,name="木头")
        row=dict(id="rice_beer",key="c:0",file="data/recipes.xml",index=0,
          name="啤酒",output="beer",output_count=source_amount,ingredients=[item],file_revision="a"*64,editable=True)
        self.js("v=>Object.assign(__F,v)",dict(
            get_recipe_editor_catalog=dict(ok=True,count=1,recipes=[row],materials=[item]),
            get_recipe_editor_recipe=dict(row,ok=True,grid=grid),
            get_live_recipe_grid=dict(WORLD,ok=True,id="rice_beer",output="beer",output_count=live_amount,grid=grid,
                capacity=2,revision="live2",**NATIVE_GRID),
            save_recipe_grid=dict(WORLD,ok=True,recipe="rice_beer",output="beer",output_count=9,grid=grid,
                capacity=2,revision="live3",readback_ok=True)))
        self.js("()=>{navigate('items','recipes');return CTWLive.refresh()}")
        field=self.loc('#recipe-output-count')
        expect(field).to_have_value(str(live_amount))
        self.yield_grid=grid
        self.yield_row=row
        self.runtime=self.loc('[data-v2="save-runtime-recipe"]')
        self.local=self.loc('[data-v2="sync-recipe-file"]')
        expect(self.runtime).to_be_visible()
        expect(self.local).to_be_visible()
        return field

    def test_output_only_memory_and_source_switch_are_independent(self):
        field=self.output_recipe()
        for n in ("0","-1","1.3","1000001",""):
            field.fill(n)
            expect(self.runtime).to_be_disabled()
            expect(self.local).to_be_disabled()
        field.fill("9")
        expect(self.loc("#recipe-output")).to_contain_text("× 9")
        expect(self.local).to_be_enabled()
        self.runtime.click()
        expect(self.runtime).to_be_enabled()
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[])
        self.assertEqual(self.calls("save_recipe_grid"),[dict(recipe_name="rice_beer",grid=self.yield_grid,
            output_count=9,expected_revision="live2",expected_pid=WORLD["pid"],expected_world_session=WORLD["world_session"])])
        self.loc('[data-recipe-source="file"]').click()
        expect(field).to_have_value("4")
        expect(self.local).to_be_disabled()
        self.loc('[data-recipe-source="live"]').click()
        expect(field).to_have_value("9")
        field.fill("16")
        self.loc('[data-recipe-source="file"]').click()
        self.loc('[data-recipe-source="draft"]').click()
        expect(field).to_have_value("16")
        self.loc('[data-rc-add]').click()
        self.loc('[data-rc-open]').click()
        expect(self.loc("#rc-list")).to_contain_text("4 → 16")

    def test_output_only_local_confirm_and_previous_restore_are_separate(self):
        field=self.output_recipe()
        field.fill("17")
        self.local.click()
        expect(self.loc('#recipe-confirm')).to_contain_text("4 → 17")
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[])
        row=dict(self.yield_row,output_count=17,file_revision="b"*64)
        values=dict(get_recipe_editor_catalog=dict(ok=True,count=1,recipes=[row],materials=row["ingredients"]),
            get_recipe_editor_recipe=dict(row,ok=True,grid=self.yield_grid,previous_grid=self.yield_grid,previous_output_count=4),
            sync_recipe_grid_to_local=dict(ok=True,readback_ok=True,recipe="rice_beer",key="c:0",
                output_count=17,grid=self.yield_grid,file_revision="b"*64))
        self.js("v=>Object.assign(__F,v)",values)
        self.loc('[data-sync-confirm]').click()
        expect(self.loc("#recipe-confirm")).to_have_count(0)
        expect(field).to_have_value("17")
        expect(self.local).to_be_disabled()
        self.assertEqual(self.calls("save_recipe_grid"),[])
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[dict(recipe_name="rice_beer",recipe_key="c:0",
            expected_file_revision="a"*64,grid=self.yield_grid,output_count=17)])
        self.js("()=>Object.assign(__F.get_live_recipe_grid,{output_count:17})")
        self.loc('[data-v2="recipe-catalog"]').click()
        self.loc('[data-recipe-source="previous"]').click()
        expect(field).to_have_value("4")
        expect(self.local).to_be_enabled()
        self.assertEqual(self.calls("save_recipe_grid"),[])

    def test_quantity_readback_mismatch_preserves_draft_and_revision(self):
        field=self.output_recipe()
        field.fill("21")
        self.runtime.click()
        expect(self.runtime).to_be_enabled()
        expect(field).to_have_value("21")
        self.assertEqual(self.calls("save_recipe_grid")[0]["output_count"],21)
        self.js("()=>Object.assign(__F.save_recipe_grid,{output_count:21})")
        self.runtime.click()
        expect(self.runtime).to_be_enabled()
        self.assertEqual(self.calls("save_recipe_grid")[1]["expected_revision"],"live2")
        self.loc('[data-craft-cell="0"]').click()
        self.loc('[data-material-id="wood"]').click()
        expect(self.runtime).to_have_text("仅应用本局")
        expect(self.runtime).to_be_enabled()
        expect(self.loc('#recipe-notice')).to_contain_text("自动")
        expect(self.local).to_be_enabled()
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[])

    def nine_cell_recipe(self, capability=NATIVE_GRID):
        start=["", "wood", "", "", "wood", "", "", "", ""]
        item=dict(id="wood", slot=2, name="木材")
        row=dict(id="ladder",key="base:0",file="data/recipes.xml",index=0,name="木梯",
                 output="ladder",output_count=2,ingredients=[item],file_revision="a"*64,editable=True)
        self.js("v=>Object.assign(__F,v)",dict(
            get_recipe_editor_catalog=dict(ok=True,count=1,recipes=[row],materials=[item]),
            get_recipe_editor_recipe=dict(row,ok=True,grid=start),
            get_live_recipe_grid=dict(WORLD,ok=True,id="ladder",grid=start,capacity=2,output="ladder",
                                      output_count=2,revision="live2",**capability),
            save_recipe_grid=dict(WORLD,ok=True,recipe="ladder",grid=["wood"]*9,capacity=9,
                                  output="ladder",output_count=2,expanded=True,revision="live9",readback_ok=True)))
        self.js("()=>{navigate('items','recipes');return CTWLive.refresh()}")
        expect(self.loc('[data-craft-cell].filled')).to_have_count(2)
        for i,item in enumerate(start):
            if not item:
                self.loc(f'[data-craft-cell="{i}"]').click()
                self.loc('[data-material-id="wood"]').click()
        expect(self.loc('[data-craft-cell].filled')).to_have_count(9)
        button=self.loc('[data-v2="save-runtime-recipe"]')
        expect(button).to_have_text("仅应用本局")
        expect(self.loc('[data-v2="sync-recipe-file"]')).to_contain_text("保存完整配方到本地")
        expect(self.loc('[data-slot-storage],[data-slot-install]')).to_have_count(0)
        self.assertEqual(self.calls("get_slot_storage_status"),[])
        self.assertEqual(self.calls("configure_slot_storage"),[])
        return button

    def test_expand_current_recipe_to_nine_then_reuse_its_capacity(self):
        button=self.nine_cell_recipe()
        field=self.loc('#recipe-output-count')
        field.fill("7")
        self.js("()=>{__F.save_recipe_grid.output_count=7}")
        expect(button).to_be_enabled()
        expect(self.loc('#recipe-notice')).to_contain_text("自动")
        expect(self.loc('#recipe-notice')).to_contain_text("9 格")
        button.click()
        expect(button).to_have_attribute("title","当前预留材料位：9")
        expect(button).to_have_text("仅应用本局")
        expect(self.loc('#recipe-notice')).not_to_contain_text("自动")
        self.assertEqual(self.calls("save_recipe_grid"),[dict(recipe_name="ladder",
            expected_revision="live2",expected_pid=WORLD['pid'],expected_world_session=WORLD['world_session'],
            grid=["wood"]*9,output_count=7)])
        self.loc('[data-recipe-source="file"]').click()
        expect(field).to_have_value("2")
        expect(self.loc('[data-craft-cell].filled')).to_have_count(2)
        self.loc('[data-recipe-source="live"]').click()
        expect(field).to_have_value("7")
        expect(self.loc('[data-craft-cell].filled')).to_have_count(9)
        self.loc('[data-craft-cell="5"]').click()
        self.loc('[data-v2="clear-recipe-cell"]').click()
        self.js("()=>{let r=__F.save_recipe_grid;r.grid[5]='';r.expanded=false;r.revision='live8';}")
        button.click()
        expect(button).to_be_enabled()
        self.assertEqual(self.calls("save_recipe_grid")[1]["expected_revision"],"live9")
        self.assertNotIn("output_count",self.calls("save_recipe_grid")[1])
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[])
        self.assertEqual(self.calls("get_slot_storage_status"),[])
        self.assertEqual(self.calls("configure_slot_storage"),[])

    def test_misreported_expansion_does_not_advance_revision(self):
        field=self.output_recipe()
        field.fill("9")
        self.loc('[data-craft-cell="8"]').click()
        self.loc('[data-material-id="wood"]').click()
        grid=self.yield_grid.copy()
        grid[8]="wood"
        receipt=dict(WORLD,ok=True,readback_ok=True,expanded=True,capacity=9,grid=grid,
                     recipe="rice_beer",output="beer",output_count=9,revision="live9")
        for change in (dict(capacity=3),dict(expanded=False),dict(readback_ok=False),
                       dict(output_count=8),dict(ok=False,error="本局保存失败")):
            self.js("r=>{__F.save_recipe_grid=r}",dict(receipt,**change))
            self.runtime.click()
            expect(self.loc('#shell-error')).to_contain_text("save_recipe_grid")
            expect(self.runtime).to_have_attribute("title","当前预留材料位：2")
            expect(self.loc('[data-craft-cell].filled')).to_have_count(3)
            expect(field).to_have_value("9")
            expect(self.local).to_be_enabled()
            self.assertEqual(self.calls("save_recipe_grid")[-1]["expected_revision"],"live2")
            self.loc('#shell-error button').click()
        self.js("r=>{__F.save_recipe_grid=r}",receipt)
        self.runtime.click()
        expect(self.runtime).to_have_attribute("title","当前预留材料位：9")
        self.assertEqual(self.calls("save_recipe_grid")[-1]["expected_revision"],"live2")
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[])

    def test_unsupported_growth_keeps_local_draft_and_rechecks_capability(self):
        button=self.nine_cell_recipe(LIMITED_GRID)
        notice=self.loc('#recipe-notice')
        field=self.loc('#recipe-output-count')
        field.fill("6")
        expect(button).to_be_disabled()
        expect(notice).to_contain_text(LIMITED_GRID['growth_error'])
        expect(notice).not_to_contain_text("安装")
        expect(notice).not_to_contain_text("自动")
        button.dispatch_event("click")
        self.assertEqual(self.calls("save_recipe_grid"),[])
        self.loc('[data-v2="sync-recipe-file"]').click()
        expect(self.loc('#recipe-confirm')).to_contain_text("2 → 6")
        self.js("()=>{__F.sync_recipe_grid_to_local={ok:false,error:'文件暂不可用'}}")
        self.loc('[data-sync-confirm]').click()
        expect(self.loc('#recipe-confirm')).to_have_count(0)
        self.assertEqual(self.calls('sync_recipe_grid_to_local'),[dict(recipe_name="ladder",
            recipe_key="base:0",expected_file_revision="a"*64,grid=["wood"]*9,output_count=6)])
        expect(self.loc('[data-craft-cell].filled')).to_have_count(9)
        expect(field).to_have_value("6")
        self.js("""v=>{
            Object.assign(__F.get_live_recipe_grid,v);
            delete __F.get_live_recipe_grid.growth_error;
            return CTWLive.refresh();
        }""",NATIVE_GRID)
        expect(button).to_be_enabled()
        expect(notice).to_contain_text("自动")
        expect(field).to_have_value("6")
        expect(self.loc('[data-craft-cell].filled')).to_have_count(9)
        self.loc('[data-v2="clear-recipe-cell"]').click()
        expect(self.loc('[data-craft-cell="8"].filled')).to_have_count(0)
        self.assertEqual(self.calls('save_recipe_grid'),[])
        self.assertEqual(self.calls("configure_slot_storage"),[])

    def test_missing_capability_never_infers_growth_from_build(self):
        self.js("()=>{delete __F.connection_status.build;delete __F.connection_status.read_only_build}")
        button=self.nine_cell_recipe({})
        expect(button).to_be_disabled()
        expect(self.loc('#recipe-notice')).to_contain_text("本局可用 2 格，当前需要 9 格")
        self.js("()=>{__F.get_live_recipe_grid.capacity=null}")
        self.loc('[data-v2="recipe-catalog"]').click()
        expect(self.loc('#recipe-notice')).to_contain_text("格数未核对")
        expect(button).to_be_disabled()
        expect(self.loc('[data-v2="sync-recipe-file"]')).to_be_enabled()
        button.dispatch_event("click")
        self.assertEqual(self.calls("save_recipe_grid"),[])

    def test_recipe_switch_and_refresh_keep_separate_grid_and_quantity_drafts(self):
        field=self.output_recipe()
        first=self.js("()=>[__F.get_recipe_editor_recipe,__F.get_live_recipe_grid]")
        other=dict(self.yield_row,id="ladder",key="c:1",index=1,name="木梯",output="ladder",output_count=2)
        second=[dict(other,ok=True,grid=self.yield_grid),
                dict(first[1],id="ladder",output="ladder",output_count=2,revision="other")]
        field.fill("12")
        self.js("""r=>{
            const catalog=__F.get_recipe_editor_catalog;
            catalog.recipes.push(r);catalog.count++;
            return CTWLive.refresh();
        }""",other)
        expect(field).to_have_value("12")

        def pick(key,data):
            self.js("r=>{[__F.get_recipe_editor_recipe,__F.get_live_recipe_grid]=r}",data)
            self.loc(f'[data-recipe-key="{key}"]').click()

        pick("c:1",second)
        expect(field).to_have_value("2")
        self.loc('[data-craft-cell="8"]').click()
        self.loc('[data-material-id="wood"]').click()
        field.fill("7")
        self.loc('[data-recipe-source="live"]').click()
        expect(field).to_have_value("2")
        pick("c:0",first)
        expect(field).to_have_value("12")
        expect(self.loc('[data-craft-cell].filled')).to_have_count(2)
        pick("c:1",second)
        self.loc('[data-recipe-source="draft"]').click()
        expect(field).to_have_value("7")
        expect(self.loc('[data-craft-cell="8"].filled')).to_have_count(1)
        catalog=self.js("()=>__F.get_recipe_editor_catalog")
        self.js("()=>{__F.get_recipe_editor_catalog={ok:false,error:'目录暂不可用'}}")
        refresh=self.loc('[data-v2="recipe-catalog"]')
        refresh.click()
        expect(self.loc('.recipe-main-head')).to_contain_text("目录暂不可用")
        expect(self.runtime).to_be_disabled()
        self.js("v=>{__F.get_recipe_editor_catalog=v}",catalog)
        refresh.click()
        expect(field).to_have_value("7")
        expect(self.loc('[data-craft-cell="8"].filled')).to_have_count(1)
        field.fill("8")
        self.js("""()=>{__F.save_recipe_grid={...__F.get_live_recipe_grid,recipe:'ladder',
            grid:['','wood','','','wood','','','','wood'],output_count:8,expanded:true,
            capacity:9,revision:'other9',readback_ok:true}}""")
        self.runtime.click()
        expect(self.runtime).to_have_attribute("title","当前预留材料位：9")
        self.assertEqual(self.calls('save_recipe_grid'),[dict(recipe_name="ladder",expected_revision="other",
            expected_pid=WORLD["pid"],expected_world_session=WORLD["world_session"],
            grid=self.yield_grid[:8]+["wood"],output_count=8)])
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[])

    def test_data_page_and_native_skill_drafts_need_no_setup(self):
        self.js("()=>{navigate('tools','data');return CTWLive.refresh()}")
        expect(self.loc('#local-data-status')).to_be_visible()
        expect(self.loc('[data-slot-storage],[data-slot-install],[data-install-change]')).to_have_count(0)
        self.js("""world=>{
            const catalog=[{id:'miner',name:'采矿'},{id:'smith',name:'锻造'},{id:'cook',name:'烹饪'}];
            const native={growth_mode:'native',growth_note:''};
            Object.assign(__F.read_dwarves,{skipped:0,roster_key:'c'.repeat(64)});
            Object.assign(__F.read_dwarf_skills,world,native,{slot_limit:3,slot_capacity:1,
              slot_edit:true,slot_revision:'slots',catalog});
            Object.assign(__F.get_dwarf_spawn_options,world,native,{spawn_skill_limit:3,
              spawn_skills_enabled:true,skills:catalog});
            navigate('creatures');return CTWLive.refresh();
        }""",WORLD)
        self.loc('[data-personal-slots]').click()
        expect(self.loc('[data-slot-value="0"]')).to_have_value("15")
        self.loc('[data-skill-slot="1"]').select_option("smith")
        self.loc('[data-slot-value="1"]').fill("0")
        self.loc('[data-skill-slot="2"]').select_option("cook")
        expect(self.loc('[data-submit-slots]')).to_be_enabled()
        expect(self.loc('[data-slot-feedback]')).to_contain_text("自动增加")
        expect(self.loc('[data-slot-storage],[data-slot-install]')).to_have_count(0)
        self.loc('[data-slot-editor] [data-action="close-dialog"]').click()
        self.loc('[data-action="spawn-dwarf"]').click()
        expect(self.loc('[data-dwarf-spawn-skill]')).to_contain_text("游戏随机")
        for i,skill in enumerate(("cook","miner","smith")):
            self.loc(f'[data-skill-slot="{i}"]').select_option(skill)
        expect(self.loc('[data-live-dwarf-spawn-confirm]')).to_be_enabled()
        expect(self.loc('[data-slot-storage],[data-slot-install]')).to_have_count(0)
        self.loc('.dwarf-spawn-actions [data-action="close-dialog"]').click()
        for command in ("get_slot_storage_status","configure_slot_storage","save_dwarf_personal_skill_slots",
                        "spawn_native_dwarf","save_recipe_grid","sync_recipe_grid_to_local"):
            self.assertEqual(self.calls(command),[],command)

    def test_skill_limit_cannot_disable_native_recipe_growth(self):
        self.js("""world=>{
            Object.assign(__F.read_dwarves,{skipped:0,roster_key:'c'.repeat(64)});
            Object.assign(__F.read_dwarf_skills,world,{slot_limit:1,slot_capacity:1,slot_edit:true,
              slot_revision:'slots',growth_mode:'existing',growth_note:'当前仅支持一项个人技能。',
              catalog:[{id:'miner',name:'采矿'},{id:'smith',name:'锻造'}]});
            navigate('creatures');return CTWLive.refresh();
        }""",WORLD)
        self.loc('[data-personal-slots]').click()
        self.loc('[data-skill-slot="1"]').select_option("smith")
        expect(self.loc('[data-submit-slots]')).to_be_disabled()
        expect(self.loc('[data-slot-feedback]')).to_contain_text("仅支持一项个人技能")
        self.loc('[data-skill-slot="1"]').select_option("")
        self.loc('[data-slot-value="0"]').fill("16")
        expect(self.loc('[data-submit-slots]')).to_be_enabled()
        self.loc('[data-slot-editor] [data-action="close-dialog"]').click()
        button=self.nine_cell_recipe()
        expect(button).to_be_enabled()
        expect(self.loc('#recipe-notice')).to_contain_text("自动")
        expect(self.loc('#recipe-notice')).not_to_contain_text("个人技能")
        button.click()
        expect(button).to_have_attribute("title","当前预留材料位：9")
        self.assertEqual(self.calls("save_recipe_grid"),[dict(recipe_name="ladder",
            expected_revision="live2",expected_pid=WORLD["pid"],expected_world_session=WORLD["world_session"],
            grid=["wood"]*9)])
        self.assertEqual(self.calls("save_dwarf_personal_skill_slots"),[])
        self.assertEqual(self.calls("sync_recipe_grid_to_local"),[])

    def test_live_recipe_capacity_keeps_original_xml_and_alt_actions(self):
        grid = ["wood"] + [""] * 8
        wood = dict(id="wood", slot=1, name="木材")
        row = dict(id="Ladder", key="base:0", file="data/recipes.xml", index=0, name="木梯",
                   output_count=2, ingredients=[wood], file_revision="c" * 64, editable=True)
        self.js("o=>Object.assign(__F,o)", dict(
            get_recipe_editor_catalog=dict(ok=True, count=1, recipes=[row], materials=[wood]),
            get_recipe_editor_recipe=dict(row, ok=True, grid=grid),
            get_live_recipe_grid=dict(WORLD, ok=True, id="ladder", grid=grid,
                                      capacity=1, revision="live-1", **LIMITED_GRID),
            save_recipe_grid=dict(WORLD, ok=True, readback_ok=True, recipe="ladder",
                                  grid=[""] * 9, revision="live-2", capacity=1)))
        self.js("()=>{navigate('items','recipes');return CTWLive.refresh()}")
        save = self.loc('[data-v2="save-runtime-recipe"]')
        expect(self.loc('.recipe-main-head .tag')).to_have_text("本局配方")
        expect(save).to_be_enabled()
        self.loc('[data-craft-cell="8"]').click()
        self.loc('[data-material-id="wood"]').click()
        expect(save).to_be_disabled()
        expect(self.loc('#recipe-notice')).to_contain_text("本局可用 1 格，当前需要 2 格")
        expect(self.loc('[data-rc-add]')).to_be_enabled()
        expect(self.loc('[data-v2="sync-recipe-file"]')).to_be_enabled()
        save.dispatch_event('click')
        self.assertEqual(self.calls('save_recipe_grid'), [])
        self.loc('[data-craft-cell="8"]').click()
        self.loc('[data-v2="clear-recipe-cell"]').click()
        expect(save).to_be_enabled()
        expect(self.loc("#recipe-notice")).to_contain_text("与本地文件一致")
        self.loc('[data-craft-cell="0"]').click()
        self.loc('[data-v2="clear-recipe-cell"]').click()
        save.click()
        expect(save).to_be_enabled()
        self.assertEqual(self.calls('save_recipe_grid'), [dict(recipe_name="Ladder",
            expected_revision="live-1", expected_pid=WORLD['pid'],
            expected_world_session=WORLD['world_session'], grid=[""] * 9)])

    def test_nine_ingredients_survive_local_save_reload_and_previous_grid_selection(self):
        material=dict(id="wood",slot=1,name="木材")
        row=dict(id="ladder",key="base:0",file="data/recipes.xml",index=0,name="木梯",
                 output_count=2,ingredients=[material],file_revision="a"*64,editable=True)
        initial=["wood"]*2+[""]*7
        expanded=["wood"]*9
        catalog=dict(ok=True,count=1,recipes=[row],materials=[material])
        self.js("v=>Object.assign(__F,v)",dict(
            get_recipe_editor_catalog=catalog,
            get_recipe_editor_recipe=dict(row,ok=True,grid=initial),
            get_live_recipe_grid=dict(WORLD,ok=True,id="ladder",grid=initial,capacity=2,
                                      revision="r1",**LIMITED_GRID)))
        self.js("()=>{navigate('items','recipes');return CTWLive.refresh()}")
        expect(self.loc('[data-craft-cell].filled')).to_have_count(2)
        for cell in range(2,9):
            self.loc(f'[data-craft-cell="{cell}"]').click()
            self.loc('[data-material-id="wood"]').click()
        expect(self.loc('[data-craft-cell].filled')).to_have_count(9)
        sync=self.loc('[data-v2="sync-recipe-file"]')
        expect(sync).to_contain_text("保存完整配方到本地")
        sync.click()
        expect(self.loc("#recipe-confirm")).to_contain_text("第 9 格")
        new_row=dict(row,file_revision="b"*64)
        self.js("v=>Object.assign(__F,v)",dict(
            get_recipe_editor_catalog=dict(catalog,recipes=[new_row]),
            get_recipe_editor_recipe=dict(new_row,ok=True,grid=expanded,previous_grid=initial),
            sync_recipe_grid_to_local=dict(ok=True,readback_ok=True,file_revision="b"*64,
                key="base:0",recipe="ladder",grid=expanded)))
        self.loc('[data-sync-confirm]').click()
        expect(self.loc('#recipe-notice')).to_contain_text("文件已保存")
        self.assertEqual(self.calls("sync_recipe_grid_to_local")[0]["grid"],expanded)
        self.assertEqual(self.calls("save_recipe_grid"),[])
        self.loc('[data-v2="recipe-catalog"]').click()
        expect(self.loc('#recipe-notice')).to_contain_text("文件已保存")
        expect(self.loc('[data-craft-cell].filled')).to_have_count(9)
        self.loc('[data-recipe-source="live"]').click()
        expect(self.loc('[data-craft-cell].filled')).to_have_count(2)
        self.loc('[data-recipe-source="file"]').click()
        expect(self.loc('[data-craft-cell].filled')).to_have_count(9)
        self.loc('[data-craft-cell="5"]').click()
        self.loc('[data-v2="clear-recipe-cell"]').click()
        self.loc('[data-recipe-source="live"]').click()
        self.loc('[data-recipe-source="draft"]').click()
        expect(self.loc('[data-craft-cell].filled')).to_have_count(8)
        # If the reloaded game adopts the edited file, the previous two-slot
        # layout is still available as an explicit draft, never auto-written.
        self.js("grid=>Object.assign(__F.get_live_recipe_grid,{grid,capacity:9,revision:'r2'})",expanded)
        self.loc('[data-v2="recipe-catalog"]').click()
        expect(self.loc('#recipe-notice')).to_contain_text("已核对本局")
        self.loc('[data-recipe-source="draft"]').click()
        expect(self.loc('[data-craft-cell].filled')).to_have_count(8)
        self.loc('[data-recipe-source="previous"]').click()
        expect(self.loc('[data-craft-cell].filled')).to_have_count(2)
        self.assertEqual(len(self.calls("sync_recipe_grid_to_local")),1)
        self.assertEqual(self.calls("save_recipe_grid"),[])

    def open_skills(self):
        self.js("()=>{navigate('items','tech');return CTWLive.refresh()}")
        self.loc('[data-v2="edit-skills"]').click()
        expect(self.loc('#skill-prod')).to_have_value('1')
        expect(self.loc('[data-library-fields]')).to_contain_text('硬化')
        self.apply=self.loc('[data-action="confirm-skills"],[data-v2="confirm-skills"]').first

    def test_library_current_values_verified_before_closing(self):
        self.open_skills()
        self.loc('#skill-prod').fill('2.5')
        self.apply.click()
        self.assertEqual(self.calls('apply_skill_targets'),[])
        self.loc('#skill-prod').fill('15')
        self.js("()=>{__defer.apply_skill_targets=true}")
        self.apply.evaluate("el=>{el.click();el.click()}")
        self.page.wait_for_function("()=>__pending.apply_skill_targets?.length===1")
        self.assertEqual(self.calls('apply_skill_targets'),[dict(expected=FRAME,prod=15,harden=2,mana=3,educ=4)])
        expect(self.loc('[data-native-skill-upgrade="craft"]')).to_be_disabled()
        self.js("r=>__pending.apply_skill_targets.shift().resolve(r)",
                dict(WORLD,ok=True,verified=True,levels=[1,2,3,4]))
        expect(self.loc('[data-library-feedback]')).to_contain_text('读回')
        self.js("r=>{__defer.apply_skill_targets=false;__F.apply_skill_targets=r}",
                dict(WORLD,ok=True,verified=True,levels=[15,2,3,4]))
        self.apply.click()
        expect(self.loc('[data-library-fields]')).to_have_count(0)
        self.assertEqual(len(self.calls('apply_skill_targets')),2)

    def test_one_level_preserves_others_and_wrong_world_rejected(self):
        self.open_skills()
        self.js('r=>__F.native_skill_upgrade=r',dict(WORLD,world_session='c'*64,ok=True,verified=True,levels=[1,2,4,4]))
        one=self.loc('[data-native-skill-upgrade="mana"]')
        one.click()
        expect(self.loc('[data-library-feedback]')).to_contain_text('不符')
        self.js('r=>__F.native_skill_upgrade=r',dict(WORLD,ok=True,verified=True,levels=[1,2,4,4]))
        one.click()
        expect(self.loc('[data-library-fields]')).to_have_count(0)
        self.assertEqual(self.calls('native_skill_upgrade'),[dict(skill_key='mana',expected=FRAME)]*2)

    def test_shop_search_reaches_final_offer_and_never_treats_empty_as_zero(self):
        rows=[dict(id=f"item_{i:04d}",name=f"商品{i}",price=i+2,pack=3,stock=9,category="材料") for i in range(130)]
        rows[-1].update(name='夜光蜗牛',id='Glow_Snail')
        self.js("r=>{__F.get_procurement_catalog=r}",dict(WORLD,ok=True,total=len(rows),rows=rows,gold=300))
        self.js("()=>{navigate('items','shop');return CTWLive.refresh()}")
        item=self.loc('#shop-entry-id')
        expect(self.loc('[data-shop-product]')).to_have_count(50)
        expect(self.loc('#shop-entry-name')).to_have_count(0)
        search=self.loc('#shop-filter')
        for key in ['蜗牛','glow_snaIL']:
            search.fill(key)
            expect(item).to_have_text("Glow_Snail")
        price=self.loc('#shop-entry-price')
        qty=self.loc('#shop-entry-qty')
        submit=self.loc('[data-live-shop-entry-save]')
        expect(price).to_have_value("131")
        qty.fill("")
        submit.click()
        expect(self.loc('#shop-entry-status')).to_contain_text('有效')
        self.assertFalse(self.calls('modify_shop_entry'))
        qty.fill('4')
        price.fill('12')
        before=dict(price=131,qty=3)
        self.js("()=>{__defer.modify_shop_entry=true}")
        submit.evaluate("b=>{b.click();b.click()}")
        self.page.wait_for_function("()=>__pending.modify_shop_entry?.length===1")
        self.assertEqual(self.calls('modify_shop_entry'),[dict(name_en='Glow_Snail',price=12,qty=4,expected=dict(WORLD,**before))])
        receipt=dict(WORLD,ok=True,verified=True,before=before,id='glow_snail',after=dict(price=12,qty=3))
        self.js("r=>__pending.modify_shop_entry.shift().resolve(r)",receipt)
        expect(self.loc('#shop-entry-status')).to_contain_text("不符")
        receipt['after']['qty']=4
        self.js("""r=>{__defer.modify_shop_entry=false;__F.modify_shop_entry=r;
            Object.assign(__F.get_procurement_catalog.rows.at(-1),{price:r.after.price,pack:r.after.qty})}""",receipt)
        submit.click()
        expect(item).to_have_text("Glow_Snail")
        expect(self.loc('#shop-entry-info')).to_contain_text('12 G / 4 个')
        expect(self.loc('#toast-root')).to_contain_text('12 G')
        self.assertEqual(len(self.calls('modify_shop_entry')),2)

    def test_gold_draft_scoped_to_world_and_displayed_balance(self):
        self.js("""()=>{
            __F.read_basics.gold=18;
            __F.get_gold_economy_state.current=222;
            Object.assign(__F.get_gold_economy_state,{pid:123,world_session:'b'.repeat(64)});
            navigate('basics','rules');return CTWLive.refresh();
        }""")
        direct=self.loc('#v2-gold-direct-target')
        submit=self.loc('[data-v2="apply-gold-direct"]')
        expect(self.loc('#gold-rule-current')).to_have_text("18")
        direct.fill('9988')
        self.js("()=>CTWLive.refresh()")
        expect(direct).to_have_value("9988")
        self.js("""()=>{
            for (const k of ['read_basics','get_timer_locks','read_time','get_xp_control_state'])
              __F[k].world_session='d'.repeat(64);
            return CTWLive.refresh();
        }""")
        expect(direct).to_have_value('')
        submit.click()
        self.assertEqual(self.calls("gold_apply_operation"),[])
        direct.fill('9999')
        self.js("()=>{__F.read_basics.gold=19;return CTWLive.refresh()}")
        expect(direct).to_have_value('')
        expect(self.loc('#gold-rule-current')).to_have_text("19")
        self.js("()=>{__F.gold_apply_operation={pid:123,world_session:'d'.repeat(64),before:19,after:101,ok:true}}")
        direct.fill('101')
        submit.click()
        self.assertEqual(self.calls('gold_apply_operation'),[dict(pid=123,world_session='d'*64,operation='set',value=101,expected=19)])

    def test_only_existing_mana_reserve_can_be_stopped(self):
        self.js("""()=>{
            __F.get_timer_locks.mana_reserve={enabled:true,low_percent:20,restore_percent:70};
            __defer.set_mana_reserve_rule=true;
            navigate('basics','rules');return CTWLive.refresh();
        }""")
        stop=self.loc('[data-cancel-old-reserve]')
        lock=self.loc('[aria-label="锁定当前法力"]')
        expect(stop).to_be_visible()
        expect(lock).to_be_disabled()
        self.assertEqual(self.calls("set_mana_reserve_rule"),[])
        stop.click()
        self.page.wait_for_function("()=>__pending.set_mana_reserve_rule?.length===1")
        self.assertEqual(self.calls("set_mana_reserve_rule"),[dict(WORLD,enabled=False)])
        self.js("""r=>{
            __F.get_timer_locks.mana_reserve.enabled=false;
            __pending.set_mana_reserve_rule.shift().resolve(r);
        }""",dict(WORLD,ok=True,enabled=False))
        expect(stop).to_have_count(0)
        expect(lock).to_be_enabled()
        self.assertEqual(self.loc('[data-v2="apply-reserve"]').count(),0)

    def test_status_normalizer_only_visits_changed_fragments_and_restores_aria(self):
        self.js("""()=>{
          const host=document.createElement('div');host.id='nm-check';document.body.append(host);
          const old=document.createTreeWalker.bind(document);
          window.fullPageWalks=0;
          document.createTreeWalker=(root,...args)=>{
            if(root===document.body)window.fullPageWalks++;return old(root,...args);
          };
          host.innerHTML='<span aria-busy="false">正在读取本局</span><code>加载中/目录</code><b>正在读取失败，请检查</b>';
        }""")
        status=self.loc('#nm-check span')
        expect(status).to_have_text('加载中...')
        expect(status).to_have_attribute('aria-busy','true')
        expect(self.loc('#nm-check code')).to_have_text('加载中/目录')
        expect(self.loc('#nm-check b')).to_contain_text('失败')
        status.evaluate("s=>s.firstChild.nodeValue='已读取 8 项'")
        expect(status).to_have_attribute('aria-busy','false')
        self.assertFalse(status.evaluate("s=>s.classList.contains('ctw-loading-text')"))
        self.js("""async()=>{for(let i=0;i<12;i++){
            document.querySelector('#time-clock').textContent='08:'+i;
            await new Promise(requestAnimationFrame)
        }}""")
        self.assertEqual(self.js('fullPageWalks'),0)

if __name__=='__main__':
    unittest.main()
