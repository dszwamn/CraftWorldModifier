"""打造世界 Mod 工具 · 结构生成离线回归。运行 python -B -X utf8 app/tests/test_structure_placer.py -v"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


MAP = "map_scan"
TOGGLE = "set_map_write_enabled"
LAYOUT = "get_structure_layout"
PREVIEW = "preview_structure_generation"
APPLY = "apply_structure_generation"
CONFIRMATION = "mock-generation-once"
OTHER_SESSION = "c" * 64
ROOM = dict(
    file="stone_room.map", name="石室", variant=1, variant_count=2, width=3, height=2,
    ready=True, objects_ready=True, unresolved=0, note="", token="a" * 64,
    cells=[[0, 0, 1, None], [2, 0, None, 8], [2, 1, 1, 8]],
    objects=[dict(col=1, row=1, id="prison_door", name="牢门")],
    blocked=[[18, 6], [23, 7], [29, 6]],
)
ALT = dict(ROOM, variant=2, token="d" * 64, width=2, cells=[[1, 0, 1, None], [0, 1, None, 8]])
TOWER = dict(ROOM, file="tower.map", name="石塔", variant_count=1, token="e" * 64,
             width=1, height=3, cells=[[0, 0, 1, None], [0, 2, 1, 8]], objects=[])


class StructurePlacer(unittest.TestCase):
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
        # 在空白地图中保留一处前景冲突，以及一处模板不应触碰的内层。
        for layer in ("front", "w2"):
            m[layer] = [65535] * m["cells"]
        m["front"][6 * m["width"] + 12] = 8
        m["w2"][6 * m["width"] + 4] = 17
        rows = [dict(file=item["file"], name=item["name"], category=group, header_ok=True,
                     width=item["width"], height=item["height"], placeable=True)
                for item, group in ((ROOM, "房间"), (TOWER, "建筑"))]
        self.data["get_structure_catalog"].update(rows=rows, count=len(rows))
        self.data[LAYOUT] = dict(self.world, ok=True, layout=ROOM)
        self.data[PREVIEW] = dict(self.world, ok=True, confirmation=CONFIRMATION, summary=self.summary())
        self.data[APPLY] = dict(self.world, ok=True, submitted=True, verified=True, error=None,
                                placed_cells=3, placed_layers=4, placed_objects=1)
        self.applies = []
        self.errors = []
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1440, height=960))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4500)
        self.page.on("pageerror", lambda e: self.errors.append(str(e)))
        self.js, self.loc = self.page.evaluate, self.page.locator
        self.host = self.loc("#structure-placer")
        self.canvas = self.part("map")
        self.status = self.part("status")
        self.preview = self.part("preview")
        self.confirm = self.part("confirm")
        self.receipt = self.part("receipt")
        self.locate = self.part("locate")

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.js("window.__CTW_ERRORS || []"), [])
        self.assertEqual(self.js("Object.keys(__pending).filter(k => __pending[k].length)"), [])
        self.assertEqual(json.dumps(self.calls(APPLY), sort_keys=True), json.dumps(self.applies, sort_keys=True))
        self.assertEqual(self.js("""__calls.filter(k => ['place_structure','apply_structure_removal',
            'map_apply_cells','map_apply_selection','map_replace_front','map_replace_inner',
            'apply_object_selection'].includes(k))"""), [])
        for args in self.calls(LAYOUT):
            self.assertIn(args, [self.layout_args(item) for item in (ROOM, ALT, TOWER)])

    def part(self, key):
        return self.host.locator(f"[data-place-{key}]")

    def calls(self, name):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", name)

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

    def layout_args(self, layout):
        return dict(self.owner, filename=layout["file"], variant=layout["variant"])

    def summary(self, layout=ROOM, col=4, row=6, overwritten=0, tiles_only=False):
        cells = layout["cells"]
        return dict(file=layout["file"], variant=layout["variant"], token=layout["token"],
                    col=col, row=row, cells=len(cells), changed_cells=len(cells),
                    layers=sum(v is not None for cell in cells for v in cell[2:]),
                    objects=0 if tiles_only else len(layout["objects"]), overwritten=overwritten)

    def goto(self, workbench=False):
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(self.data, ensure_ascii=False)))
        url = (APP / "dist/index.html").as_uri() + "?page=map"
        self.page.goto(url + ("&view=structures" if workbench else ""))
        self.assertTrue(self.js("typeof CTWStructurePlacer === 'function' && !!window.CTWLive"),
                        "dist 页面未加载结构生成脚本")
        self.entry = self.loc('[data-v2="place-structure"]' if workbench else '[data-structure-generate="map"]')
        expect(self.entry).to_be_visible()
        expect(self.loc("#structure-filter" if workbench else "#map-canvas")).to_be_visible()
        self.assertFalse(self.calls(LAYOUT))

    def opened(self):
        self.entry.click()
        self.phase("browse")
        expect(self.canvas).to_be_visible()
        expect(self.part("count")).to_have_text("2 / 2 项")
        self.assertFalse(self.calls(TOGGLE))
        self.assertFalse(self.calls(PREVIEW))

    def selected(self, layout):
        self.phase("browse")
        expect(self.host.locator('[data-place-file][aria-pressed="true"]')).to_have_attribute(
            "data-place-file", layout["file"])
        expect(self.part("title")).to_have_text(layout["name"])
        expect(self.part("size")).to_have_text(f'{layout["width"]} × {layout["height"]}')
        expect(self.part("variant")).to_have_value(str(layout["variant"]))
        self.assertEqual(self.calls(LAYOUT)[-1], self.layout_args(layout))

    def select(self, layout):
        self.update(LAYOUT, layout=layout)
        if layout["variant"] == 1:
            self.host.locator(f'[data-place-file="{layout["file"]}"]').click()
        else:
            self.part("variant").select_option(str(layout["variant"]))
        self.selected(layout)

    def point(self, col="", row=""):
        expect(self.part("x")).to_have_value(str(col))
        expect(self.part("y")).to_have_value(str(row))

    def hit(self, col, row):
        # 不预先 hover，直接点击适配后的格心，避免沿用上次鼠标位置。
        expect(self.part("zoom")).to_have_text("100%")
        box = self.canvas.bounding_box()
        self.canvas.click(position=dict(x=box["width"] * (col + .5) / self.map["width"],
                                        y=box["height"] * (row + .5) / self.map["height"]))
        self.point(col, row)

    def open(self, layout=ROOM):
        self.goto()
        self.opened()
        self.select(layout)
        self.hit(4, 6)

    def review(self, layout=ROOM, col=4, row=6, overwritten=0, tiles_only=False):
        summary = self.summary(layout, col, row, overwritten, tiles_only)
        self.update(PREVIEW, summary=summary)
        args = dict(self.layout_args(layout), col=col, row=row, overwrite=bool(overwritten),
                    tiles_only=tiles_only, token=layout["token"])
        before = self.calls(PREVIEW)
        self.preview.click()
        self.phase("confirm")
        expect(self.confirm).to_be_enabled()
        expect(self.status).to_contain_text(f'组合 {layout["variant"]} ({col}, {row})')
        expect(self.status).to_contain_text(f'改动 {summary["changed_cells"]} 格 / {summary["layers"]} 层')
        expect(self.status).to_contain_text(f'生成 {summary["objects"]} 个对象')
        self.assertEqual(self.calls(TOGGLE), [dict(self.owner, enabled=True)])
        self.assertEqual(self.calls(PREVIEW), before + [args])
        self.assertFalse(self.calls(APPLY))

    def submit(self, layout=ROOM, double=False):
        self.applies.append(dict(self.owner, token=layout["token"], confirmation=CONFIRMATION))
        if double:
            self.confirm.dblclick()
        else:
            self.confirm.click()
        self.assertEqual(self.calls(APPLY), self.applies)

    def refreshed(self, label, ok=False, *, tone=None):
        expect(self.receipt).to_contain_text(label)
        expect(self.receipt).to_have_attribute("data-tone", tone or ("ok" if ok else "error"))
        self.phase("browse")
        expect(self.confirm).to_be_hidden()
        if ok:
            expect(self.locate).to_be_enabled()
        else:
            expect(self.locate).to_be_hidden()
        events = self.js("""([apply, map, layout]) => __calls.slice(__calls.indexOf(apply))
                            .filter(c => c === map || c === layout)""", [APPLY, MAP, LAYOUT])
        self.assertEqual(events, [MAP, LAYOUT])

    def room_mode(self, stones=False):
        optional = [dict(id="primal_stone_charred_03", col=x, row=y)
                    for (x, y) in [(0, 0), (2, 1)]] if stones else []
        actors = [] if stones else [dict(id="dead_lord", col=0, row=1),
                                    dict(id="zombie_solder", col=0, row=1)]
        modes = dict(ready=True, note="游戏整座加载，可能出现敌人", actors=actors, optional=optional,
                     occupied=[[4, 5, 1, 1]], stone_id=8 if stones else None, stone_points=optional)
        layout = dict(ROOM, variant_count=1, room_modes=modes)
        self.map["water"] = [0] * self.map["cells"]
        self.map["water"][7 * self.map["width"] + 4] = 2
        self.map["water"][7 * self.map["width"] + 5] = 0xe0  # upper flags, dry
        self.open(layout)
        expect(self.part("method")).to_have_value("room")
        expect(self.part("overwrite")).to_be_hidden()
        expect(self.part("tiles-only")).to_be_hidden()
        expect(self.preview).to_be_disabled()
        expect(self.status).to_contain_text("双层空地")
        self.part("empty").click()
        self.point(5, 6)
        expect(self.part("accept")).not_to_be_checked()
        self.part("accept").check()
        summary = dict(self.summary(layout, col=5), whole_room=True, actors=len(actors),
                       optional_objects=len(optional), accept_review=True, skipped=0, merged=0)
        self.update(PREVIEW, summary=summary)
        return layout, summary

    def test_whole_mode_excludes_existing_layers_hazards_and_counts_candidate_once(self):
        layout, summary = self.room_mode()
        self.preview.click()
        self.phase("confirm")
        req = self.calls(PREVIEW)[-1]
        self.assertTrue(req["whole_room"] and req["accept_review"])
        self.assertFalse(req["overwrite"] or req["tiles_only"])
        expect(self.status).to_contain_text("2 条出生标记")
        self.update(APPLY, whole_room=True, complete=False, optional_objects=0, requested_optional=0,
                    actor_result=dict(confirmed=1, candidates=2, expected=2))
        self.submit(layout, double=True)
        self.refreshed("房间主体已加载，部分内容待核对", ok=True, tone="warn")
        expect(self.receipt).to_contain_text("另有 1 只同类待辨认")
        expect(self.receipt).not_to_contain_text("整座加载已核对")

    def test_whole_mode_changes_revoke_authorization_and_stone_readback_is_required(self):
        layout, summary = self.room_mode(stones=True)
        self.preview.click()
        self.phase("confirm")
        expect(self.status).to_contain_text("另核对 2 处焦黑石")
        self.part("method").select_option("stones")
        self.phase("browse")
        expect(self.confirm).to_be_hidden()
        expect(self.part("empty")).to_be_hidden()
        expect(self.part("accept")).not_to_be_checked()
        self.part("accept").check()
        summary.update(whole_room=False, optional_objects=0, charred_stones=True)
        self.update(PREVIEW, summary=summary)
        self.preview.click()
        self.phase("confirm")
        req = self.calls(PREVIEW)[-1]
        self.assertTrue(req["charred_stones"] and not req.get("whole_room"))
        self.update(APPLY, charred_stones=True, stones_verified=1)
        self.submit(layout)
        self.refreshed("生成结果未核验")
        expect(self.receipt).not_to_contain_text("两处焦黑石已核对")

    def test_whole_mode_rejects_changed_count_and_mixed_mode(self):
        layout, summary = self.room_mode()
        for mismatch in (dict(actors=1), dict(whole_room=False), dict(charred_stones=True), dict(overwritten=1)):
            self.update(PREVIEW, summary=dict(summary, **mismatch))
            self.preview.click()
            self.phase("browse")
            expect(self.confirm).to_be_hidden()
            self.assertFalse(self.calls(APPLY))

    def test_whole_mode_golem_supplement_displays_actual_stone_types(self):
        layout, summary = self.room_mode(stones=True)
        self.part("method").select_option("room-stones")
        expect(self.part("accept")).not_to_be_checked()
        expect(self.part("accept-text")).to_contain_text("补前景")
        self.part("accept").check()
        self.update(PREVIEW, summary=dict(summary, charred_stones=True))
        self.preview.click()
        self.phase("confirm")
        expect(self.status).to_contain_text("最多 2 处")
        args = self.calls(PREVIEW)[-1]
        self.assertTrue(args["whole_room"] and args["charred_stones"] and args["accept_review"])
        self.assertFalse(args["overwrite"] or args["tiles_only"])
        self.update(APPLY, whole_room=True, charred_stones=True, optional_objects=1, requested_optional=2,
                    optional_tiles=1, optional_confirmed=2, stone_points=[[5, 6]], supplemented=1,
                    complete=True, actor_result=dict(confirmed=0, candidates=0, expected=0))
        self.submit(layout)
        self.refreshed("整座加载已核对", ok=True)
        expect(self.receipt).to_contain_text("物件 1，方块 1")
        expect(self.receipt).to_contain_text("已补放 1 格")

    def test_whole_mode_actors_scan_failure_is_not_a_missing_creature(self):
        layout, summary = self.room_mode()
        self.preview.click()
        self.phase("confirm")
        self.update(APPLY, whole_room=True, complete=False, optional_objects=0, requested_optional=0,
                    actor_result=dict(confirmed=0, candidates=0, expected=2, readable=False, read_errors=1))
        self.submit(layout)
        self.refreshed("出生情况未知", ok=True, tone="warn")
        expect(self.receipt).not_to_contain_text("未核对到 2 条")

    def test_whole_mode_unknown_response_does_not_promise_partial_completion(self):
        layout, summary = self.room_mode()
        self.preview.click()
        self.phase("confirm")
        self.update(APPLY, whole_room=True, ok=False, submitted=True, unknown=True,
                    complete=False, verified=False, error="世界已变化")
        self.submit(layout)
        self.refreshed("勿重复提交")
        expect(self.receipt).not_to_contain_text("部分完成")

    def test_whole_mode_complete_evidence_and_scratch_warning(self):
        layout, summary = self.room_mode()
        self.preview.click()
        self.phase("confirm")
        self.update(APPLY, whole_room=True, complete=True, optional_objects=0, requested_optional=0,
                    actor_result=dict(confirmed=2, candidates=2, expected=2),
                    cleanup_warning="临时文件需要核对")
        self.submit(layout)
        self.refreshed("整座加载已核对", ok=True, tone="warn")
        expect(self.receipt).to_contain_text("临时文件需要核对")

    def test_map_carries_selected_cell_and_filters_templates(self):
        self.goto()
        expect(self.loc("[data-map-write-toggle]")).to_be_enabled()
        canvas = self.loc("#map-canvas")
        box = canvas.bounding_box()
        w, h = self.map["width"], self.map["height"]
        zoom = float(self.loc("#zoom-label").inner_text().rstrip("%")) / 100
        size = min(box["width"] / w, box["height"] / h) * zoom
        canvas.click(position=dict(x=box["width"]/2 + (16.5-w/2)*size, y=box["height"]/2 + (8.5-h/2)*size))
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 16, 8 ·")
        self.opened()
        self.point(16, 8)
        self.assertFalse(self.calls(LAYOUT))
        expect(self.preview).to_be_disabled()
        self.part("category").select_option("房间")
        expect(self.part("count")).to_have_text("1 / 2 项")
        self.part("search").fill("tower")
        expect(self.part("list")).to_contain_text("没有匹配")
        self.part("category").select_option("")
        self.select(TOWER)
        self.point(16, 8)
        expect(self.part("variant")).to_be_disabled()
        expect(self.part("tiles-only")).to_be_hidden()

    def test_workbench_preselects_template_and_locates_success(self):
        self.goto(workbench=True)
        self.loc("#structure-filter").fill(ROOM["file"])
        self.loc(f'[data-live-structure="{ROOM["file"]}"]').click()
        self.loc("#structure-x").fill("5")
        self.loc("#structure-y").fill("7")
        self.opened()
        self.selected(ROOM)
        self.point(5, 7)
        self.hit(4, 6)
        self.review()
        # 提交后返回带新图层的地图，验证主图定位确实读到了刷新结果。
        front, inner = self.map["front"].copy(), self.map["w2"].copy()
        for dx, dy, first, second in ROOM["cells"]:
            index = (6 + dy) * self.map["width"] + 4 + dx
            if first is not None:
                front[index] = first
            if second is not None:
                inner[index] = second
        self.update(MAP, front=front, w2=inner)
        self.update(LAYOUT, layout=dict(ROOM, blocked=ROOM["blocked"] + [[4, 6], [6, 6], [6, 7], [5, 7]]))
        self.submit()
        self.refreshed("生成成功", ok=True)
        expect(self.preview).to_be_disabled()
        expect(self.receipt).to_contain_text("石室 (4, 6)")
        expect(self.receipt).to_contain_text("实际写入 3 格 · 4 层 · 1 个对象")
        self.locate.click()
        expect(self.host).to_have_count(0)
        expect(self.loc("#map-canvas")).to_be_visible()
        # 回执显示左上角，主图聚焦到离中心最近的双层格。
        expect(self.loc("#coordinate-text")).to_contain_text("坐标 6, 7 ·")
        expect(self.loc("#coordinate-text")).to_contain_text("#1 · 内层")
        expect(self.loc("#coordinate-text")).to_contain_text("#8")
        expect(self.loc("[data-room-overlay]")).to_contain_text("石室 3 格")
        expect(self.loc("#map-selection-details .mw-meta")).to_contain_text("1 格")

    def test_saved_record_and_map_label_survive_layout_refresh(self):
        self.open()
        self.review()
        self.update(APPLY, record_index=0, persisted=True, history_warning="  ")
        self.submit()
        self.refreshed("生成成功", ok=True)
        expect(self.receipt).to_contain_text("生成记录已保存")
        expect(self.receipt).to_contain_text("#0")
        expect(self.receipt).to_contain_text("结构定位与删除")
        expect(self.receipt).not_to_contain_text("警告")
        self.locate.click()
        expect(self.loc("[data-room-overlay]")).to_contain_text("生成 · 已保存 · 石室")

    def test_verified_generation_with_unsaved_record_can_still_locate(self):
        self.open()
        self.review()
        warning = "无法写入 <history> 文件"
        self.update(APPLY, record_index=17, persisted=False, history_warning=warning)
        self.submit()
        self.refreshed("生成成功", ok=True, tone="warn")
        expect(self.receipt).to_contain_text("仅本次会话有效")
        expect(self.receipt).to_contain_text("#17")
        expect(self.receipt).to_contain_text(warning)
        expect(self.receipt).not_to_contain_text("已保存")
        self.locate.click()
        expect(self.loc("[data-room-overlay]")).to_contain_text("生成 · 仅本次 · 石室")

    def test_unverified_generation_keeps_warning_and_does_not_claim_saved(self):
        self.open()
        self.review()
        self.update(APPLY, verified=False, persisted=True, record_index=12, error="对象核验中断",
                    history_warning="写入生成记录未获确认")
        self.submit()
        self.refreshed("生成结果未核验")
        expect(self.receipt).to_contain_text("对象核验中断")
        expect(self.receipt).to_contain_text("写入生成记录未获确认")
        expect(self.receipt).not_to_contain_text("生成成功")
        expect(self.receipt).not_to_contain_text("已保存")

    def test_legacy_record_index_does_not_imply_persistence(self):
        self.open()
        self.review()
        self.update(APPLY, record_index=8)
        self.submit()
        self.refreshed("生成成功", ok=True)
        expect(self.receipt).to_contain_text("#8")
        expect(self.receipt).not_to_contain_text("已保存")
        expect(self.receipt).not_to_contain_text("仅本次")

    def test_change_variant_or_template_discards_review_and_options(self):
        self.open()
        self.review()
        self.select(ALT)
        self.point(4, 6)
        expect(self.confirm).to_be_hidden()
        self.review(ALT)
        self.part("tiles-only").check()
        self.part("overwrite").check()
        self.select(TOWER)
        expect(self.part("overwrite")).not_to_be_checked()
        expect(self.part("tiles-only")).not_to_be_checked()
        expect(self.part("tiles-only")).to_be_hidden()
        self.review(TOWER)
        self.part("cancel").click()
        expect(self.status).to_contain_text("已取消")
        expect(self.confirm).to_be_hidden()

    def test_click_before_template_zoom_pan_nudge_and_clear_confirmation(self):
        self.goto()
        self.opened()
        self.hit(9, 8)
        self.select(ROOM)
        self.point(9, 8)
        self.part("zoom-in").click()
        expect(self.part("zoom")).to_have_text("150%")
        self.part("zoom-out").click()
        expect(self.part("zoom")).to_have_text("100%")
        self.point(9, 8)
        self.part("zoom-in").click()
        self.canvas.press("ArrowRight")
        self.canvas.press("ArrowUp")
        self.point(10, 7)
        box = self.canvas.bounding_box()
        x, y = box["x"] + box["width"]/2, box["y"] + box["height"]/2
        self.page.mouse.move(x, y)
        self.page.mouse.down()
        self.page.mouse.move(x-80, y-30, steps=4)
        self.page.mouse.up()
        self.point(10, 7)
        self.page.mouse.wheel(0, -120)
        expect(self.part("zoom")).to_have_text("188%")
        self.part("fit").click()
        self.hit(4, 6)
        self.review()
        self.part("clear").click()
        self.point()
        self.phase("browse")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_disabled()
        self.selected(ROOM)

    def test_click_without_pointermove_uses_event_instead_of_stale_hover(self):
        self.open()
        box = self.canvas.bounding_box()
        dx, dy = box["width"] / self.map["width"], box["height"] / self.map["height"]
        self.canvas.hover(position=dict(x=18.5 * dx, y=6.5 * dy))
        expect(self.part("hover")).to_contain_text("(18, 6)")
        expect(self.part("hover")).to_contain_text("独立对象")
        self.point(4, 6)
        # Playwright 的普通 click 会先移动鼠标。这里单独派发 click，保留上次悬停坐标。
        self.canvas.dispatch_event("click", dict(clientX=round(box["x"] + 7.5 * dx),
                                                 clientY=round(box["y"] + 9.5 * dy), button=0))
        self.point(7, 9)
        self.review(col=7, row=9)

    def test_protection_uses_occupied_cells_and_never_overwrites_objects(self):
        self.open()
        expect(self.preview).to_be_enabled()
        self.hit(39, 19)
        expect(self.status).to_contain_text("超出地图")
        expect(self.preview).to_be_disabled()
        self.hit(18, 6)
        self.part("overwrite").check()
        expect(self.status).to_contain_text("独立对象")
        expect(self.preview).to_be_disabled()
        self.part("tiles-only").check()
        expect(self.preview).to_be_disabled()
        self.part("tiles-only").uncheck()
        self.hit(22, 6)  # 只有附属点与保护格重叠。
        expect(self.preview).to_be_disabled()
        self.part("tiles-only").check()
        expect(self.preview).to_be_enabled()
        self.part("tiles-only").uncheck()
        self.hit(28, 6)  # 保护格位于模板留白。
        expect(self.part("note")).to_contain_text("未见冲突")
        expect(self.preview).to_be_enabled()
        self.assertFalse(self.calls(TOGGLE))
        self.assertFalse(self.calls(PREVIEW))

    def test_foreground_at_attachment_stays_protected_even_with_terrain_permission(self):
        self.open()
        self.hit(11, 5)
        self.part("overwrite").check()
        expect(self.status).to_contain_text("附属点 (12, 6)")
        expect(self.preview).to_be_disabled()
        self.part("tiles-only").check()
        expect(self.preview).to_be_enabled()
        self.assertFalse(self.calls(PREVIEW))

    def test_terrain_overwrite_requires_explicit_confirmation(self):
        self.open()
        self.hit(12, 6)
        expect(self.status).to_contain_text("地形冲突")
        expect(self.preview).to_be_disabled()
        self.part("overwrite").check()
        self.review(col=12, overwritten=1)
        expect(self.confirm).to_have_text("确认覆盖并生成")
        expect(self.status).to_contain_text("将覆盖 1 层")
        self.part("overwrite").uncheck()
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_disabled()

    def test_catalog_filter_finds_attachments_in_chinese_and_by_id_and_resets_preview(self):
        room,tower = self.data["get_structure_catalog"]["rows"]
        room.update(fixture_terms="trolley 轨道车", fixture_group="reviewed")
        tower.update(fixture_terms="scroll_chest 卷轴宝箱", fixture_group="repair")
        self.open()
        self.review()
        self.part("scope").select_option("repair")
        expect(self.part("count")).to_have_text("1 / 2 项")
        expect(self.confirm).to_be_hidden()
        expect(self.part("title")).to_have_text("本局地图")
        expect(self.part("list")).to_contain_text("可补点")
        self.part("search").fill("轨道车")
        expect(self.part("count")).to_have_text("0 / 2 项")
        self.part("scope").select_option("objects")
        expect(self.part("list")).to_contain_text("石室")
        self.part("search").fill("SCROLL_CHEST")
        expect(self.part("list")).to_contain_text("石塔")
        expect(self.part("list")).not_to_contain_text("石室")
        self.assertFalse(self.calls(APPLY))

    def test_approved_foreground_keeps_rail_and_still_checks_terrain_override(self):
        layout = dict(ROOM, objects=[dict(col=0, row=0, id="trolley", name="矿车", template_front=1)],
                      attachment_notes=["含运输设施，位置可能变化"], requires_review=True, skipped=[])
        self.map["front"][6 * self.map["width"] + 4] = 1
        self.open(layout)
        expect(self.part("attachment-summary")).to_contain_text("运输设施")
        expect(self.preview).to_be_disabled()
        self.part("accept").check()
        expect(self.preview).to_be_enabled()
        self.part("x").fill("12")
        expect(self.status).to_contain_text("地形冲突")
        expect(self.preview).to_be_disabled()
        self.part("overwrite").check()
        expect(self.preview).to_be_enabled()
        self.part("tiles-only").check()
        expect(self.part("accept")).to_be_hidden()
        self.part("tiles-only").uncheck()
        expect(self.part("accept")).not_to_be_checked()
        self.select(ALT)
        expect(self.part("accept")).to_be_hidden()
        expect(self.part("attachment-summary")).to_be_empty()

    @staticmethod
    def repair_layout():
        return dict(ROOM, objects_ready=False, partial_ready=True, unresolved=1,
                    requires_review=True, attachment_notes=[], skipped=["第 7 条卷轴宝箱坐标无效"],
                    repairable=[dict(record=7, id="scroll_chest", name="卷轴宝箱", index=0, column=2)],
                    support_points=[[2, 0]])

    def test_support_click_is_relative_and_never_changes_the_origin(self):
        layout = self.repair_layout()
        self.open(layout)
        expect(self.part("point-count")).to_contain_text("跳过 1 条")
        self.part("point-count").click()
        expect(self.part("point-rows")).to_contain_text("第 7 条卷轴宝箱")
        self.part("fix").click()
        expect(self.preview).to_be_disabled()
        box = self.canvas.bounding_box()
        def click(col, row):
            self.canvas.click(position=dict(x=box["width"]*(col+.5)/self.map["width"],
                                            y=box["height"]*(row+.5)/self.map["height"]))
            self.point(4, 6)
        click(5, 6)
        expect(self.status).to_contain_text("绿色")
        click(6, 6)
        expect(self.part("total")).to_contain_text("补点 1")
        expect(self.part("accept")).not_to_be_checked()
        self.part("accept").check()
        summary = dict(self.summary(layout), objects=2, skipped=0, merged=0, accept_review=True, repairs=[[7, 2, 0]])
        self.update(PREVIEW, summary=summary)
        self.preview.click()
        self.phase("confirm")
        expect(self.status).to_contain_text("含 1 个补点")
        args = self.calls(PREVIEW)[-1]
        self.assertEqual(args["repairs"], [[7, 2, 0]])
        self.assertIs(args["accept_review"], True)
        self.assertEqual((args["col"], args["row"]), (4, 6))
        self.part("unfix").click()
        expect(self.confirm).to_be_hidden()
        expect(self.part("accept")).not_to_be_checked()
        self.part("suggest").click()
        expect(self.part("total")).to_contain_text("补点 1")
        self.part("accept").check()
        self.preview.click()
        self.phase("confirm")
        self.update(APPLY, placed_objects=2, skipped=0, merged=0)
        self.submit(layout)
        self.refreshed("生成成功", ok=True)
        expect(self.part("accept")).not_to_be_checked()

    def test_skip_needs_consent_and_partial_receipt_never_says_full(self):
        layout=self.repair_layout()
        self.open(layout)
        self.part("accept").check()
        summary = dict(self.summary(layout), skipped=1, merged=0, accept_review=True, repairs=[])
        self.update(PREVIEW, summary=summary)
        self.preview.click()
        self.phase("confirm")
        expect(self.status).to_contain_text("跳过 1 条")
        self.assertNotIn("repairs", self.calls(PREVIEW)[-1])
        self.update(APPLY, skipped=1, merged=0)
        self.submit(layout)
        self.refreshed("跳过 1 条", ok=True, tone="warn")
        expect(self.receipt).not_to_contain_text("生成成功")

    def test_unapproved_points_or_changed_receipt_cannot_authorize(self):
        layout=self.repair_layout()
        self.open(layout)
        self.part("suggest").click()
        self.part("accept").check()
        self.update(PREVIEW, summary=dict(self.summary(layout), objects=2, skipped=0, merged=0,
                                          accept_review=True, repairs=[[7, 1, 0]]))
        self.preview.click()
        expect(self.status).to_contain_text("不一致")
        expect(self.confirm).to_be_hidden()
        self.assertFalse(self.calls(APPLY))
        self.select(ALT)
        expect(self.part("repairs")).to_be_hidden()
        expect(self.part("total")).not_to_contain_text("补点")

    def test_unresolved_objects_allow_tiles_only(self):
        self.open(dict(ROOM, objects_ready=False, unresolved=1))
        expect(self.status).to_contain_text("附属对象未就绪")
        expect(self.preview).to_be_disabled()
        self.part("tiles-only").check()
        expect(self.part("total")).to_contain_text("3 格 · 仅方块")
        self.review(tiles_only=True)
        expect(self.status).to_contain_text("仅方块")
        self.update(APPLY, placed_objects=0)
        self.submit()
        self.refreshed("生成成功", ok=True)
        expect(self.receipt).to_contain_text("4 层 · 0 个对象")

    def test_double_confirm_submits_once_and_refreshes_in_order(self):
        self.open()
        self.select(ALT)
        self.review(ALT)
        self.update(APPLY, placed_cells=2, placed_layers=2)
        self.defer(APPLY)
        self.defer(MAP)
        self.submit(ALT, double=True)
        self.pending(APPLY)
        self.phase("apply")
        expect(self.confirm).to_be_disabled()
        expect(self.part("clear")).to_be_disabled()
        self.release(APPLY)
        self.pending(MAP)
        self.phase("refresh")
        expect(self.locate).to_be_disabled()
        self.assertEqual(len(self.calls(LAYOUT)), 2)
        self.release(MAP)
        self.refreshed("生成成功", ok=True)
        self.selected(ALT)

    def test_partial_failure_keeps_actual_counts_and_error(self):
        self.open()
        self.review()
        self.update(APPLY, ok=False, verified=False, placed_cells=1, placed_layers=2,
                    placed_objects=0, error="对象未写入")
        self.submit()
        self.refreshed("部分完成")
        expect(self.receipt).to_contain_text("1 格 · 2 层 · 0 个对象")
        expect(self.receipt).to_contain_text("对象未写入")

    def test_inconsistent_receipt_never_claims_success(self):
        self.open()
        self.review()
        self.update(APPLY, placed_layers=3)
        self.submit()
        self.refreshed("生成结果未核验")
        expect(self.receipt).not_to_contain_text("生成成功")

    def test_backend_rejection_requires_new_preview_without_refresh(self):
        self.open()
        self.review()
        self.update(APPLY, ok=False, submitted=False, verified=False, placed_cells=0,
                    placed_layers=0, placed_objects=0, error="确认已失效")
        before = len(self.calls(MAP))
        self.submit()
        expect(self.receipt).to_contain_text("生成失败")
        expect(self.receipt).to_contain_text("确认已失效")
        expect(self.confirm).to_be_hidden()
        expect(self.locate).to_be_hidden()
        expect(self.preview).to_be_enabled()
        self.assertEqual(len(self.calls(MAP)), before)

    def test_late_preview_after_new_point_is_ignored(self):
        self.open()
        self.defer(PREVIEW)
        self.preview.click()
        self.pending(PREVIEW)
        self.hit(6, 8)
        self.release(PREVIEW)
        self.phase("browse")
        expect(self.status).to_contain_text("(6, 8)")
        expect(self.confirm).to_be_hidden()
        self.review(col=6, row=8)

    def test_mismatched_preview_or_missing_confirmation_cannot_submit(self):
        self.open()
        for change in (dict(col=5), dict(variant=2), dict(token=ALT["token"]),
                       dict(objects=0), dict(overwritten=1), dict(layers=7), {}):
            with self.subTest(change=change):
                self.update(PREVIEW, summary=dict(self.summary(), **change),
                            confirmation=CONFIRMATION if change else "")
                self.preview.click()
                expect(self.status).to_contain_text("无法预览")
                expect(self.confirm).to_be_hidden()
                expect(self.preview).to_be_enabled()
        self.assertEqual(len(self.calls(PREVIEW)), 7)

    def test_confirmation_expires_after_120_seconds(self):
        self.page.clock.install()
        self.open()
        self.review()
        self.page.clock.fast_forward(121_000)
        expect(self.status).to_contain_text("预览已过期")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_enabled()

    def test_foreign_session_receipt_invalidates_dialog(self):
        self.open()
        self.review()
        self.update(APPLY, world_session=OTHER_SESSION)
        self.submit()
        expect(self.receipt).to_contain_text("生成结果未知")
        expect(self.receipt).to_have_attribute("data-tone", "error")
        expect(self.locate).to_be_hidden()
        expect(self.preview).to_be_disabled()
        expect(self.part("refresh")).to_be_disabled()
        self.assertEqual(len(self.calls(LAYOUT)), 1)

    def test_read_only_can_view_but_cannot_authorize(self):
        self.data["connection_status"]["writable"] = False
        self.open()
        expect(self.preview).to_have_text("仅可查看")
        expect(self.preview).to_be_disabled()
        self.assertFalse(self.calls(TOGGLE))
        self.assertFalse(self.calls(PREVIEW))

    def test_wrong_world_enable_reply_stops_before_preview(self):
        self.open()
        self.update(TOGGLE, world_session=OTHER_SESSION)
        self.preview.click()
        expect(self.status).to_have_attribute("data-tone", "error")
        expect(self.confirm).to_be_hidden()
        expect(self.loc("[data-map-write-toggle]")).to_have_attribute("aria-checked", "false")
        self.assertEqual(self.calls(TOGGLE), [dict(self.owner, enabled=True)])
        self.assertFalse(self.calls(PREVIEW))

    def test_world_changed_after_review_locks_dialog(self):
        self.open()
        self.review()
        self.update(MAP, world_session=OTHER_SESSION)
        self.js("() => CTWLive.refresh()")
        expect(self.status).to_contain_text("本局地图已变化")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_disabled()
        expect(self.part("x")).to_be_disabled()

    def test_edit_revoked_in_same_world_discards_confirmation(self):
        self.open()
        self.review()
        self.update(MAP, write_enabled=False)
        self.js("() => CTWLive.refresh()")
        expect(self.loc("[data-map-write-toggle]")).to_have_attribute("aria-checked", "false")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_contain_text("开启编辑")
        self.selected(ROOM)
        self.point(4, 6)
        self.assertEqual(len(self.calls(PREVIEW)), 1)

    def test_transport_failure_refreshes_without_retry(self):
        self.open()
        self.review()
        self.defer(APPLY)
        self.submit()
        self.release(APPLY, "IPC disconnected")
        self.refreshed("生成结果未核验")
        expect(self.receipt).to_contain_text("IPC disconnected")

    def test_map_failure_preserves_receipt_and_requires_refresh_before_locating(self):
        self.open()
        self.review()
        self.update(MAP, ok=False, error="读取中断")
        self.submit()
        expect(self.status).to_contain_text("地图刷新失败")
        expect(self.receipt).to_contain_text("生成成功")
        expect(self.locate).to_be_disabled()
        expect(self.preview).to_be_disabled()
        self.assertEqual(len(self.calls(LAYOUT)), 1)
        before = len(self.calls(MAP))
        self.update(MAP)
        self.part("refresh").click()
        self.selected(ROOM)
        expect(self.locate).to_be_enabled()
        self.assertEqual(len(self.calls(MAP)), before + 1)
        self.assertEqual(len(self.calls(LAYOUT)), 2)
        expect(self.receipt).to_contain_text("生成成功")

    def test_bad_layout_rejected_then_reselect_recovers(self):
        self.goto()
        self.opened()
        self.update(LAYOUT, layout=dict(ROOM, cells=[[3, 0, 1, None]]))
        self.host.locator(f'[data-place-file="{ROOM["file"]}"]').click()
        expect(self.status).to_contain_text("读取失败")
        expect(self.preview).to_be_disabled()
        self.hit(4, 6)
        self.select(dict(ROOM, ready=False, token=""))
        expect(self.status).to_contain_text("图层尚不可生成")
        expect(self.preview).to_be_disabled()
        self.select(ROOM)
        expect(self.preview).to_be_enabled()
        self.assertFalse(self.calls(TOGGLE))

    def test_coordinate_edit_cancels_review_and_rejects_invalid_input(self):
        self.open()
        self.review()
        self.part("x").fill("4.5")
        expect(self.confirm).to_be_hidden()
        expect(self.preview).to_be_disabled()
        self.part("x").fill("0")
        self.part("y").fill("-1")
        expect(self.preview).to_be_disabled()
        self.part("y").fill("0")
        self.canvas.press("ArrowLeft")
        self.canvas.press("ArrowUp")
        self.point(0, 0)
        self.review(col=0, row=0)


if __name__ == "__main__":
    unittest.main()
