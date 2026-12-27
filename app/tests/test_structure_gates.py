"""结构传送门离线回归。运行 python -B -X utf8 app/tests/test_structure_gates.py -v"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


MAP = "map_scan"
SCAN = "scan_structure_portals"
TOGGLE = "set_map_write_enabled"
PREVIEW = "preview_structure_activation"
APPLY = "apply_structure_activation"
CONFIRMATION = "mock-gate-once"
OTHER_SESSION = "c" * 64

# 11 与 12 相邻，12 和 13 同格且属于不同类型。编号不等于列表下标。
MAIN = dict(serial=11, id="portal", name="主传送门", col=16, row=8, token="1" * 64,
            active=False, parts=[True, False, True, False, True], ready=True, note="")
NEAR = dict(MAIN, serial=12, id="primal_portal", name="原始主传送门", col=17,
            token="2" * 64, parts=[False, True, True, True, True])
SAME = dict(MAIN, serial=13, col=17, token="3" * 64, parts=[True] * 5)
ACTIVE = dict(MAIN, serial=24, col=30, row=12, token="4" * 64, parts=[True] * 5,
              active=True, ready=False, note="已激活，无需重复操作")
UNKNOWN = dict(NEAR, serial=35, col=7, row=13, token="5" * 64, active=None,
               parts=[], ready=False, note="传送门还未完成初始化")
BLOCKED = dict(MAIN, serial=46, col=30, row=4, token="6" * 64, ready=False,
               note="当前结构门的部件处理逻辑未匹配，未提交")
GATES = [MAIN, NEAR, SAME, ACTIVE, UNKNOWN, BLOCKED]
DONE = dict(MAIN, token="f" * 64, parts=[True] * 5, active=True, ready=False, note=ACTIVE["note"])


class StructureGates(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.data = fixtures()
        self.map = m = self.data[MAP]
        self.world = {key: m[key] for key in ("pid", "signature", "world_session")}
        self.owner = {"expected_" + key: value for key, value in self.world.items()}
        self.data["connection_status"].update(connected=True, pid=m["pid"], build=27594712, writable=True)
        self.data[TOGGLE].update(self.world, write_enabled=True)
        self.data[SCAN] = dict(self.world, ok=True, portals=GATES)
        self.data[PREVIEW] = dict(self.world, ok=True, portal=MAIN, confirmation=CONFIRMATION)
        self.data[APPLY] = dict(self.world, ok=True, submitted=True, verified=True,
                                added=2, portal=DONE, error=None)
        self.expected_actions = []
        self.needs_edit = True
        self.errors = []
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1440, height=960))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4500)
        self.page.on("pageerror", lambda e: self.errors.append(str(e)))
        self.js, self.loc = self.page.evaluate, self.page.locator
        self.host = self.loc("#structure-gates")
        self.canvas = self.part("map")
        self.status = self.part("status")
        self.preview = self.part("preview")
        self.confirm = self.part("confirm")
        self.receipt = self.part("receipt")
        self.locate = self.part("locate")
        self.refresh = self.part("refresh")

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.js("window.__CTW_ERRORS || []"), [])
        self.assertEqual(self.js("Object.keys(__pending).filter(k => __pending[k].length)"), [])
        self.check_actions()
        for args in self.calls(SCAN):
            self.assertEqual(args, self.owner)

    def part(self, key):
        return self.host.locator(f"[data-gate-{key}]")

    def row(self, gate):
        return self.host.locator(f'[data-gate-serial="{gate["serial"]}"]')

    def calls(self, name):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", name)

    def check_actions(self):
        # 逐次核对授权、预览与提交，旧版直接激活及无关写入均不应出现。
        names = (TOGGLE, "activate_structure_portal", "place_structure")
        prefixes = ("preview_structure_", "apply_", "map_apply_", "map_replace_")
        actions = [[call["name"], call.get("args")] for call in self.js("__callArgs")
                   if call["name"] in names or call["name"].startswith(prefixes)]
        self.assertEqual(actions, self.expected_actions)

    def after_submit(self):
        events = self.js("__calls")
        return [k for k in events[events.index(APPLY):] if k in (APPLY, MAP, SCAN, PREVIEW, TOGGLE)]

    def update(self, name, **changes):
        self.js("([k, v]) => { __F[k] = v }", [name, dict(self.data[name], **changes)])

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

    def phase(self, value):
        expect(self.host).to_have_attribute("data-phase", value)

    def goto(self, workbench=False):
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(self.data, ensure_ascii=False)))
        url = (APP / "dist/index.html").as_uri() + "?page=map"
        self.page.goto(url + ("&view=structures" if workbench else ""))
        self.assertTrue(self.js("typeof CTWStructureGates === 'function' && !!window.CTWLive"),
                        "dist 页面未加载结构传送门脚本")
        self.entry = self.loc('[data-v2="activate-structure-portal"]' if workbench
                              else '[data-structure-gates="map"]')
        expect(self.loc("#structure-filter" if workbench else "#map-canvas")).to_be_visible()
        expect(self.entry).to_be_visible()
        expect(self.entry).to_be_enabled()
        self.assertFalse(self.calls(SCAN))

    def opened(self):
        self.entry.click()
        expect(self.canvas).to_be_visible()
        expect(self.part("size")).to_have_text(f'{self.map["width"]} × {self.map["height"]}')
        expect(self.part("count")).to_have_text("共 6 座 · 3 座可激活")
        self.phase("browse")
        self.assertEqual(self.calls(SCAN), [self.owner])
        self.check_actions()

    def selected(self, gate):
        self.phase("browse")
        expect(self.host.locator('[data-gate-serial][aria-pressed="true"]')).to_have_attribute(
            "data-gate-serial", str(gate["serial"]))
        expect(self.part("title")).to_have_text(f'#{gate["serial"]} {gate["name"]}')
        expect(self.part("coords")).to_have_text(f'坐标 ({gate["col"]}, {gate["row"]})')
        parts = gate["parts"]
        active = {None: "状态未知", True: "已激活", False: "未激活"}[gate["active"]]
        if gate["active"] and sum(parts) != 5:
            active = "部件不全"
        expect(self.part("active")).to_have_text(active)
        expect(self.part("total")).to_have_text(f"{sum(parts)} / 5 件" if parts else "部件未知")
        states = ["present" if v else "missing" for v in parts] or ["unknown"] * 5
        self.assertEqual(self.part("part").evaluate_all("els => els.map(e => e.dataset.state)"), states)

    def select(self, gate):
        self.row(gate).click()
        self.selected(gate)

    def open(self, gate=MAIN, workbench=False):
        self.goto(workbench)
        self.opened()
        self.select(gate)

    def target(self, gate):
        return dict(self.owner, serial=gate["serial"], token=gate["token"])

    def request_preview(self, gate=MAIN):
        if self.needs_edit:
            self.expected_actions.append([TOGGLE, dict(self.owner, enabled=True)])
            self.needs_edit = False
        self.expected_actions.append([PREVIEW, self.target(gate)])
        self.preview.click()
        self.check_actions()

    def review(self, gate=MAIN, confirmation=CONFIRMATION):
        self.update(PREVIEW, portal=gate, confirmation=confirmation)
        self.request_preview(gate)
        self.phase("confirm")
        expect(self.confirm).to_be_enabled()
        expect(self.preview).to_be_hidden()
        expect(self.locate).to_be_disabled()
        expect(self.part("countdown")).to_be_visible()
        expect(self.status).to_contain_text(f'#{gate["serial"]} {gate["name"]} ({gate["col"]}, {gate["row"]})')
        expect(self.status).to_contain_text("请核对后确认")

    def submit(self, gate=MAIN, confirmation=CONFIRMATION, double=False):
        self.expected_actions.append([APPLY, dict(self.target(gate), confirmation=confirmation)])
        if double:
            self.confirm.dblclick()
        else:
            self.confirm.click()
        self.check_actions()

    def unselected(self):
        self.phase("browse")
        expect(self.host.locator('[data-gate-serial][aria-pressed="true"]')).to_have_count(0)
        expect(self.part("title")).to_have_text("尚未选择传送门")
        expect(self.preview).to_be_disabled()
        expect(self.confirm).to_be_hidden()
        expect(self.locate).to_be_disabled()

    def invalidated(self):
        expect(self.status).to_contain_text("地图或游戏会话已变化")
        expect(self.status).to_have_attribute("data-tone", "error")
        expect(self.refresh).to_be_disabled()
        expect(self.part("serial")).to_have_count(0)
        self.unselected()

    def click_main_map(self, gate):
        expect(self.loc("[data-map-write-toggle]")).to_be_enabled()
        canvas = self.loc("#map-canvas")
        box = canvas.bounding_box()
        w, h = self.map["width"], self.map["height"]
        zoom = float(self.loc("#zoom-label").inner_text().rstrip("%")) / 100
        size = min(box["width"] / w, box["height"] / h) * zoom
        col, row = gate["col"], gate["row"]
        canvas.click(position=dict(x=box["width"] / 2 + (col + .5 - w / 2) * size,
                                   y=box["height"] / 2 + (row + .5 - h / 2) * size))
        expect(self.loc("#coordinate-text")).to_contain_text(f"坐标 {col}, {row} ·")

    def point(self, gate, dx=0, dy=0):
        expect(self.part("zoom")).to_have_text("100%")
        box = self.canvas.bounding_box()
        return dict(x=box["width"] * (gate["col"] + .5) / self.map["width"] + dx,
                    y=box["height"] * (gate["row"] + .5) / self.map["height"] + dy)

    def test_workbench_double_confirm_reads_back_then_locates_on_main_map(self):
        self.open(workbench=True)
        expect(self.preview).to_have_text("开启编辑并预览")
        expect(self.part("note")).to_contain_text("2 个部件")
        self.review()
        expect(self.status).to_contain_text("将补齐 2 个部件（第 2、4 件）")
        expect(self.part("part")).to_have_text(["1已有", "2待补", "3已有", "4待补", "5已有"])

        # 分开返回回执、主图和新门列表，确保定位使用刷新后的图层。
        front, inner = self.map["front"].copy(), self.map["w2"].copy()
        index = MAIN["row"] * self.map["width"] + MAIN["col"]
        front[index], inner[index] = 8, 17
        self.update(MAP, front=front, w2=inner)
        self.update(SCAN, portals=[DONE, *GATES[1:]])
        for name in (APPLY, MAP, SCAN):
            self.defer(name)
        self.submit(double=True)
        self.pending(APPLY)
        self.phase("apply")
        expect(self.confirm).to_be_disabled()
        expect(self.refresh).to_be_disabled()
        expect(self.locate).to_be_disabled()
        self.assertEqual(self.after_submit(), [APPLY])
        self.release(APPLY)
        self.pending(MAP)
        expect(self.receipt).to_have_attribute("data-tone", "ok")
        expect(self.receipt).to_contain_text("激活成功")
        expect(self.receipt).to_contain_text("#11 主传送门 (16, 8)")
        expect(self.receipt).to_contain_text("实际新增 2 个部件")
        expect(self.locate).to_be_disabled()
        self.assertEqual(self.after_submit(), [APPLY, MAP])
        self.release(MAP)
        self.pending(SCAN)
        expect(self.part("serial")).to_have_count(0)
        expect(self.locate).to_be_disabled()
        self.release(SCAN)
        self.selected(DONE)
        expect(self.part("count")).to_have_text("共 6 座 · 2 座可激活")
        expect(self.row(DONE)).to_have_attribute("data-state", "active")
        expect(self.preview).to_be_disabled()
        expect(self.confirm).to_be_hidden()
        self.assertEqual(self.after_submit(), [APPLY, MAP, SCAN])
        self.locate.click()
        expect(self.host).to_have_count(0)
        expect(self.loc("#map-canvas")).to_be_visible()
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 16, 8 ·")
        expect(self.loc("#coordinate-text")).to_contain_text("#8 · 内层")
        expect(self.loc("#coordinate-text")).to_contain_text("#17")
        expect(self.loc("#map-selection-details .mw-meta")).to_contain_text("1 格")
        self.assertGreaterEqual(int(self.loc("#zoom-label").inner_text().rstrip("%")), 400)

    def test_map_unique_cell_preselected_and_non_structure_filtered(self):
        self.data[SCAN]["portals"] = [*GATES, dict(MAIN, id="magic_portal", serial=77)]
        self.goto()
        self.click_main_map(MAIN)
        self.opened()
        self.selected(MAIN)
        expect(self.part("serial")).to_have_count(6)
        expect(self.part("part")).to_have_text(["1已有", "2缺少", "3已有", "4缺少", "5已有"])
        expect(self.row(MAIN)).to_have_attribute("data-state", "ready")
        self.canvas.click(position=dict(x=12, y=12))
        self.selected(MAIN)

    def test_ambiguous_cell_and_offset_markers_cancel_old_confirmation(self):
        self.goto()
        self.click_main_map(NEAR)
        self.opened()
        self.unselected()
        expect(self.status).to_contain_text("相邻或同格")
        self.canvas.click(position=self.point(MAIN))
        self.selected(MAIN)
        # 适配全图时这两个编号被分别向右和向下错开，命中编号而非格心。
        right, down = self.point(NEAR, dx=33), self.point(SAME, dy=33)
        self.canvas.hover(position=right)
        expect(self.part("hover")).to_contain_text("#12 原始主传送门 (17, 8) · 未激活")
        self.canvas.click(position=right)
        self.selected(NEAR)
        expect(self.part("note")).to_contain_text("同格有多座门")
        self.review(NEAR)
        expect(self.status).to_contain_text("第 1 件")
        self.canvas.click(position=down)
        self.selected(SAME)
        expect(self.confirm).to_be_hidden()
        expect(self.part("countdown")).to_be_hidden()
        self.review(SAME, "mock-same-cell")
        expect(self.status).to_contain_text("5 个部件已齐，无需补件")
        self.part("cancel").click()
        expect(self.status).to_contain_text("已取消，未提交激活")
        self.selected(SAME)
        self.select(NEAR)
        self.assertFalse(self.calls(APPLY))

    def test_canvas_click_targets_only_the_nearby_primal_gate(self):
        self.goto()
        self.opened()
        # 单独派发 click，验证实际点击位置优先于之前悬停的另一座门。
        self.canvas.hover(position=self.point(MAIN))
        expect(self.part("hover")).to_contain_text("#11 主传送门")
        pos = self.point(NEAR, dx=33)
        box = self.canvas.bounding_box()
        self.canvas.dispatch_event("click", dict(clientX=round(box["x"] + pos["x"]),
                                                 clientY=round(box["y"] + pos["y"]), button=0))
        self.selected(NEAR)
        self.review(NEAR)
        updated = dict(NEAR, active=True, parts=[True] * 5, ready=False, token="a" * 64, note=ACTIVE["note"])
        self.update(APPLY, portal=updated, added=1)
        self.update(SCAN, portals=[MAIN, updated, *GATES[2:]])
        self.submit(NEAR)
        self.selected(updated)
        expect(self.receipt).to_contain_text("#12 原始主传送门 (17, 8)")
        expect(self.receipt).to_have_attribute("data-tone", "ok")
        expect(self.row(SAME)).to_have_attribute("data-state", "ready")
        expect(self.row(MAIN)).to_have_attribute("data-state", "ready")
        expect(self.preview).to_be_disabled()

    def test_zoom_pan_wheel_and_fit_keep_hit_testing_in_sync(self):
        self.open()
        unit = self.canvas.bounding_box()["width"] / self.map["width"]
        expect(self.part("zoom-out")).to_be_disabled()
        self.part("zoom-in").click()
        expect(self.part("zoom")).to_have_text("150%")
        self.part("zoom-out").click()
        expect(self.part("zoom")).to_have_text("100%")
        self.part("zoom-in").click()
        self.part("zoom-in").click()
        # 当前 40 × 20 小图在这个窗口里放大到 200% 即达上限。
        expect(self.part("zoom")).to_have_text("200%")
        expect(self.part("zoom-in")).to_be_disabled()
        box = self.canvas.bounding_box()
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        mouse = self.page.mouse
        self.canvas.click(position=dict(x=box["width"] / 2 + unit * 2, y=box["height"] / 2))
        self.selected(NEAR)
        # 从另一座门上起拖，松手时编号跟着平移，但不应触发选门。
        mouse.move(x, y)
        expect(self.part("hover")).to_contain_text("#11 主传送门")
        mouse.down()
        mouse.move(x - 80, y - 30, steps=5)
        mouse.up()
        self.selected(NEAR)
        self.canvas.click(position=dict(x=box["width"] / 2 - 80, y=box["height"] / 2 - 30))
        self.selected(MAIN)
        mouse.wheel(0, 120)
        expect(self.part("zoom")).to_have_text("160%")
        mouse.wheel(0, -120)
        expect(self.part("zoom")).to_have_text("200%")
        self.part("fit").click()
        expect(self.part("zoom-out")).to_be_disabled()
        self.canvas.click(position=self.point(ACTIVE))
        self.selected(ACTIVE)

    def test_active_blocked_and_unknown_gates_only_allow_location(self):
        self.goto()
        self.opened()
        for gate in (ACTIVE, BLOCKED, UNKNOWN):
            with self.subTest(serial=gate["serial"]):
                self.canvas.click(position=self.point(gate))
                self.selected(gate)
                state = "active" if gate["active"] else "other"
                expect(self.row(gate)).to_have_attribute("data-state", state)
                expect(self.part("note")).to_contain_text(gate["note"])
                expect(self.status).to_contain_text("已激活" if gate["active"] else "不可激活")
                expect(self.preview).to_be_disabled()
                expect(self.locate).to_be_enabled()
        self.locate.click()
        expect(self.host).to_have_count(0)
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 7, 13 ·")

    def test_read_only_session_can_locate_but_not_enable_edit(self):
        self.data["connection_status"]["writable"] = False
        self.open(NEAR)
        expect(self.preview).to_have_text("仅可查看")
        expect(self.preview).to_be_disabled()
        expect(self.status).to_contain_text("仅可查看和定位")
        self.locate.click()
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 17, 8 ·")

    def test_late_preview_cannot_reselect_previous_gate_or_undo_cancel(self):
        self.open()
        self.defer(PREVIEW)
        self.request_preview()
        self.pending(PREVIEW)
        expect(self.preview).to_be_disabled()
        self.select(NEAR)
        self.release(PREVIEW)
        self.selected(NEAR)
        expect(self.confirm).to_be_hidden()
        self.update(PREVIEW, portal=NEAR)
        self.defer(PREVIEW)
        self.request_preview(NEAR)
        self.pending(PREVIEW)
        self.part("cancel").click()
        self.release(PREVIEW)
        self.selected(NEAR)
        expect(self.status).to_contain_text("已取消")
        expect(self.confirm).to_be_hidden()
        self.review(NEAR, "fresh-preview")

    def test_changed_preview_or_empty_confirmation_never_arms_submit(self):
        self.open()
        for change in (dict(serial=12), dict(id="primal_portal"), dict(col=17), dict(row=9),
                       dict(token=NEAR["token"]), dict(name="另一座门"), dict(ready=False),
                       dict(active=None), dict(parts=[False, True, True, False, True]), {}):
            with self.subTest(change=change):
                self.update(PREVIEW, portal=dict(MAIN, **change),
                            confirmation=CONFIRMATION if change else " ")
                self.request_preview()
                expect(self.status).to_contain_text("无法预览")
                expect(self.status).to_have_attribute("data-tone", "error")
                expect(self.confirm).to_be_hidden()
                expect(self.preview).to_be_enabled()
                self.selected(MAIN)

    def test_preview_must_not_change_active_flag_for_same_token(self):
        self.open()
        self.update(PREVIEW, portal=dict(MAIN, active=True))
        self.request_preview()
        expect(self.host).to_have_attribute("aria-busy", "false")
        self.assertEqual(self.host.get_attribute("data-phase"), "browse",
                         f'同一门的 active 从 false 变为 true，仍允许确认。{self.status.inner_text()}')
        expect(self.status).to_contain_text("无法预览")
        expect(self.confirm).to_be_hidden()

    def test_blur_expiry_and_manual_rescan_discard_confirmation(self):
        self.page.clock.install()
        self.open()
        self.review()
        self.js("window.dispatchEvent(new Event('blur'))")
        expect(self.status).to_contain_text("窗口已失去焦点")
        expect(self.confirm).to_be_hidden()
        self.review(confirmation="expires")
        self.page.clock.fast_forward(121_000)
        expect(self.status).to_contain_text("预览已过期")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_enabled()
        self.review(confirmation="rescan")
        self.refresh.click()
        self.selected(MAIN)
        expect(self.confirm).to_be_hidden()
        self.assertEqual(self.calls(SCAN), [self.owner, self.owner])

    def test_same_serial_with_new_token_requires_reselection(self):
        self.open()
        self.review()
        changed = dict(MAIN, token="d" * 64, parts=[True, True, True, False, True])
        self.update(SCAN, portals=[changed, *GATES[1:]])
        self.refresh.click()
        expect(self.part("count")).to_have_text("共 6 座 · 3 座可激活")
        self.unselected()
        self.select(changed)
        self.review(changed, "changed-token")
        expect(self.status).to_contain_text("将补齐 1 个部件（第 4 件）")

    def test_wrong_world_edit_reply_stops_before_preview(self):
        self.open()
        self.update(TOGGLE, world_session=OTHER_SESSION)
        self.expected_actions.append([TOGGLE, dict(self.owner, enabled=True)])
        self.preview.click()
        expect(self.status).to_contain_text("无法在本局开启地图编辑")
        expect(self.loc("[data-map-write-toggle]")).to_have_attribute("aria-checked", "false")
        expect(self.confirm).to_be_hidden()
        self.assertFalse(self.calls(PREVIEW))

    def test_revoked_edit_in_same_world_requires_new_authorization(self):
        self.open()
        self.review()
        self.update(MAP, write_enabled=False)
        self.js("() => CTWLive.refresh()")
        expect(self.loc("[data-map-write-toggle]")).to_have_attribute("aria-checked", "false")
        expect(self.status).to_contain_text("地图编辑已关闭")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_have_text("开启编辑并预览")
        self.selected(MAIN)
        self.needs_edit = True
        self.review(confirmation="re-enabled")

    def test_world_changes_while_awaiting_confirmation(self):
        self.open()
        self.review()
        self.update(MAP, world_session=OTHER_SESSION)
        self.update(TOGGLE, write_enabled=False)
        self.expected_actions.append([TOGGLE, dict(enabled=False)])
        self.js("() => CTWLive.refresh()")
        self.invalidated()

    def test_foreign_scan_reply_never_displays_old_gates(self):
        self.goto()
        self.update(SCAN, pid=self.world["pid"] + 1)
        self.entry.click()
        self.invalidated()
        self.assertEqual(self.calls(SCAN), [self.owner])

    def test_foreign_preview_error_invalidates_selection(self):
        self.open()
        self.update(PREVIEW, ok=False, signature="different-map", error="地图已切换")
        self.request_preview()
        self.invalidated()

    def test_foreign_receipt_never_refreshes_or_retries(self):
        self.open()
        self.review()
        self.update(APPLY, world_session=OTHER_SESSION)
        self.submit()
        self.invalidated()
        expect(self.receipt).to_have_attribute("data-tone", "error")
        expect(self.receipt).to_contain_text("回执无法核对")
        expect(self.receipt).to_contain_text("勿重复提交")
        self.assertEqual(self.after_submit(), [APPLY])

    def test_disconnect_before_delayed_apply_returns(self):
        self.open()
        self.review()
        self.defer(APPLY)
        self.submit()
        self.pending(APPLY)
        # 连接检查可独立完成。主图和编辑开关与提交共用 IPC 队列，不能在放行前等待整轮刷新。
        self.update("connection_status", connected=False, pid=None, reason="已退出本局")
        self.update(TOGGLE, write_enabled=False)
        self.expected_actions.append([TOGGLE, dict(enabled=False)])
        self.js("() => { void CTWLive.refresh(); }")
        expect(self.loc("[data-map-write-toggle]")).to_have_attribute("aria-checked", "false")
        self.release(APPLY)
        self.invalidated()
        expect(self.receipt).to_contain_text("回执无法核对")
        expect(self.receipt).not_to_contain_text("激活成功")
        self.assertEqual(self.after_submit(), [APPLY, TOGGLE])

    def test_rejected_without_submission_requires_fresh_confirmation(self):
        self.open()
        self.review()
        self.update(APPLY, ok=False, submitted=False, verified=False, added=0,
                    portal=None, error="确认已失效")
        self.submit()
        expect(self.receipt).to_have_attribute("data-tone", "error")
        expect(self.receipt).to_contain_text("激活失败，未提交")
        expect(self.receipt).to_contain_text("确认已失效")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_enabled()
        self.assertEqual(self.after_submit(), [APPLY])
        self.review(confirmation="second-confirmation")
        self.assertEqual(len(self.calls(APPLY)), 1)
        self.update(APPLY)
        self.update(SCAN, portals=[DONE, *GATES[1:]])
        self.submit(confirmation="second-confirmation")
        self.selected(DONE)
        self.assertEqual(self.after_submit(), [APPLY, PREVIEW, APPLY, MAP, SCAN])

    def test_transport_error_only_refreshes_and_blocks_serial_or_token_reuse(self):
        self.open()
        self.review()
        self.defer(APPLY)
        self.submit()
        self.release(APPLY, "IPC disconnected")
        self.selected(MAIN)
        expect(self.receipt).to_have_attribute("data-tone", "error")
        expect(self.receipt).to_contain_text("提交结果未知")
        expect(self.receipt).to_contain_text("IPC disconnected")
        expect(self.receipt).to_contain_text("勿重复提交")
        expect(self.preview).to_be_disabled()
        self.assertEqual(self.after_submit(), [APPLY, MAP, SCAN])
        # 再次读取时，匹配已提交的编号或令牌均不能重发，其他门照常预览。
        by_serial = dict(MAIN, token="e" * 64)
        by_token = dict(MAIN, serial=77, col=4)
        self.update(SCAN, portals=[by_serial, NEAR, by_token])
        self.refresh.click()
        expect(self.part("count")).to_have_text("共 3 座 · 1 座可激活")
        self.unselected()
        for gate in (by_serial, by_token):
            self.select(gate)
            expect(self.status).to_contain_text("勿重复提交")
            expect(self.preview).to_be_disabled()
            expect(self.locate).to_be_enabled()
        self.select(NEAR)
        self.review(NEAR, "another-gate")
        self.assertEqual(self.after_submit(), [APPLY, MAP, SCAN, MAP, SCAN, PREVIEW])

    def test_partial_failure_reads_actual_parts_without_retrying(self):
        self.open()
        self.review()
        self.update(APPLY, ok=False, verified=False, added=1, portal=None, error="部件读回不一致")
        partial = dict(MAIN, active=True, token="d" * 64, parts=[True, True, True, False, True])
        self.update(SCAN, portals=[partial, *GATES[1:]])
        self.submit()
        expect(self.receipt).to_have_attribute("data-tone", "error")
        expect(self.receipt).to_contain_text("已提交，激活结果未核验")
        expect(self.receipt).to_contain_text("实际新增 1 个部件")
        expect(self.receipt).to_contain_text("部件读回不一致")
        self.unselected()
        self.select(partial)
        expect(self.part("part")).to_have_text(["1已有", "2已有", "3已有", "4缺少", "5已有"])
        expect(self.preview).to_be_disabled()
        expect(self.status).to_contain_text("勿重复提交")
        self.assertEqual(self.after_submit(), [APPLY, MAP, SCAN])

    def test_active_flag_with_incomplete_parts_is_not_complete(self):
        partial = dict(MAIN, active=True, parts=[True, True, True, False, True])
        self.data[SCAN]["portals"] = [partial, *GATES[1:]]
        self.open(partial)
        expect(self.row(partial)).to_have_attribute("data-state", "ready")
        self.review(partial)
        expect(self.status).to_contain_text("将补齐 1 个部件（第 4 件）")
        self.update(APPLY, added=1)
        self.update(SCAN, portals=[DONE, *GATES[1:]])
        self.submit(partial)
        self.selected(DONE)
        expect(self.receipt).to_contain_text("实际新增 1 个部件")
        expect(self.receipt).to_have_attribute("data-tone", "ok")

    def test_inconsistent_receipts_never_claim_success(self):
        self.goto()
        self.opened()
        for gate, change in ((MAIN, dict(verified=False)),
                             (NEAR, dict(added=0)),
                             (SAME, dict(portal=DONE))):
            with self.subTest(serial=gate["serial"]):
                self.select(gate)
                confirmation = f'confirm-{gate["serial"]}'
                self.review(gate, confirmation)
                result = dict(added=gate["parts"].count(False),
                              portal=dict(gate, parts=[True] * 5, active=True, ready=False, token="f" * 64))
                result.update(change)
                self.update(APPLY, **result)
                self.submit(gate, confirmation)
                self.selected(gate)
                expect(self.receipt).to_have_attribute("data-tone", "error")
                expect(self.receipt).to_contain_text(f'#{gate["serial"]} ')
                expect(self.receipt).to_contain_text("激活结果未核验")
                expect(self.receipt).not_to_contain_text("激活成功")
                expect(self.preview).to_be_disabled()
                self.assertEqual(self.after_submit()[-3:], [APPLY, MAP, SCAN])

    def test_failed_map_read_preserves_receipt_and_manual_refresh_recovers(self):
        self.open()
        self.review()
        self.update(MAP, ok=False, error="地图读取中断")
        self.defer(MAP)
        self.submit()
        self.update(TOGGLE, write_enabled=False)
        self.expected_actions.append([TOGGLE, dict(enabled=False)])
        self.release(MAP)
        expect(self.loc("[data-map-write-toggle]")).to_have_attribute("aria-checked", "false")
        expect(self.status).to_contain_text("主图刷新失败")
        expect(self.receipt).to_contain_text("激活成功")
        self.unselected()
        self.assertEqual(self.after_submit(), [APPLY, MAP, TOGGLE])
        self.update(MAP)
        self.update(SCAN, portals=[DONE, *GATES[1:]])
        self.refresh.click()
        self.select(DONE)
        expect(self.receipt).to_contain_text("激活成功")
        expect(self.preview).to_be_disabled()
        expect(self.locate).to_be_enabled()
        self.assertEqual(self.after_submit(), [APPLY, MAP, TOGGLE, MAP, SCAN])

    def test_empty_broken_and_recovered_scan_never_leaves_partial_list(self):
        self.open()
        self.update(SCAN, portals=[])
        self.refresh.click()
        expect(self.part("count")).to_have_text("共 0 座 · 0 座可激活")
        expect(self.status).to_contain_text("本局未找到")
        self.unselected()
        for change in (dict(serial=MAIN["serial"]), dict(col=self.map["width"]), dict(parts=[True]),
                       dict(parts=[True, 1, False, True, False]), dict(token="")):
            with self.subTest(change=change):
                self.update(SCAN, portals=[MAIN, dict(NEAR, **change)])
                self.refresh.click()
                expect(self.part("count")).to_have_text("读取失败")
                expect(self.status).to_contain_text("记录不完整或编号重复")
                expect(self.part("serial")).to_have_count(0)
                self.unselected()
        self.update(SCAN)
        self.refresh.click()
        self.select(MAIN)
        expect(self.preview).to_be_enabled()


if __name__ == "__main__":
    unittest.main()
