"""地图矩形选区的离线浏览器回归。运行 python -B -X utf8 app/tests/test_map_area.py -v"""
import json
import re
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


EMPTY = 65535
WRITE = "map_apply_selection"
SMALL = (11, 6, 13, 7)
FAILURE = re.compile("不符|不一致|不匹配|失败|未通过|未确认|未完成|未生效|未达预期|未验证|已变化|已切换|失效|请.*核对")
SUCCESS = re.compile("已(?:填充|替换|清除|应用|写入|完成|更新|修改)|操作成功")
# 右下向左上拖动。两层的变化有交集，也有各自独立变化和完全不变的格子。
SAMPLE = {
    "front": [0, EMPTY, 8, 1, 0, 8],
    "inner": [1, 0, EMPTY, 1, 8, 0],
    "water": [0x84, 0x40, 0xFF, 0x25, 0xC0, 0x1F],
    "explored": [1, 0, 1, 0, 1, 0],
}


def indices(width, bounds):
    left, top, right, bottom = bounds
    return [row * width + col for row in range(top, bottom + 1)
            for col in range(left, right + 1)]


class MapArea(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = fixtures()
        self.scan = scan = data["map_scan"]
        self.world = {key: scan[key] for key in ("pid", "signature", "world_session")}
        self.guard = {"expected_" + k: v for k, v in self.world.items()}
        data["connection_status"].update(pid=scan["pid"], build=27594712, writable=True)
        data["set_map_write_enabled"].update(self.world, write_enabled=True)
        scan["front_edits"] = []
        for layer, values in SAMPLE.items():
            for i, value in zip(indices(scan["width"], SMALL), values):
                self.layer_data(layer)[i] = value
        blocks = [dict(id=i, name=name, title=title, simple=True, group=group)
                  for i, name, title, group in (
                      (0, "dirt", "泥土", "earth"), (1, "dirt_iron", "铁矿", "ore"),
                      (8, "sand", "沙子", "earth"), (845, "stone", "石头", "earth"))]
        data["map_block_catalog"] = dict(self.world, ok=True, blocks=blocks)
        data["map_block_tiles"] = dict(ok=True, tiles=[])

        self.errors, self.writes = [], []
        self.page = page = self.browser.new_page(offline=True, viewport=dict(width=1440, height=960))
        self.addCleanup(page.close)
        page.set_default_timeout(4500)
        page.on("pageerror", lambda e: self.errors.append(str(e)))
        page.clock.install()
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(data)) +
                             "__defer.map_apply_selection = true;")
        self.js, self.loc = page.evaluate, page.locator
        self.area = self.loc('[data-mw-tab="area"]')
        self.apply = self.loc("[data-mr-apply]")
        self.confirm = self.loc("[data-mr-confirm]")
        self.details = self.loc("#map-selection-details")
        self.water = self.loc('input[type="number"][data-mr-water]')
        self.explored = self.loc("select[data-mr-explored]")
        self.notices = self.loc('.mw-area [role="status"]:visible, .mw-area [data-state]:visible, '
                                '#toast-root:visible, #shell-error:visible')
        page.goto((APP / "dist/index.html").as_uri() + "?page=map")
        toggle = self.loc("[data-map-write-toggle]")
        expect(toggle).to_be_enabled()
        toggle.click()
        expect(toggle).to_have_attribute("aria-checked", "true")
        self.assertEqual(self.calls("set_map_write_enabled"), [dict(self.guard, enabled=True)])
        expect(self.loc("[data-map-front]")).to_have_attribute("data-materials", "ready")

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.calls(WRITE), self.writes)
        self.assertEqual(self.js("() => __pending.map_apply_selection?.length || 0"), 0)
        for command in ("map_replace_front", "map_apply_cells", "map_explore_all"):
            self.assertEqual(self.calls(command), [], command)

    def calls(self, name):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", name)

    def layer_data(self, layer):
        return self.scan["w2" if layer == "inner" else layer]

    def layer(self, name):
        return self.loc(f'input[type="checkbox"][data-mr-layer="{name}"]')

    def select(self, bounds=SMALL):
        left, top, right, bottom = bounds
        w, h = self.scan["width"], self.scan["height"]
        self.cells = indices(w, bounds)
        self.bounds = dict(left=left, top=top, right=right, bottom=bottom)
        self.loc('[data-map-tool="select"]').click()
        canvas = self.loc("#map-canvas")
        box = canvas.bounding_box()
        zoom = float(self.loc("#zoom-label").inner_text().rstrip("%")) / 100
        size = min(box["width"] / w, box["height"] / h) * zoom

        def point(col, row):
            return dict(x=box["width"] / 2 + (col + .5 - w / 2) * size,
                        y=box["height"] / 2 + (row + .5 - h / 2) * size)

        canvas.drag_to(canvas, source_position=point(right, bottom), target_position=point(left, top))
        expect(self.area).to_have_attribute("aria-pressed", "true")
        expect(self.details.locator("b")).to_contain_text(
            f"{left}, {top} → {right}, {bottom} · {len(self.cells)} 格")
        expect(self.layer("front")).to_be_checked()
        expect(self.layer("inner")).not_to_be_checked()
        self.assertEqual(self.calls(WRITE), [])

    def test_right_drag_pans_without_overwriting_area_or_consuming_next_left_drag(self):
        self.select()
        canvas = self.loc("#map-canvas")
        box = canvas.bounding_box()
        x, y = box["x"]+box["width"]/2, box["y"]+box["height"]/2
        before = self.details.locator("b").inner_text()
        camera = self.js("()=>[state.panX||0,state.panY||0]")
        self.page.mouse.move(x, y)
        self.page.mouse.down(button="right")
        self.page.mouse.move(x+44,y-32,steps=5)
        self.page.mouse.up(button="right")
        self.page.clock.run_for(70)
        expect(self.details.locator("b")).to_have_text(before)
        expect(self.area).to_have_attribute("aria-pressed", "true")
        self.assertNotEqual(camera,self.js("()=>[state.panX||0,state.panY||0]"))
        self.assertEqual(self.js("()=>state.mapTool"),"select")
        w,h = self.scan["width"], self.scan["height"]
        size = min(box["width"]/w,box["height"]/h)*self.js("()=>state.mapZoom/100")
        left,top=w//2-2,h//2-1
        self.page.mouse.move(x+44+(left+.5-w/2)*size,y-32+(top+.5-h/2)*size)
        self.page.mouse.down()
        self.page.mouse.move(x+44+(left+3.5-w/2)*size,y-32+(top+2.5-h/2)*size,steps=6)
        self.page.mouse.up()
        expect(self.details.locator("b")).to_contain_text(f"{left}, {top} → {left+3}, {top+2} · 12 格")

    def mode(self, name):
        self.loc(f'button[data-mr-mode="{name}"]').click()

    def choose(self, layer, block):
        self.loc(f'[data-mr-target="{layer}"]').click()
        self.loc(".mw-query input").fill(f"#{block}")
        self.loc(f'[data-mw-block="{block}"]').click()
        expect(self.area).to_have_attribute("aria-pressed", "true")
        expect(self.confirm).not_to_be_visible()
        self.assertEqual(self.calls(WRITE), self.writes)

    def source(self, layer, block):
        self.loc(f'select[data-mr-source="{layer}"]').select_option(str(block))

    def preview(self):
        self.apply.click()
        expect(self.confirm).to_be_visible()
        self.assertEqual(self.calls(WRITE), self.writes)

    def cannot_submit(self):
        expect(self.apply).to_be_visible()
        if self.apply.is_enabled():
            self.apply.click()
        expect(self.confirm).not_to_be_visible()
        self.assertEqual(self.calls(WRITE), [])

    def commit(self, mode, targets, after, *, stale=None, receipt=None):
        """用用例给出的各层终值计算变化格数，独立于页面生成的计划。"""
        self.assertEqual(targets.keys(), after.keys())
        expected = {}
        for layer, values in after.items():
            self.assertEqual(len(values), len(self.cells))
            old = [self.layer_data(layer)[i] for i in self.cells]
            expected[layer] = [v & 31 for v in old] if layer == "water" else old
        changes = sum(any(expected[k][n] != after[k][n] for k in targets)
                      for n in range(len(self.cells)))
        plan = dict(bounds=self.bounds, mode=mode, expected=expected, changes=changes, **targets)
        self.preview()
        self.confirm.click()
        self.page.wait_for_function("() => __pending.map_apply_selection?.length")
        self.writes.append(dict(self.guard, plan=plan))
        actual = self.calls(WRITE)
        self.assertEqual(actual, self.writes)
        # Python 的 False == 0。再按 JSON 检验所有 ID、水位、探索目标和快照的类型。
        self.assertEqual(json.dumps(actual[-1], sort_keys=True), json.dumps(self.writes[-1], sort_keys=True))
        self.assertEqual(self.notices.filter(has_text=SUCCESS).count(), 0, "回执到达前提示成功")

        # 仅更新请求的字段。可故意漏写一格，模拟回执成功但刷新读回不符。
        for layer, values in after.items():
            raw = self.layer_data(layer)
            for n, i in enumerate(self.cells):
                if stale == (layer, n):
                    self.assertNotEqual(expected[layer][n], values[n])
                    continue
                if layer == "water":
                    # 与 map_edit/area.rs 一致，保留第 5、6 位，仅在水位改变时置第 7 位。
                    if expected[layer][n] != values[n]:
                        raw[i] = (raw[i] & 0x60) | 0x80 | values[n]
                else:
                    raw[i] = values[n]
        reply = dict(self.world, ok=True, verified=True, changed=changes,
                     cells=len(self.cells), batches=(changes + 127) // 128)
        if 'runs' in self.bounds:
            reply['bounds']=self.bounds
        reply.update(receipt or {})
        start = self.js("""([scan, reply]) => {
            __F.map_scan = scan;
            const start = __calls.length;
            __pending.map_apply_selection.shift().resolve(reply);
            return start;
        }""", [self.scan, reply])
        if not receipt:
            self.page.wait_for_function("n => __calls.slice(n).includes('map_scan')", arg=start)
        if stale or receipt:
            self.check_failure()
        else:
            expect(self.loc("[data-map-write-toggle]")).to_be_enabled()
            self.check_display()
        self.assertEqual(self.calls(WRITE), self.writes)

    def check_display(self):
        # 反向拖动的终点在矩形左上角，核对实际渲染出的两层与环境。
        i = self.cells[0]
        for label, key in (("前景", "front"), ("内层", "w2")):
            block = self.scan[key][i]
            value = "空" if block == EMPTY else rf"[^·]*#{block}(?!\d)"
            expect(self.loc("#coordinate-text")).to_contain_text(re.compile(rf"{label}\s+{value}"))
        fog = "已探索" if self.scan["explored"][i] else "未探索"
        expect(self.details).to_contain_text(f"水位 {self.scan['water'][i] & 31} · {fog}")
        expect(self.loc('.mw-area [data-state="error"]:visible')).to_have_count(0)
        expect(self.notices.filter(has_text=FAILURE)).to_have_count(0)

    def check_failure(self):
        errors = self.notices.filter(has_text=FAILURE).or_(self.loc('.mw-area [data-state="error"]:visible'))
        expect(errors.first).to_be_visible()
        self.assertEqual(self.notices.filter(has_text=SUCCESS).count(), 0, "错误提示与成功提示同时出现")
        expect(self.loc('.mw-area [data-state="ok"]:visible')).to_have_count(0)


    def drag_another(self, x1,y1,x2,y2, modifier=None):
        el=self.loc('#map-canvas')
        box=el.bounding_box()
        w,h=self.scan['width'],self.scan['height']
        s=min(box['width']/w,box['height']/h)*float(self.loc('#zoom-label').inner_text().rstrip('%'))/100
        def xy(col,row):
            return (box['x']+box['width']/2+(col+.5-w/2)*s,
                    box['y']+box['height']/2+(row+.5-h/2)*s)
        if modifier:self.page.keyboard.down(modifier)
        self.page.mouse.move(*xy(x1,y1))
        self.page.mouse.down()
        self.page.mouse.move(*xy(x2,y2),steps=4)
        self.page.mouse.up()
        if modifier:self.page.keyboard.up(modifier)

    def test_shift_two_regions_single_verified_edit(self):
        self.select((17,6,18,7))
        self.drag_another(13,7,11,6,'Shift')
        expect(self.loc('#mw-pick-count')).to_have_text('已选 10 格')
        expect(self.details).to_contain_text('多选 · 10 格')
        self.bounds=dict(left=11,top=6,right=18,bottom=7,
                         runs=[[6,11,13],[6,17,18],[7,11,13],[7,17,18]])
        self.cells=[r*self.scan['width']+x for r in (6,7) for x in (11,12,13,17,18)]
        self.mode('fill')
        self.choose('front',8)
        self.commit('fill',dict(front=dict(target=8)),dict(front=[8]*10))

    def test_subtract_hole_then_add_overlap_and_step_back(self):
        self.select((10,4,16,9))
        self.loc('[data-pick-mode=subtract]').click()
        self.drag_another(11,5,15,8)
        expect(self.loc('#mw-pick-count')).to_have_text('已选 22 格')
        self.loc('[data-pick-mode=add]').click()
        self.drag_another(10,4,12,6)
        expect(self.loc('#mw-pick-count')).to_have_text('已选 26 格')
        self.loc('[data-pick-back]').click()
        expect(self.loc('#mw-pick-count')).to_have_text('已选 22 格')
        self.drag_another(10,4,16,9,'Alt')
        expect(self.loc('#mw-pick-count')).to_have_text('未选择')
        expect(self.apply).to_be_disabled()
        self.loc('[data-pick-back]').click()
        expect(self.loc('#mw-pick-count')).to_have_text('已选 22 格')
        self.loc('[data-map-reset]').click()
        expect(self.loc('#mw-pick-count')).to_have_text('未选择')
        expect(self.loc('[data-pick-back]')).to_be_disabled()

    def test_single_click_and_cancel_during_drag_keep_preimage(self):
        self.select()
        self.drag_another(17,7,17,7,'Shift')
        expect(self.loc('#mw-pick-count')).to_have_text('已选 7 格')
        self.drag_another(17,7,17,7,'Alt')
        expect(self.loc('#mw-pick-count')).to_have_text('已选 6 格')
        self.loc('[data-pick-mode=add]').click()
        c=self.loc('#map-canvas').bounding_box()
        self.page.mouse.move(c['x']+20,c['y']+c['height']/2)
        self.page.mouse.down()
        self.page.mouse.move(c['x']+150,c['y']+c['height']/2+20,steps=4)
        self.js("window.dispatchEvent(new Event('blur'))")
        self.page.mouse.up()
        expect(self.loc('#mw-pick-count')).to_have_text('已选 6 格')

    def test_sparse_algebra_matches_independent_cell_set(self):
        self.assertTrue(self.js("""()=>{
          const s=CTWMapSelection,w=45,h=20;
          let mask=null,rand=9183;
          const next=n=>{rand=(1664525*rand+1013904223)>>>0;return rand%n};
          const actual=new Set();
          for(let n=0;n<600;n++){
            const l=next(w),t=next(h),r=Math.min(w-1,l+next(9)),b=Math.min(h-1,t+next(6));
            const op=n%97===0?'new':next(13)<6?'subtract':'add';
            mask=s.combine(mask,{left:l,top:t,right:r,bottom:b},op);
            if(op==='new')actual.clear();
            for(let y=t;y<=b;y++)for(let x=l;x<=r;x++)actual[op==='subtract'?'delete':'add'](y*w+x);
            const got=[];s.each({width:w},mask,i=>got.push(i));
            if(mask&&!s.valid({width:w,height:h},mask)||s.size(mask)!==actual.size||
              got.join()!==[...actual].sort((a,b)=>a-b).join())throw Error('selection '+n);
            for(let i=0;i<40;i++){
              const col=next(w),row=next(h);
              if(s.contains(mask,{col,row})!==actual.has(row*w+col))throw Error('membership '+n);
            }
          }
          return true;
        }"""))


    def test_selection_tools_do_not_move_or_rescale_canvas(self):
        for w,h in [(1000,680),(1440,950)]:
            self.page.set_viewport_size(dict(width=w,height=h))
            self.page.clock.run_for(165)
            c=self.loc('#map-canvas')
            self.loc('[data-map-tool=hand]').click()
            self.page.clock.run_for(100)
            before=c.bounding_box()
            self.loc('[data-map-tool=select]').click()
            self.page.clock.run_for(100)
            self.assertEqual(before,c.bounding_box())
            for op in ('add','subtract','new'):
                self.loc(f'[data-pick-mode={op}]').click()
                self.assertEqual(before,c.bounding_box())
            self.assertTrue(self.js("()=>{const b=document.querySelector('#mw-selection');return b.scrollWidth<=b.clientWidth}"))

    def test_mismatched_mask_with_same_bounds_fails_receipt(self):
        self.select((17,6,18,7))
        self.drag_another(13,7,11,6,'Shift')
        self.bounds=dict(left=11,top=6,right=18,bottom=7,
                         runs=[[6,11,13],[6,17,18],[7,11,13],[7,17,18]])
        self.cells=[r*self.scan['width']+x for r in (6,7) for x in (11,12,13,17,18)]
        self.mode('fill')
        self.choose('front',8)
        wrong=dict(self.bounds,runs=[[6,11,12],[6,16,18],[7,11,13],[7,17,18]])
        self.commit('fill',dict(front=dict(target=8)),dict(front=[8]*10),receipt=dict(bounds=wrong))

    def test_cancel_never_submits(self):
        self.select()
        expect(self.loc("button[data-mr-mode]")).to_have_count(4)
        self.mode("fill")
        self.choose("front", 8)
        self.preview()
        self.loc('#overlay-root [data-action="close-dialog"].btn').click()
        expect(self.confirm).not_to_be_visible()
        expect(self.area).to_have_attribute("aria-pressed", "true")
        self.assertEqual(self.calls(WRITE), [])
        self.check_display()

    def test_undo_only_uses_live_record_id_and_original_world(self):
        self.select()
        self.mode("clear")
        self.scan["area_undo"] = dict(bounds=self.bounds, changes=5, id=17)
        self.commit("clear", dict(front=dict(target=EMPTY)), dict(front=[EMPTY]*6))
        undo=self.loc('[data-mr-undo]')
        expect(undo).to_be_visible()
        undo.click()
        expect(self.confirm).to_be_visible()
        self.loc('.mr-confirmation [data-action="close-dialog"]').click()
        self.assertEqual(self.calls("map_undo_selection"),[])
        self.scan["area_undo"]=None
        for at, old in zip(self.cells,SAMPLE["front"]):
            self.scan["front"][at]=old
        reply=dict(self.world,ok=True,verified=True,changed=5,cells=6,batches=1,bounds=self.bounds)
        self.js("""([scan,result])=>{__F.map_scan=scan;__F.map_undo_selection=result;}""",[self.scan,reply])
        undo.click()
        self.confirm.click()
        expect(undo).to_be_hidden()
        self.assertEqual(self.calls("map_undo_selection"),[dict(self.guard,undo_id=17)])
        self.check_display()
        expect(self.loc("[data-mr-state]")).to_contain_text("已撤销")

    def test_switching_selection_before_confirmation_never_writes(self):
        self.select()
        self.mode("clear")
        self.preview()
        self.js("""()=>{
          document.querySelector("[data-map-reset]").click()
        }""")
        self.confirm.click()
        self.assertEqual(self.calls(WRITE),[])

    def test_fill_two_independent_targets_counts_each_cell_once(self):
        self.select()
        self.mode("fill")
        self.layer("inner").check()
        self.choose("front", 8)
        self.choose("inner", 0)
        self.commit("fill", dict(front=dict(target=8), inner=dict(target=0)),
                    dict(front=[8] * 6, inner=[0] * 6))

    def test_fill_inner_only_excludes_previous_front_choice(self):
        self.select()
        self.mode("fill")
        self.choose("front", 8)
        self.layer("inner").check()
        self.layer("front").uncheck()
        # 夹具中的 17 仅在选区外的内层出现，不在普通前景目录中。
        self.choose("inner", 17)
        self.commit("fill", dict(inner=dict(target=17)), dict(inner=[17] * 6))

    def test_replace_matches_each_source_independently(self):
        self.select()
        self.mode("replace")
        self.layer("inner").check()
        self.source("front", 0)
        self.source("inner", 1)
        self.choose("front", 8)
        self.choose("inner", 0)
        self.commit("replace", dict(front=dict(source=0, target=8), inner=dict(source=1, target=0)),
                    dict(front=[8, EMPTY, 8, 1, 8, 8], inner=[0, 0, EMPTY, 0, 8, 0]))

    def test_replace_empty_with_zero(self):
        self.select()
        self.mode("replace")
        self.source("front", EMPTY)
        self.choose("front", 0)
        self.commit("replace", dict(front=dict(source=EMPTY, target=0)),
                    dict(front=[0, 0, 8, 1, 0, 8]))

    def test_clear_front_skips_empty_and_includes_zero(self):
        self.select()
        self.mode("clear")
        self.commit("clear", dict(front=dict(target=EMPTY)), dict(front=[EMPTY] * 6))

    def test_clear_inner_keeps_front(self):
        self.select()
        self.mode("clear")
        self.layer("inner").check()
        self.layer("front").uncheck()
        self.commit("clear", dict(inner=dict(target=EMPTY)), dict(inner=[EMPTY] * 6))

    def test_environment_zero_and_false_are_explicit_changes(self):
        self.select()
        self.mode("environment")
        self.water.fill("0")
        self.explored.select_option("0")
        self.commit("environment", dict(water=0, explored=False),
                    dict(water=[0] * 6, explored=[0] * 6))
        self.assertEqual(self.js("ids => ids.map(i => __F.map_scan.water[i])", self.cells),
                         [0x80, 0x40, 0xE0, 0xA0, 0xC0, 0x80])

    def test_water_only_preserves_exploration_and_high_bits(self):
        self.select()
        self.mode("environment")
        self.explored.select_option("")
        self.water.fill("31")
        self.commit("environment", dict(water=31), dict(water=[31] * 6))
        self.assertEqual(self.js("ids => ids.map(i => __F.map_scan.water[i])", self.cells),
                         [0x9F, 0xDF, 0xFF, 0xBF, 0xDF, 0x1F])

    def test_explore_only_omits_cleared_water_input(self):
        self.select()
        self.mode("environment")
        self.water.fill("17")
        self.water.fill("")
        self.explored.select_option("1")
        self.commit("environment", dict(explored=True), dict(explored=[1] * 6))

    def test_empty_or_invalid_environment_cannot_submit(self):
        self.select()
        self.mode("environment")
        self.explored.select_option("")
        for value in ("", "-1", "32", "1.5"):
            with self.subTest(water=value):
                self.water.fill(value)
                self.cannot_submit()

    def test_unchanged_environment_cannot_submit(self):
        # 样例以外均为 0x84、已探索。按完整字节比较会误判为六格变化。
        self.select((11, 9, 13, 10))
        self.mode("environment")
        self.water.fill("4")
        self.explored.select_option("1")
        self.cannot_submit()

    def test_large_area_sends_one_request_across_batches(self):
        self.select((5, 3, 24, 16))
        self.mode("fill")
        self.choose("front", 845)
        self.commit("fill", dict(front=dict(target=845)), dict(front=[845] * 280))
        self.assertEqual(len(self.calls(WRITE)), 1)

    def test_verified_receipt_but_one_inner_cell_unchanged_is_not_success(self):
        self.select()
        self.mode("fill")
        self.layer("inner").check()
        self.choose("front", 8)
        self.choose("inner", 0)
        self.commit("fill", dict(front=dict(target=8), inner=dict(target=0)),
                    dict(front=[8] * 6, inner=[0] * 6), stale=("inner", 4))

    def test_wrong_changed_count_is_not_success_even_after_matching_scan(self):
        self.select()
        self.mode("clear")
        self.commit("clear", dict(front=dict(target=EMPTY)), dict(front=[EMPTY] * 6),
                    receipt=dict(changed=6))

    def test_other_world_receipt_with_same_pid_and_signature_is_not_success(self):
        self.select()
        self.mode("fill")
        self.choose("front", 8)
        self.commit("fill", dict(front=dict(target=8)), dict(front=[8] * 6),
                    receipt=dict(world_session="c" * 64))

    def test_water_matches_but_one_exploration_flag_is_stale(self):
        self.select()
        self.mode("environment")
        self.water.fill("31")
        self.explored.select_option("0")
        self.commit("environment", dict(water=31, explored=False),
                    dict(water=[31] * 6, explored=[0] * 6), stale=("explored", 4))

    def test_unverified_environment_receipt_is_not_success(self):
        self.select()
        self.mode("environment")
        self.explored.select_option("0")
        self.commit("environment", dict(explored=False), dict(explored=[0] * 6),
                    receipt=dict(verified=False))


    def whole_map(self):
        self.area.click()
        default = self.loc('[data-mr-scope="selection"]')
        expect(default).to_have_attribute("aria-pressed", "true")
        self.loc('[data-mr-scope="world"]').click()
        self.bounds = dict(left=0, top=0, right=self.scan["width"] - 1, bottom=self.scan["height"] - 1)
        self.cells = list(range(self.scan["cells"]))
        expect(self.loc("[data-mr-state]")).to_contain_text(f'全图 {len(self.cells)} 格')

    def finish_whole(self, mode, targets, output, *, shortcut=False, bad_undo=False):
        old = {key: self.layer_data(key)[:] for key in targets}
        n = len(self.cells)
        amount = sum(any(old[k][i] != output[k][i] for k in targets) for i in self.cells)
        counts = {k: sum(a != b for a,b in zip(old[k],output[k])) if k in targets else 0
                  for k in ("front","inner","water","explored")}
        if not shortcut:
            self.preview()
        expect(self.confirm).to_have_text("确认应用到全图")
        expect(self.loc(".mr-confirmation")).to_contain_text(f"共 {n} 格")
        expect(self.loc(".mr-confirmation")).to_contain_text("水位保持原状")
        self.assertEqual(self.calls(WRITE), [])
        self.confirm.click()
        self.page.wait_for_function("__pending.map_apply_selection?.length === 1")
        plan = dict(bounds=self.bounds,mode=mode,expected=old,changes=amount,**targets)
        self.writes.append(dict(self.guard,plan=plan))
        self.assertEqual(json.dumps(self.calls(WRITE),sort_keys=True),json.dumps(self.writes,sort_keys=True))
        for key,values in output.items():
            self.layer_data(key)[:] = values
        reply = dict(self.world,ok=True,verified=True,changed=amount,cells=n,bounds=self.bounds,
                     layers=counts,batches=(amount+127)//128)
        self.scan["area_undo"] = dict(id=305,bounds=self.bounds,changes=amount)
        self.js("""([scan,r])=>{__F.map_scan=scan;__pending.map_apply_selection.shift().resolve(r);}""",
                [self.scan,dict(reply,undo_id=305)])
        expect(self.loc("[data-mr-state]")).to_contain_text(f"已应用全图 {amount} 格")
        expect(self.loc("[data-mr-undo]")).to_have_text("撤销全图")
        self.loc("[data-mr-undo]").click()
        expect(self.loc(".mr-confirmation")).to_contain_text("恢复原值")
        for key,values in old.items():
            self.layer_data(key)[:] = values
        self.scan.pop("area_undo")
        if bad_undo:
            k=next(iter(old))
            i=next(i for i in self.cells if old[k][i]!=output[k][i])
            self.layer_data(k)[i]=output[k][i]
        self.js("([scan,r])=>{__F.map_scan=scan;__F.map_undo_selection=r}",[self.scan,reply])
        self.confirm.click()
        expect(self.loc("[data-mr-state]")).to_contain_text("撤销后原值不符" if bad_undo else f"已撤销全图 {amount} 格")
        self.assertEqual(self.calls("map_undo_selection"),[dict(self.guard,undo_id=305)])
        self.assertFalse(self.calls("map_fill") or self.calls("map_clear"))

    def test_world_fill_only_front_including_empty_and_last_tile(self):
        self.whole_map()
        self.choose("front", 8)
        self.finish_whole("fill", dict(front=dict(target=8)), dict(front=[8]*len(self.cells)))

    def test_world_clear_both_layers_then_restore(self):
        self.whole_map()
        self.mode("clear")
        self.layer("inner").check()
        empty = [EMPTY]*len(self.cells)
        self.finish_whole("clear",dict(front=dict(target=EMPTY),inner=dict(target=EMPTY)),
                          dict(front=empty,inner=empty))

    def test_world_replace_only_matching_inner(self):
        self.whole_map()
        self.mode("replace")
        self.layer("inner").check()
        self.layer("front").uncheck()
        self.source("inner", 0)
        self.choose("inner", 8)
        self.finish_whole("replace",dict(inner=dict(target=8,source=0)),
                          dict(inner=[8 if v==0 else v for v in self.scan["w2"]]))

    def test_world_explore_shortcut_ignores_prior_water(self):
        self.select()
        self.mode("environment")
        self.water.fill("23")
        self.loc("[data-map-explore-all]").click()
        self.bounds=dict(left=0,top=0,right=self.scan["width"]-1,bottom=self.scan["height"]-1)
        self.cells=list(range(self.scan["cells"]))
        expect(self.water).to_be_hidden()
        self.finish_whole("environment",dict(explored=True),dict(explored=[1]*len(self.cells)),shortcut=True)

    def test_world_undo_receipt_does_not_mask_bad_readback(self):
        self.whole_map()
        self.mode("clear")
        self.finish_whole("clear",dict(front=dict(target=EMPTY)),dict(front=[EMPTY]*len(self.cells)),bad_undo=True)

    def test_world_cancel_and_return_to_range(self):
        self.whole_map()
        self.mode("clear")
        self.preview()
        self.loc('.mr-confirmation [data-action="close-dialog"]').click()
        self.loc('[data-mw-tab="tile"]').click()
        self.area.click()
        expect(self.loc('[data-mr-scope="selection"]')).to_have_attribute("aria-pressed","true")
        self.assertEqual(self.calls(WRITE),[])


if __name__ == "__main__":
    unittest.main()
