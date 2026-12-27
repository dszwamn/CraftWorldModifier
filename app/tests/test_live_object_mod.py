"""使用本地 dist 和替身 IPC 核对特殊实体页。运行 python -B -X utf8 app/tests/test_live_object_mod.py -v"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


BUILD = 27594712
WORLD = dict(pid=789, signature="map-a", world_session="b"*64)
EGG = dict(id="dragon_egg", col=6, row=8, address="0x10001", serial=71, removable=True,
           registered=True, item_id="dragon_egg")
EXPECTED = {"expected_"+k: v for k, v in WORLD.items()}
CATALOG = "get_special_entity_catalog"
SCAN = "scan_map_world_objects"
SPAWN = "spawn_special_entity"
BATCH = "spawn_special_entity_batch"
PREVIEW = "preview_object_selection"
APPLY = "apply_object_selection"
TOGGLE = "#entity-tools [data-map-write-toggle]"
CREATE = '[data-entity-create="dragon_egg"]'
RUN = "[data-live-entity-run]"
ACK = "[data-entity-ack]"
LONG = "large_crystal_of_the_main_hall"
BARREL = "exploding_barrel"
TRAP = "iron_trap"
PYRAMID = "pyramid_spawner"
RISK = "可能关联任务或关卡机关，放置不会同步任务进度。"


def catalog(ready=True):
    placement = dict(ready=ready, message="开启地图编辑后即可选点生成" if ready else "当前版本的对象生成入口不匹配")

    def kind(name, key, count):
        return dict(id=key, name=name, category="特殊", supported=True, live_count=count,
                    live_spawn=ready, live_remove=bool(count), batch_allowed=True, available=True)
    return dict(WORLD, ok=True, build=BUILD, live_scan_ok=True, placement=placement,
                occupied_cells=[[6, 8], [13, 8]],
                rows=[kind("龙蛋", "dragon_egg", 1), kind("卷轴宝箱", "scroll_chest", 0),
                      kind("主传送门", "portal", 1)])


def scan(egg=EGG):
    portal = dict(id="portal", address="0x20000", col=13, row=8, serial=None, removable=False)
    return dict(WORLD, ok=True, build=BUILD, state="verified", precise=False, transient_failures=0,
                count=2, entities=[egg, portal])


def extended_catalog():
    """A mixed world served exclusively by the in-page IPC fixture."""
    data, snapshot = catalog(), scan()
    data["rows"] = []
    snapshot["entities"] = [dict(EGG)]

    def add(key, name, group, **changes):
        row = dict(id=key, name=name, group=group, category="特殊", supported=True,
                   live_type=True, available=True, live_spawn=True, live_copy=True,
                   live_remove=True, batch_allowed=True, single_only=False,
                   can_fall=False, breaks_on_fall=False, disabled_reason="", warning="", note="")
        row.update(changes)
        data["rows"].append(row)

    add("dragon_egg", "龙蛋", "巢穴与孵化", can_fall=True)
    add(LONG, "大厅大型水晶", "装饰与水晶", category="特殊装饰", warning=RISK)
    add(BARREL, "爆炸桶", "陷阱与爆炸桶", category="交互装置", warning="爆炸可能伤及附近生物。")
    add(TRAP, "铁制陷阱", "陷阱与爆炸桶", category="交互装置", can_fall=True, breaks_on_fall=True,
        warning="会捕获或伤害生物。", note="下落会损坏，请选下方有支撑的空格。")
    for key, name, group in [("home", "主仓库", "建筑与据点"), ("portal", "主传送门", "门与传送门")]:
        add(key, name, group, live_spawn=False, live_remove=False, live_copy=False, single_only=True,
            batch_allowed=False, disabled_reason=f"本局已有{name}，仅可定位。")
    add(PYRAMID, "金字塔生成器", "任务与事件", single_only=True, batch_allowed=False, live_copy=False,
        warning="会持续产生大量敌人。")
    add("snow_globe", "雪景球", "装饰与水晶", live_copy=False, live_remove=False)
    add("beetle_nest", "甲虫巢", "巢穴与孵化", available=False, live_spawn=False, live_copy=False,
        live_remove=False, disabled_reason="本局没有加载此对象定义。")
    add("boost_chest", "增益宝箱", "宝箱与容器", live_remove=False)
    # Name overlaps the primary portal. Only the ID can select a specific type.
    add("static_portal", "静态主传送门", "门与传送门", live_type=False, live_spawn=False,
        live_copy=False, live_remove=False, disabled_reason="尚未接入当前版本。")
    for serial, (key, x, y, removable) in enumerate([
            (LONG, 12, 10, True), (BARREL, 14, 9, True), (TRAP, 10, 9, True),
            ("home", 16, 5, False), ("portal", 22, 9, False), (PYRAMID, 19, 12, True),
            ("snow_globe", 28, 3, False), (LONG, 24, 4, False), ("static_portal", 31, 2, False)], 72):
        snapshot["entities"].append(dict(EGG, id=key, item_id=key, col=x, row=y,
                                         removable=removable, serial=serial, address=hex(0x20000+serial)))
    snapshot["count"] = len(snapshot["entities"])
    data["occupied_cells"] = [[o["col"], o["row"]] for o in snapshot["entities"]]
    for row in data["rows"]:
        row["live_count"] = sum(o["id"] == row["id"] for o in snapshot["entities"])
    return data, snapshot


def created(serial=101, col=3, row=4, key="dragon_egg"):
    return dict(WORLD, ok=True, created=True, state="verified",
                entity=dict(id=key, item_id=key, registered=True, col=col, row=row,
                            address=hex(0x80000+serial), serial=serial))


def review(copy=False):
    action = dict(kind="copy", left=1, top=1) if copy else dict(kind="remove")
    return dict(WORLD, ok=True, read_only=True, executed=False, can_apply=True, key="selection",
                action=action, area=dict(left=0, top=0, right=39, bottom=19),
                source=[dict(id="dragon_egg", col=6, row=8)], shared=[], before=2,
                inside=1, outside=0, after=3 if copy else 1,
                copies=[dict(id="dragon_egg", col=1, row=1)] if copy else [])


class LiveObjects(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def open(self, data, build=BUILD):
        f = fixtures()
        f["connection_status"].update(connected=True, pid=WORLD["pid"], build=build, writable=True)
        f["map_scan"].update(WORLD)
        f["set_map_write_enabled"].update(WORLD)
        f["map_scan"].update(front=[9 if i==7*40+7 else 65535 for i in range(800)],water=[0]*800)
        f.update({CATALOG: data, SCAN: scan(), SPAWN: created(), PREVIEW: review()})
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1280, height=760))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4000)
        self.errors = []
        self.page.on("pageerror", lambda e: self.errors.append(str(e)))
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
        self.loc = self.page.locator
        self.page.goto((APP/"dist/index.html").as_uri()+"?page=map&view=entities")
        expect(self.loc("#entity-grid .entity-card")).to_have_count(len(data["rows"]))
        self.assertEqual(self.page.evaluate("window.__CTW_LIVE_VERSION"), "2.1.0")
        self.assertFalse(self.calls("set_map_write_enabled"))
        self.assertFalse(self.loc("[data-install-object-mod],[data-entity-prepare],[data-entity-locate]").count())

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.page.evaluate("window.__CTW_ERRORS||[]"), [])
        self.assertFalse(self.calls("install_object_mod"))

    def calls(self, name):
        return self.page.evaluate("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args??null)", name)

    def update(self, name, data):
        self.page.evaluate("([k,v])=>{__F[k]=v}", [name, data])

    def enable(self):
        self.loc(TOGGLE).click()
        expect(self.loc(TOGGLE)).to_have_attribute("aria-checked", "true")
        self.assertEqual(self.calls("set_map_write_enabled"), [dict(enabled=True, **EXPECTED)])

    def select(self):
        self.loc('[data-object-type="dragon_egg"]').click()
        expect(self.loc(".object-groups details")).to_have_attribute("open", "")
        expect(self.loc("[data-object-focus]")).to_contain_text("#71")
        self.loc("[data-object-pick]").check()

    def extended(self, manage=False):
        data, snapshot = extended_catalog()
        self.open(data)
        self.update(SCAN, snapshot)
        self.enable()
        if manage:
            self.loc("[data-object-manage]").click()
            expect(self.loc("[data-object-focus]")).to_have_count(snapshot["count"]-1)
        return data, snapshot

    def test_extended_catalog_filters_small_window_and_exact_type(self):
        self.extended()
        self.page.set_viewport_size(dict(width=930, height=530))
        cards = self.loc("#entity-grid [data-entity-card]")
        ids = lambda: set(cards.evaluate_all("a=>a.map(n=>n.dataset.entityCard)"))
        self.loc('[data-entity-scope="available"]').click()
        self.assertEqual(ids(), {"dragon_egg", LONG, BARREL, TRAP, PYRAMID, "snow_globe", "boost_chest"})
        self.loc('[data-entity-group]').select_option("陷阱与爆炸桶")
        self.assertEqual(ids(), {TRAP, BARREL})
        self.loc('[data-entity-category="交互装置"]').click()
        self.loc("#entity-filter").fill("IRON_TRAP")
        self.assertEqual(ids(), {TRAP})
        self.loc("#entity-filter").fill("")
        self.loc('[data-entity-category=""]').click()
        self.loc("[data-entity-group]").select_option("")
        self.loc('[data-entity-scope="existing"]').click()
        self.assertEqual(ids(), {"dragon_egg", LONG, BARREL, TRAP, "home", "portal", PYRAMID,
                                 "snow_globe", "static_portal"})
        self.loc('[data-entity-scope="all"]').click()
        expect(self.loc('[data-entity-card="beetle_nest"]')).to_contain_text("没有加载此对象定义")
        expect(self.loc('[data-entity-card="static_portal"]')).to_contain_text("尚未接入")
        for key in ("home", "portal"):
            card = self.loc(f'[data-entity-card="{key}"]')
            expect(card).to_contain_text("本局已有")
            expect(card).not_to_contain_text("未载入")
            expect(card.locator("[data-entity-create],[data-entity-batch]")).to_have_count(0)
            expect(card.locator("[data-object-type]")).to_contain_text("定位")
        self.assertTrue(cards.evaluate_all("""a=>a.every(n=>n.scrollWidth<=n.clientWidth+1 &&
            [...n.querySelectorAll('button')].every(b=>b.scrollHeight<=b.clientHeight+1))"""))
        self.loc('[data-object-type="portal"]').click()
        expect(self.loc("[data-object-kind]")).to_have_value("portal")
        expect(self.loc("[data-object-focus]")).to_have_count(1)
        expect(self.loc("[data-object-focus]")).to_contain_text("#76")
        expect(self.loc("[data-object-copy-one],[data-object-remove-one]")).to_have_count(0)
        self.loc("[data-object-kind]").select_option(LONG)
        expect(self.loc("[data-object-focus]")).to_have_count(2)
        expect(self.loc(".object-groups summary")).to_contain_text("大厅大型水晶")
        self.loc("[data-object-search]").fill("#79")
        expect(self.loc("[data-object-copy-one]")).to_have_count(1)
        expect(self.loc("[data-object-remove-one]")).to_have_count(0)
        expect(self.loc(".object-pair")).to_contain_text("受保护")
        self.loc("[data-object-focus]").click()
        expect(self.loc("#coordinate-text")).to_contain_text("24, 4")
        self.assertFalse(self.calls(SPAWN) or self.calls(BATCH) or self.calls(APPLY))

    def test_warning_requires_new_acknowledgement_after_edit_and_recheck(self):
        data, _ = self.extended()
        self.loc(f'[data-entity-create="{LONG}"]').click()
        expect(self.loc("[data-entity-warning]")).to_contain_text(RISK)
        self.click_point(7, 1)
        expect(self.loc("[data-placement-note]")).not_to_contain_text("下落")
        expect(self.loc("[data-placement-ground]")).to_be_hidden()
        expect(self.loc(RUN)).to_be_disabled()
        self.loc(ACK).check()
        expect(self.loc(RUN)).to_be_enabled()
        self.click_point(7, 2)
        expect(self.loc(ACK)).not_to_be_checked()
        expect(self.loc(RUN)).to_be_disabled()
        self.loc(ACK).check()
        next(row for row in data["rows"] if row["id"] == LONG)["warning"] = "风险提示有更新"
        self.update(CATALOG, data)
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("未提交")
        self.assertFalse(self.calls(SPAWN))

    def test_fixed_long_id_free_batch_has_no_false_shared_landing(self):
        self.extended()
        self.loc(f'[data-entity-batch="{LONG}"]').click()
        expect(self.loc("[data-entity-warning]")).to_contain_text(RISK)
        self.click_point(7, 1)
        self.loc(ACK).check()
        self.click_point(7, 5)
        expect(self.loc("[data-placement-note]")).to_contain_text("已选 2 个落点")
        expect(self.loc("[data-placement-note]")).not_to_contain_text("下落")
        expect(self.loc("[data-batch-ground]")).to_be_disabled()
        expect(self.loc(RUN)).to_be_disabled()
        self.loc(ACK).check()
        self.assert_request([(7, 1), (7, 5)], LONG)

    def test_single_only_prohibits_batch_even_when_called_directly(self):
        data, _ = extended_catalog()
        for row in data["rows"]:
            if row["single_only"]:
                row.update(batch_allowed=True, available=True, live_spawn=True, live_copy=True)
        self.open(data)
        self.enable()
        for key in ("home", "portal", PYRAMID):
            expect(self.loc(f'[data-entity-batch="{key}"]')).to_have_count(0)
            self.page.evaluate("id=>CTWLive.openEntitySpawn(id,true)", key)
            expect(self.loc(RUN)).to_have_count(0)
        self.loc(f'[data-entity-create="{PYRAMID}"]').click()
        expect(self.loc("[data-entity-warning]")).to_contain_text("持续产生")
        self.click_point(3, 4)
        expect(self.loc(RUN)).to_be_disabled()
        self.loc(ACK).check()
        self.update(SPAWN, created(300, 3, 4, PYRAMID))
        self.loc(RUN).evaluate("b=>{b.click();b.click()}")
        expect(self.loc("#entity-result")).to_contain_text("#300")
        self.assertEqual(self.calls(SPAWN), [dict(EXPECTED, entity_id=PYRAMID, col=3, row=4)])
        self.assertFalse(self.calls(BATCH))

    def test_trap_requires_immediate_support_in_single_batch_and_copy(self):
        self.extended()
        for attr in ("create", "batch"):
            self.loc(f'[data-entity-{attr}="{TRAP}"]').click()
            self.click_point(7, 2)
            expect(self.loc("[data-placement-note]")).to_contain_text("实心支撑")
            expect(self.loc(RUN)).to_be_disabled()
            # Long pointer hints used to resize the centered dialog and move
            # the map by a row before the click event arrived.
            canvas = self.loc("[data-placement-map]")
            before = canvas.bounding_box()
            canvas.hover(position=self.point_xy(7, 6))
            self.assertEqual(before, canvas.bounding_box())
            self.click_point(7, 6)
            expect(self.loc("#entity-row")).to_have_value("6")
            expect(self.loc("[data-placement-note]")).to_contain_text("下方有前景支撑")
            self.loc(ACK).check()
            expect(self.loc(RUN)).to_be_enabled()
            self.loc('.dialog-head [data-action="close-dialog"]').click()
        self.loc(f'[data-object-type="{TRAP}"]').click()
        self.loc("[data-object-copy-one]").click()
        self.click_point(7, 2)
        expect(self.loc("[data-placement-note]")).to_contain_text("实心支撑")
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        self.click_point(7, 6)
        expect(self.loc("[data-object-preview]")).to_be_enabled()
        self.assertFalse(self.calls(SPAWN) or self.calls(BATCH) or self.calls(APPLY) or self.calls(PREVIEW))

    def test_scroll_chest_air_to_ground_and_checked_position(self):
        self.open(catalog())
        self.enable()
        self.loc('[data-entity-create="scroll_chest"]').click()
        self.loc("#entity-col").fill("7")
        self.loc("#entity-row").fill("2")
        expect(self.loc("[data-placement-ground]")).to_contain_text("7, 6")
        self.loc("[data-placement-ground]").click()
        expect(self.loc("#entity-row")).to_have_value("6")
        self.loc("[data-placement-up]").click()
        expect(self.loc("#entity-row")).to_have_value("5")
        self.loc("[data-placement-down]").click()
        expect(self.loc("#entity-row")).to_have_value("6")
        expect(self.loc("[data-placement-note]")).to_contain_text("支撑")
        self.assertFalse(self.calls(SPAWN))
        self.update(SPAWN, created(202, 7, 6, "scroll_chest"))
        self.loc(RUN).click()
        expect(self.loc("#entity-result")).to_contain_text("卷轴宝箱 · #202 (7, 6)")
        self.assertEqual(self.calls(SPAWN), [dict(EXPECTED, entity_id="scroll_chest", col=7, row=6)])

    def test_real_drop_and_rejection_below_floor(self):
        self.open(catalog())
        self.enable()
        for row in [8, 6]:
            self.loc(CREATE).click()
            self.loc("#entity-col").fill("7")
            self.loc("#entity-row").fill("2")
            self.update(SPAWN,dict(created(203, 7, row),col=7,row=2,landed=True))
            self.loc(RUN).click()
            if row==8:
                expect(self.loc("[data-entity-feedback]")).to_contain_text("勿直接重试")
                expect(self.loc(RUN)).to_be_disabled()
                self.loc('.dialog-head [data-action="close-dialog"]').click()
            else:
                expect(self.loc("#entity-result")).to_contain_text("#203 落至 (7, 6)")
        self.assertEqual(len(self.calls(SPAWN)),2)

    def management(self, more=None):
        data=catalog()
        data["rows"][1].update(live_count=1,live_remove=True)
        self.open(data)
        self.enable()
        snapshot=scan()
        chest=dict(EGG,id="scroll_chest",item_id="scroll_chest",col=12,row=10,serial=72,address="0x10002")
        snapshot["entities"]+=[chest]+(more or [])
        snapshot["count"]=len(snapshot["entities"])
        self.update(SCAN,snapshot)
        self.loc("[data-object-manage]").click()
        expect(self.loc("[data-object-focus]")).to_have_count(2+len(more or []))
        return snapshot

    def manage_plan(self,source,points=None,custom=False,total=3,shared=None):
        plan=review()
        copies=[] if points is None else [dict(id=o["id"],col=p[0],row=p[1]) for o,p in zip(source,points)]
        if copies:
            plan.update(action=dict(kind="copy",left=points[0][0],top=points[0][1]))
        plan.update(before=total,after=total+len(source)*(1 if copies else -1),inside=total-len(source),
                    source=[{k:o[k] for k in ("id","col","row")} for o in source],
                    source_serials=[o["serial"] for o in source],copies=copies,custom_copy=custom,shared=shared or [])
        self.update(PREVIEW,plan)
        return plan

    def select_two(self,individual=False):
        snapshot=self.management()
        self.loc("[data-object-select-visible]").click()
        expect(self.loc("[data-object-selected]")).to_contain_text("2 项")
        self.loc("[data-object-action]").select_option("copy")
        if individual:
            self.loc('[data-copy-layout="individual"]').click()
            expect(self.loc("[data-copy-slot]")).to_have_count(2)
        return snapshot,[snapshot["entities"][i] for i in (0,2)]

    def test_extended_bulk_and_identity_guards(self):
        data, snapshot = self.extended(manage=True)
        select = self.loc("[data-object-select-visible]")
        selected = self.loc("[data-object-pick]:checked")
        select.click()
        expect(selected).to_have_count(4)
        self.loc("[data-object-action]").select_option("copy")
        select.click()
        expect(selected).to_have_count(5)
        for index in (4, 5, 6, 7):
            pair = self.loc(".object-pair").filter(has=self.loc(f'[data-object-pick="{index}"]'))
            expect(pair.locator("[data-object-copy-one]")).to_have_count(0)
            expect(pair.locator("[data-object-pick]")).not_to_be_checked()
        self.loc("[data-object-clear]").click()
        self.loc("[data-object-action]").select_option("remove")
        self.loc('[data-object-pick="6"]').check()
        self.loc('[data-object-pick="1"]').click()
        expect(selected).to_have_count(1)
        expect(self.loc("[data-object-status]")).to_contain_text("仅限单个")
        self.loc("[data-object-clear]").click()
        self.loc("[data-object-kind]").select_option("snow_globe")
        self.loc("[data-object-action]").select_option("copy")
        expect(select).to_be_disabled()
        self.loc("[data-object-kind]").select_option(LONG)
        source = snapshot["entities"][1]
        for change in (dict(registered=False), dict(serial=None), dict(item_id="dragon_egg")):
            snapshot["entities"][1] = dict(source, **change)
            self.update(SCAN, snapshot)
            self.loc("[data-object-refresh]").click()
            expect(self.loc('[data-object-pick="1"]').locator("..")).to_contain_text("登记未确认")
            expect(self.loc('[data-object-one="1"]')).to_have_count(0)
        snapshot["entities"][1] = source
        self.update(SCAN, snapshot)
        next(row for row in data["rows"] if row["id"] == LONG).pop("live_copy")
        self.update(CATALOG, data)
        self.loc("[data-object-refresh]").click()
        expect(self.loc('[data-object-remove-one]')).to_have_count(1)
        expect(self.loc('[data-object-copy-one]')).to_have_count(0)
        self.loc('[data-object-pick="1"]').check()
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        expect(self.loc("[data-object-pick-map]")).to_be_hidden()
        self.assertFalse(self.calls(PREVIEW) or self.calls(APPLY))

    def test_mixed_copy_rejects_static_object_in_fall_path(self):
        self.extended(manage=True)
        for index in (0, 1):
            self.loc(f'[data-object-pick="{index}"]').check()
        self.loc("[data-object-action]").select_option("copy")
        self.loc('[data-copy-layout="individual"]').click()
        self.click_point(7, 1)
        self.click_point(7, 4)
        expect(self.loc("[data-placement-note]")).to_contain_text("下落路径重叠")
        expect(self.loc("[data-copy-slot][data-conflict]")).to_have_count(2)
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        self.click_point(8, 4)
        expect(self.loc("[data-object-preview]")).to_be_enabled()
        self.assertFalse(self.calls(PREVIEW) or self.calls(APPLY))

    def test_mixed_copy_validates_each_source_and_revokes_changed_permissions(self):
        data, snapshot = self.extended(manage=True)
        chosen = [snapshot["entities"][i] for i in (0, 1, 3)]
        for index in (0, 1, 3):
            self.loc(f'[data-object-pick="{index}"]').check()
        self.loc("[data-object-action]").select_option("copy")
        self.loc('[data-copy-layout="individual"]').click()
        expect(self.loc("[data-object-warning]")).to_contain_text(RISK)
        expect(self.loc("[data-object-warning]")).to_contain_text("会捕获或伤害生物")
        self.click_point(2, 3)
        self.click_point(7, 2)
        self.click_point(7, 5)
        expect(self.loc("[data-placement-note]")).to_contain_text("实心支撑")
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        self.click_point(7, 6)
        points = [(2, 3), (7, 2), (7, 6)]
        self.manage_plan(chosen, points, True, total=snapshot["count"])
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("大厅大型水晶")
        self.assertEqual(self.calls(PREVIEW)[0]["copy_points"], [
            dict(source_serial=o["serial"], col=x, row=y) for o, (x, y) in zip(chosen, points)])
        self.loc("[data-object-apply]").click()
        expect(self.loc("[data-object-warning]")).to_be_visible()
        expect(self.loc("[data-object-confirm]")).to_contain_text("复制 3 项")
        next(row for row in data["rows"] if row["id"] == LONG)["live_copy"] = False
        self.update(CATALOG, data)
        self.loc("[data-object-confirm]").click()
        expect(self.loc("[data-object-status]")).to_contain_text("未提交")
        self.assertFalse(self.calls(APPLY))

    def test_extended_delete_by_serial_warns_and_rechecks_instance(self):
        _, snapshot = self.extended(manage=True)
        self.loc("[data-object-search]").fill("#73")
        self.manage_plan([snapshot["entities"][2]], total=snapshot["count"])
        self.loc("[data-object-remove-one]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("#73")
        expect(self.loc("[data-object-warning]")).to_contain_text("爆炸可能伤及附近生物")
        self.loc("[data-object-apply]").click()
        expect(self.loc("[data-object-warning]")).to_be_visible()
        self.loc("[data-object-cancel]").click()
        self.assertFalse(self.calls(APPLY))
        self.loc("[data-object-apply]").click()
        snapshot["entities"][2].update(removable=False)
        self.update(SCAN, snapshot)
        self.loc("[data-object-confirm]").evaluate("b=>{b.click();b.click()}")
        expect(self.loc("[data-object-status]")).to_contain_text("未提交")
        self.assertFalse(self.calls(APPLY))

    def test_selection_loads_late_catalog_before_enabling_actions(self):
        data, _ = self.extended()
        self.loc(f'[data-object-type="{LONG}"]').click()
        self.loc('[data-object-focus="1"]').click()
        expect(self.loc("#coordinate-text")).to_contain_text("12, 10")
        self.update(CATALOG, dict(ok=False, error="目录稍后就绪"))
        self.page.evaluate("async()=>{navigate('map','entities');await CTWLive.refresh()}")
        expect(self.loc("#entity-grid")).to_contain_text("目录稍后就绪")
        self.page.evaluate("k=>{__defer[k]=true}", CATALOG)
        self.loc('[data-v2="selected-entities"]').click()
        self.page.wait_for_function("k=>__pending[k]?.length===1", arg=CATALOG)
        expect(self.loc("[data-object-one]")).to_have_count(0)
        self.page.evaluate("([k,data])=>{__F[k]=data;__defer[k]=false;__pending[k].shift().resolve(data)}",
                           [CATALOG, data])
        expect(self.loc("[data-object-status]")).to_contain_text("1 × 1 格 · 1 类 · 1 个锚点")
        expect(self.loc(".object-groups summary")).to_contain_text("大厅大型水晶")
        expect(self.loc("[data-object-copy-one]")).to_be_visible()
        expect(self.loc("[data-object-remove-one]")).to_be_visible()
        self.assertFalse(self.calls(APPLY) or self.calls(SPAWN) or self.calls(BATCH))

    def test_explicit_denial_never_uses_legacy_fallback(self):
        data = catalog()
        data["rows"][0].update(live_type=False, live_copy=True, note="可生成")
        data["rows"][1].update(live_type=True, live_copy=False, live_spawn=False)
        data["rows"][2].update(name="龙蛋", note="可生成")
        self.open(data)
        self.enable()
        expect(self.loc("[data-entity-create],[data-entity-batch]")).to_have_count(0)
        self.loc('[data-object-type="dragon_egg"]').click()
        expect(self.loc("[data-object-focus]")).to_have_count(1)
        expect(self.loc("[data-object-copy-one],[data-object-remove-one]")).to_have_count(0)
        self.assertFalse(self.calls(APPLY) or self.calls(SPAWN) or self.calls(BATCH))

    def test_management_map_pick_box_add_subtract_and_search(self):
        self.management()
        canvas=self.loc("[data-object-source-map]")
        def pos(x,y):
            rect=canvas.bounding_box()
            return dict(x=(x+.5)*rect["width"]/40,y=(y+.5)*rect["height"]/20)
        canvas.click(position=pos(6,8))
        expect(self.loc('[data-object-pick="0"]')).to_be_checked()
        canvas.click(position=pos(6,8))
        expect(self.loc("[data-object-pick]:checked")).to_have_count(0)
        canvas.drag_to(canvas,source_position=pos(14,12),target_position=pos(2,4))
        expect(self.loc("[data-object-pick]:checked")).to_have_count(2)
        self.page.keyboard.down("Alt")
        canvas.drag_to(canvas,source_position=pos(2,4),target_position=pos(8,10))
        self.page.keyboard.up("Alt")
        expect(self.loc("[data-object-pick]:checked")).to_have_count(1)
        expect(self.loc('[data-object-pick="2"]')).to_be_checked()
        self.loc("[data-object-search]").fill("6，8")
        expect(self.loc("[data-object-focus]")).to_have_count(1)
        expect(self.loc("[data-object-selected]")).to_contain_text("0 项")
        self.loc("[data-object-search]").fill("72")
        expect(self.loc("[data-object-focus]")).to_contain_text("#72")
        self.assertFalse(self.calls(APPLY) or self.calls(PREVIEW))

    def test_same_tile_requires_exact_choice_and_preserves_the_other(self):
        other=dict(EGG,serial=73,address="0x10003")
        self.management([other])
        canvas=self.loc("[data-object-source-map]")
        rect=canvas.bounding_box()
        canvas.click(position=dict(x=rect["width"]*6.5/40,y=rect["height"]*8.5/20))
        expect(self.loc("[data-object-overlap] button")).to_have_count(2)
        expect(self.loc("[data-object-pick]:checked")).to_have_count(0)
        self.loc("[data-object-overlap] button").last.click()
        self.manage_plan([other],total=4,shared=[dict(id="dragon_egg",col=6,row=8)])
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("同格保留 1 项")
        self.assertEqual([p["serial"] for p in self.calls(PREVIEW)[0]["selected"]],[73])
        self.loc("[data-object-apply]").click()
        expect(self.loc("[data-object-confirm]")).to_contain_text("确认删除 1 项")
        self.loc("[data-object-cancel]").click()
        self.assertFalse(self.calls(APPLY))

    def test_management_mixed_group_keeps_relative_offsets(self):
        _,chosen=self.select_two()
        self.click_point(20,5)
        self.manage_plan(chosen,[(20,5),(26,7)])
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("→ (26, 7)")
        self.assertNotIn("copy_points",self.calls(PREVIEW)[0])
        self.loc("[data-object-apply]").click()
        self.loc('[data-object-pick="2"]').uncheck()
        expect(self.loc("[data-object-confirm]")).to_be_hidden()
        expect(self.loc("[data-object-result]")).to_be_hidden()
        self.assertFalse(self.calls(APPLY))

    def test_management_scattered_copy_exact_order_receipt_and_select_new(self):
        self.copy_receipt(False)

    def test_management_copy_again_reselects_only_originals_and_clears_old_points(self):
        self.copy_receipt(True)

    def copy_receipt(self,repeat):
        original,chosen=self.select_two(True)
        self.click_point(23,13)
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        expect(self.loc('[data-copy-slot="1"]')).to_have_attribute("aria-pressed","true")
        self.click_point(0,0)
        self.loc('[data-copy-slot="0"]').click()
        expect(self.loc("[data-object-left]")).to_have_value("23")
        self.click_point(30,11)
        self.loc("[data-copy-undo]").click()
        expect(self.loc("[data-object-left]")).to_have_value("23")
        plan=self.manage_plan(chosen,[(23,13),(0,0)],True)
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("→ (0, 0)")
        expect(self.loc("[data-object-export]")).to_be_hidden()
        requested=self.calls(PREVIEW)[0]
        self.assertEqual(requested["copy_points"],[dict(source_serial=71,col=23,row=13),dict(source_serial=72,col=0,row=0)])
        self.assertEqual(requested["action"],plan["action"])
        self.assertEqual(requested["selected"],[{k:p[k] for k in ("id","address","serial","col","row")} for p in chosen])
        self.loc("[data-object-apply]").click()
        copies=[dict(o,source_serial=chosen[i]["serial"],serial=90+i) for i,o in enumerate(plan["copies"])]
        additions=[dict(chosen[i],**o,address=hex(0x11000+i)) for i,o in enumerate(copies)]
        updated=dict(original,count=5,entities=original["entities"]+additions)
        self.page.evaluate("k=>__defer[k]=true",APPLY)
        self.loc("[data-object-confirm]").evaluate("b=>{b.click();b.click()}")
        self.page.wait_for_function("()=>__pending.apply_object_selection?.length===1")
        self.update(SCAN,updated)
        self.page.evaluate("r=>__pending.apply_object_selection.shift().resolve(r)",
                           dict(WORLD,ok=True,key="selection",action=plan["action"],requested=2,attempted=2,verified=2,objects=copies))
        expect(self.loc("[data-object-status]")).to_contain_text("已复制")
        expect(self.loc(".object-plan .om-last")).to_contain_text("#71 → #90")
        self.assertEqual(self.calls(APPLY),[dict(key="selection",action=plan["action"],count=2)])
        if repeat:
            self.loc("[data-object-repeat-copy]").click()
            expect(self.loc("[data-object-action]")).to_have_value("copy")
            expect(self.loc('[data-object-pick="0"]')).to_be_checked()
            expect(self.loc('[data-object-pick="2"]')).to_be_checked()
            expect(self.loc('[data-object-pick="3"]')).not_to_be_checked()
            expect(self.loc("[data-object-left]")).to_have_value("")
            expect(self.loc("[data-object-top]")).to_have_value("")
            expect(self.loc("[data-object-preview]")).to_be_disabled()
            self.assertEqual(len(self.calls(APPLY)),1)
            return
        self.loc("[data-object-select-new]").click()
        expect(self.loc('[data-object-pick="3"]')).to_be_checked()
        expect(self.loc('[data-object-pick="4"]')).to_be_checked()
        expect(self.loc('[data-object-pick="0"]')).not_to_be_checked()
        self.assertFalse(self.calls(SPAWN) or self.calls(BATCH))

    def test_management_rejects_duplicate_or_shared_landing_and_mismatched_preview(self):
        _,chosen=self.select_two(True)
        self.click_point(7,1)
        self.click_point(7,4)
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        expect(self.loc("[data-placement-note]")).to_contain_text("同一格")
        expect(self.loc("[data-copy-slot][data-conflict]")).to_have_count(2)
        self.loc("[data-copy-clear]").click()
        self.click_point(22,13)
        self.click_point(22,13)
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        self.click_point(3,0)
        plan=self.manage_plan(chosen,[(22,13),(3,0)],True)
        for changed in (dict(source_serials=[72,71]),dict(custom_copy=False),
                        dict(copies=[plan["copies"][0],dict(plan["copies"][1],row=2)])):
            self.update(PREVIEW,dict(plan,**changed))
            self.loc("[data-object-preview]").click()
            expect(self.loc("[data-object-result]")).to_contain_text("不一致")
            expect(self.loc("[data-object-apply]")).to_be_hidden()
        self.assertFalse(self.calls(APPLY))

    def test_management_removal_rechecks_every_serial_before_applying(self):
        snapshot=self.management()
        self.loc("[data-object-select-visible]").click()
        self.manage_plan([snapshot["entities"][i] for i in (0,2)])
        self.loc("[data-object-preview]").click()
        self.loc("[data-object-apply]").click()
        snapshot["entities"][2].update(removable=False)
        self.update(SCAN,snapshot)
        self.loc("[data-object-confirm]").click()
        expect(self.loc("[data-object-status]")).to_contain_text("未提交")
        self.assertFalse(self.calls(APPLY))

    def test_management_partial_removal_keeps_verified_rows_and_stops(self):
        snapshot=self.management()
        self.loc("[data-object-select-visible]").click()
        plan=self.manage_plan([snapshot["entities"][i] for i in (0,2)])
        self.loc("[data-object-preview]").click()
        self.loc("[data-object-apply]").click()
        self.update(APPLY,dict(WORLD,ok=False,key="selection",action=plan["action"],requested=2,attempted=2,
            verified=1,error="第 2 项未确认",objects=[dict(plan["source"][0],serial=71)]))
        self.loc("[data-object-confirm]").evaluate("b=>{b.click();b.click()}")
        expect(self.loc("[data-object-status]")).to_contain_text("1 / 2")
        expect(self.loc(".om-interruption")).to_contain_text("#71")
        expect(self.loc(".om-interruption")).not_to_contain_text("#72")
        expect(self.loc("[data-object-apply]")).to_be_hidden()
        self.assertEqual(len(self.calls(APPLY)),1)
        self.loc("[data-object-refresh]").click()
        expect(self.loc(".om-interruption")).to_be_hidden()
        expect(self.loc("[data-object-selected]")).to_contain_text("0 项")

    def test_management_full_selection_respects_current_eligibility_and_limit(self):
        more=[dict(EGG,serial=200+i,address=hex(0x20011+i),col=i,row=18) for i in range(31)]
        self.management(more)
        expect(self.loc("[data-object-select-visible]")).to_be_disabled()
        self.loc("[data-object-search]").fill("龙蛋")
        self.loc("[data-object-select-visible]").click()
        expect(self.loc("[data-object-selected]")).to_contain_text("32 项")
        self.loc("[data-object-search]").fill("")
        self.loc('[data-object-pick="2"]').click()
        expect(self.loc('[data-object-pick="2"]')).not_to_be_checked()
        expect(self.loc("[data-object-pick]:checked")).to_have_count(32)
        self.loc("[data-object-search]").fill("#72")
        expect(self.loc("[data-object-selected]")).to_contain_text("0 项")
        self.assertFalse(self.calls(PREVIEW) or self.calls(APPLY))

    def test_management_in_flight_confirmation_does_not_change_its_sources(self):
        _,chosen=self.select_two(True)
        self.click_point(3,5)
        self.click_point(19,6)
        plan=self.manage_plan(chosen,[(3,5),(19,6)],True)
        self.page.evaluate("k=>__defer[k]=true",PREVIEW)
        self.loc("[data-object-preview]").click()
        self.page.wait_for_function("()=>__pending.preview_object_selection?.length===1")
        expect(self.loc("[data-object-clear]")).to_be_disabled()
        expect(self.loc("[data-object-search]")).to_be_disabled()
        expect(self.loc("[data-copy-undo]")).to_be_disabled()
        self.click_point(8,8)
        self.page.evaluate("v=>__pending.preview_object_selection.shift().resolve(v)",plan)
        expect(self.loc("[data-object-result]")).to_contain_text("→ (19, 6)")
        self.loc("[data-object-apply]").click()
        self.click_point(14,10)
        expect(self.loc("[data-object-confirm]")).to_be_hidden()
        self.assertFalse(self.calls(APPLY))

    def test_quick_copy_on_map_then_delete_preview_cancel(self):
        self.open(catalog())
        self.enable()
        self.loc('[data-object-type="dragon_egg"]').click()
        self.loc("[data-object-copy-one]").click()
        expect(self.loc("[data-object-action]")).to_have_value("copy")
        expect(self.loc("[data-object-selected]")).to_contain_text("1 项")
        pick=self.loc("[data-placement-map]")
        rect=pick.bounding_box()
        def click(x,y):
            pick.click(position=dict(x=rect["width"]*(x+.5)/40, y=rect["height"]*(y+.5)/20))
        click(7,7)
        expect(self.loc("[data-object-preview]")).to_be_disabled()
        click(6,8)
        expect(self.loc("[data-placement-note]")).to_contain_text("已有对象")
        click(7, 2)
        self.loc("[data-placement-ground]").click()
        expect(self.loc("[data-object-top]")).to_have_value("6")
        self.loc("[data-placement-up]").click()
        expect(self.loc("[data-object-top]")).to_have_value("5")
        self.loc("[data-placement-down]").click()
        expect(self.loc("[data-object-top]")).to_have_value("6")
        click(1,1)
        expect(self.loc("[data-object-left]")).to_have_value("1")
        expect(self.loc("[data-object-top]")).to_have_value("1")
        self.update(PREVIEW,review(True))
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("龙蛋")
        expect(self.loc("[data-object-apply]")).to_be_visible()
        click(2,1)
        expect(self.loc("[data-object-apply]")).to_be_hidden()
        self.update(PREVIEW,review())
        self.loc("[data-object-remove-one]").click()
        expect(self.loc("[data-object-action]")).to_have_value("remove")
        expect(self.loc("[data-object-result]")).to_contain_text("#71")
        self.loc("[data-object-apply]").click()
        self.loc("[data-object-cancel]").click()
        self.assertFalse(self.calls(APPLY) or self.calls(SPAWN))

    def test_mismatched_new_serial_is_not_a_verified_copy(self):
        self.open(catalog())
        self.enable()
        self.loc('[data-object-type="dragon_egg"]').click()
        self.loc("[data-object-copy-one]").click()
        self.loc("[data-object-left]").fill("1")
        self.loc("[data-object-top]").fill("1")
        value=review(True)
        self.update(PREVIEW,value)
        self.update(APPLY,dict(WORLD,ok=True,key=value["key"],requested=1,attempted=1,verified=1,
                        action=value["action"],objects=[dict(serial=71,source_serial=71,id="dragon_egg",col=1,row=1)]))
        self.loc("[data-object-preview]").click()
        self.loc("[data-object-apply]").click()
        self.loc("[data-object-confirm]").click()
        expect(self.loc("[data-object-status]")).to_contain_text("对象编号或落点不匹配")
        self.assertEqual(len(self.calls(APPLY)),1)
        self.assertFalse(self.loc("#entity-result").inner_text())

    def test_direct_cards_and_edit_switch_without_setup(self):
        data = catalog()
        data["rows"].reverse()
        self.open(data)
        self.assertEqual(self.loc("#entity-grid h3").all_text_contents()[:2], ["龙蛋", "卷轴宝箱"])
        self.assertNotRegex(" ".join(self.loc("#entity-tools, #entity-grid").all_inner_texts()),
                            "模组|安装|预选|重进|独立测试世界|ctw_workshop_objects")
        buttons = self.loc("[data-entity-create],[data-entity-batch]")
        expect(buttons).to_have_count(4)
        self.assertTrue(all(b.is_disabled() for b in buttons.all()))
        self.page.evaluate("CTWLive.openEntitySpawn('dragon_egg', false)")
        expect(self.loc(RUN)).to_have_count(0)
        self.enable()
        self.assertTrue(all(b.is_enabled() for b in buttons.all()))
        self.loc('[data-entity-create="scroll_chest"]').click()
        expect(self.loc("[data-placement-map]")).to_be_visible()
        self.assertNotRegex(self.loc(".dialog").inner_text(), "模组|预选|重进|独立测试世界")
        self.loc('.dialog-head [data-action="close-dialog"]').click()
        self.update("set_map_write_enabled", dict(WORLD, ok=True, write_enabled=False))
        self.loc(TOGGLE).click()
        expect(self.loc(TOGGLE)).to_have_attribute("aria-checked", "false")
        self.assertTrue(all(b.is_disabled() for b in buttons.all()))
        self.assertFalse(self.calls(SPAWN) or self.calls(BATCH) or self.calls(APPLY))

    def test_unloaded_world_and_unconfirmed_entry_do_not_claim_readiness(self):
        data = dict(catalog(False), live_scan_ok=False, live_scan_error="对象数据不完整",
                    placement=dict(ready=False, message="请先进入已加载的世界"),
                    pid=None, signature=None, world_session=None)
        self.open(data)
        expect(self.loc("#entity-tools-message")).to_contain_text("请先进入已加载的世界")
        expect(self.loc(TOGGLE)).to_be_disabled()
        expect(self.loc("#entity-grid")).to_contain_text("— 个")
        expect(self.loc("[data-object-type],[data-entity-create],[data-entity-batch]")).to_have_count(0)
        for placement, reason in [(None, "未确认对象生成入口"), (catalog(False)["placement"], "入口不匹配")]:
            # A stale row must not override the placement check.
            self.update(CATALOG, dict(catalog(), placement=placement))
            self.page.evaluate("CTWLive.refresh()")
            expect(self.loc("#entity-tools-message")).to_contain_text(reason)
            expect(self.loc("[data-entity-create],[data-entity-batch]")).to_have_count(0)
        self.assertFalse(self.calls(SPAWN) or self.calls(BATCH) or self.calls("set_map_write_enabled"))

    def test_per_type_checks_and_placement_change_before_submission(self):
        data = catalog()
        data["rows"][0]["available"] = False
        data["rows"][1]["live_spawn"] = False
        self.open(data)
        self.enable()
        expect(self.loc("#entity-grid")).to_contain_text("未载入对应物品定义")
        expect(self.loc("[data-entity-create],[data-entity-batch]")).to_have_count(0)
        self.update(CATALOG, catalog())
        self.page.evaluate("CTWLive.refresh()")
        self.loc(CREATE).click()
        self.loc("#entity-col").fill("3")
        self.loc("#entity-row").fill("4")
        self.update(CATALOG, catalog(False))
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("入口不匹配")
        expect(self.loc(RUN)).to_be_disabled()
        self.assertFalse(self.calls(SPAWN) or self.calls(BATCH))

    def test_copy_rechecks_placement_before_applying(self):
        self.open(catalog())
        self.enable()
        self.loc('[data-object-type="dragon_egg"]').click()
        self.loc("[data-object-copy-one]").click()
        self.loc("[data-object-left]").fill("1")
        self.loc("[data-object-top]").fill("1")
        self.update(PREVIEW, review(True))
        self.loc("[data-object-preview]").click()
        self.loc("[data-object-apply]").click()
        self.update(CATALOG, catalog(False))
        self.loc("[data-object-confirm]").click()
        expect(self.loc("[data-object-status]")).to_contain_text("未提交")
        self.assertFalse(self.calls(APPLY))

    def test_pick_on_map_nudge_and_recheck_occupied_before_submit(self):
        self.open(catalog())
        self.enable()
        self.loc(CREATE).click()
        expect(self.loc(RUN)).to_be_disabled()
        canvas=self.loc("[data-placement-map]")
        rect=canvas.bounding_box()
        def pick(x,y):
            canvas.click(position=dict(x=rect['width']*(x+.5)/40,y=rect['height']*(y+.5)/20))
        pick(7,7)
        expect(self.loc("[data-placement-note]")).to_contain_text("前景方块")
        expect(self.loc(RUN)).to_be_disabled()
        pick(6,8)
        expect(self.loc("[data-placement-note]")).to_contain_text("已有对象")
        expect(self.loc(RUN)).to_be_disabled()
        pick(23,13)
        zoom=self.loc("[data-placement-zoom]")
        rect2=zoom.bounding_box()
        zoom.click(position=dict(x=rect2["width"]*10.5/17,y=rect2["height"]*7.5/17))
        expect(self.loc("#entity-col")).to_have_value("25")
        expect(self.loc("#entity-row")).to_have_value("10")
        pick(2,4)
        canvas.press("ArrowRight")
        expect(self.loc("#entity-col")).to_have_value("3")
        expect(self.loc("#entity-row")).to_have_value("4")
        canvas.press("ArrowUp")
        expect(self.loc("#entity-row")).to_have_value("3")
        canvas.press("ArrowDown")
        expect(self.loc("#entity-row")).to_have_value("4")
        expect(self.loc(RUN)).to_be_enabled()
        self.update(CATALOG,dict(catalog(),occupied_cells=[[3,4]]))
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("未提交")
        expect(self.loc(RUN)).to_be_disabled()
        self.assertFalse(self.calls(SPAWN))
        pick(0,0)
        expect(self.loc("[data-placement-up]")).to_be_disabled()
        expect(self.loc(RUN)).to_be_enabled()
        self.update(SPAWN,created(102,0,0))
        self.loc(RUN).click()
        expect(self.loc("#entity-result")).to_contain_text("#102")
        self.assertEqual(len(self.calls(SPAWN)),1)
        self.assertEqual(len(self.calls("map_scan")),1)

    def pick_batch(self,key="dragon_egg",mode="free"):
        self.open(catalog())
        self.enable()
        self.loc(f'[data-entity-batch="{key}"]').click()
        expect(self.loc('[data-batch-mode="free"]')).to_have_attribute("aria-pressed","true")
        expect(self.loc(RUN)).to_be_disabled()
        expect(self.loc("[data-batch-point]")).to_have_count(0)
        if mode!="free":
            self.loc(f'[data-batch-mode="{mode}"]').click()

    def point_xy(self,col,row,zoom=False):
        box=self.loc("[data-placement-zoom]" if zoom else "[data-placement-map]").bounding_box()
        return dict(x=box["width"]*(col+.5)/(13 if zoom else 40),y=box["height"]*(row+.5)/(13 if zoom else 20))

    def click_point(self,col,row,zoom=False,button='left'):
        self.loc("[data-placement-zoom]" if zoom else "[data-placement-map]").click(
            position=self.point_xy(col,row,zoom),button=button)

    def assert_request(self, positions, key="dragon_egg", spacing=1):
        cells=[dict(col=x,row=y) for x,y in positions]
        self.assertFalse(self.calls(BATCH) or self.calls(SPAWN))
        many=[created(500+i,p["col"],p["row"],key) for i,p in enumerate(cells)]
        self.update(BATCH,dict(WORLD,ok=True,created_count=len(cells),requested_count=len(cells),created=many))
        expect(self.loc(RUN)).to_be_enabled()
        self.loc(RUN).evaluate("b=>{b.click();b.click()}")
        expect(self.loc("#entity-result")).to_contain_text("#500")
        self.assertEqual(self.calls(BATCH),[dict(EXPECTED,entity_id=key,points=cells,count=len(cells),
            col=cells[0]["col"],row=cells[0]["row"],spacing=spacing)])
        self.assertFalse(self.calls(SPAWN))

    def test_free_preserves_exact_unordered_points_and_handles_origin(self):
        self.pick_batch("scroll_chest")
        for x,y in [(30,5),(0,0),(9,17),(3,12)]:
            self.click_point(x,y)
        expect(self.loc("[data-batch-point]")).to_have_count(4)
        self.click_point(0,0)
        expect(self.loc("[data-batch-point]")).to_have_count(3)
        self.click_point(0,0)
        self.loc('[data-batch-point="1"]').click()
        expect(self.loc("#entity-col")).to_have_value("9")
        expect(self.loc("#entity-row")).to_have_value("17")
        self.loc("[data-placement-up]").click()
        self.assert_request([(30,5),(9,16),(3,12),(0,0)],"scroll_chest")

    def test_first_click_in_lens_keeps_the_original_view(self):
        self.pick_batch()
        self.click_point(8,7,True)
        expect(self.loc("[data-placement-hover]")).to_contain_text("(22, 11) #1")
        self.click_point(10,4,True)
        self.click_point(4,6,True)
        self.assert_request([(22,11),(24,8),(18,10)])

    def test_local_undo_and_delete_in_map_focus(self):
        self.pick_batch()
        self.click_point(5,4)
        self.click_point(15,8)
        canvas=self.loc("[data-placement-map]")
        canvas.press("Delete")
        expect(self.loc("[data-batch-point]")).to_have_count(1)
        canvas.press("Control+z")
        expect(self.loc("[data-batch-point]")).to_have_count(2)
        self.assert_request([(5,4),(15,8)])

    def test_zoom_free_clicks_keep_the_lens_steady_and_secondary_click_only_pans(self):
        self.pick_batch()
        self.click_point(10,10,button="right")
        expect(self.loc("[data-batch-point]")).to_have_count(0)
        self.click_point(8,7,True)
        self.click_point(11,5,True)
        self.click_point(6,6,True)
        self.assert_request([(12,11),(15,9),(10,10)])

    def test_toggle_undo_clear_and_independent_presets(self):
        self.pick_batch()
        for p in [(3,2),(12,6),(24,15)]:
            self.click_point(*p)
        self.loc('[data-batch-mode="horizontal"]').click()
        self.click_point(2,3)
        self.loc('[data-batch-mode="free"]').click()
        expect(self.loc("[data-batch-point]")).to_have_count(3)
        self.loc("[data-batch-clear]").click()
        expect(self.loc(RUN)).to_be_disabled()
        self.loc("[data-batch-undo]").click()
        expect(self.loc("[data-batch-point]")).to_have_count(3)
        self.loc('[data-batch-point="1"]').click()
        self.loc("[data-batch-remove]").click()
        self.assert_request([(3,2),(24,15)])

    def test_free_skips_occupied_cells_and_limits_count(self):
        self.pick_batch()
        for col,row,reason in [(7,7,"前景方块"),(6,8,"已有对象")]:
            self.click_point(col,row)
            expect(self.loc("[data-placement-note]")).to_contain_text(reason)
            expect(self.loc(RUN)).to_be_disabled()
        for i in range(16):
            self.click_point(i+20,3)
        self.click_point(36,3)
        expect(self.loc("[data-placement-note]")).to_contain_text("最多 16")
        expect(self.loc("[data-batch-point]")).to_have_count(16)
        self.assert_request([(x,3) for x in range(20,36)])

    def test_free_ground_collision_markers_and_undo(self):
        self.pick_batch()
        self.click_point(7,1)
        self.click_point(7,5)
        expect(self.loc("[data-placement-note]")).to_contain_text("同一格")
        expect(self.loc("[data-batch-point][data-conflict]")).to_have_count(2)
        expect(self.loc(RUN)).to_be_disabled()
        self.loc("[data-batch-ground]").click()
        expect(self.loc("[data-placement-note]")).to_contain_text("重叠")
        self.click_point(7,5)
        self.click_point(12,2)
        self.loc("[data-batch-ground]").click()
        self.loc('[data-batch-point="0"]').click()
        expect(self.loc("#entity-row")).to_have_value("6")
        self.loc("[data-batch-undo]").click()
        self.loc('[data-batch-point="0"]').click()
        expect(self.loc("#entity-row")).to_have_value("1")
        self.loc("[data-placement-ground]").click()
        self.assert_request([(7,6),(12,2)])

    def test_drag_free_marker_changes_only_one_item(self):
        self.pick_batch()
        self.click_point(4,5)
        self.click_point(13,10)
        canvas=self.loc("[data-placement-map]")
        canvas.drag_to(canvas,source_position=self.point_xy(4,5),target_position=self.point_xy(31,16))
        expect(self.loc("[data-batch-point]")).to_have_count(2)
        expect(self.loc("#entity-col")).to_have_value("31")
        canvas.drag_to(canvas,source_position=self.point_xy(31,16),target_position=self.point_xy(7,7))
        expect(self.loc("[data-placement-note]")).to_contain_text("前景方块")
        self.assert_request([(31,16),(13,10)])

    def test_manual_add_move_and_draft_cannot_submit(self):
        self.pick_batch()
        self.loc("#entity-col").fill("25")
        self.loc("#entity-row").fill("10")
        expect(self.loc(RUN)).to_be_disabled()
        self.loc("[data-batch-add]").click()
        self.loc("#entity-col").fill("13")
        self.loc("#entity-row").fill("7")
        expect(self.loc(RUN)).to_be_disabled()
        self.loc("[data-batch-add]").click()
        self.loc('[data-batch-point="0"]').click()
        self.loc("#entity-col").fill("30")
        self.loc("[data-batch-move]").click()
        self.assert_request([(30,10),(13,7)])

    def test_vertical_reverse_layout_and_collision(self):
        self.pick_batch(mode="vertical")
        self.loc("#entity-count").fill("4")
        self.loc("#entity-spacing").fill("2")
        self.click_point(7,0)
        expect(self.loc("[data-placement-note]")).to_contain_text("同一格")
        expect(self.loc(RUN)).to_be_disabled()
        self.loc("[data-batch-direction]").select_option("up")
        expect(self.loc("[data-placement-note]")).to_contain_text("越界")
        self.click_point(22,8)
        self.assert_request([(22,8),(22,6),(22,4),(22,2)],spacing=2)

    def test_diagonal_to_free_preserves_order_and_allows_moves(self):
        self.pick_batch("scroll_chest","diagonal")
        self.click_point(19,10)
        self.loc("[data-batch-direction]").select_option("nw")
        self.loc("[data-batch-convert]").click()
        expect(self.loc('[data-batch-mode="free"]')).to_have_attribute('aria-pressed','true')
        expect(self.loc("[data-batch-point]")).to_have_count(4)
        self.loc('[data-batch-point="1"]').click()
        self.loc("[data-placement-down]").click()
        self.assert_request([(19,10),(17,9),(15,6),(13,4)],"scroll_chest")

    def test_recheck_all_explicit_points_against_updated_world(self):
        self.pick_batch()
        self.click_point(23,10)
        self.click_point(30,12)
        self.update(CATALOG,dict(catalog(),occupied_cells=[[30,12]]))
        self.loc(RUN).click()
        expect(self.loc('[data-entity-feedback]')).to_contain_text("未提交")
        expect(self.loc('[data-batch-point="1"]')).to_have_attribute("data-conflict","")
        self.assertFalse(self.calls(BATCH))
        self.click_point(30,12)
        self.assert_request([(23,10)])

    def test_free_mixed_result_order_does_not_claim_success(self):
        self.pick_batch()
        self.click_point(9,3)
        self.click_point(24,5)
        self.update(BATCH,dict(WORLD,ok=True,created_count=2,created=[created(201,24,5),created(202,9,3)]))
        self.loc(RUN).click()
        expect(self.loc('[data-entity-feedback]')).to_contain_text("勿直接重试")
        expect(self.loc(RUN)).to_be_disabled()
        expect(self.loc('#entity-result')).to_be_empty()
        self.assertEqual(len(self.calls(BATCH)),1)

    def test_whole_batch_rejected_when_another_cell_is_blocked(self):
        self.open(catalog())
        self.enable()
        self.loc('[data-entity-batch="scroll_chest"]').click()
        self.loc('[data-batch-mode="grid"]').click()
        self.loc("#entity-row").fill("5")
        for col,reason in [("5","前景方块"),("39","越界")]:
            self.loc("#entity-col").fill(col)
            expect(self.loc("[data-placement-note]")).to_contain_text(reason)
            expect(self.loc(RUN)).to_be_disabled()
        self.loc("#entity-col").fill("4")
        self.loc("#entity-row").fill("6")
        expect(self.loc("[data-placement-note]")).to_contain_text("已有对象")
        expect(self.loc(RUN)).to_be_disabled()
        self.assertFalse(self.calls(BATCH))

    def test_horizontal_layout_prevents_stacking_over_the_same_floor(self):
        self.open(catalog())
        self.enable()
        self.loc('[data-entity-batch="dragon_egg"]').click()
        self.loc('[data-batch-mode="horizontal"]').click()
        self.loc("#entity-col").fill("7")
        self.loc("#entity-row").fill("4")
        self.loc("#entity-count").fill("3")
        self.loc('[data-batch-mode="grid"]').click()
        expect(self.loc("[data-placement-note]")).to_contain_text("同一格")
        expect(self.loc(RUN)).to_be_disabled()
        self.loc('[data-batch-mode="horizontal"]').click()
        expect(self.loc(RUN)).to_be_enabled()
        many=[created(300+i,7+i*2,4) for i in range(3)]
        self.update(BATCH, dict(WORLD,ok=True,created_count=3,created=many))
        self.loc(RUN).click()
        expect(self.loc("#entity-result")).to_contain_text("#302 (11, 4)")
        self.assertEqual(self.calls(BATCH), [dict(EXPECTED, entity_id="dragon_egg", col=7, row=4,
                                                  count=3, spacing=2, points=[dict(col=7+i*2,row=4) for i in range(3)])])

    def test_direct_entry_and_batch(self):
        self.open(catalog())
        expect(self.loc(CREATE)).to_be_disabled()
        self.assertFalse(self.loc('[data-entity-create="portal"],[data-entity-batch="portal"]').count())
        self.enable()
        self.loc(CREATE).click()
        self.loc("#entity-col").fill("3")
        self.loc("#entity-row").fill("4")
        self.loc(RUN).evaluate("b=>{b.click();b.click()}")
        expect(self.loc("#entity-result")).to_contain_text("#101")
        args = dict(EXPECTED, col=3, row=4)
        self.assertEqual(self.calls(SPAWN), [dict(args, entity_id="dragon_egg")])
        many = [created(201+i, 3+i%2*2, 4+i//2*2, "scroll_chest") for i in range(3)]
        self.update(BATCH, dict(WORLD, ok=True, created_count=3, created=many))
        self.loc('[data-entity-batch="scroll_chest"]').click()
        self.loc('[data-batch-mode="grid"]').click()
        for key, value in (("count", 3), ("spacing", 2), ("col", 3), ("row", 4)):
            self.loc("#entity-"+key).fill(str(value))
        self.loc(RUN).click()
        expect(self.loc("#entity-result")).to_contain_text("#201 (3, 4)、#202 (5, 4)、#203 (3, 6)")
        self.assertEqual(self.calls(BATCH), [dict(args, entity_id="scroll_chest", count=3, spacing=2, points=[dict(col=x,row=y) for x,y in [(3,4),(5,4),(3,6)]])])
        self.update(BATCH, dict(ok=False, error="批量中断", created_count=1, retry_safe=False))
        self.loc('[data-entity-batch="dragon_egg"]').click()
        self.loc('[data-batch-mode="horizontal"]').click()
        self.loc("#entity-col").fill("3")
        self.loc("#entity-row").fill("4")
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("返回创建数量 1 个，待核对")
        expect(self.loc("#entity-result")).to_be_empty()
        expect(self.loc(RUN)).to_be_disabled()
        self.loc(RUN).evaluate("b=>b.click()")
        self.assertEqual(len(self.calls(BATCH)), 2)

    def test_changed_signature_blocks_batch_before_submission(self):
        self.open(catalog())
        self.enable()
        self.loc('[data-entity-batch="scroll_chest"]').click()
        self.loc('[data-batch-mode="horizontal"]').click()
        self.loc("#entity-col").fill("3")
        self.loc("#entity-row").fill("4")
        self.update(CATALOG, dict(catalog(), signature="map-b"))
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("未提交")
        expect(self.loc(RUN)).to_be_disabled()
        self.assertFalse(self.calls(BATCH))
        expect(self.loc("#entity-result")).to_be_empty()

    def test_removal_requires_catalog_permission_even_for_a_removable_instance(self):
        data = catalog()
        data["rows"][0]["live_remove"] = False
        self.open(data)
        self.enable()
        self.select()
        expect(self.loc("[data-object-copy-one]")).to_be_visible()
        expect(self.loc("[data-object-remove-one]")).to_have_count(0)
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("仅预览")
        expect(self.loc("[data-object-apply]")).to_be_hidden()
        self.assertFalse(self.calls(APPLY))

    def test_changed_world_and_invalid_receipt(self):
        self.open(catalog())
        self.enable()
        self.loc(CREATE).click()
        self.loc("#entity-col").fill("0")
        self.loc("#entity-row").fill("0")
        self.update(SPAWN, dict(created(col=0, row=0), signature="map-b"))
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("勿直接重试")
        self.assertFalse(self.loc("#entity-result").inner_text())
        self.loc('.dialog-head [data-action="close-dialog"]').click()
        self.loc(CREATE).click()
        self.loc("#entity-col").fill("0")
        self.loc("#entity-row").fill("0")
        self.update(CATALOG, dict(catalog(), world_session="c"*64))
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("已变化")
        self.assertEqual(len(self.calls(SPAWN)), 1)

    def test_unverified_identity_never_creates_a_receipt_or_allows_resubmission(self):
        self.open(catalog())
        self.enable()
        cases = [("registered", False), ("registered", None), ("item_id", "scroll_chest"),
                 ("item_id", None), ("serial", 0)]
        for key, value in cases:
            with self.subTest(key=key, value=value):
                reply = created()
                if value is None:
                    del reply["entity"][key]
                else:
                    reply["entity"][key] = value
                self.update(SPAWN, reply)
                self.loc(CREATE).click()
                self.loc("#entity-col").fill("3")
                self.loc("#entity-row").fill("4")
                self.loc(RUN).click()
                expect(self.loc("[data-entity-feedback]")).to_contain_text("勿直接重试")
                expect(self.loc(RUN)).to_be_disabled()
                expect(self.loc("#entity-result")).to_be_empty()
                self.loc(RUN).evaluate("b=>b.click()")
                self.loc('.dialog-head [data-action="close-dialog"]').click()
        self.assertEqual(len(self.calls(SPAWN)), len(cases))

    def test_batch_checks_every_item_and_serial(self):
        self.open(catalog())
        self.enable()
        for bad in (dict(registered=False), dict(item_id="scroll_chest"), dict(serial=101)):
            with self.subTest(bad=bad):
                second = created(102, 5, 4)
                second["entity"].update(bad)
                self.update(BATCH, dict(WORLD, ok=True, created_count=2, created=[created(), second]))
                self.loc('[data-entity-batch="dragon_egg"]').click()
                self.loc('[data-batch-mode="horizontal"]').click()
                self.loc("#entity-col").fill("3")
                self.loc("#entity-row").fill("4")
                self.loc("#entity-count").fill("2")
                self.loc(RUN).click()
                expect(self.loc("[data-entity-feedback]")).to_contain_text("勿直接重试")
                expect(self.loc(RUN)).to_be_disabled()
                expect(self.loc("#entity-result")).to_be_empty()
                self.loc('.dialog-head [data-action="close-dialog"]').click()
        self.assertEqual(len(self.calls(BATCH)), 3)

    def test_failure_only_allows_an_explicitly_safe_retry(self):
        self.open(catalog())
        self.enable()
        self.loc(CREATE).click()
        self.loc("#entity-col").fill("3")
        self.loc("#entity-row").fill("4")
        self.update(SPAWN, dict(ok=False, retry_safe=True, error="落点已占用"))
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("落点已占用")
        expect(self.loc(RUN)).to_be_enabled()
        self.update(SPAWN, dict(ok=False, error="游戏未确认"))
        self.loc(RUN).click()
        expect(self.loc("[data-entity-feedback]")).to_contain_text("游戏未确认")
        expect(self.loc(RUN)).to_be_disabled()
        expect(self.loc("#entity-result")).to_be_empty()
        self.assertEqual(len(self.calls(SPAWN)), 2)

    def test_legacy_build_keeps_its_old_payload_and_receipts(self):
        legacy = dict(catalog(), build=27501645)
        del legacy["placement"]
        self.open(legacy, build=27501645)
        expect(self.loc("#entity-tools")).to_be_hidden()
        self.page.evaluate("async()=>{navigate('map'); await CTWLive.refresh(); navigate('map','entities'); await CTWLive.refresh()}")
        args = dict(entity_id="dragon_egg", col=3, row=4, expected_pid=WORLD["pid"],
                    expected_world_session=WORLD["world_session"])
        for cmd, selector in [(SPAWN, CREATE), (BATCH, '[data-entity-batch="dragon_egg"]')]:
            self.update(cmd, dict(ok=True, created=True, created_count=4, pid=WORLD["pid"],
                                  world_session=WORLD["world_session"]))
            self.loc(selector).click()
            self.loc("#entity-col").fill("3")
            self.loc("#entity-row").fill("4")
            self.loc(RUN).click()
            expect(self.loc(RUN)).to_have_count(0)
            self.assertEqual(self.calls(cmd), [args if cmd == SPAWN else dict(args, count=4, spacing=2)])

    def test_direct_copy_and_protected_removal(self):
        self.open(catalog())
        self.enable()
        self.update(SCAN, scan(dict(EGG, removable=False)))
        self.select()
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("#71")
        expect(self.loc("[data-object-apply]")).to_be_hidden()
        self.loc("[data-object-action]").select_option("copy")
        self.loc("[data-object-left]").fill("1")
        self.loc("[data-object-top]").fill("1")
        plan = review(True)
        self.update(PREVIEW, plan)
        self.update(APPLY, dict(WORLD, ok=True, key=plan["key"], requested=1, attempted=1,
                                verified=1, action=plan["action"],
                                objects=[dict(serial=102, source_serial=71, id="dragon_egg", col=1, row=1)]))
        self.loc("[data-object-preview]").click()
        self.loc("[data-object-apply]").click()
        self.assertFalse(self.calls(APPLY))
        self.loc("[data-object-confirm]").click()
        expect(self.loc("[data-object-status]")).to_contain_text("已复制")
        self.assertEqual(self.calls(APPLY), [dict(key=plan["key"], action=plan["action"], count=1)])
        self.assertFalse(self.calls(SPAWN) or self.calls(BATCH))

    def test_direct_location_and_missing_serial(self):
        self.open(catalog())
        self.update(SCAN, scan(dict(EGG, serial=None, removable=False)))
        self.loc('[data-object-type="dragon_egg"]').click()
        expect(self.loc(".object-groups details")).to_have_attribute("open", "")
        self.loc("[data-object-pick]").check()
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("仅预览")
        self.assertNotIn("serial", self.calls(PREVIEW)[-1]["selected"][0])
        expect(self.loc("[data-object-apply]")).to_be_hidden()
        self.update(SCAN, scan())
        self.loc("[data-object-focus]").click()
        expect(self.loc("[data-object-status]")).to_contain_text("对象已变化")
        self.assertFalse(self.calls(APPLY) or self.calls("set_map_write_enabled"))

    def test_removal_independent_of_placement_and_address_reuse(self):
        self.open(catalog(False))
        self.enable()
        self.select()
        expect(self.loc("[data-object-copy-one]")).to_have_count(0)
        expect(self.loc("[data-object-remove-one]")).to_be_visible()
        self.loc("[data-object-action]").select_option("copy")
        self.loc("[data-object-left]").fill("1")
        self.loc("[data-object-top]").fill("1")
        self.update(PREVIEW, review(True))
        self.loc("[data-object-preview]").click()
        expect(self.loc("[data-object-result]")).to_contain_text("#71")
        expect(self.loc("[data-object-result]")).to_contain_text("入口不匹配")
        expect(self.loc("[data-object-apply]")).to_be_hidden()
        self.loc("[data-object-action]").select_option("remove")
        self.update(PREVIEW, review())
        for replaced in (True, False):
            self.loc("[data-object-preview]").click()
            self.loc("[data-object-apply]").click()
            self.assertEqual(self.calls(PREVIEW)[-1]["selected"], [
                {k: EGG[k] for k in ("id", "address", "col", "row", "serial")}])
            self.assertFalse(self.calls(APPLY))
            if replaced:
                self.update(SCAN, scan(dict(EGG, serial=72)))
            else:
                self.update(APPLY, dict(WORLD, ok=True, key="selection", requested=1, attempted=1,
                                        verified=1, action=dict(kind="remove"),
                                        objects=[dict(serial=71, id="dragon_egg", col=6, row=8)]))
            self.loc("[data-object-confirm]").evaluate("b=>{b.click();b.click()}")
            if replaced:
                expect(self.loc("[data-object-status]")).to_contain_text("未提交")
                self.assertFalse(self.calls(APPLY))
                self.update(SCAN, scan())
                self.loc("[data-object-refresh]").click()
                expect(self.loc(".object-groups details")).to_have_attribute("open", "")
                self.loc("[data-object-pick]").check()
        expect(self.loc("[data-object-status]")).to_contain_text("逐项回读")
        self.assertEqual(self.calls(APPLY), [dict(key="selection", action=dict(kind="remove"), count=1)])
        expect(self.loc("#entity-result")).to_contain_text("#71 (6, 8)")


if __name__ == "__main__":
    unittest.main()
