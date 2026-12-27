"""现有 dist 的离线按钮回归。所有 IPC 均由内存替身接收。"""
import json
import re
import unittest

from playwright.sync_api import expect, sync_playwright

from test_live_data import APP, CHROME, INIT

BUILD = 27594712
WORLD = dict(pid=123, world_session="b" * 64)
NEXT_WORLD = dict(WORLD, world_session="d" * 64)
DURATION = "get_magic_portal_duration_multiplier"
SET_DURATION = "set_magic_portal_duration_multiplier"
COMPLETE = "unlock_all_technology"
SET_MAGIC = "set_magic_value"


class NonMapContracts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def open_view(self, route, view, data):
        data["connection_status"] = dict(connected=True, writable=True, pid=WORLD["pid"],
                                         build=BUILD, read_only_build=BUILD, reason="离线模拟")
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1100, height=680))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4000)
        errors = []
        self.page.on("pageerror", lambda error: errors.append(str(error)))
        self.addCleanup(self.assertEqual, errors, [])
        self.loc = self.page.locator
        self.js = self.page.evaluate
        # 只检查点击发出的参数，待测操作停在替身中，不构造成功回执。
        pending = dict.fromkeys([COMPLETE, SET_MAGIC, SET_DURATION], True)
        init = INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False))
        self.page.add_init_script(init + "window.__defer = " + json.dumps(pending) + ";")
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=" + route)
        if view:
            self.js("args => navigate(...args)", [route, view])
        self.js("() => CTWLive.refresh()")

    def calls(self, command):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", command)

    def replace_and_refresh(self, data, command):
        before = len(self.calls(command))
        self.js("data => { Object.assign(__F, data); return CTWLive.refresh(); }", data)
        self.assertGreater(len(self.calls(command)), before)

    @staticmethod
    def tech_data(world, key, state=1):
        node = dict(id="steel_work", title="钢铁加工", group=0, index=0, state=state,
                    state_text="可研究" if state == 1 else "锁定",
                    progress=0.0, address="0x100")
        tree = dict(world, ok=True, tree_key=key, count=1, completed=0, nodes=[node],
                    group_titles=["路线 1"])
        return dict(get_tech_tree=tree, get_tech_definitions=dict(ok=True, trees=[]),
                    get_tech_node_detail=dict(ok=True, node=dict(node, runtime_state=state),
                                              prerequisites=[], next_nodes=[]))

    def open_completion(self):
        self.open_view("items", "tech", self.tech_data(WORLD, "a" * 64))
        expect(self.loc("[data-tech-node]")).to_contain_text("钢铁加工")
        self.loc('[data-v2="complete-tech"]').click()
        confirm = self.loc("[data-live-complete-tech-confirm]")
        expect(confirm).to_be_visible()
        expect(confirm).to_be_enabled()
        self.assertEqual(self.calls(COMPLETE), [])
        return confirm

    def test_f035_current_tree_confirm_submits_once(self):
        self.open_completion().click()
        self.assertEqual(len(self.calls(COMPLETE)), 1)

    def test_f035_changed_node_invalidates_confirm(self):
        confirm = self.open_completion()
        self.replace_and_refresh(self.tech_data(WORLD, "c" * 64, state=0), "get_tech_tree")
        expect(self.loc("[data-tech-node]")).to_contain_text("锁定")
        expect(confirm).to_be_hidden()
        self.assertEqual(self.calls(COMPLETE), [])

    def test_f035_identical_nodes_in_new_world_invalidate_confirm(self):
        confirm = self.open_completion()
        # 同一进程下节点结构和状态完全相同，只有本局和对应的树标识变化。
        self.replace_and_refresh(self.tech_data(NEXT_WORLD, "f" * 64), "get_tech_tree")
        if confirm.is_visible() and confirm.is_enabled():
            confirm.click()
        self.assertEqual(self.calls(COMPLETE), [], "换局并刷新后，旧确认框仍提交了全部科技操作")

    @staticmethod
    def magic_items(world):
        field = dict(name="use_mana", label="法力", type="int", value=5, default=5, located=True)
        spell = dict(id="magic_collect", title="收集魔法", record="0x100", score=1,
                     located=True, fields=[field])
        return dict(world, ok=True, state="ready", count=1, located_count=1, items=[spell])

    def open_spell(self):
        self.open_view("magic", "", dict(get_magic_items=self.magic_items(WORLD)))
        box = self.loc('[data-magic-field="use_mana"]')
        expect(box).to_have_value("5")
        apply = self.loc("[data-magic-apply]")
        expect(apply).to_be_enabled()
        return box, apply

    def test_f039_session_keys_match_tauri_command(self):
        box, apply = self.open_spell()
        box.fill("7")
        apply.click()
        # 替身原样记录参数。根据命令声明选择 Tauri 默认驼峰或显式下划线命名。
        rust = (APP / "src-tauri/src/main.rs").read_text(encoding="utf-8")
        command = re.search(
            r"#\[tauri::command([^\]]*)\]\s*(?:async\s+)?fn\s+set_magic_value\s*\(([^)]*)\)", rust
        )
        self.assertIsNotNone(command, "未找到 set_magic_value 命令声明")
        for param in ("magic_id", "expected_pid", "expected_world_session"):
            self.assertRegex(command.group(2), rf"\b{param}\s*:")
        if re.search(r'rename_all\s*=\s*"snake_case"', command.group(1)):
            args = dict(magic_id="magic_collect", expected_pid=WORLD["pid"],
                        expected_world_session=WORLD["world_session"])
        else:
            args = dict(magicId="magic_collect", expectedPid=WORLD["pid"],
                        expectedWorldSession=WORLD["world_session"])
        self.assertEqual(self.calls(SET_MAGIC), [dict(args, field="use_mana", value=7)])

    def test_f039_blank_mana_does_not_submit_zero(self):
        box, apply = self.open_spell()
        box.fill("")
        if apply.is_visible() and apply.is_enabled():
            apply.click()
        self.assertEqual(self.calls(SET_MAGIC), [], "空白法力被转换成了提交值")

    def portal_data(self, world, enabled):
        common = dict(world, ok=True, state="verified", read_only=False, build=BUILD)
        duration = dict(common, installed=enabled, enabled=enabled, value=2 if enabled else 1)
        if enabled:
            duration["verified"] = True
        else:
            duration["available"] = True
        return {"get_portals": dict(common, portals=[], count=0, return_endpoints=0),
                "get_magic_items": self.magic_items(world), DURATION: duration}

    def open_duration(self):
        self.open_view("magic", "portals", self.portal_data(WORLD, True))
        box = self.loc("#portal-multiplier")
        expect(box).to_have_value("2")
        return box

    def check_duration(self, box, world, current):
        button = self.loc('[data-v2="apply-portal-multiplier"]')
        expect(button).to_be_enabled()
        shown = box.evaluate("input => input.valueAsNumber")
        box.fill("2.5")
        button.click()
        request = dict(value=2.5, enabled=True, expected_pid=world["pid"],
                       expected_world_session=world["world_session"])
        self.assertEqual((shown, self.calls(SET_DURATION)), (current, [request]))

    def test_f040_current_world_multiplier(self):
        self.check_duration(self.open_duration(), WORLD, 2)

    def test_f040_refresh_binds_multiplier_to_new_world(self):
        box = self.open_duration()
        self.replace_and_refresh(self.portal_data(NEXT_WORLD, False), "get_portals")
        self.check_duration(box, NEXT_WORLD, 1)


if __name__ == "__main__":
    unittest.main()
