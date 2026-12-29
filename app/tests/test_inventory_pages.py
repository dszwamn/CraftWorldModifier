"""打造世界 Mod 工具 · 库存分页离线回归。运行 python -B -X utf8 app/tests/test_inventory_pages.py -v"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures, stock_result, stock_source


class InventoryPages(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.data = fixtures()
        self.stock = self.data["read_items"]
        self.stock.update(stock_source(123), slots=2539, stocked=108, items=[
            dict(name_cn=f"真实物品{i}", name_en=f"live_item_{i}", slot=hex(0x20000 + i * 16),
                 qty=200 + i if i < 108 else 0, category="工具" if i % 2 else "资源/材料")
            for i in range(2539)
        ])
        self.data["get_locked_items"].update(stock_source(123), locked=[])
        self.data["item_icons"] = dict(ok=True, icons={})
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1100, height=680))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4000)
        self.errors = []
        self.page.on("pageerror", lambda e: self.errors.append(str(e)))
        self.loc, self.js = self.page.locator, self.page.evaluate
        self.rows = self.loc("#items-body tr[data-item]")
        self.status = self.loc("#item-status")
        self.search = self.loc("#item-search")
        self.field = self.loc("#item-page")
        self.next = self.loc('[data-item-page="next"]')
        self.prev = self.loc('[data-item-page="prev"]')
        self.all = self.loc("#select-all-items")

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.js("window.__CTW_ERRORS || []"), [])

    def open(self):
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(self.data, ensure_ascii=False)))
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=items")
        expect(self.rows.first).to_be_visible()

    def jump(self, value):
        self.field.fill(str(value))
        self.field.press("Enter")

    def test_filter_jump_icons_and_refresh(self):
        self.open()
        expect(self.status).to_have_value("")
        expect(self.loc("#item-range")).to_have_text("1–50 / 108 项")
        expect(self.prev).to_be_disabled()
        self.status.select_option("all")
        expect(self.rows).to_have_count(50)
        expect(self.loc("#item-page-count")).to_have_text("/ 51")
        head = self.loc(".inventory-scroll .item-check-page").bounding_box()
        label = self.loc(".inventory-scroll thead th:nth-child(2)").bounding_box()
        check = self.rows.first.locator('input[type="checkbox"]').bounding_box()
        self.assertGreaterEqual(label["x"] - head["x"] - head["width"], 6)
        self.assertAlmostEqual(head["x"], check["x"], delta=1)
        self.jump(0)
        expect(self.field).to_have_value("1")
        self.jump(999)
        expect(self.field).to_have_value("51")
        expect(self.next).to_be_disabled()
        expect(self.rows).to_have_count(39)
        expect(self.loc("#item-range")).to_have_text("2501–2539 / 2539 项")
        self.loc('[data-item="2538"] b').click()
        expect(self.loc('[data-item="2538"] [data-item-art]')).to_have_attribute("data-item-art", "live_item_2538")
        expect(self.loc("#item-inspector h2")).to_have_text("真实物品2538")
        self.loc("#item-amount").fill("73")
        self.js("window.oldRow = document.querySelector('[data-item=\"2538\"]')")
        self.js("() => CTWLive.refresh()")
        self.assertTrue(self.js("oldRow.isConnected"))
        expect(self.loc("#item-amount")).to_have_value("73")
        self.page.wait_for_function("__calls.includes('item_icons')")
        icons = self.js("__callArgs.filter(x=>x.name==='item_icons').flatMap(x=>x.args.names)")
        self.assertTrue(all(int(k.split('_')[-1]) < 50 or int(k.split('_')[-1]) >= 2500 for k in icons))
        self.assertLess(len(icons), 89)
        self.search.fill("LIVE_ITEM_2538")
        expect(self.rows).to_have_count(1)
        expect(self.field).to_have_value("1")
        self.search.fill("真实物品2537")
        expect(self.rows.first).to_have_attribute("data-item", "2537")
        self.search.fill("不存在")
        expect(self.loc("#item-range")).to_have_text("0–0 / 0 项")
        expect(self.all).to_be_disabled()
        expect(self.loc("#item-inspector h2")).to_have_count(0)
        self.search.fill("")
        self.field.fill("3")
        self.loc('[data-item-page="go"]').click()
        expect(self.rows.first).to_have_attribute("data-item", "100")
        self.loc('[data-category="工具"]').click()
        expect(self.field).to_have_value("1")
        expect(self.rows.first).to_have_attribute("data-item", "1")
        self.jump(4)
        self.status.select_option("")
        expect(self.field).to_have_value("1")
        self.next.click()
        self.js("""() => {
            __F.read_items.items[107].qty = 0;
            __F.read_items.stocked--;
            return CTWLive.refresh();
        }""")
        expect(self.rows).to_have_count(3)
        self.js("""() => {
            __F.read_items.items.slice(100).forEach(i => i.qty = 0);
            __F.read_items.stocked = 100;
            return CTWLive.refresh();
        }""")
        expect(self.field).to_have_value("1")
        expect(self.rows).to_have_count(50)

    def mod_inventory(self):
        # Physical slot 17 is absent. The catalog contains zero-quantity rows
        # and is sorted independently of the in-game resource numbers.
        rows = [dict(row, index=i) for i, row in enumerate(self.stock["items"][:2097]) if i != 17]
        rows[50], rows[51] = rows[51], rows[50]
        self.stock.update(slots=2097, items=rows, stocked=107, skipped=1,
                          inventory_warning="已读取 2096 / 2097 个资源槽，跳过 1 项。涉及编号 #17。")
        return rows

    def test_mod_missing_slot_paging_edit_details_and_full_refresh(self):
        rows = self.mod_inventory()
        self.data["modify_item_qty"] = dict(stock_result(123, [("live_item_52", "0x20340", 252, 12)]),
                                            before=252, after=12, changed=True)
        self.open()
        notice = self.loc("#item-skipped")
        expect(notice).to_have_text("已跳过 1 项")
        expect(self.loc("#item-range")).to_have_text("1–50 / 107 项")
        notice.click()
        expect(self.loc("#item-skip-detail")).to_contain_text("2096 / 2097")
        expect(self.loc("#item-skip-detail")).to_contain_text("#17")
        self.loc('[data-action="close-dialog"]').click()
        self.status.select_option("all")
        expect(self.loc("#item-range")).to_have_text("1–50 / 2096 项")
        expect(self.loc("#item-page-count")).to_have_text("/ 42")
        self.assertTrue(self.loc("#item-pages").evaluate("e=>e.scrollWidth<=e.clientWidth"))
        self.jump(42)
        expect(self.rows).to_have_count(46)
        expect(self.rows.last).to_contain_text("live_item_2096")
        self.jump(2)
        expect(self.rows.first).to_contain_text("live_item_52")
        self.rows.first.locator("b").click()
        self.loc("#item-amount").fill("12")
        self.js("__F.read_items.items[50].qty=12")
        self.loc('[data-action="apply-item"]').click()
        expect(self.rows.first.locator("td:nth-child(4)")).to_have_text("12")
        self.assertEqual(self.js("__callArgs.find(x=>x.name==='modify_item_qty').args"),
                         dict(stock_source(123), name_en="live_item_52", slot="0x20340", before=252, qty=12))
        self.rows.first.locator("input").check()
        self.js("""() => {
            const v=__F.read_items;
            v.items.push({...v.items[0],index:17,slot:'0x20110',qty:0,name_en:'pack:家具.door'});
            v.skipped=0; delete v.inventory_warning; v.catalog_token='e'.repeat(64);
            return CTWLive.refresh();
        }""")
        expect(notice).to_be_hidden()
        expect(self.loc("#bulk-label")).to_have_text("已选 0 项")
        self.search.fill("pack:家具.door")
        expect(self.rows).to_have_count(1)
        expect(self.rows.first).to_contain_text("pack:家具.door")

    def test_mod_partial_payload_must_account_for_every_slot(self):
        self.mod_inventory()
        self.open()
        for change in [
            "s.skipped=2", "s.skipped=-1", "delete s.inventory_warning", "s.stocked++",
            "s.items[0].index=s.items[1].index", "s.items[0].index=2097",
            "s.items[0].name_en=s.items[1].name_en.toUpperCase()", "s.items.pop()",
        ]:
            self.js("data=>{__F.read_items=data;const s=__F.read_items;" + change +
                    ";return CTWLive.refresh()}", self.stock)
            expect(self.rows).to_have_count(0)
            expect(self.loc("#items-body")).to_contain_text("库存读数不完整")
            expect(self.loc("#item-skipped")).to_be_hidden()
            self.js("data=>{__F.read_items=data;return CTWLive.refresh()}", self.stock)
            expect(self.rows).to_have_count(50)

    def test_cross_page_checks_and_quantity(self):
        self.data["modify_item_qty"] = dict(stock_result(123, [("live_item_52", "0x20340", 252, 12)]),
                                            before=252, after=12, changed=True)
        self.data["apply_item_quick_selection"] = stock_result(123, [
            ("live_item_2", "0x20020", 202, 7), ("live_item_52", "0x20340", 12, 7)])
        self.open()
        self.loc('[data-check="2"]').check()
        self.next.click()
        self.all.check()
        expect(self.loc("#bulk-label")).to_have_text("已选 51 项")
        for selector in ("#item-pages", ".bulkbar", ".inventory-scroll", ".main"):
            self.assertTrue(self.loc(selector).evaluate(
                "e => e.scrollWidth <= e.clientWidth && e.getBoundingClientRect().bottom <= innerHeight"))
        self.all.uncheck()
        expect(self.loc("#bulk-label")).to_have_text("已选 1 项")
        self.loc('[data-check="52"]').check()
        self.loc('[data-item="52"] b').click()
        self.loc("#item-amount").fill("12")
        self.js("__F.read_items.items[52].qty = 12")
        self.loc('[data-action="apply-item"]').click()
        expect(self.loc('[data-item="52"] td:nth-child(4)')).to_have_text("12")
        self.assertEqual(self.js("__callArgs.find(x=>x.name==='modify_item_qty').args"),
                         dict(stock_source(123), name_en="live_item_52", slot="0x20340", before=252, qty=12))
        self.prev.click()
        self.assertTrue(self.all.evaluate("e=>e.indeterminate"))
        expect(self.loc('[data-check="2"]')).to_be_checked()
        self.status.select_option("checked")
        expect(self.rows).to_have_count(2)
        self.loc("#bulk-amount").fill("7")
        self.loc('[data-action="apply-bulk"]').click()
        expect(self.loc("#bulk-review")).to_contain_text("live_item_52")
        self.loc("[data-confirm-items]").click()
        expect(self.loc("#bulk-label")).to_have_text("已选 0 项")
        self.assertEqual(self.js("__callArgs.find(x=>x.name==='apply_item_quick_selection').args"),
                         dict(stock_source(123), settings={
                             "live_item_2": dict(slot="0x20020", before=202, qty=7),
                             "live_item_52": dict(slot="0x20340", before=12, qty=7)}))
        self.all.check()
        self.loc("[data-clear-checked]").click()
        expect(self.loc("[data-check]:checked")).to_have_count(0)

    def test_wheel_and_session(self):
        self.open()
        scroll = self.loc(".inventory-scroll")
        scroll.evaluate("e => e.scrollTop = e.scrollHeight")
        scroll.dispatch_event("wheel", dict(deltaY=120, ctrlKey=True))
        scroll.dispatch_event("wheel", dict(deltaY=120))
        expect(self.field).to_have_value("1")
        scroll.dispatch_event("wheel", dict(deltaY=120))
        expect(self.field).to_have_value("2")
        self.assertEqual(scroll.evaluate("e=>e.scrollTop"), 0)
        self.page.wait_for_function("performance.now() >= document.querySelector('.inventory-scroll').cooldown")
        scroll.dispatch_event("wheel", dict(deltaY=-120))
        scroll.dispatch_event("wheel", dict(deltaY=-120))
        expect(self.field).to_have_value("1")
        self.assertTrue(scroll.evaluate("e=>e.scrollTop + e.clientHeight >= e.scrollHeight - 1"))
        expect(self.loc("#item-inspector h2")).to_have_text("真实物品49")
        self.next.click()
        self.all.check()
        self.js("() => {__F.read_items.world_session = 'd'.repeat(64); return CTWLive.refresh()}")
        expect(self.field).to_have_value("1")
        expect(self.loc("#bulk-label")).to_have_text("已选 0 项")
        self.next.click()
        self.all.check()
        self.js("""() => {
            __F.connection_status.pid = __F.read_items.pid = __F.get_locked_items.pid = 456;
            return CTWLive.refresh();
        }""")
        expect(self.field).to_have_value("1")
        expect(self.loc("#bulk-label")).to_have_text("已选 0 项")

    def test_temporary_rows_share_page_size(self):
        self.data["connection_status"].update(read_only_build=27313933)
        self.stock["items"] = self.stock["items"][:108]
        self.data["get_resource_tech_control_state"] = dict(stock_source(123), ok=True, total=2539,
            hidden_count=53, inventory_summary=dict(stocked=0, empty=53, unknown=0, priced=53),
            rows=[dict(id=f"hidden_{i}", name=f"临时资源{i}", index=i, shop_count=1, stock=0, price=3)
                  for i in range(53)])
        self.open()
        self.js("navigate('items','hidden')")
        self.loc("#hl-pick").click()
        self.loc("#hl-show").click()
        self.loc("#hl-inventory").click()
        expect(self.loc("[data-local-item]")).to_have_count(50)
        expect(self.all).to_be_disabled()
        self.next.click()
        expect(self.loc("[data-local-item]")).to_have_count(3)
        self.status.select_option("")
        self.next.click()
        expect(self.rows).to_have_count(47)
        self.all.check()
        expect(self.loc("#bulk-label")).to_have_text("已选 47 项")
        self.loc("[data-local-hide]").first.click()
        expect(self.loc("[data-local-item]")).to_have_count(2)
        expect(self.rows).to_have_count(48)


if __name__ == "__main__":
    unittest.main()
