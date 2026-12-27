"""结构分类离线回归。使用 dist 页面和替身 IPC，不启动游戏。"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright

from test_live_data import APP, CHROME, INIT, fixtures
from test_structure_placer import APPLY, LAYOUT, PREVIEW, ROOM


FILE = "aliens_room_2.map"


class StructureCategories(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = fixtures()
        world = data["map_scan"]
        owner = {key: world[key] for key in ("pid", "signature", "world_session")}
        data["connection_status"].update(pid=world["pid"], build=27594712, writable=True)
        for layer in ("front", "w2"):
            world[layer] = [65535] * world["cells"]
        self.rows = data["get_structure_catalog"]["rows"]
        layout = dict(ROOM, file=FILE, name=next(r["name"] for r in self.rows if r["file"] == FILE))
        data[LAYOUT] = dict(owner, ok=True, layout=layout)
        summary = dict(file=FILE, variant=1, token=layout["token"], col=4, row=6,
                       cells=3, changed_cells=3, layers=4, objects=1, overwritten=0)
        data[PREVIEW] = dict(owner, ok=True, confirmation="offline-only", summary=summary)
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1280, height=800))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(5000)
        self.errors = []
        self.page.on("pageerror", lambda exc: self.errors.append(str(exc)))
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
        self.loc = self.page.locator
        self.url = (APP / "dist/index.html").as_uri() + "?page=map"

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertNotIn(APPLY, self.page.evaluate("__calls"))

    def files(self, attr):
        return self.loc(f"[{attr}]").evaluate_all(
            "(nodes, attr) => nodes.map(n => n.getAttribute(attr))", attr)

    def options(self, selector):
        return self.loc(selector).evaluate("s => [...s.options].map(o => [o.value, o.text])")

    def test_workbench_and_placer_share_all_groups_and_file_order(self):
        self.page.goto(self.url + "&view=structures")
        select = self.loc("#structure-category")
        search = self.loc("#structure-filter")
        action = self.loc('[data-v2="place-structure"]')
        expect(select).to_be_enabled()
        expect(action).to_be_disabled()
        expect(self.loc('[data-live-structure][aria-pressed="true"]')).to_have_count(0)
        files = self.files("data-live-structure")
        self.assertCountEqual(files, [r["file"] for r in self.rows])
        options = self.options("#structure-category")
        groups = self.loc("[data-structure-group]").evaluate_all(
            "nodes => nodes.map(n => [n.dataset.structureGroup, Number(n.querySelector('span').textContent)])")
        self.assertEqual(sum(count for _, count in groups), len(files))
        self.assertEqual(options[1:], [[group, f"{group} · {count}"] for group, count in groups])
        self.assertIn(["原始世界", 102], groups)
        self.assertTrue(self.loc("#structure-catalog").evaluate("n => n.scrollWidth <= n.clientWidth"))

        select.select_option("异星房间")
        self.assertEqual(self.files("data-live-structure"), [f"aliens_room_{i}.map" for i in range(1, 36)])
        self.loc(f'[data-live-structure="{FILE}"]').click()
        expect(action).to_be_enabled()
        select.select_option("远古房间")
        expect(self.loc("#structure-title")).to_have_text("未选择结构")
        expect(action).to_be_disabled()
        search.fill("ALIENS_ROOM_2")
        expect(self.loc("#structure-catalog")).to_contain_text("没有匹配")
        select.select_option("")
        self.assertEqual(self.files("data-live-structure"), [FILE])
        search.fill("原始世界")
        expect(self.loc("[data-live-structure]")).to_have_count(102)
        search.fill("矿脉与地形片段")
        expect(self.loc("[data-live-structure]")).to_have_count(446)
        search.fill(FILE)
        self.loc("[data-live-structure]").click()
        self.loc("#structure-x").fill("4")
        self.loc("#structure-y").fill("6")
        action.click()
        expect(self.loc("[data-place-size]")).to_have_text("3 × 2")
        self.assertEqual(self.options("[data-place-category]"), options)
        self.assertEqual(self.files("data-place-file"), files)
        self.assertTrue(self.loc("[data-place-list]").evaluate("n => n.scrollWidth <= n.clientWidth"))
        self.loc("[data-place-search]").fill("ALIENS_ROOM_2")
        self.assertEqual(self.files("data-place-file"), [FILE])
        expect(self.loc('[data-place-file][aria-pressed="true"]')).to_have_attribute("data-place-file", FILE)
        self.loc("[data-place-preview]").click()
        expect(self.loc("[data-place-confirm]")).to_be_enabled()
        self.loc("[data-place-category]").select_option("远古房间")
        expect(self.loc("[data-place-confirm]")).to_be_hidden()
        expect(self.loc("[data-place-preview]")).to_be_disabled()
        self.loc("[data-place-category]").select_option("")
        expect(self.loc('[data-place-file][aria-pressed="true"]')).to_have_count(0)
        expect(self.loc("[data-place-size]")).to_be_empty()

    def test_filter_ignores_late_layout_and_never_auto_selects(self):
        self.page.goto(self.url)
        self.loc('[data-structure-generate="map"]').click()
        category = self.loc("[data-place-category]")
        expect(category).to_be_enabled()
        expect(self.loc('[data-place-file][aria-pressed="true"]')).to_have_count(0)
        self.assertNotIn(LAYOUT, self.page.evaluate("__calls"))
        category.select_option("异星房间")
        self.page.evaluate("key => { __defer[key] = true }", LAYOUT)
        self.loc(f'[data-place-file="{FILE}"]').click()
        self.page.wait_for_function("key => __pending[key]?.length === 1", arg=LAYOUT)
        category.select_option("原始世界")
        self.page.evaluate("""key => {
            __defer[key] = false;
            __pending[key].shift().resolve(structuredClone(__F[key]));
        }""", LAYOUT)
        category.select_option("异星房间")
        expect(self.loc("#structure-placer")).to_have_attribute("data-phase", "browse")
        expect(self.loc('[data-place-file][aria-pressed="true"]')).to_have_count(0)
        expect(self.loc("[data-place-title]")).to_have_text("本局地图")
        expect(self.loc("[data-place-size]")).to_be_empty()
        expect(self.loc("[data-place-preview]")).to_be_disabled()
        self.assertEqual(self.page.evaluate("__calls").count(LAYOUT), 1)


if __name__ == "__main__":
    unittest.main()
