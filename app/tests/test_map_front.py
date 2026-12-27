"""地图单格前景和内层的离线浏览器回归。运行 python -B -X utf8 app/tests/test_map_front.py -v"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


EMPTY = 65535
WRITE = "map_replace_front"
INNER_WRITE = "map_replace_inner"
COMMAND = {"front": WRITE, "inner": INNER_WRITE}
PLANE = {"front": "front", "inner": "w2"}
NAME = {"front": "前景", "inner": "内层"}
TOGGLE = "set_map_write_enabled"


class MapFront(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = fixtures()
        self.scan = scan = data["map_scan"]
        data["connection_status"].update(pid=scan["pid"], build=27594712, writable=True)
        scan["front_edits"] = []
        scan["inner_edits"] = []
        scan["front"][10 * scan["width"] + 19] = EMPTY
        # 同一格的两个原值不同，另一格保留空内层。17 只在内层出现。
        scan["w2"][6 * scan["width"] + 13] = 8
        scan["inner_palette"] = [8, 17]
        self.initial = {layer: scan[key].copy() for layer, key in PLANE.items()}
        self.labels = {0:"泥土",1:"铁矿",8:"沙子",845:"石头",999:"星岩"}
        blocks = [dict(id=i,name=name,title=self.labels.get(i,name),simple=True,group=group)
                  for i, name, group in ((0,"dirt","earth"),(1,"dirt_iron","ore"),(8,"sand","earth"),
                                         (845,"stone","earth"),(999,"local_star_rock","other"))]
        blocks += [dict(id=i,name=f"extra_{i}",title=f"测试 {i}",simple=True,group="other")
                   for i in range(2000,5500)]
        blocks.append(dict(id=6500,name="portal_part",title="组合部件",simple=False,group="build"))
        data["map_block_catalog"] = dict(ok=True,blocks=blocks,**{k:scan[k] for k in ("pid","signature","world_session")})
        data["map_block_tiles"] = dict(ok=True,tiles=[])
        self.writes = {WRITE: [], INNER_WRITE: []}
        self.errors = []
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1440, height=960))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4500)
        self.page.on("pageerror", lambda e: self.errors.append(str(e)))
        self.page.clock.install()
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(data)) +
                                  "__defer.map_replace_front = __defer.map_replace_inner = true;")
        self.js, loc = self.page.evaluate, self.page.locator
        self.nav = loc('#navigation [data-page="map"]')
        self.toggle = loc("[data-map-write-toggle]")
        self.canvas = loc("#map-canvas")
        self.target = loc("[data-map-front-target]")
        self.layers = loc("#map-layer")
        self.status = loc('[data-map-front] [role="status"]')
        self.search = loc(".mw-query input")
        self.coords = loc("#coordinate-text")
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=map")
        expect(self.toggle).to_be_enabled()  # Direct entry also requests the map.
        self.enable()
        expect(self.page.locator("[data-map-front]")).to_have_attribute("data-materials","ready")

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assert_writes()
        for command in (WRITE, INNER_WRITE, "map_scan"):
            self.assertEqual(self.js("k => __pending[k]?.length || 0", command), 0, command)
        for command in ("map_apply_cells", "map_apply_selection", "map_undo_selection"):
            self.assertEqual(self.calls(command), [], command)

    def assert_writes(self):
        for command, expected in self.writes.items():
            actual = self.calls(command)
            self.assertEqual(actual, expected, command)
            # Python 中 0 == False，IPC 中方块 ID 和 restore 必须分别是数字和布尔值。
            self.assertEqual(json.dumps(actual, sort_keys=True), json.dumps(expected, sort_keys=True))

    def calls(self, name):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", name)

    def enable(self):
        self.world = {k: self.scan[k] for k in ("pid", "signature", "world_session")}
        self.guard = {"expected_" + k: v for k, v in self.world.items()}
        self.js("v => Object.assign(__F.set_map_write_enabled, v)", dict(self.world, write_enabled=True))
        previous = self.calls(TOGGLE)
        self.toggle.click()
        expect(self.toggle).to_have_attribute("aria-checked", "true")
        self.assertEqual(self.calls(TOGGLE), previous + [dict(self.guard, enabled=True)])

    def button(self, action):
        return self.page.locator(f"button[data-map-front-{action}]")

    def layer_button(self, layer):
        return self.page.locator(f'#map-selection-details button[data-map-front-layer="{layer}"]')

    def check_layer(self, layer):
        expect(self.layers).to_have_value(PLANE[layer])
        expect(self.page.locator("[data-map-front]")).to_have_attribute("data-edit-layer", layer)
        expect(self.target.locator("small")).to_have_text(NAME[layer] + "目标")
        for key in PLANE:
            expect(self.layer_button(key)).to_have_attribute("aria-pressed", str(key == layer).lower())
        self.check_cell(self.scan["front"][self.index])
        self.assert_writes()

    def click_layer(self, layer):
        self.layer_button(layer).click()
        self.check_layer(layer)

    def disabled(self):
        for action in ("pick", "replace", "clear", "restore"):
            expect(self.button(action)).to_be_disabled()

    def point(self, row, col):
        box = self.canvas.bounding_box()
        # Zoom scales terrain around the viewport center, not the canvas DOM box.
        zoom = float(self.page.locator("#zoom-label").inner_text().rstrip("%")) / 100
        w, h = self.scan["width"], self.scan["height"]
        size = min(box["width"]/w, box["height"]/h)*zoom
        return dict(x=box["width"]*.5 + (col+.5-w*.5)*size,
                    y=box["height"]*.5 + (row+.5-h*.5)*size)

    def choose(self, idx):
        self.search.fill("#" + str(idx))
        self.page.locator(f'[data-mw-block="{idx}"]').click()
        expect(self.target).to_contain_text(f"#{idx}")

    def label(self, block):
        return "空" if block == EMPTY else (self.labels.get(block, "") + f" #{block}").strip()

    def check_cell(self, front):
        inner = self.scan["w2"][self.index]
        expect(self.coords).to_have_text(
            f"坐标 {self.col}, {self.row} · 前景 {self.label(front)} · 内层 {self.label(inner)}")
        fog = "已探索" if self.scan["explored"][self.index] else "未探索"
        expect(self.page.locator("#map-selection-details")).to_contain_text(
            f"水位 {self.scan['water'][self.index] & 31} · {fog}")

    def select(self, row, col):
        self.row, self.col = row, col
        self.index = row * self.scan["width"] + col
        self.canvas.click(position=self.point(row, col))
        self.check_cell(self.scan["front"][self.index])

    def begin_write(self, action, target, layer, repeat=False):
        before = self.scan[PLANE[layer]][self.index]
        original = self.initial[layer][self.index]
        cell = dict(row=self.row, col=self.col)
        self.assert_writes()
        if action == "brush":
            self.canvas.click(position=self.point(self.row,self.col))
        else:
            self.button(action).click(click_count=2 if repeat else 1)
        self.page.wait_for_function(
            "() => __pending.map_replace_front?.length || __pending.map_replace_inner?.length")
        self.writes[COMMAND[layer]].append({
            **self.guard, **cell, layer + "_id": target, "expected_" + layer: before,
            "restore": action == "restore",
        })
        self.assert_writes()
        expect(self.status).to_have_attribute("aria-busy", "true")
        expect(self.status).to_have_attribute("data-state", "")
        self.disabled()
        return {**self.world, **cell, "ok": True, "verified": True, "changed": 1,
                "before": before, "original": original, layer: target}

    def resolve_write(self, layer, receipt, scan):
        # 分别放行回执和扫描，避免只凭写入回执就显示成功。
        self.js("""([command, scan, receipt]) => {
            __F.map_scan = scan;
            __defer.map_scan = true;
            __pending[command].shift().resolve(receipt);
        }""", [COMMAND[layer], scan, receipt])
        self.page.wait_for_function("() => __pending.map_scan?.length === 1")
        expect(self.status).to_have_attribute("aria-busy", "true")
        expect(self.status).to_have_attribute("data-state", "")
        expect(self.button("restore")).to_be_disabled()
        self.js("""() => {
            __defer.map_scan = false;
            __pending.map_scan.shift().resolve(structuredClone(__F.map_scan));
        }""")

    def commit(self, action, target, repeat=False, *, layer="front"):
        receipt = self.begin_write(action, target, layer, repeat)
        original = self.initial[layer][self.index]
        self.scan[PLANE[layer]][self.index] = target
        edits = self.scan[layer + "_edits"]
        edits[:] = [r for r in edits if (r["row"], r["col"]) != (self.row, self.col)]
        if target != original:
            edits.append({"row": self.row, "col": self.col, "original": original, layer: target})
        self.resolve_write(layer, receipt, self.scan)
        expect(self.status).to_have_attribute("data-state", "ok")
        expect(self.status).to_contain_text(NAME[layer])
        self.check_cell(self.scan["front"][self.index])
        expect(self.button("restore")).to_be_enabled(enabled=target != original)
        if target != original:
            expect(self.button("restore")).to_have_attribute(
                "title", f"恢复{NAME[layer]}到 {self.label(original)}")
        if layer == "inner":
            self.check_layer(layer)

    def test_pick_replace_clear_and_restore_initial(self):
        self.disabled()
        self.select(6, 13)
        expect(self.button("restore")).to_be_disabled()
        self.choose(8)
        self.button("pick").click()
        expect(self.target).to_contain_text("铁矿 #1")
        self.choose(0)
        self.commit("replace", 0, repeat=True)
        self.commit("clear", EMPTY)
        self.commit("restore", 1)

    def test_inner_pick_replace_clear_restore_from_selected_cell(self):
        self.select(6, 13)
        expect(self.layer_button("front")).to_have_attribute("aria-pressed", "true")
        self.click_layer("inner")
        expect(self.button("restore")).to_be_disabled()
        self.button("pick").click()
        expect(self.target).to_contain_text("沙子 #8")
        expect(self.button("replace")).to_be_disabled()
        self.choose(0)
        self.commit("replace", 0, repeat=True, layer="inner")
        expect(self.status).to_contain_text("内层已替换为 泥土 #0")
        self.commit("clear", EMPTY, layer="inner")
        expect(self.status).to_contain_text("已清除内层")
        expect(self.button("pick")).to_be_disabled()
        expect(self.button("clear")).to_be_disabled()
        self.commit("restore", 8, layer="inner")
        expect(self.status).to_contain_text("已恢复原格 · 内层")
        expect(self.button("clear")).to_be_enabled()
        self.assertEqual(self.calls(WRITE), [])

    def test_front_and_inner_keep_separate_targets_and_originals(self):
        self.select(6, 13)
        self.choose(845)
        self.commit("replace", 845)
        self.click_layer("inner")
        expect(self.button("restore")).to_be_disabled()
        self.choose(17)
        self.commit("replace", 17, layer="inner")
        self.click_layer("front")
        # #17 仅在内层出现，前景不能选中，切回后应记得原来的前景目标。
        expect(self.page.locator('[data-mw-block="17"]')).to_have_count(0)
        expect(self.target).to_contain_text("石头 #845")
        expect(self.button("restore")).to_have_attribute("title", "恢复前景到 铁矿 #1")
        self.commit("restore", 1)
        self.click_layer("inner")
        expect(self.target).to_contain_text("#17")
        expect(self.button("restore")).to_have_attribute("title", "恢复内层到 沙子 #8")
        self.commit("restore", 8, layer="inner")
        self.click_layer("front")
        expect(self.button("restore")).to_be_disabled()

    def test_display_layer_switches_edit_layer_and_restores_empty_inner(self):
        self.select(6, 14)
        self.layers.select_option("w2")
        self.check_layer("inner")
        expect(self.button("clear")).to_be_disabled()
        expect(self.button("pick")).to_be_disabled()
        self.choose(0)
        self.commit("replace", 0, layer="inner")
        self.layers.select_option("front")
        self.check_layer("front")
        expect(self.button("restore")).to_be_disabled()
        self.layers.select_option("w2")
        self.check_layer("inner")
        expect(self.button("restore")).to_have_attribute("title", "恢复内层到 空")
        self.commit("restore", EMPTY, layer="inner")
        expect(self.button("clear")).to_be_disabled()
        self.assertEqual(self.calls(WRITE), [])

    def test_inner_rejects_mismatched_receipts_and_stale_readback(self):
        self.select(6, 13)
        self.click_layer("inner")
        self.choose(0)
        for mismatch in [
            {"verified": False}, {"world_session": "c" * 64}, {"row": self.row + 1},
            {"before": 1}, {"inner": 1}, {"original": 1}, {},
        ]:
            with self.subTest(mismatch=mismatch):
                receipt = self.begin_write("replace", 0, "inner")
                receipt.update(mismatch)
                self.resolve_write("inner", receipt, self.scan)
                message = "内层回执与目标不符" if mismatch else "刷新后内层与目标不符"
                expect(self.status).to_have_attribute("data-state", "error")
                expect(self.status).to_contain_text(message)
                self.check_layer("inner")
                expect(self.button("restore")).to_be_disabled()

    def test_pending_inner_restore_rejects_layer_switch_and_foreground_receipt(self):
        self.select(6, 13)
        self.choose(845)
        self.commit("replace", 845)
        self.click_layer("inner")
        self.commit("clear", EMPTY, layer="inner")
        receipt = self.begin_write("restore", 8, "inner")
        expect(self.toggle).to_be_disabled()
        self.layer_button("front").click()
        self.check_layer("inner")
        self.layers.select_option("front")
        self.check_layer("inner")
        self.disabled()

        # 世界、坐标、原值和目标数值都正确，只有回执的图层错误。
        receipt["front"] = receipt.pop("inner")
        self.resolve_write("inner", receipt, self.scan)
        expect(self.status).to_have_attribute("data-state", "error")
        expect(self.status).to_contain_text("内层回执与目标不符")
        expect(self.button("restore")).to_have_attribute("title", "恢复内层到 沙子 #8")
        self.commit("restore", 8, layer="inner")
        self.click_layer("front")
        expect(self.button("restore")).to_have_attribute("title", "恢复前景到 铁矿 #1")
        self.commit("restore", 1)

    def test_inner_verified_value_without_inner_history_is_not_success(self):
        self.select(6, 13)
        self.click_layer("inner")
        self.choose(0)
        receipt = self.begin_write("replace", 0, "inner")
        self.scan["w2"][self.index] = 0
        self.resolve_write("inner", receipt, self.scan)
        expect(self.status).to_have_attribute("data-state", "error")
        expect(self.status).to_contain_text("内层已变化，请核对原格记录")
        self.check_layer("inner")
        expect(self.button("restore")).to_be_disabled()

    def test_inner_restore_requires_stale_record_to_disappear(self):
        self.select(6, 13)
        self.click_layer("inner")
        self.commit("clear", EMPTY, layer="inner")
        receipt = self.begin_write("restore", 8, "inner")
        # 数值恢复了，扫描却仍返回清除后的旧记录，不能宣布恢复成功。
        self.scan["w2"][self.index] = 8
        self.resolve_write("inner", receipt, self.scan)
        expect(self.status).to_have_attribute("data-state", "error")
        expect(self.status).to_contain_text("原格记录尚未更新")
        self.check_layer("inner")
        expect(self.button("restore")).to_be_disabled()

    def test_locate_uses_current_registered_blocks_after_replacement(self):
        self.select(6, 13)
        self.choose(845)
        self.commit("replace", 845)
        self.page.locator('[data-mw-tab="locate"]').click()
        self.page.locator("[data-map-names]").click()
        self.page.locator("#map-names-query").fill("石头")
        self.page.locator('[data-map-mat="845"]').click()
        expect(self.page.locator("[data-map-hit]")).to_have_count(1)
        self.page.locator("[data-map-hit]").click()
        self.check_cell(845)
        self.page.locator('[data-mw-tab="tile"]').click()
        self.commit("restore", 1)
        self.assertEqual(self.calls("compare_map_materials"), [])
        self.assertEqual(len(self.calls("map_block_catalog")), 1)

    def test_placement_tool_never_writes_on_drag_or_after_escape(self):
        brush=self.page.locator('[data-map-tool="brush"]')
        expect(brush).to_be_disabled()
        self.choose(845)
        expect(brush).to_be_enabled()
        self.select(6,13)
        brush.click()
        self.commit("brush",845)
        self.canvas.drag_to(self.canvas,source_position=self.point(6,13),target_position=self.point(7,16))
        self.assert_writes()
        self.page.locator('[data-action="fit-map"]').click()
        self.page.keyboard.press("Escape")
        self.select(6,13)
        self.commit("restore",1)
        self.select(7,16)
        self.assert_writes()

    def test_cursor_zoom_and_keyboard_on_compact_window(self):
        self.page.set_viewport_size(dict(width=1120,height=700))
        self.select(6,13)
        self.canvas.hover(position=self.point(6,13))
        self.page.mouse.wheel(0,-100)
        expect(self.page.locator("#zoom-label")).to_have_text("110%")
        self.page.mouse.down()
        self.page.mouse.up()
        self.check_cell(1)
        self.canvas.press("ArrowRight")
        expect(self.coords).to_contain_text("坐标 14, 6")
        self.page.locator("[data-map-expand]").click()
        expect(self.page.locator("[data-map-expand]")).to_have_attribute("aria-pressed","true")
        self.page.keyboard.press("Escape")
        expect(self.page.locator("[data-map-expand]")).to_have_attribute("aria-pressed","false")
        for width, height in [(1040,680),(1120,700),(1366,768),(1600,1000)]:
            self.page.set_viewport_size(dict(width=width,height=height))
            self.assertTrue(self.js("""()=>['.map-inspector','#main','.map-workspace'].every(s=>{
                const n=document.querySelector(s),r=n.getBoundingClientRect();
                return n.scrollWidth<=n.clientWidth+1 && r.bottom<=innerHeight && n.scrollHeight<=n.clientHeight+1;
            })"""), (width,height))
            expect(self.button("restore")).to_be_in_viewport()

    def test_zoomed_selection_switches_to_foreground_and_survives_toggle(self):
        self.page.locator('[data-action="zoom-in"]').click()
        expect(self.page.locator("#zoom-label")).to_have_text("125%")
        self.layers.select_option("w2")
        self.select(6, 13)
        self.check_layer("inner")
        self.click_layer("front")
        self.choose(8)
        self.commit("replace", 8)
        expect(self.layers).to_have_value("front")
        self.js("() => __F.set_map_write_enabled.write_enabled=false")
        self.toggle.click()
        expect(self.target).to_have_count(0)
        self.enable()
        self.page.locator('[data-action="fit-map"]').click()
        self.select(6, 13)
        self.commit("restore", self.initial["front"][self.index])

    def test_false_success_receipt_and_lost_update_do_not_enable_restore(self):
        self.select(6, 13)
        before = self.scan["front"][self.index]
        self.choose(8)
        payload = dict(self.guard, row=self.row, col=self.col, expected_front=before, front_id=8, restore=False)
        for col, text in [(self.col + 1, "回执与目标不符"), (self.col, "刷新后前景与目标不符")]:
            receipt = self.begin_write("replace", 8, "front")
            self.resolve_write("front", dict(receipt, col=col), self.scan)
            expect(self.status).to_have_attribute("data-state", "error")
            expect(self.status).to_contain_text(text)
            self.check_cell(before)
            expect(self.button("restore")).to_be_disabled()
        self.assertEqual(self.calls(WRITE), [payload, payload])

    def test_library_search_sampling_and_unknown_assets(self):
        self.assertLess(self.page.locator("[data-mw-block]").count(), 50)
        self.select(6, 13)
        self.search.fill("石头")
        expect(self.page.locator("[data-mw-block]")).to_have_count(1)
        self.search.fill("stone")
        self.page.locator('[data-mw-block="845"]').click()
        self.commit("replace", 845)
        self.commit("restore", 1)
        self.search.fill("组合部件")
        expect(self.page.locator("[data-mw-block]")).to_have_count(0)
        self.search.fill("local_star_rock")
        self.page.locator('[data-mw-block="999"]').click()
        self.commit("replace", 999)
        self.canvas.click(button="right",position=self.point(10,20))
        expect(self.target).to_contain_text("沙子 #8")
        self.check_cell(999)
        self.commit("restore", 1)
        self.page.locator('[data-mw-tab="locate"]').click()
        self.page.locator("#map-resource-id").fill("14")
        self.page.locator('[data-mw-tab="tile"]').click()
        expect(self.target).to_contain_text("沙子 #8")
        self.page.locator('[data-mw-library]').click()
        self.search.fill("")
        self.page.locator('[data-mw-kind]').select_option("ore")
        expect(self.page.locator("[data-mw-block]")).to_have_count(1)
        self.page.locator('[data-mw-kind]').select_option("")
        self.page.locator(".mw-scroll").evaluate("el=>el.scrollTop=el.scrollHeight")
        expect(self.page.locator('[data-mw-block="5499"]')).to_be_visible()
        self.page.keyboard.press("Escape")
        expect(self.page.locator("[data-mw-library]")).to_have_attribute("aria-expanded","false")

    def test_active_cache_cap_missing_graphics_and_world_switch(self):
        stats = self.js("""async()=>{
          const fixture=document.createElement('canvas');
          fixture.width=fixture.height=32;
          const pixel=fixture.toDataURL();
          let batches=[],id=1,done=0;
          const counts=Array.from({length:520},(_,i)=>i);
          const rows=counts.map(n=>({id:n,key:'x'+n,name:'x'+n,title:'本地'+n,group:'other',simple:true}));
          const load=async(name,args)=>{
            if(name==='map_block_catalog')return {ok:true,id:args.id,blocks:structuredClone(rows)};
            batches.push(args.names.slice());
            return {ok:true,tiles:args.names.filter(x=>x!=='x518').map(name=>({name,src:pixel}))};
          };
          const palette=window.CTWMapPalette({invoke:load,currentMapSession:v=>({id:v.id}),
             sameWorld:(a,b)=>a.id===b.id,changed:()=>{},draw:()=>{done++}});
          const settle=async(n)=>{
             for(let j=0;j<160;j++){
               if(batches.flat().length>=n&&done===batches.length)return;
               await new Promise(r=>requestAnimationFrame(r));
             }
             throw Error('image queue did not settle');
          };
          palette.update({id,front:[0],w2:[65535]});
          await new Promise(r=>requestAnimationFrame(r));
          const host=document.createElement('div');host.className='mw-space';
          for(let from=0;from<520;from+=40){
            host.innerHTML=counts.slice(from,from+40).map(n=>'<i data-mw-swatch="'+n+'"></i>').join('');
            palette.swatches(host);
            await settle(from+40);
          }
          const maxBatch=Math.max(...batches.map(b=>b.length)),count=batches.flat().length;
          const held=counts.filter(n=>palette.request(n,true)).length;
          const oldMissing=!palette.request(518,true)&&palette.entry(518).placeable;
          palette.reset();palette.update({id:2,front:[519],w2:[65535]});
          const stale=!!palette.request(519);
          palette.reset();
          return {maxBatch,count,held,oldMissing,stale};
        }""")
        self.assertLessEqual(stats["maxBatch"],32)
        self.assertEqual(stats["count"],520)
        self.assertEqual(stats["held"],256)
        self.assertTrue(stats["oldMissing"])
        self.assertFalse(stats["stale"])

    def test_empty_cell_area_and_new_world(self):
        self.select(10, 19)
        expect(self.button("clear")).to_be_disabled()
        self.choose(8)
        self.commit("replace", 8)
        self.commit("restore", EMPTY)
        self.choose(1)
        self.commit("replace", 1)
        self.choose(0)
        self.page.locator('[data-map-tool="select"]').click()
        self.canvas.drag_to(self.canvas, source_position=self.point(8, 17), target_position=self.point(10, 19))
        expect(self.page.locator("#map-selection-details b")).to_contain_text("· 9 格")
        expect(self.page.locator("[data-map-front-layer]")).to_have_count(0)
        self.disabled()
        self.select(10, 19)
        expect(self.button("restore")).to_be_enabled()

        # 同进程、同签名、同坐标和现值，只有世界会话及其编辑记录不同。
        self.scan.update(world_session="c" * 64, front_edits=[])
        self.js("""scan => {
            __F.map_scan = scan;
            __F.map_block_catalog.world_session=scan.world_session;
            Object.assign(__F.set_map_write_enabled, {world_session: scan.world_session, write_enabled: false});
        }""", self.scan)
        self.page.clock.fast_forward(3000)  # 越过地图读取缓存
        self.nav.click()
        expect(self.toggle).to_have_attribute("aria-checked", "false")
        self.enable()
        self.select(10, 19)
        expect(self.button("restore")).to_be_disabled()


if __name__ == "__main__":
    unittest.main()
