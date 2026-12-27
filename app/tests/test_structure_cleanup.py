"""打造世界 Mod 工具 · 结构清理离线回归。运行 python -B -X utf8 app/tests/test_structure_cleanup.py -v"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


SCAN = "scan_structure_sites"
PREVIEW = "preview_structure_removal"
APPLY = "apply_structure_removal"
TOGGLE = "set_map_write_enabled"
MAP = "map_scan"
OTHER_SESSION = "c" * 64
CONFIRMATION = "mock-one-use-confirmation"
ROOM = dict(
    record_index=7, name="石室", file="stone.level", basis="固定模板 · 逐层吻合",
    bounds=dict(col=4, row=4, width=7, height=6), focus_col=9, focus_row=8,
    ready=True, token="a" * 64, cells=[[4, 4, 1], [5, 5, 2], [10, 9, 3]],
    objects=[dict(col=9, row=8, id="prison_door", name="牢门", serial=71)],
    kept_objects=[dict(col=8, row=7, id="dragon_egg", name="龙蛋", serial=72, reason="模板未声明")],
    kept_layers=1, note="保留未选对象",
)
SECOND = dict(
    ROOM, record_index=19, name="石塔", file="tower.level", token="d" * 64,
    bounds=dict(col=11, row=5, width=4, height=4), focus_col=12, focus_row=6,
    cells=[[12, 6, 1], [14, 8, 3]], objects=[], kept_objects=[], kept_layers=0, note="",
)
LOCKED = dict(
    SECOND, record_index=23, name="登记区域 24", file="", basis="仅定位", token="e" * 64,
    bounds=dict(col=22, row=10, width=3, height=2), focus_col=22, focus_row=10,
    cells=[], ready=False, kept_layers=1, note="无法核对模板",
)
RESTORED = dict(
    ROOM, generated=True, persisted=True, restored=True, protected_layers=1, restored_layers=2,
    basis="按生成记录匹配", note="仅移除仍吻合的内容",
    kept_objects=[dict(ROOM["kept_objects"][0], reason="生成后放置")],
)


class StructureCleanup(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.data = fixtures()
        self.map = m = self.data[MAP]
        self.world = {k: m[k] for k in ("pid", "signature", "world_session")}
        self.owner = {"expected_" + k: v for k, v in self.world.items()}
        self.data["connection_status"].update(connected=True, pid=m["pid"], build=27594712, writable=True)
        self.data[TOGGLE].update(self.world, write_enabled=True)
        # 用共享地图，仅调整登记区域，使各层、留白及保留锚点与扫描一致。
        for site in (ROOM, SECOND, LOCKED):
            b = site["bounds"]
            for y in range(b["row"], b["row"] + b["height"]):
                for x in range(b["col"], b["col"] + b["width"]):
                    m["front"][y*m["width"]+x] = m["w2"][y*m["width"]+x] = 65535
            for x, y, mask in site["cells"]:
                i = y*m["width"]+x
                if mask & 1:
                    m["front"][i] = 1
                if mask & 2:
                    m["w2"][i] = 8
        m["front"][7*m["width"]+8] = m["front"][10*m["width"]+22] = 1
        self.data[SCAN] = dict(self.world, ok=True, sites=[ROOM, SECOND, LOCKED], empty_count=2)
        self.data[PREVIEW] = dict(self.world, ok=True, site=ROOM, confirmation=CONFIRMATION)
        self.data[APPLY] = dict(self.world, ok=True, verified=True, submitted=True, error=None,
                                deleted_cells=3, deleted_layers=4, deleted_objects=1,
                                requested_cells=3, requested_objects=1)
        self.applies = []
        self.errors = []
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1440, height=960))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4500)
        self.page.on("pageerror", lambda error: self.errors.append(str(error)))
        self.js, self.loc = self.page.evaluate, self.page.locator
        self.host = self.loc("#structure-cleanup")
        self.status = self.part("status")
        self.receipt = self.part("receipt")
        self.preview = self.part("preview")
        self.confirm = self.part("confirm")
        self.toggle = self.loc("[data-map-write-toggle]")

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.js("window.__CTW_ERRORS || []"), [])
        self.assertEqual(self.js("Object.keys(__pending).filter(k => __pending[k].length)"), [])
        # 比较完整 JSON，同时排除额外的坐标、地址、掩码和布尔值冒充数字等。
        self.assertEqual(json.dumps(self.calls(APPLY), sort_keys=True), json.dumps(self.applies, sort_keys=True),
                         "未明确确认、确认已过期或提交次数不符，检查 apply 的完整参数")
        for args in self.calls(SCAN):
            self.assertEqual(args, self.owner)
        for args in self.calls(PREVIEW):
            self.assertIn(args, [self.request(ROOM), self.request(SECOND)])
        self.assertEqual(self.js("""__calls.filter(k => [
            'map_apply_cells','map_apply_selection','map_replace_front','map_replace_inner',
            'apply_object_selection','delete_structure','place_structure'
        ].includes(k))"""), [])

    def calls(self, name):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", name)

    def request(self, site=ROOM):
        return dict(self.owner, record_index=site["record_index"], token=site["token"])

    def update(self, name, **changes):
        self.reply(name, dict(self.data[name], **changes))

    def reply(self, name, value):
        self.js("([k, v]) => { __F[k] = v }", [name, value])

    def defer(self, name):
        self.js("k => { __defer[k] = true }", name)

    def pending(self, name):
        self.page.wait_for_function("k => __pending[k]?.length === 1", arg=name)

    def release(self, name, error=None):
        self.pending(name)
        self.js("""([k, error]) => {
            __defer[k] = false;
            const p = __pending[k].shift();
            if (error) p.reject(new Error(error));
            else p.resolve(structuredClone(__F[k]));
        }""", [name, error])

    def part(self, key):
        return self.host.locator(f"[data-site-{key}]")

    def phase(self, value):
        expect(self.host).to_have_attribute("data-phase", value)

    def goto(self, source):
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(self.data, ensure_ascii=False)))
        url = (APP / "dist/index.html").as_uri() + "?page=map"
        self.page.goto(url + ("&view=structures" if source == "list" else ""))
        self.assertTrue(self.js("typeof CTWStructureCleanup === 'function' && !!window.CTWLive"))
        self.entry = self.loc(f'[data-structure-cleanup="{source}"]')
        expect(self.entry).to_be_visible()
        expect(self.loc("#structure-filter" if source == "list" else "#map-canvas")).to_be_visible()
        self.assertFalse(self.calls(SCAN))
        self.assertFalse(self.calls(TOGGLE))

    def open(self, source="map", cell=None):
        self.goto(source)
        if cell:
            self.map_click(*cell)
        self.entry.click()
        self.phase("browse")
        expect(self.part("count")).to_contain_text("结构 3")
        expect(self.part("count")).to_contain_text("空记录 2")
        self.assertEqual(self.calls(SCAN), [self.owner])
        self.assertFalse(self.calls(TOGGLE))
        self.assertFalse(self.calls(PREVIEW))
        self.assertFalse(self.calls(APPLY))

    def selected(self, site):
        active = self.host.locator('[data-site-index][aria-pressed="true"]')
        if site is None:
            expect(active).to_have_count(0)
            expect(self.preview).to_be_disabled()
            expect(self.part("locate")).to_be_disabled()
        else:
            expect(active).to_have_attribute("data-site-index", str(site["record_index"]))
            expect(self.host.locator(".sc-title")).to_contain_text(site["name"])

    def map_click(self, col, row):
        canvas = self.loc("#map-canvas")
        expect(self.toggle).to_be_enabled()
        box = canvas.bounding_box()
        w, h = self.map["width"], self.map["height"]
        zoom = float(self.loc("#zoom-label").inner_text().rstrip("%")) / 100
        size = min(box["width"]/w, box["height"]/h) * zoom
        canvas.click(position=dict(x=box["width"]/2 + (col+.5-w/2)*size,
                                   y=box["height"]/2 + (row+.5-h/2)*size))
        expect(self.loc("#coordinate-text")).to_contain_text(f"坐标 {col}, {row} ·")

    def hit(self, x, y, local=False):
        canvas = self.part("main" if local else "mini")
        # 石室局部图的四周各留两格，整图始终覆盖共享 fixture。
        left, top, w, h = (2, 2, 11, 10) if local else (0, 0, self.map["width"], self.map["height"])
        box = canvas.bounding_box()
        pos = dict(x=box["width"]*(x-left+.5)/w, y=box["height"]*(y-top+.5)/h)
        canvas.hover(position=pos)
        expect(self.host.locator(".sc-hover")).to_contain_text(f"({x}, {y})")
        canvas.click(position=pos)

    def review(self):
        self.selected(ROOM)
        self.preview.click()
        self.phase("confirm")
        expect(self.confirm).to_be_visible()
        expect(self.confirm).to_be_enabled()
        expect(self.part("locate")).to_be_disabled()
        expect(self.status).to_contain_text("3 格（4 层）")
        expect(self.host.locator(".sc-review")).to_contain_text("删除预览")
        self.assertEqual(self.calls(PREVIEW), [self.request()])
        self.assertEqual(self.calls(TOGGLE), [dict(self.owner, enabled=True)])
        self.assertFalse(self.calls(APPLY))

    def submit(self, site=ROOM, confirmation=CONFIRMATION, double=False):
        self.applies.append(dict(self.request(site), confirmation=confirmation))
        if double:
            self.confirm.dblclick()
        else:
            self.confirm.click()
        self.assertEqual(self.calls(APPLY), self.applies)

    def refreshed(self, text, tone="error"):
        expect(self.receipt).to_contain_text(text)
        expect(self.receipt).to_have_attribute("data-tone", tone)
        self.phase("browse")
        self.selected(None)
        expect(self.confirm).to_be_hidden()
        events = self.js("__calls.slice(__calls.indexOf('apply_structure_removal'))")
        self.assertIn(MAP, events)
        self.assertIn(SCAN, events)
        self.assertLess(events.index(MAP), events.index(SCAN))
        self.assertEqual(self.calls(SCAN), [self.owner, self.owner])

    def test_workbench_locate_uses_object_focus_and_exact_overlay(self):
        self.open("list")
        self.selected(ROOM)
        for mask in (1, 2, 3):
            expect(self.host.locator(f'[data-mask="{mask}"]')).to_have_text("1")
        expect(self.host.locator(".sc-items")).to_contain_text("牢门")
        expect(self.host.locator(".sc-items")).to_contain_text("#71")
        self.host.locator("summary").filter(has_text="保留对象").click()
        expect(self.host.locator(".sc-items")).to_contain_text("龙蛋")
        self.part("locate").click()
        expect(self.host).to_have_count(0)
        expect(self.loc("#map-canvas")).to_be_visible()
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 9, 8 ·")
        expect(self.loc("[data-room-overlay]")).to_contain_text("石室 3 格")
        expect(self.loc("#map-selection-details .mw-meta")).to_contain_text("1 格")
        self.assertFalse(self.calls(TOGGLE))
        self.assertFalse(self.calls(PREVIEW))

    def test_reopen_prioritizes_restored_record_and_labels_map(self):
        self.open()
        self.loc('.dialog-head [data-action="close-dialog"]').click()
        self.update(SCAN, sites=[LOCKED, dict(SECOND, generated=True, persisted=True), RESTORED])
        self.entry.click()
        self.phase("browse")
        self.assertEqual(self.calls(SCAN), [self.owner, self.owner])
        self.selected(RESTORED)
        rows = self.part("index")
        self.assertEqual(rows.evaluate_all("rows => rows.map(r => r.dataset.siteIndex)"), ["7", "19", "23"])
        expect(rows.first).to_contain_text("生成 · 已恢复")
        expect(rows.nth(1)).to_contain_text("生成 · 已保存")
        expect(rows.last).not_to_contain_text("生成")
        basis = self.host.locator(".sc-basis")
        for text in ("生成记录已恢复", "已重新识别 1 个对象", RESTORED["basis"], RESTORED["note"]):
            expect(basis).to_contain_text(text)
        self.part("locate").click()
        expect(self.loc("[data-room-overlay]")).to_contain_text("生成 · 已恢复 · 石室")
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 9, 8 ·")
        self.assertFalse(self.calls(TOGGLE))
        self.assertFalse(self.calls(PREVIEW))

    def test_generated_preview_keeps_changed_layers_and_later_objects(self):
        self.data[SCAN].update(sites=[SECOND, LOCKED, RESTORED])
        # 兼容未重复发送持久化字段的预览，仍核对原清单和令牌。
        legacy = {k: v for k, v in RESTORED.items() if k not in ("persisted", "restored", "protected_layers")}
        self.data[PREVIEW].update(site=legacy)
        self.open()
        self.selected(RESTORED)
        self.hit(8, 7)
        self.selected(RESTORED)
        self.preview.click()
        self.phase("confirm")
        expect(self.status).to_contain_text("还原 2 层原地形")
        expect(self.status).to_contain_text("保留已改动的 1 层和后来添加的对象")
        expect(self.host.locator(".sc-basis")).to_contain_text("生成记录已恢复")
        expect(self.host.locator(".sc-review")).to_contain_text("保留 1 层 · 1 个对象")
        self.host.locator("summary").filter(has_text="保留对象").click()
        expect(self.host.locator(".sc-items")).to_contain_text("生成后放置")
        self.update(APPLY, history_warning="未能更新生成记录")
        self.update(SCAN, sites=[SECOND, LOCKED], history_warning="部分记录未能读取")
        self.submit(RESTORED)
        self.refreshed("删除成功", "warn")
        expect(self.receipt).to_contain_text("未能更新生成记录")
        expect(self.status).to_contain_text("部分记录未能读取")
        self.assertEqual(self.calls(PREVIEW), [self.request(RESTORED)])

    def test_restored_object_only_marker_does_not_expand_click_target(self):
        site = dict(RESTORED, cells=[], restored_layers=0)
        self.data[SCAN].update(sites=[SECOND, LOCKED, site])
        self.data[PREVIEW].update(site=site)
        self.open(cell=(12, 6))
        self.hit(8, 7)  # 后来放置的保留对象。
        self.selected(SECOND)
        self.hit(9, 8)
        self.selected(site)
        expect(self.host.locator(".sc-total")).to_contain_text("0 格 · 1 个对象")
        self.preview.click()
        self.phase("confirm")
        self.hit(10, 8)  # 定位框旁的空格不应命中结构并取消预览。
        self.phase("confirm")
        self.assertEqual(self.calls(PREVIEW), [self.request(site)])

    def test_map_hint_wins_over_generated_priority_and_location_only_stays_locked(self):
        self.data[SCAN].update(sites=[ROOM, dict(SECOND, generated=True),
                                      dict(LOCKED, generated=True, persisted=False, protected_layers=1)])
        self.open(cell=(4, 4))
        self.selected(ROOM)
        expect(self.part("index").first).to_contain_text("本次生成")
        expect(self.part("index").first).not_to_contain_text("已保存")
        row = self.loc('[data-site-index="23"]')
        expect(row).to_contain_text("生成 · 仅本次")
        expect(row).to_contain_text("#23 · 仅定位")
        row.click()
        self.selected(LOCKED)
        expect(self.status).to_contain_text(LOCKED["note"])
        expect(self.part("locate")).to_be_enabled()
        expect(self.preview).to_be_disabled()
        self.assertFalse(self.calls(PREVIEW))

    def test_scan_warning_survives_selection_and_failure_until_clean_scan(self):
        warning = "记录 <history> 读取异常"
        self.data[SCAN].update(sites=[ROOM, dict(SECOND, generated=True, persisted=True), LOCKED],
                              history_warning=warning)
        self.open()
        expect(self.status).to_contain_text(warning)
        expect(self.part("index").first).not_to_contain_text("已保存")
        self.loc('[data-site-index="7"]').click()
        self.selected(ROOM)
        expect(self.status).to_contain_text(warning)
        self.update(SCAN, ok=False, error="扫描中断", history_warning="记录损坏")
        self.part("refresh").click()
        expect(self.status).to_contain_text("扫描中断")
        expect(self.status).to_contain_text("记录损坏")
        self.selected(None)
        self.update(SCAN, history_warning="")
        self.part("refresh").click()
        self.phase("browse")
        expect(self.status).not_to_contain_text("记录损坏")
        expect(self.part("index").first).to_contain_text("生成 · 已保存")
        self.selected(None)

    def test_unverified_removal_keeps_error_and_history_warning_after_rescan(self):
        self.open()
        self.review()
        self.update(APPLY, verified=False, error="删除后核验中断", history_warning="记录更新失败")
        self.submit()
        self.refreshed("删除结果未核验")
        expect(self.receipt).to_contain_text("删除后核验中断")
        expect(self.receipt).to_contain_text("记录更新失败")
        expect(self.receipt).not_to_contain_text("删除成功")

    def test_map_cell_selects_nonfirst_record_and_matching_preview(self):
        self.open(cell=(12, 6))
        self.selected(SECOND)
        self.update(PREVIEW, site=SECOND, confirmation="tower-only")
        self.preview.click()
        self.phase("confirm")
        expect(self.status).to_contain_text("石塔")
        self.assertEqual(self.calls(PREVIEW), [self.request(SECOND)])
        self.assertFalse(self.calls(APPLY))
        self.update(APPLY, deleted_cells=2, deleted_layers=3, deleted_objects=0,
                    requested_cells=2, requested_objects=0)
        self.update(SCAN, sites=[ROOM, LOCKED], empty_count=3)
        self.submit(SECOND, "tower-only")
        self.refreshed("石塔", "ok")
        expect(self.receipt).to_contain_text("2 格 · 3 层 · 0 个对象")

    def test_blank_inside_bounds_and_kept_object_are_not_targets(self):
        self.open(cell=(6, 6))
        self.selected(None)
        self.hit(8, 7)
        self.selected(None)
        self.hit(9, 8)  # 只有附属对象，没有目标图层。
        self.selected(ROOM)
        self.hit(12, 6, local=True)
        self.selected(SECOND)
        for cell in ((6, 6), (8, 7)):
            self.hit(*cell)
            self.selected(SECOND)
        self.hit(5, 5)
        self.selected(ROOM)
        self.assertFalse(self.calls(PREVIEW))

    def test_read_only_connection_can_locate_only(self):
        self.data["connection_status"]["writable"] = False
        self.open()
        self.selected(ROOM)
        expect(self.preview).to_be_disabled()
        expect(self.part("locate")).to_be_enabled()
        expect(self.toggle).to_be_disabled()
        self.assertFalse(self.calls(TOGGLE))

    def test_main_map_toggle_off_requires_new_authorization(self):
        self.goto("map")
        self.toggle.click()
        expect(self.toggle).to_have_attribute("aria-checked", "true")
        self.update(TOGGLE, write_enabled=False)
        self.toggle.click()
        expect(self.toggle).to_have_attribute("aria-checked", "false")
        self.entry.click()
        self.phase("browse")
        expect(self.preview).to_contain_text("开启编辑")
        self.assertEqual(self.calls(TOGGLE), [dict(self.owner, enabled=True), dict(enabled=False)])
        self.assertFalse(self.calls(PREVIEW))

    def test_unverified_site_cannot_preview_even_with_edit_enabled(self):
        self.goto("map")
        self.toggle.click()
        expect(self.toggle).to_have_attribute("aria-checked", "true")
        self.entry.click()
        self.phase("browse")
        expect(self.preview).to_have_text("预览删除")
        self.loc('[data-site-index="23"]').click()
        self.selected(LOCKED)
        expect(self.part("locate")).to_be_enabled()
        expect(self.preview).to_be_disabled()
        expect(self.status).to_contain_text(LOCKED["note"])
        self.assertEqual(self.calls(TOGGLE), [dict(self.owner, enabled=True)])
        self.assertFalse(self.calls(PREVIEW))

    def test_enable_reply_for_another_world_blocks_preview(self):
        self.open()
        self.update(TOGGLE, world_session=OTHER_SESSION)
        self.preview.click()
        expect(self.status).to_have_attribute("data-tone", "error")
        self.phase("browse")
        expect(self.confirm).to_be_hidden()
        expect(self.toggle).to_have_attribute("aria-checked", "false")
        self.assertEqual(self.calls(TOGGLE)[0], dict(self.owner, enabled=True))
        self.assertFalse(self.calls(PREVIEW))

    def test_turn_off_edit_after_preview_blocks_confirmation(self):
        self.open()
        self.review()
        self.update(MAP, write_enabled=False)
        self.js("() => CTWLive.refresh()")
        expect(self.toggle).to_have_attribute("aria-checked", "false")
        if self.confirm.is_visible() and self.confirm.is_enabled():
            self.confirm.click()
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_contain_text("开启编辑")

    def test_cancel_then_change_selection_discards_confirmation(self):
        self.open("list")
        expect(self.preview).to_contain_text("开启编辑")
        self.review()
        self.part("cancel").click()
        self.phase("browse")
        expect(self.status).to_contain_text("取消")
        expect(self.confirm).to_be_hidden()
        self.preview.click()
        self.phase("confirm")
        self.hit(12, 6)
        self.selected(SECOND)
        self.phase("browse")
        expect(self.confirm).to_be_hidden()
        self.assertEqual(self.calls(PREVIEW), [self.request()] * 2)
        self.assertEqual(len(self.calls(TOGGLE)), 1)

    def test_cancel_inflight_preview_ignores_late_reply(self):
        self.open()
        self.defer(PREVIEW)
        self.preview.click()
        self.pending(PREVIEW)
        self.phase("preview")
        self.part("cancel").click()
        self.phase("browse")
        self.release(PREVIEW)
        expect(self.status).to_contain_text("取消")
        expect(self.confirm).to_be_hidden()
        self.assertEqual(self.calls(PREVIEW), [self.request()])

    def test_fast_double_click_preview_is_not_consent(self):
        self.open()
        self.preview.dblclick()
        self.assertEqual(self.calls(PREVIEW), [self.request()])
        self.assertFalse(self.calls(APPLY))
        # 快速返回时，原位置可能已变为取消按钮。两种结果均须重新明确确认。
        if self.host.get_attribute("data-phase") == "browse":
            expect(self.status).to_contain_text("取消")
            expect(self.confirm).to_be_hidden()
        else:
            self.phase("confirm")
            expect(self.confirm).to_be_visible()

    def test_confirm_twice_submits_once_then_refreshes_map_before_sites(self):
        self.open()
        self.review()
        self.defer(APPLY)
        self.defer(MAP)
        self.update(SCAN, sites=[SECOND, LOCKED], empty_count=3)
        self.submit(double=True)
        self.pending(APPLY)
        self.phase("apply")
        expect(self.confirm).to_be_disabled()
        expect(self.part("refresh")).to_be_disabled()
        self.release(APPLY)
        self.pending(MAP)
        self.phase("scan")
        self.assertEqual(self.calls(SCAN), [self.owner])
        self.release(MAP)
        self.refreshed("删除成功", "ok")
        expect(self.receipt).to_contain_text("3 格 · 4 层 · 1 个对象")
        expect(self.part("index")).to_have_count(2)
        expect(self.loc('[data-site-index="7"]')).to_have_count(0)

    def test_switch_world_same_pid_and_signature_after_preview(self):
        self.open()
        self.review()
        self.update(MAP, world_session=OTHER_SESSION)
        self.js("() => CTWLive.refresh()")
        expect(self.toggle).to_have_attribute("aria-checked", "false")
        self.assertIn(dict(enabled=False), self.calls(TOGGLE))
        if self.confirm.is_visible() and self.confirm.is_enabled():
            self.confirm.click()
        expect(self.confirm).to_be_hidden()
        self.selected(None)

    def test_stale_or_changed_preview_cannot_be_confirmed(self):
        self.open()
        for changes in (dict(world_session=OTHER_SESSION), dict(confirmation=""),
                        dict(site=dict(ROOM, token="f"*64)), dict(site=dict(ROOM, record_index=19)),
                        dict(site=dict(ROOM, cells=[[4, 4, 3], [5, 5, 2], [10, 9, 3]])),
                        dict(site=dict(ROOM, objects=[dict(ROOM["objects"][0], serial=99)]))):
            with self.subTest(change=changes):
                self.update(PREVIEW, **changes)
                self.preview.click()
                expect(self.status).to_have_attribute("data-tone", "error")
                expect(self.confirm).to_be_hidden()
                self.selected(None)
                self.part("refresh").click()
                self.phase("browse")
                self.selected(None)
                self.loc('[data-site-index="7"]').click()
                self.selected(ROOM)

    def test_refresh_invalidates_preview_even_if_record_index_is_reused(self):
        self.open(cell=(4, 4))
        self.review()
        self.update(SCAN, sites=[dict(SECOND, record_index=7)])
        self.part("refresh").click()
        expect(self.part("index")).to_contain_text("石塔")
        self.selected(None)
        expect(self.confirm).to_be_hidden()
        self.assertEqual(self.calls(SCAN), [self.owner, self.owner])

    def test_expired_confirmation_is_not_sent_after_120_seconds(self):
        self.page.clock.install()
        self.open()
        self.review()
        self.reply(APPLY, dict(ok=False, submitted=False, error="预览已过期或本局已变化，请重新预览"))
        start = self.js("Date.now()")
        self.page.clock.fast_forward(121_000)
        self.assertGreater(self.js("Date.now()") - start, 120_000)
        if self.confirm.is_visible() and self.confirm.is_enabled():
            self.confirm.click()
        # tearDown 统一检查 apply 必须为零，避免一次越界提交报告两次失败。

    def test_backend_rejects_expired_key_without_retry(self):
        self.open()
        self.review()
        self.reply(APPLY, dict(ok=False, submitted=False, error="确认已失效"))
        self.submit()
        expect(self.receipt).to_contain_text("删除失败")
        expect(self.receipt).to_contain_text("确认已失效")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_enabled()
        self.assertEqual(self.calls(SCAN), [self.owner])

    def test_partial_receipt_preserves_counts_through_refresh(self):
        self.open("list")
        self.review()
        self.update(APPLY, ok=False, verified=False, deleted_cells=0, deleted_layers=0,
                    error="图层已变化")
        self.submit()
        self.refreshed("部分完成")
        expect(self.receipt).to_contain_text("0 格 · 0 层 · 1 个对象")
        expect(self.receipt).to_contain_text("图层已变化")

    def test_transport_failure_is_unknown_and_never_retried(self):
        self.open()
        self.review()
        self.defer(APPLY)
        self.submit()
        self.release(APPLY, "IPC disconnected")
        self.refreshed("删除结果未核验")
        expect(self.receipt).to_contain_text("IPC disconnected")

    def test_stale_receipt_never_claims_success(self):
        self.open()
        self.review()
        self.update(APPLY, world_session=OTHER_SESSION)
        self.submit()
        expect(self.status).to_contain_text("过期")
        expect(self.receipt).to_be_hidden()
        self.selected(None)
        self.assertEqual(self.calls(SCAN), [self.owner])

    def failed_refresh(self):
        self.open()
        self.review()
        self.update(MAP, ok=False, error="地图读取中断")
        self.submit()
        expect(self.status).to_have_attribute("data-tone", "error")
        expect(self.receipt).to_contain_text("删除成功")
        self.selected(None)
        self.assertEqual(self.calls(SCAN), [self.owner])
        self.update(MAP)

    def test_map_refresh_failure_gives_actionable_recovery(self):
        self.failed_refresh()
        if "重新打开" in self.status.inner_text():
            expect(self.confirm).to_be_hidden()
            return
        expect(self.status).to_contain_text("刷新")
        before = len(self.calls(MAP))
        self.part("refresh").click()
        self.phase("browse")
        self.assertGreater(len(self.calls(MAP)), before, "提示刷新重试，但未重读地图：" + self.status.inner_text())
        self.refreshed("删除成功", "ok")

    def test_reopen_after_map_failure_rescans_without_resubmitting(self):
        self.failed_refresh()
        self.loc('.dialog-head [data-action="close-dialog"]').click()
        self.entry.click()
        self.phase("browse")
        self.assertEqual(self.calls(SCAN), [self.owner, self.owner])
        expect(self.confirm).to_be_hidden()
        expect(self.receipt).to_be_hidden()
        self.assertEqual(len(self.calls(PREVIEW)), 1)

    def test_wrong_scan_owner_and_duplicate_cells_rejected(self):
        self.goto("map")
        self.update(SCAN, world_session=OTHER_SESSION)
        self.entry.click()
        expect(self.status).to_contain_text("过期")
        self.selected(None)
        self.update(SCAN, sites=[dict(ROOM, cells=ROOM["cells"] + [[4, 4, 2]])])
        self.part("refresh").click()
        expect(self.status).to_contain_text("异常")
        expect(self.part("index")).to_have_count(0)
        self.selected(None)
        self.update(SCAN)
        self.part("refresh").click()
        expect(self.part("index")).to_have_count(3)
        self.selected(None)
        self.assertFalse(self.calls(PREVIEW))

    def test_preview_returned_after_disconnect_is_discarded(self):
        self.open()
        self.defer(PREVIEW)
        self.preview.click()
        self.pending(PREVIEW)
        # connection_status 可并发返回。map_scan 和预览共用队列，释放预览前不能等待整次刷新。
        self.reply("connection_status", dict(connected=False, reason="游戏已退出"))
        self.js("() => { CTWLive.refresh() }")
        expect(self.toggle).to_have_attribute("aria-checked", "false")
        self.release(PREVIEW)
        self.phase("browse")
        expect(self.confirm).to_be_hidden()
        self.selected(None)
        self.assertEqual(self.calls(PREVIEW), [self.request()])

    def test_incomplete_receipt_is_unverified_and_refreshes(self):
        self.open()
        self.review()
        incomplete = self.data[APPLY].copy()
        del incomplete["deleted_layers"]
        self.reply(APPLY, incomplete)
        self.submit()
        self.refreshed("删除结果未核验")

    def test_receipt_counts_disagreeing_with_plan_cannot_claim_success(self):
        self.open()
        self.review()
        self.update(APPLY, deleted_cells=2)
        self.submit()
        expect(self.receipt).to_be_visible()
        self.assertNotIn("删除成功", self.receipt.inner_text())
        self.refreshed("删除结果未核验")


if __name__ == "__main__":
    unittest.main()
