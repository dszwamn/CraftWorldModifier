"""打造世界 Mod 工具 · 隐藏资源与离线库存分页。只使用内存中的模拟数据。"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, stock_source
from test_visibility_session import SIM, STATE, SHOW, RESTORE


class ResourcePages(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1100, height=680))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4500)
        self.loc, self.js = self.page.locator, self.page.evaluate
        self.data = dict(
            connection_status=dict(connected=True, pid=123),
            get_operation_history=dict(ok=True, history=[]),
            get_save_manager_catalog=dict(ok=True, current="slot2", game_running=False, slots=[
                dict(slot="slot2", profile="x", folder="x", files=[
                    dict(name=name, size=10000, modified_ms=1700000000000)
                    for name in ("game1.sav", "game2.sav")])]),
            get_category_catalog=dict(ok=True, categories=[]), get_item_states=dict(ok=True),
            read_items=dict(stock_source(123), ok=True, items=[], stocked=0, slots=200),
            get_locked_items=dict(stock_source(123), ok=True, locked=[]),
            item_icons=dict(ok=True, icons={}))

    def tearDown(self):
        self.assertEqual(self.js("window.__CTW_ERRORS || []"), [])

    def open(self, name, local=False):
        self.name = name
        if name == "hidden":
            if local:
                self.data["connection_status"]["read_only_build"] = 27313933
            rows = [dict(id=f"res_{i}", index=i, name=f"物资{i}", price=3, shop_count=2,
                         stock=None if local and i == 1 else i % 2) for i in range(103)]
            self.data[STATE] = dict(stock_source(123), ok=True, rows=rows, shown=[], total=200,
                                    hidden_count=103, inventory_summary=dict(
                                        stocked=51-int(local), empty=52, unknown=int(local), priced=103))
            url = "?page=items&view=hidden"
            self.rows = self.loc("[data-hidden-row]")
        else:
            self.data["connection_status"] = dict(connected=False)
            self.data["get_offline_save_data"] = dict(
                ok=True, sha256="a"*64, slot="slot2", file="game1.sav",
                entries=[dict(id=f"ore_{i}", title=("矿石" if i % 2 == 0 else "木料")+str(i),
                              quantity=i) for i in range(123)],
                technology=[dict(id=f"tech_{i}", title=f"科技{i}", state=1,
                                 state_text="可研究", progress=0.5) for i in range(51)])
            url = "?page=saves&view=inventory"
            self.rows = self.loc("[data-offline-item]")
        marker = "    if (name==='get_tech_node_detail'"
        init = INIT.replace(marker, SIM+marker).replace("FIXTURE", json.dumps(self.data, ensure_ascii=False))
        self.page.add_init_script(init+";window.__rows=structuredClone(__F.get_resource_tech_control_state?.rows);")
        self.page.goto((APP / "dist/index.html").as_uri()+url)
        expect(self.rows).to_have_count(50)
        self.scroll = self.loc(f".{name}-scroll")
        self.count = self.loc(f"#{name}-page-count")
        self.range = self.loc(f"#{name}-range")
        expect(self.button("prev")).to_be_disabled()
        for width, height in [(1280, 760), (1100, 680)]:
            self.page.set_viewport_size(dict(width=width, height=height))
            self.assertTrue(self.loc(f"#{name}-pages").evaluate(
                "e=>e.scrollWidth<=e.clientWidth+1 && e.getBoundingClientRect().bottom<=innerHeight"))

    def button(self, action):
        return self.loc(f'#{self.name}-pages [data-list-page="{action}"]')

    def turn(self, action):
        self.scroll.evaluate("e=>e.scrollTop=e.scrollHeight")
        self.button(action).click()
        self.assertEqual(self.scroll.evaluate("e=>e.scrollTop"), 0)

    def calls(self, command):
        return self.js("key=>__callArgs.filter(c=>c.name===key).map(c=>c.args)", command)

    def test_hidden_batch_and_restore(self):
        self.open("hidden")
        expect(self.range).to_have_text("1–50 / 103 项")
        expect(self.loc("#hidden-panel [data-item-art]")).to_have_count(50)
        self.page.wait_for_function("__calls.includes('item_icons')")
        icons = {k for c in self.calls("item_icons") for k in c["names"]}
        self.assertTrue(icons and icons <= {f"res_{i}" for i in range(50)})
        select = self.loc('[data-v2="hidden-select-all"]')
        selected = self.loc("#hidden-selected")
        self.loc('[data-hidden-check="2"]').check()
        self.turn("next")
        select.click()
        expect(selected).to_have_text("51")
        select.click()
        expect(selected).to_have_text("1")
        self.turn("last")
        expect(self.button("next")).to_be_disabled()
        expect(self.range).to_have_text("101–103 / 103 项")
        self.loc('[data-v2="refresh-hidden"]').click()
        expect(self.count).to_have_text("第 3 / 3 页")
        select.click()
        expect(selected).to_have_text("4")
        self.loc('[data-v2="show-hidden"]').click()
        expect(self.loc("#visibility-review .detail-key")).to_have_count(4)
        self.loc("[data-confirm-visibility]").click()
        expect(self.range).to_have_text("51–99 / 99 项")
        expect(selected).to_have_text("0")
        self.assertEqual(self.calls(SHOW), [dict(source=stock_source(123), resource_ids=[2, 100, 101, 102])])
        self.loc('[data-v2="restore-hidden"]').click()
        self.loc("[data-confirm-visibility]").click()
        expect(self.range).to_have_text("51–100 / 103 项")
        self.assertEqual(self.calls(RESTORE), [dict(source=stock_source(123), indices=[2, 100, 101, 102])])
        self.loc("#hidden-scope").select_option("empty")
        expect(self.range).to_have_text("1–50 / 52 项")
        self.loc("#hidden-matches").click()
        expect(selected).to_have_text("52")
        self.turn("next")
        self.loc("#hidden-filter").fill("#102")
        expect(self.rows.first).to_have_attribute("data-hidden-row", "102")
        expect(self.count).to_have_text("第 1 / 1 页")
        self.loc("#hidden-clear").click()
        expect(selected).to_have_text("0")
        self.loc("#hidden-filter").fill("不存在")
        expect(self.range).to_have_text("0–0 / 0 项")
        expect(select).to_be_disabled()

    def test_local_selection_and_temporary_visibility(self):
        self.open("hidden", local=True)
        expect(self.loc('[data-local-pick="1"]')).to_be_disabled()
        self.loc("#hl-page").click()
        expect(self.loc("#hl-note")).to_contain_text("已选 49 项")
        self.turn("last")
        self.loc("#hl-page").click()
        expect(self.loc("#hl-note")).to_contain_text("已选 52 项")
        self.loc("#hl-clear").click()
        self.loc("#hl-pick").click()
        expect(self.loc("#hl-note")).to_contain_text("已选 102 项")
        self.loc("#hl-show").click()
        self.loc("#hidden-scope").select_option("shown")
        expect(self.range).to_have_text("1–50 / 52 项")
        self.turn("next")
        self.loc("#hl-page").click()
        self.loc("#hl-restore").click()
        expect(self.range).to_have_text("1–50 / 50 项")
        self.loc("#hl-restore").click()
        expect(self.rows).to_have_count(0)
        self.assertFalse(self.calls(SHOW) or self.calls(RESTORE))

    def test_offline_filtered_edit_and_refresh(self):
        self.data["prepare_offline_inventory_edit"] = dict(
            ok=True, token="test", slot="slot2", target_id="ore_102", original=102, candidate=45)
        self.data["confirm_offline_save_edit"] = dict(ok=True, pre_edit_snapshot="test")
        self.open("offline")
        expect(self.range).to_have_text("1–50 / 123 项")
        self.turn("last")
        expect(self.rows).to_have_count(23)
        self.turn("prev")
        self.loc("#offline-search").fill("矿石")
        expect(self.range).to_have_text("1–50 / 62 项（共 123 项）")
        self.turn("next")
        expect(self.rows.first).to_have_attribute("data-offline-item", "100")
        self.loc('[data-offline-select="102"]').click()
        expect(self.loc("#offline-qty")).to_have_value("102")
        self.loc("#offline-qty").fill("45")
        self.js("()=>CTWLive.refresh()")
        expect(self.loc("#offline-qty")).to_have_value("45")
        prepare = self.loc('[data-v2="prepare-offline"]')
        prepare.click()
        self.assertEqual(self.calls("prepare_offline_inventory_edit"), [
            dict(profile="x", slot="slot2", expected_sha256="a"*64, item_id="ore_102", quantity=45)])
        confirm = self.loc("#confirm-offline-btn")
        expect(confirm).to_be_enabled()
        self.turn("first")
        expect(confirm).to_be_disabled()
        expect(self.loc("#offline-item-name")).to_have_text("请先选择条目")
        self.turn("next")
        self.loc('[data-offline-item="102"]').click()
        self.loc("#offline-qty").fill("45")
        prepare.click()
        confirm.click()
        self.js("__F.get_offline_save_data.entries[102].quantity=45")
        self.loc("[data-save-apply]").click()
        expect(self.loc('[data-offline-item="102"] .mono')).to_have_text("45")
        expect(self.count).to_have_text("第 2 / 2 页")
        self.assertEqual(self.calls("confirm_offline_save_edit"), [dict(slot="slot2", token="test", phrase="APPLY")])
        self.js("__F.get_offline_save_data.entries.length=90")
        self.loc('[data-v2="refresh-offline"]').click()
        expect(self.range).to_have_text("1–45 / 45 项（共 90 项）")
        self.loc("#offline-search").fill("找不到")
        expect(self.rows).to_have_count(0)
        expect(self.button("last")).to_be_disabled()

    def test_offline_tab_and_world_reset(self):
        self.open("offline")
        self.turn("next")
        self.loc('[data-offline-item="51"]').click()
        self.loc('[data-offline-tab="tech"]').click()
        expect(self.range).to_have_text("1–50 / 51 项")
        self.turn("next")
        self.loc('[data-offline-select="50"]').click()
        expect(self.loc("#offline-item-name")).to_have_text("科技50 · tech_50")
        self.loc('[data-offline-tab="inventory"]').click()
        expect(self.count).to_have_text("第 1 / 3 页")
        self.turn("last")
        self.loc('[data-offline-item="122"]').click()
        self.js("Object.assign(__F.get_offline_save_data,{file:'game2.sav',copy_only:true})")
        self.loc("#offline-world").select_option("game2.sav")
        expect(self.range).to_have_text("1–50 / 123 项")
        expect(self.loc("#offline-item-name")).to_have_text("请先选择条目")
        expect(self.loc("#confirm-offline-btn")).to_be_hidden()
        expect(self.loc('[data-inv-open="disk"]')).to_be_enabled()


if __name__ == "__main__":
    unittest.main()
