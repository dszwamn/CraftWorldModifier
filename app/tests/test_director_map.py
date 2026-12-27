"""红门地图离线回归。只使用浏览器内的地图和 IPC 替身。"""
import re
import unittest

from playwright.sync_api import expect, sync_playwright
from test_portal_director_session import CHROME, editable_director, open_director


WIDTH, HEIGHT = 128, 64
PAIR = [[16, 47], [112, 47]]


class DirectorMap(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = editable_director(WIDTH, HEIGHT)
        for y in range(8, 16):
            for x in range(28, 38):
                data["map_scan"]["front"][y * WIDTH + x] = 1
        data["map_scan"]["water"][24 * WIDTH + 44] = 0x85
        page = self.browser.new_page(offline=True, viewport=dict(width=1440, height=960),
                                     device_scale_factor=1.5)
        self.addCleanup(page.close)
        self.page = page
        self.errors = []
        page.on("pageerror", lambda error: self.errors.append(str(error)))
        page.set_default_timeout(6500)
        open_director(page, data)
        self.canvas = page.locator("#director-canvas")
        self.hover = page.locator("#director-hover")
        self.generate = page.locator('[data-v2="generate-director"]')
        self.preview_button = page.locator('[data-v2="preview-director"]')
        self.strategy = page.locator("#director-strategy")
        self.manual = page.locator("#director-manual")
        self.assertTrue(self.canvas.is_hidden())
        self.assertFalse(page.evaluate("__calls.includes('get_portal_director_grid_map')"))

    def tearDown(self):
        self.assertFalse(self.page.evaluate("""__calls.some(k=>['spawn_monster_portal','write_timer',
            'set_timer_lock','end_current_monster_portal_event','set_map_write_enabled',
            'map_apply_cells'].includes(k))"""))
        self.assertEqual(self.errors, [])

    def preview(self):
        self.preview_button.click()
        self.canvas.wait_for()
        self.canvas.scroll_into_view_if_needed()

    def points(self):
        return self.page.evaluate("state.portalPreview")

    def position(self, x, y):
        # Only used in fit mode, so an incorrect canvas aspect ratio is visible.
        box = self.canvas.bounding_box()
        self.assertAlmostEqual(box["width"], box["height"] * WIDTH / HEIGHT, delta=1)
        return (box["x"] + (x + .5) * box["width"] / WIDTH,
                box["y"] + (y + .5) * box["height"] / HEIGHT)

    def pick(self, x, y):
        self.page.mouse.click(*self.position(x, y))

    def test_real_layers_and_direct_picking(self):
        page = self.page
        self.preview()
        self.assertEqual(self.points(), PAIR)
        self.assertEqual(self.strategy.input_value(), "双门夹击")
        # The gold block must use the asynchronously loaded palette, not the
        # binary surface outline. Coordinates here are backing pixels at 1.5x.
        page.wait_for_function("""()=>{
          const c=document.querySelector('#director-canvas');
          const pixel=c.getContext('2d').getImageData(c.width*32.5/128,c.height*12.5/64,1,1).data;
          return pixel[0]===240 && pixel[1]===200 && pixel[2]===91;
        }""")
        page.mouse.move(*self.position(32, 12))
        expect(self.hover).to_contain_text("金矿")
        page.mouse.move(*self.position(44, 24))
        expect(self.hover).to_contain_text("水位 5/31")
        self.pick(44, 20)
        self.assertEqual(self.strategy.input_value(), "手动选点")
        self.assertEqual(self.manual.input_value(), "44, 20")
        self.assertEqual(self.points(), [[44, 20]])
        self.pick(44, 20)
        self.assertEqual(self.points(), [])
        self.assertTrue(self.generate.is_disabled())
        self.pick(0, 0)
        self.pick(127, 63)
        self.assertEqual(self.points(), [[0, 0], [127, 63]])
        page.locator('[data-director-point="0"]').click()
        self.assertTrue(self.generate.is_disabled())
        self.pick(127, 63)
        self.assertEqual(self.points(), [[0, 0], [127, 63]])
        self.pick(35, 20)
        self.assertEqual(self.manual.input_value(), "35, 20\n127, 63")
        page.locator('[data-director-remove="1"]').click()
        self.assertEqual(self.points(), [[35, 20]])
        self.assertTrue(self.generate.is_enabled())
        page.locator('[data-v2="clear-director"]').click()
        self.assertTrue(self.canvas.is_visible())
        self.assertEqual(self.points(), [])
        self.assertEqual(page.evaluate("__calls.filter(k=>k==='map_scan').length"), 1)

    def test_marker_and_preserving_the_whole_preset(self):
        self.preview()
        self.pick(*PAIR[0])
        self.assertEqual(self.points(), [PAIR[0]])
        self.pick(*PAIR[0])
        self.assertEqual(self.points(), [])
        self.strategy.select_option("双门夹击")
        self.preview()
        self.page.locator("#director-adopt").click()
        self.assertEqual(self.strategy.input_value(), "手动选点")
        self.assertEqual(self.points(), PAIR)
        self.pick(*PAIR[1])
        self.assertEqual(self.points(), [PAIR[0]])
        self.manual.fill("\n".join(f"{i}, 20" for i in range(20)))
        self.preview()
        self.pick(60, 24)
        self.assertEqual(len(self.points()), 20)
        self.manual.fill("3, 8\n3, 8")
        self.preview_button.click()
        expect(self.page.locator("#director-empty")).to_contain_text("重合")
        self.assertTrue(self.generate.is_disabled())
        self.assertTrue(self.canvas.is_hidden())

    def test_small_map_with_out_of_range_defaults(self):
        small = editable_director()
        self.page.evaluate("replies=>Object.assign(__F,replies)",
                           {k: small[k] for k in ("get_portal_director_grid_map", "map_scan")})
        self.preview()
        self.assertEqual(self.points(), [])
        self.assertIn("越界", self.page.locator("#director-hint").inner_text())
        self.assertTrue(self.generate.is_disabled())
        self.assertEqual(self.page.locator("#director-radius").input_value(), "48")
        box = self.canvas.bounding_box()
        self.page.mouse.click(box["x"] + box["width"] * 6.5 / 24,
                              box["y"] + box["height"] * 4.5 / 16)
        self.assertEqual(self.points(), [[6, 4]])
        self.assertTrue(self.generate.is_enabled())

    def test_adjacent_cells_at_grid_scale(self):
        self.preview()
        fit_size = self.canvas.bounding_box()["width"] / WIDTH
        for _ in range(4):
            self.page.locator("#director-zoom-in").click()
        size = fit_size * 1.5 ** 4
        self.assertGreater(size, 10)
        for offset, expected in [(0, [[64, 32]]), (1, [[64, 32], [65, 32]]), (0, [[65, 32]])]:
            box = self.canvas.bounding_box()
            x = box["x"] + box["width"] / 2 + (offset + .5) * size
            y = box["y"] + box["height"] / 2 + .5 * size
            self.page.mouse.move(x, y)
            expect(self.hover).to_contain_text(f"({64 + offset}, 32)")
            self.page.mouse.click(x, y)
            self.assertEqual(self.points(), expected)

    def test_zoom_drag_fit_and_click_after_pan(self):
        page, mouse = self.page, self.page.mouse
        self.preview()
        zoom = page.locator("#director-zoom")
        mouse.move(*self.position(64, 32))
        mouse.wheel(0, -120)
        expect(zoom).to_have_text("125%")
        expect(self.hover).to_contain_text("(64, 32)")
        page.locator("#director-zoom-out").click()
        expect(zoom).to_have_text("100%")
        for _ in range(5):
            page.locator("#director-zoom-in").click()
        box = self.canvas.bounding_box()
        x, y = (box["x"] + box["width"] / 2 + 4, box["y"] + box["height"] / 2 + 4)
        mouse.move(x, y)
        expect(self.hover).to_contain_text("(64, 32)")
        mouse.down()
        mouse.move(x + 80, y + 44, steps=6)
        mouse.up()
        self.assertEqual(self.points(), PAIR)
        self.assertEqual(self.strategy.input_value(), "双门夹击")
        mouse.move(x, y)
        expect(self.hover).not_to_contain_text("(64, 32)")
        expect(self.hover).to_contain_text("地图格")
        selected = re.search(r"\((\d+), (\d+)\)", self.hover.inner_text())
        self.assertIsNotNone(selected)
        mouse.click(x, y)
        self.assertEqual(self.points(), [[int(n) for n in selected.groups()]])
        page.locator("#director-fit").click()
        expect(zoom).to_have_text("100%")
        page.set_viewport_size(dict(width=1280, height=760))
        page.evaluate("()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))")
        self.pick(12, 10)
        self.assertEqual(self.points()[-1], [12, 10])

    def test_mismatched_and_late_layers(self):
        page = self.page
        page.evaluate("__F.map_scan.signature='other'")
        self.preview()
        expect(page.locator("#director-terrain")).to_contain_text("未匹配")
        self.assertTrue(self.generate.is_disabled())
        self.assertFalse(page.evaluate("__calls.includes('map_block_catalog')"))
        page.evaluate("__F.map_scan.signature='terrain-r';__defer.map_scan=true")
        self.preview_button.click()
        page.wait_for_function("()=>__pending.map_scan?.length===1")
        page.fill("#director-x", "63")
        page.evaluate("""()=>{__defer.map_scan=false;__pending.map_scan.shift().resolve(__F.map_scan)}""")
        self.assertTrue(self.canvas.is_hidden())
        self.assertTrue(self.generate.is_disabled())
        self.preview()
        self.assertEqual(self.points(), [[15, 47], [111, 47]])
        self.assertTrue(self.generate.is_enabled())
        page.evaluate("""()=>{__F.get_monster_portal_event_state.world_session='c'.repeat(64);
            return CTWLive.refresh()}""")
        self.assertTrue(self.canvas.is_hidden())
        self.assertTrue(self.generate.is_disabled())

    def test_confirm_rechecks_event_before_submission(self):
        self.preview()
        self.generate.click()
        self.page.evaluate("__F.get_monster_portal_event_state.timer_lock={pending:true}")
        self.page.locator("[data-live-director-confirm]").click()
        expect(self.page.locator("[data-live-director-confirm]")).to_have_count(0)
        self.assertTrue(self.generate.is_disabled())


if __name__ == "__main__":
    unittest.main()
