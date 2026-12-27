"""python -B app/tests/test_personal_skill_picker.py -v，仅使用本地页面和离线技能样例。"""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from playwright.sync_api import sync_playwright


APP = Path(__file__).resolve().parents[1]
CHROME = Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
CATALOG = [dict(id=key, name=name) for key, name in (
    ("miner", "采矿"), ("carpenter", "木工"), ("swordsman", "战斗"), ("archer", "射击"),
    ("smith", "锻造"), ("cook", "烹饪"), ("hunter", "狩猎"), ("mage", "法师"),
    ("logger", "伐木"), ("miller", "碾磨"), ("fisher", "钓鱼"), ("stonecutter", "石匠"),
    ("climber", "攀爬"), ("swimmer", "游泳"),
)]
INITIAL = [dict(id="miner", value=12.234567891234567), dict(id="archer", value=0)]


class PersonalSkillPicker(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory(prefix="ctw-skill-picker-")
        cls.addClassCleanup(tmp.cleanup)
        env = patch.dict(os.environ, dict.fromkeys(("TEMP", "TMP", "TMPDIR"), tmp.name))
        env.start()
        cls.addClassCleanup(env.stop)
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(
            headless=True, executable_path=str(CHROME) if CHROME.is_file() else None,
            args=["--disable-background-networking", "--disable-component-update",
                  "--host-resolver-rules=MAP * ~NOTFOUND"])
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.errors = []
        self.page = self.browser.new_page(offline=True, service_workers="block",
                                          viewport={"width": 1100, "height": 680})
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(3000)
        self.page.on("pageerror", lambda error: self.errors.append(str(error)))
        self.page.route("**/*", lambda route: route.continue_()
                        if route.request.url.startswith("file:") else route.abort())
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=creatures")
        self.js = self.page.evaluate
        self.assertTrue(self.js("typeof window.__TAURI__ === 'undefined'"))
        self.page.add_script_tag(path=str(APP / "personal-skills.js"))
        self.host = self.page.locator("#picker")
        self.select = lambda i: self.host.locator(f'select[data-skill-slot="{i}"]')
        self.field = lambda i: self.host.locator(f'input[data-slot-value="{i}"]')
        self.clear = lambda i: self.host.locator(f'button[data-slot-clear="{i}"]')
        self.clear_all = self.host.get_by_role("button", name="清空", exact=True)
        self.restore = self.host.get_by_role("button", name="还原", exact=True)

    def tearDown(self):
        self.assertEqual(self.errors, [])

    def mount(self, mode="spawn", initial=()):
        self.js("""({catalog, initial, mode}) => {
            const spawn = mode === 'spawn';
            const options = '<div class="dwarf-spawn-options">' +
                '<label class="field"><span>性别</span><select><option>随机</option></select></label>' +
                '<label class="field"><span>姓名</span><select disabled><option>游戏随机分配</option></select></label></div>';
            dialog(spawn ? '新居民' : '编辑居民',
                '<div class="' + (spawn ? 'dwarf-spawn-dialog' : '') + '">' +
                (spawn ? options : '') + '<div id="picker"></div></div>');
            document.querySelector('.dialog').style.width = '420px';
            window.changes = [];
            window.source = initial;
            window.picker = CTWPersonalSkills.mount(document.querySelector('#picker'), {
                catalog, initial, mode,
                onChange() { changes.push(picker.isValid() ? picker.values() : null); }
            });
        }""", dict(catalog=CATALOG, initial=initial, mode=mode))
        self.assertEqual(self.js("changes"), [])

    def assert_values(self, expected):
        self.assertIs(self.js("picker.isValid()"), True)
        self.assertEqual(self.js("picker.values()"), expected)

    def assert_invalid(self, message):
        self.assertIs(self.js("picker.isValid()"), False)
        error = self.js("""() => {
            try { picker.values(); } catch (e) { return e instanceof Error && e.message; }
        }""")
        self.assertIn(message, error)
        self.assertEqual(self.host.get_by_role("status").inner_text(), error)

    def test_spawn_random_and_single_explicit_skill(self):
        self.mount()
        self.assert_values([])
        self.assertIn("游戏随机", self.host.inner_text())
        self.assertEqual(self.host.locator("select").count(), 3)
        self.assertEqual(self.host.locator("input[type=number]").count(), 3)
        self.assertEqual(self.host.locator("button:not([type=button])").count(), 0)
        for i in range(3):
            self.assertEqual(self.select(i).input_value(), "")
            self.assertEqual(self.select(i).locator("option").all_text_contents()[1:],
                             [skill["name"] for skill in CATALOG])
            self.assertTrue(self.field(i).is_disabled())
            self.assertTrue(self.clear(i).is_disabled())
        self.select(2).select_option("swimmer")
        self.assert_values([dict(id="swimmer", value=10)])
        self.assertIn("只分配所选的 1 项", self.host.inner_text())
        self.field(2).fill("0")
        self.assert_values([dict(id="swimmer", value=0)])
        self.select(2).select_option("")
        self.assert_values([])
        self.assertTrue(self.field(2).is_disabled())
        self.assertIn("游戏随机", self.host.inner_text())
        self.assertEqual(self.js("changes"), [[dict(id="swimmer", value=10)],
                                              [dict(id="swimmer", value=0)], []])

    def test_edit_add_replace_remove_clear_and_restore(self):
        self.mount("edit", INITIAL)
        self.assert_values(INITIAL)
        self.assertTrue(self.restore.is_disabled())
        self.js("source[0].value = 1; picker.values()[0].value = 2")
        self.select(2).select_option("mage")
        self.assert_values(INITIAL + [dict(id="mage", value=10)])
        self.field(1).fill("68.75")
        self.select(1).select_option("carpenter")
        self.assert_values([INITIAL[0], dict(id="carpenter", value=68.75), dict(id="mage", value=10)])
        self.clear(1).click()
        self.assert_values([INITIAL[0], dict(id="mage", value=10)])
        self.assertTrue(self.field(1).is_disabled())
        self.clear_all.click()
        self.assert_values([])
        self.assertIn("将清空", self.host.inner_text())
        self.restore.click()
        self.assert_values(INITIAL)
        self.assertEqual(self.js("changes.at(-1)"), INITIAL)
        self.field(0).fill("")
        self.js("picker.reset()")
        self.assert_values(INITIAL)
        self.assertEqual(self.field(0).input_value(), str(INITIAL[0]["value"]))
        self.assertTrue(self.restore.is_disabled())

    def test_replacing_a_skill_keeps_its_value_and_only_new_slots_default_to_ten(self):
        self.mount("edit", INITIAL)
        self.select(0).select_option("smith")
        self.select(1).select_option("cook")
        self.select(2).select_option("mage")
        self.assert_values([dict(id="smith", value=INITIAL[0]["value"]),
                            dict(id="cook", value=0), dict(id="mage", value=10)])
        self.field(2).fill("")
        self.select(2).select_option("swimmer")
        self.assert_invalid("第 3 格")
        self.restore.click()
        self.assert_values(INITIAL)

    def test_spawn_preserves_three_values_across_busy_and_returns_to_random(self):
        self.mount()
        for i, skill in enumerate(("miner", "archer", "smith")):
            self.select(i).select_option(skill)
            self.field(i).fill(("0", "16.125", "100000")[i])
        self.select(1).select_option("cook")
        self.js("picker.setBusy(true); picker.setBusy(false)")
        self.assert_values([dict(id="miner", value=0), dict(id="cook", value=16.125),
                            dict(id="smith", value=100000)])
        self.clear_all.click()
        self.assert_values([])
        self.assertIn("游戏随机", self.host.inner_text())

    def test_numeric_boundaries_and_empty_value(self):
        self.mount()
        self.select(0).select_option("miner")
        for raw in ("", "-0.01", "100000.001"):
            with self.subTest(raw=raw):
                self.field(0).fill(raw)
                self.assert_invalid("第 1 格")
                self.assertIsNone(self.js("changes.at(-1)"))
                self.assertEqual(self.field(0).get_attribute("aria-invalid"), "true")
        for raw in ("0", "1.234567891234567", "100000"):
            self.field(0).fill(raw)
            self.assert_values([dict(id="miner", value=float(raw))])
            self.assertEqual(self.field(0).get_attribute("aria-invalid"), "false")
        self.field(0).fill("")
        self.clear(0).click()
        self.assert_values([])
        self.select(0).select_option("miner")
        self.assert_values([dict(id="miner", value=10)])
        self.js("picker.reset()")
        self.assert_values([])

    def test_duplicate_prevention_and_release(self):
        self.mount("edit", INITIAL)
        miner = self.select(2).locator('option[value="miner"]')
        self.assertTrue(miner.is_disabled())
        self.assertTrue(self.select(0).locator('option[value="miner"]').is_enabled())
        self.select(0).select_option("cook")
        self.assertTrue(miner.is_enabled())
        self.select(2).select_option("miner")
        # 即使外部脚本强制选中已禁用的选项，读取也必须拒绝重复项。
        self.select(2).evaluate("""s => {
            s.value = 'cook';
            s.dispatchEvent(new Event('change', {bubbles:true}));
        }""")
        self.assert_invalid("重复")
        self.clear(0).click()
        self.assert_values([INITIAL[1], dict(id="cook", value=10)])
        self.assertTrue(self.select(0).locator('option[value="cook"]').is_disabled())

    def test_invalid_initial_data_cannot_silently_drop_skills(self):
        self.mount("edit", [dict(id="miner", value=None)])
        self.assert_invalid("第 1 格")
        self.field(0).fill("0")
        self.assert_values([dict(id="miner", value=0)])
        messages = self.js("""catalog => {
            const host = document.querySelector('#picker');
            const missing = [{id:'missing', value:10}];
            const extra = catalog.slice(0, 4).map(({id}) => ({id, value:10}));
            return [missing, extra].map(initial => {
                try { CTWPersonalSkills.mount(host, {catalog, initial, mode:'edit'}); }
                catch (e) { return e.message; }
            });
        }""", CATALOG)
        self.assertIn("不在目录", messages[0])
        self.assertIn("最多", messages[1])
        self.assertEqual(self.select(0).input_value(), "miner")
        self.select(0).evaluate("""s => {
            s.value = 'missing';
            s.dispatchEvent(new Event('change', {bubbles:true}));
        }""")
        self.assert_invalid("不在目录")
        self.select(0).select_option("")
        self.assert_values([])

    def test_busy_keeps_invalid_draft_and_empty_slots(self):
        self.mount("edit", INITIAL)
        self.field(1).fill("")
        self.js("picker.setBusy(true)")
        self.assertEqual(self.host.locator(":is(select,input,button):enabled").count(), 0)
        self.assert_invalid("第 2 格")
        self.js("picker.setBusy(false)")
        self.assertEqual(self.js("changes"), [None])
        self.assertTrue(self.field(1).is_enabled())
        self.assertTrue(self.clear(1).is_enabled())
        self.assertTrue(self.field(2).is_disabled())
        self.assertTrue(self.clear(2).is_disabled())
        self.assertTrue(self.select(2).is_enabled())
        self.assert_invalid("第 2 格")
        self.restore.click()
        self.assert_values(INITIAL)

    def test_multiple_instances_and_remount_without_callback(self):
        self.mount("edit", INITIAL)
        result = self.js("""() => {
            const host = document.createElement('div');
            document.querySelector('.dialog').append(host);
            const catalog = [{id:'one', name:'<b>木工</b>'}];
            const mount = () => CTWPersonalSkills.mount(host, {catalog, mode:'spawn', initial:[]});
            mount();
            const second = mount();
            const select = host.querySelector('select');
            select.value = 'one';
            select.dispatchEvent(new Event('change', {bubbles:true}));
            picker.setBusy(true);
            return [host.querySelectorAll('select').length, select.disabled,
                    select.selectedOptions[0].text, second.values(), changes];
        }""")
        self.assertEqual(result, [3, False, "<b>木工</b>", [dict(id="one", value=10)], []])
        self.assert_values(INITIAL)

    def test_compact_dialog_in_both_themes(self):
        for mode in ("spawn", "edit"):
            self.mount(mode, INITIAL if mode == "edit" else [])
            self.select(2).select_option("swimmer")
            self.field(2).fill("100000")
            for theme in ("dark", "light"):
                with self.subTest(mode=mode, theme=theme):
                    issues = self.host.evaluate("""(host, theme) => {
                        document.documentElement.dataset.theme = theme;
                        const dialog = host.closest('.dialog');
                        const bounds = dialog.getBoundingClientRect();
                        const box = host.getBoundingClientRect();
                        const errors = [];
                        if (bounds.width !== 420 || bounds.top < 0 || bounds.bottom > innerHeight ||
                            bounds.left < 0 || bounds.right > innerWidth) errors.push('窗口边界');
                        if (box.height > 180 || box.width > 380) errors.push('组件尺寸');
                        for (const el of [dialog, host, ...host.querySelectorAll('*')]) {
                            if (el.clientWidth && (el.scrollWidth > el.clientWidth + 1 ||
                                el.scrollHeight > el.clientHeight + 1)) errors.push(el.tagName + ' 溢出');
                        }
                        let bottom = box.top;
                        for (let i = 0; i < 3; i++) {
                            const row = ['data-skill-slot','data-slot-value','data-slot-clear'].map(attr =>
                                host.querySelector('[' + attr + '="' + i + '"]').getBoundingClientRect());
                            const [select, input, clear] = row;
                            if (select.top < bottom || select.left < box.left || clear.right > box.right ||
                                select.right > input.left || input.right > clear.left ||
                                row.some(r => r.width < 32 || r.height < 25 || r.top !== select.top ||
                                              r.bottom > box.bottom)) errors.push('第 ' + (i+1) + ' 行');
                            bottom = select.bottom;
                        }
                        return errors;
                    }""", theme)
                    self.assertEqual(issues, [])


if __name__ == "__main__":
    unittest.main()
