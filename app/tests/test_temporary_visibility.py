"""临时全图可见的离线界面回归。只加载 dist 和浏览器内的 IPC 替身。"""
import json
import re
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


KEY = "reveal_map"
NEXT_WORLD = "c" * 64
MAP_WRITES = re.compile(r"^(?:set_map_write_enabled|map_(?:apply|undo|replace|set|explore|fill|clear)(?:_|$))")
SUCCESS = re.compile(r"(?:全图可见|临时全图).*已(?:开启|打开|启用)|操作成功")


class TemporaryVisibility(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = fixtures()
        scan = data["map_scan"]
        self.owner = {k: scan[k] for k in ("pid", "world_session")}
        self.explored = scan["explored"] = [i % 2 for i in range(scan["cells"])]
        data["connection_status"].update(pid=scan["pid"], build=27594712, writable=True)
        data["get_other_features"] = dict(
            self.owner, ok=True, build=27594712, writable=True, features=[dict(key=KEY, status="off")])

        self.errors, self.sent = [], []
        self.page = page = self.browser.new_page(offline=True, viewport=dict(width=1280, height=760))
        self.addCleanup(page.close)
        page.set_default_timeout(5000)
        page.on("pageerror", lambda exc: self.errors.append(str(exc)))
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(data)) +
                             "__defer.toggle_other_feature = true;")
        self.js = page.evaluate
        self.button = page.locator("[data-map-visibility]")
        self.world = page.locator('.live-world [aria-label="全图可见"]')
        self.fog = page.locator("#map-fog")
        self.toast = page.locator("#toast-root")
        page.goto((APP / "dist/index.html").as_uri() + "?page=map")
        expect(self.button).to_have_attribute("role", "switch")
        self.check_map(False)
        self.assertIn("get_other_features", self.js("__calls"))

    def tearDown(self):
        self.assertEqual([name for name in self.js("__calls") if MAP_WRITES.match(name)], [])
        self.assertEqual(self.js("__callArgs.filter(c => c.name === 'toggle_other_feature').map(c => c.args)"),
                         self.sent)
        self.assertEqual(self.errors, [])
        self.assertFalse(self.js("window.__CTW_ERRORS"))

    def check_map(self, on, preference=True, *, available=True):
        expect(self.button).to_be_enabled(enabled=available)
        expect(self.button).to_have_attribute("aria-checked", str(on).lower())
        expect(self.fog).to_be_checked(checked=preference and not on)
        expect(self.fog).to_be_enabled(enabled=not on)
        expect(self.page.locator("[data-map-write-toggle]")).to_have_attribute("aria-checked", "false")
        # INIT 会克隆返回值，直接检查画布实际收到的探索记录。
        self.assertEqual(self.js("document.querySelector('#map-canvas').lastMap.explored"), self.explored)

    def begin(self, switch, enabled):
        switch.click()
        self.page.wait_for_function("__pending.toggle_other_feature?.length === 1")
        expect(switch).to_be_disabled()
        self.sent.append(dict(key=KEY, enabled=enabled, expected_pid=self.owner["pid"],
                              expected_world_session=self.owner["world_session"]))
        return dict(self.owner, ok=True, verified=True, key=KEY, enabled=enabled)

    def wait_for_readback(self):
        self.page.wait_for_function(
            "__calls.lastIndexOf('get_other_features') > __calls.lastIndexOf('toggle_other_feature')")

    def toggle(self, switch, enabled):
        reply = self.begin(switch, enabled)
        self.js("""reply => {
            __F.get_other_features.features[0].status = reply.enabled ? 'on' : 'off';
            __pending.toggle_other_feature.shift().resolve(reply);
        }""", reply)
        self.wait_for_readback()
        expect(switch).to_be_enabled()
        expect(switch).to_have_attribute("aria-checked", str(enabled).lower())

    def test_map_switch_restores_both_fog_preferences(self):
        for preference in (True, False):
            with self.subTest(fog=preference):
                self.fog.set_checked(preference)
                self.toggle(self.button, True)
                self.check_map(True)
                self.toggle(self.button, False)
                self.check_map(False, preference)

    def test_visible_pixels_round_trip_without_another_scan(self):
        # Compare actual canvas frames as well as the preference and switch.
        # No new map is loaded so returning to identical pixels is meaningful.
        canvas = self.page.locator("#map-canvas")
        self.page.wait_for_function("document.getElementById('map-canvas').lastMap?.cells > 0")
        self.js("() => new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)))")
        frame = "() => document.getElementById('map-canvas').toDataURL()"
        original = self.js(frame)
        scans = self.js("__calls.filter(name=>name==='map_scan').length")
        self.toggle(self.button, True)
        self.page.wait_for_function("before => document.getElementById('map-canvas').toDataURL() !== before", arg=original)
        self.assertTrue(canvas.is_visible())
        self.toggle(self.button, False)
        self.page.wait_for_function("before => document.getElementById('map-canvas').toDataURL() === before", arg=original)
        self.check_map(False)
        self.assertEqual(scans, self.js("__calls.filter(name=>name==='map_scan').length"))

    def test_map_and_world_share_one_switch(self):
        self.fog.uncheck()
        self.toggle(self.button, True)
        self.js("navigate('world')")
        expect(self.world).to_have_attribute("aria-checked", "true")
        self.toggle(self.world, False)
        self.js("navigate('map')")
        self.check_map(False, preference=False)
        self.js("navigate('world')")
        expect(self.world).to_have_attribute("aria-checked", "false")
        self.toggle(self.world, True)
        self.js("navigate('map')")
        self.check_map(True)
        self.toggle(self.button, False)
        self.check_map(False, preference=False)

    def test_mismatched_feature_identity_cannot_override_fog(self):
        for mismatch in (dict(pid=self.owner["pid"] + 1), dict(world_session=NEXT_WORLD)):
            with self.subTest(mismatch=mismatch):
                self.js("""owner => {
                    Object.assign(__F.get_other_features, owner);
                    __F.get_other_features.features[0].status = 'on';
                    return CTWLive.refresh();
                }""", dict(self.owner, **mismatch))
                self.check_map(False, available=False)

    def test_failed_or_unconfirmed_toggle(self):
        for case in ("reject", "unverified", "wrong_world", "readback_off"):
            with self.subTest(case=case):
                reply = self.begin(self.button, True)
                if case == "reject":
                    self.js("__pending.toggle_other_feature.shift().reject(new Error('模拟断开'))")
                else:
                    if case == "unverified":
                        reply["verified"] = False
                    if case == "wrong_world":
                        reply["world_session"] = NEXT_WORLD
                    self.js("reply => __pending.toggle_other_feature.shift().resolve(reply)", reply)
                    if case == "readback_off":
                        self.wait_for_readback()
                self.check_map(False)
                expect(self.toast).not_to_contain_text(SUCCESS)

    def test_late_success_after_same_pid_world_change(self):
        reply = self.begin(self.button, True)
        expect(self.toast).not_to_contain_text(SUCCESS)
        # 旧局回执有效，读回的开关却已属于另一局，不能把新局的 on 套到旧地图上。
        self.js("""([session, reply]) => {
            __F.get_other_features.world_session = session;
            __F.get_other_features.features[0].status = 'on';
            __pending.toggle_other_feature.shift().resolve(reply);
        }""", [NEXT_WORLD, reply])
        self.wait_for_readback()
        self.check_map(False, available=False)
        expect(self.toast).not_to_contain_text(SUCCESS)
        self.owner["world_session"] = NEXT_WORLD
        self.js("session => { __F.map_scan.world_session = session; return CTWLive.refresh(); }", NEXT_WORLD)
        self.check_map(True)
        self.toggle(self.button, False)
        self.check_map(False)

    def test_toolbar_visibility(self):
        for width, height in ((1120, 700), (1280, 760)):
            with self.subTest(size=(width, height)):
                self.page.set_viewport_size(dict(width=width, height=height))
                for control in (self.button, self.fog):
                    expect(control).to_be_visible()
                    expect(control).to_be_in_viewport(ratio=1)
                self.toggle(self.button, True)
                self.check_map(True)
                self.toggle(self.button, False)
                self.check_map(False)


if __name__ == "__main__":
    unittest.main()
