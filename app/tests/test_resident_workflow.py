"""运行 python -B app/tests/test_resident_workflow.py -v，仅使用离线页面和模拟 IPC。"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


PID = 123
WORLD = "b" * 64
SPAWN = "spawn_native_dwarf"
BATCH = "set_creature_health_batch"
SELECT = "[data-creature-entry-check]"
ALL = "[data-creature-checkall]"
BULK = '[data-v2="creature-operations"]'
CONFIRM = "[data-live-dwarf-spawn-confirm]"
BACK = '[data-go="creatures"][data-view=""]'


def workflow_data():
    data = fixtures()
    data["connection_status"].update(build=27594712, pid=PID, writable=True)
    for key in ("read_dwarves", "get_creature_list", "get_dwarf_spawn_options", "map_scan"):
        data[key].update(pid=PID, world_session=WORLD)
    data["get_dwarf_spawn_options"].update(
        resident_count=6, generation_supported=True,
        names={"male": [dict(index=7, name="阿尔")],
               "female": [dict(index=0, name="琳"), dict(index=23, name="贝拉")]})
    data[SPAWN].update(address="0x1abc0", name="贝拉")
    pet = dict(address="0x19200", pet_type="imp_pet", explored=True,
               hp=5, hp_max=12, hp_state="verified", map_col=6, map_row=2,
               map_coords_state="verified")
    data["get_pet_houses"] = dict(ok=True, pid=PID, world_session=WORLD,
                                  direct_only=True, pets=[pet], pet_count=1,
                                  houses=[], house_count=0)
    data["get_creature_list"]["pets"] = [pet]
    for i, row in enumerate(data["get_creature_list"]["creatures"]):
        # 保留同类同名行，只有实例、格子和可操作状态不同。
        serial = 8101 + i
        vtable = 0xc93674 if row["category"] == "monster" else 0xc6d76c
        token = f"{int(row['entry'], 16):08x}:{int(row['object'], 16):08x}:{vtable:08x}:{row['id']}:{serial}"
        row.update(vtable=hex(vtable), serial=serial, creature_token=token,
                   col=8 + i, row=3 + i, editable=i not in (2, 3, 6))
        if i == 3:
            row.update(hp=None, col=None, row=None)
    data[BATCH] = dict(ok=True, verified=True, zeros=1, failures=[], pid=PID, world_session=WORLD)
    return data


class ResidentWorkflow(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = workflow_data()
        self.rows = data["get_creature_list"]["creatures"]
        self.errors = []
        self.page = self.browser.new_page(offline=True, viewport={"width": 1600, "height": 1000})
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(3500)
        self.page.on("pageerror", lambda error: self.errors.append(str(error)))
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
        self.loc = self.page.locator
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=creatures")
        expect(self.loc("#dwarf-body [data-dwarf]")).to_have_count(6)
        expect(self.loc('[data-creature-tab="怪物"] small')).to_have_text("4")

    def tearDown(self):
        self.assertEqual(self.errors, [])

    def calls(self, command):
        return self.page.evaluate("name => __callArgs.filter(c=>c.name===name).map(c=>c.args)", command)

    def tab(self, label):
        self.loc(f'[data-creature-tab="{label}"]').click()

    def checked(self, *indices):
        expect(self.loc("#dwarf-selected")).to_have_text(str(len(indices)))
        checked = self.loc(SELECT + ":checked").evaluate_all(
            "boxes => boxes.map(box=>box.dataset.creatureEntryCheck)")
        self.assertEqual(checked, [self.rows[i]["entry"] for i in indices])

    def replace_instance(self, index, serial):
        # 复用原条目、对象地址、类型和格子，只更新 Rust 同步返回的编号和身份串。
        prefix = self.rows[index]["creature_token"].rsplit(":", 1)[0]
        self.page.evaluate("""([index, serial, token]) => {
            Object.assign(__F.get_creature_list.creatures[index], {serial, creature_token: token});
        }""", [index, serial, f"{prefix}:{serial}"])

    def open_spawn(self):
        self.loc('[data-action="spawn-dwarf"]').click()
        expect(self.loc(".dwarf-spawn-dialog")).to_contain_text("当前 6 位居民")
        return self.loc("#dwarf-spawn-gender"), self.loc("#dwarf-spawn-name")

    def test_spawn_gender_name_session_and_single_submission(self):
        gender, name = self.open_spawn()
        expect(gender).to_have_value("random")
        expect(name).to_be_disabled()
        expect(name.locator("option")).to_have_text(["游戏随机分配"])
        gender.select_option("male")
        expect(name.locator("option")).to_have_text(["不指定姓名", "阿尔"])
        name.select_option("7")
        gender.select_option("female")
        expect(name).to_have_value("-1")
        expect(name.locator("option")).to_have_text(["不指定姓名", "琳", "贝拉"])
        name.select_option("23")
        self.page.evaluate("() => { __defer.spawn_native_dwarf = true; }")
        confirm = self.loc(CONFIRM)
        confirm.click()
        self.page.wait_for_function("__pending.spawn_native_dwarf?.length === 1")
        expect(confirm).to_be_disabled()
        expect(gender).to_be_disabled()
        expect(name).to_be_disabled()
        # 在首个请求仍未返回时重发同一点击事件，回执之后再核对队列。
        confirm.dispatch_event("click")
        self.page.evaluate("""() => {
            const list = __F.read_dwarves;
            list.dwarves.push({...list.dwarves[1], index: 6, address: '0x1abc0', name: '贝拉'});
            list.count = list.dwarves.length;
            __defer.spawn_native_dwarf = false;
            __pending.spawn_native_dwarf.shift().resolve(__F.spawn_native_dwarf);
        }""")
        expect(self.loc(".dwarf-spawn-dialog")).to_have_count(0)
        expect(self.loc("#dwarf-body [data-dwarf]")).to_have_count(7)
        expect(self.loc('#dwarf-body tr[aria-selected="true"]')).to_contain_text("贝拉")
        expect(self.loc("#creature-inspector h2")).to_have_text("贝拉")
        self.assertEqual(self.calls(SPAWN), [dict(
            gender="female", name=dict(gender="female", index=23), skills=[],
            expected_pid=PID, expected_world_session=WORLD)])

    def test_spawn_rejects_foreign_pid_then_allows_safe_retry_with_index_zero(self):
        self.page.evaluate("() => { __F.get_dwarf_spawn_options.pid=999; }")
        self.loc('[data-action="spawn-dwarf"]').click()
        expect(self.loc("#toast-root")).to_contain_text("游戏已切换")
        expect(self.loc(".dwarf-spawn-dialog")).to_have_count(0)
        self.assertEqual(self.calls(SPAWN), [])
        self.page.evaluate("""pid => {
            __F.get_dwarf_spawn_options.pid=pid;
            __F.spawn_native_dwarf={ok:false, created:false, retry_safe:true, error:'请重试'};
        }""", PID)
        gender, name = self.open_spawn()
        gender.select_option("female")
        name.select_option("0")
        self.loc(CONFIRM).click()
        expect(self.loc("[data-dwarf-spawn-result]")).to_have_text("请重试")
        expect(self.loc(CONFIRM)).to_be_enabled()
        expect(name).to_have_value("0")
        self.assertEqual(self.calls(SPAWN), [dict(
            gender="female", name=dict(gender="female", index=0), skills=[],
            expected_pid=PID, expected_world_session=WORLD)])
        gender.select_option("male")
        expect(name).to_have_value("-1")
        self.loc(CONFIRM).click()
        self.page.wait_for_function("__calls.filter(k=>k==='spawn_native_dwarf').length===2")
        self.assertEqual(self.calls(SPAWN)[1], dict(
            gender="male", name=None, skills=[], expected_pid=PID, expected_world_session=WORLD))

    def test_queued_spawn_cannot_be_repeated(self):
        gender, name = self.open_spawn()
        gender.select_option("female")
        name.select_option("0")
        gender.select_option("random")
        expect(name).to_have_value("-1")
        expect(name).to_be_disabled()
        self.page.evaluate("""() => {
            __F.spawn_native_dwarf = {ok:false, queued:true, error:'已排队，等待回读'};
        }""")
        self.loc(CONFIRM).click()
        expect(self.loc("[data-dwarf-spawn-result]")).to_have_text("已排队，等待回读")
        expect(self.loc(CONFIRM)).to_be_disabled()
        self.loc(CONFIRM).dispatch_event("click")
        self.loc('.dwarf-spawn-dialog [data-action="close-dialog"]').click()
        expect(self.loc(".dwarf-spawn-dialog")).to_have_count(0)
        self.assertEqual(self.calls(SPAWN), [dict(
            gender="random", name=None, skills=[], expected_pid=PID, expected_world_session=WORLD)])

    def test_pet_tab_and_return_during_pending_read(self):
        self.tab("宠物")
        expect(self.loc(".pet-card")).to_contain_text("5 / 12")
        expect(self.loc("[data-dwarf]")).to_have_count(0)
        self.loc(BACK).click()
        expect(self.loc("[data-dwarf]")).to_have_count(6)
        self.page.evaluate("() => { __defer.get_pet_houses = true; }")
        self.loc('[data-go="creatures"][data-view="pets"]').click()
        self.page.wait_for_function("__pending.get_pet_houses?.length === 1")
        self.loc(BACK).click()
        expect(self.loc('[data-creature-tab="矮人"]')).to_be_visible()
        self.page.evaluate("""() => {
            __defer.get_pet_houses=false;
            __pending.get_pet_houses.shift().resolve(__F.get_pet_houses);
        }""")
        expect(self.loc("#creature-inspector h2")).to_have_text("雅各布")
        expect(self.loc("[data-pet-panel]")).to_have_count(0)
        self.tab("怪物")
        expect(self.loc(SELECT)).to_have_count(4)

    def submit(self, *indices):
        self.checked(*indices)
        self.page.evaluate("n => { __F.set_creature_health_batch.zeros = n; }", len(indices))
        before = self.calls(BATCH)
        self.loc(BULK).click()
        dialog = self.loc("#overlay-root")
        expect(dialog.locator(".detail-key")).to_have_count(len(indices))
        for i in indices:
            expect(dialog).to_contain_text(f"#{self.rows[i]['serial']}")
        self.assertEqual(self.calls(BATCH), before)
        self.loc("[data-confirm-creatures]").click()
        expect(self.loc("#toast-root")).to_contain_text(f"已完成 {len(indices)} 项")
        self.checked()
        fields = ("entry", "object", "vtable", "id", "category", "creature_token")
        selected = [{k: self.rows[i][k] for k in fields} for i in indices]
        self.assertEqual(self.calls(BATCH), before + [dict(pid=PID, world_session=WORLD, creatures=selected)])

    def test_category_search_and_exact_batch_arguments(self):
        self.tab("怪物")
        expect(self.loc(SELECT)).to_have_count(4)
        expect(self.loc(SELECT + ":disabled")).to_have_count(2)
        self.loc(ALL).check()
        self.checked(0, 1)
        search = self.loc("#dwarf-search")
        search.fill("8102")
        expect(self.loc(SELECT)).to_have_count(1)
        self.checked(1)
        search.clear()
        expect(self.loc(SELECT)).to_have_count(4)
        self.submit(1)
        self.loc(ALL).check()
        search.fill("8, 3")
        self.checked(0)
        self.tab("其他")
        expect(search).to_have_value("")
        expect(self.loc(SELECT)).to_have_count(3)
        expect(self.loc(SELECT + ":disabled")).to_have_count(1)
        self.checked()
        self.loc(ALL).check()
        self.submit(4, 5)

    def test_other_rows_after_scroll_mixed_select_all_and_exact_batch(self):
        # One mock screen with ten supplemental entries at the end of the
        # scroll area. Duplicate fish names must still identify individuals.
        names=['ball_fish','fish_yellow','piranha_deep','piranha_deep','fish_red',
               'piranha_deep','piranha_deep','fish_yellow','dwarf_fortress_bow','fish_yellow']
        template=self.rows[4]
        self.rows=self.rows[:4]
        for i in range(115):
            serial=12000+i
            family='sheep' if i<105 else names[i-105]
            entry=hex(0x10000+i*4) if i<105 else f'observed-{family}-{serial}'
            row=dict(template,id=family,name=family,species_id=family,species_name=family,
                serial=serial,hp=27 if family=='dwarf_fortress_bow' else 4.5,editable=True,
                entry=entry,object=f'actor-{serial}',vtable='registry' if i>=105 else '0x123000',
                creature_token=f'actor:{serial}',col=135+i%8,row=30)
            self.rows.append(row)
        self.page.evaluate("rows=>{__F.get_creature_list.creatures=rows}",self.rows)
        self.loc('#main .heading-actions [data-action="refresh"]').first.click()
        self.tab("其他")
        expect(self.loc(SELECT)).to_have_count(115)
        expect(self.loc(SELECT+":disabled")).to_have_count(0)
        self.loc(SELECT).last.check()
        self.loc(SELECT).nth(113).check()
        self.checked(117,118)
        self.loc(ALL).check()
        self.checked(*range(4,119))
        self.loc(SELECT).last.uncheck()
        self.assertTrue(self.loc(ALL).evaluate("e=>e.indeterminate"))
        self.loc(ALL).check()
        self.submit(*range(4,119))

    def test_confirmation_rejects_reused_slot(self):
        self.tab("怪物")
        self.loc(SELECT).first.click()
        self.checked(0)
        self.loc(BULK).click()
        expect(self.loc("#overlay-root")).to_contain_text("#8101")
        self.replace_instance(0, 9901)
        self.loc("[data-confirm-creatures]").click()
        expect(self.loc("#toast-root")).to_contain_text("生物列表或选择已变化")
        self.checked()
        expect(self.loc(BULK)).to_be_disabled()
        expect(self.loc("#creature-inspector")).to_contain_text("#9901")
        self.assertEqual(self.calls(BATCH), [])

    def test_confirmation_aborts_whole_batch_if_one_becomes_uneditable(self):
        self.tab("其他")
        self.loc(ALL).check()
        self.checked(4, 5)
        self.loc(BULK).click()
        self.page.evaluate("() => { __F.get_creature_list.creatures[4].editable=false; }")
        self.loc("[data-confirm-creatures]").click()
        expect(self.loc("#toast-root")).to_contain_text("生物列表或选择已变化")
        expect(self.loc(SELECT).first).to_be_disabled()
        self.checked(5)
        self.assertEqual(self.calls(BATCH), [])
        # 用户重新核对后才允许提交余下的单个目标。
        self.submit(5)

    def test_refresh_drops_replaced_instance_and_missing_token_prevents_batch(self):
        self.tab("怪物")
        self.loc(ALL).check()
        self.checked(0, 1)
        self.replace_instance(0, 9911)
        previous=len(self.calls("get_creature_list"))
        self.loc('#main .heading-actions [data-action="refresh"]').click()
        self.checked(1)
        self.assertEqual(len(self.calls("get_creature_list")),previous+1)
        expect(self.loc("#creature-inspector")).to_contain_text("#9911")
        # 身份串缺失时，即使行上还有编号、地址和生命，也不能提交。
        self.page.evaluate("() => { delete __F.get_creature_list.creatures[1].creature_token; }")
        self.page.evaluate("() => CTWLive.refresh()")
        self.checked()
        self.loc(SELECT).nth(1).click()
        self.loc(BULK).click()
        expect(self.loc("#toast-root")).to_contain_text("当前生物列表缺少本局身份")
        expect(self.loc("[data-confirm-creatures]")).to_have_count(0)
        self.assertEqual(self.calls(BATCH), [])

    def test_other_toolbar_refresh_clears_same_ids_on_new_world(self):
        self.tab("其他")
        self.loc(SELECT).first.click()
        expect(self.loc("#dwarf-selected")).to_have_text("1")
        self.page.evaluate("world => { __F.get_creature_list.world_session=world; }", "d" * 64)
        previous=len(self.calls("get_creature_list"))
        self.loc('#main .heading-actions [data-action="refresh"]').click()
        self.checked()
        self.assertEqual(len(self.calls("get_creature_list")),previous+1)
        self.assertEqual(self.calls(BATCH), [])

    def test_confirmation_rejects_changed_world(self):
        self.tab("其他")
        self.loc(SELECT).first.click()
        self.loc(BULK).click()
        self.page.evaluate("world => { __F.get_creature_list.world_session=world; }", "d" * 64)
        self.loc("[data-confirm-creatures]").click()
        expect(self.loc("#toast-root")).to_contain_text("本局或生物列表已变化")
        self.assertEqual(self.calls(BATCH), [])

    def test_locate_rejects_reused_slot_and_clears_old_selection(self):
        self.tab("其他")
        self.loc(SELECT).first.click()
        self.checked(4)
        expect(self.loc("#creature-inspector")).to_contain_text("#8105")
        self.replace_instance(4, 9905)
        self.loc("[data-locate-creature]").click()
        expect(self.loc("#toast-root")).to_contain_text("生物位置已变化")
        self.assertIn("page=creatures", self.page.url)
        self.checked()
        expect(self.loc("#creature-inspector")).to_contain_text("#9905")
        self.assertEqual(self.calls(BATCH), [])

    def test_locate_uses_fresh_position_and_rejects_foreign_map(self):
        self.tab("怪物")
        self.loc("[data-creature-entry]").nth(3).click()
        expect(self.loc("#creature-inspector")).to_contain_text("未定位")
        expect(self.loc("[data-locate-creature]")).to_have_count(0)
        self.loc("[data-creature-entry]").nth(1).click()
        expect(self.loc("#creature-inspector")).to_contain_text("9, 4")
        self.page.evaluate("world => { __F.map_scan.world_session=world; }", "d" * 64)
        self.loc("[data-locate-creature]").click()
        expect(self.loc("#toast-root")).to_contain_text("本局或地图已变化")
        expect(self.loc(SELECT)).to_have_count(4)
        self.page.evaluate("""world => {
            __F.map_scan.world_session=world;
            Object.assign(__F.get_creature_list.creatures[1], {col: 29, row: 11});
        }""", WORLD)
        self.loc("[data-locate-creature]").click()
        expect(self.loc("#map-selection-details b")).to_have_text("29, 11 · 1 格")
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 29, 11")
        self.assertIn("page=map", self.page.url)
        self.assertEqual(self.calls(BATCH), [])


if __name__ == "__main__":
    unittest.main()
