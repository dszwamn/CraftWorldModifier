"""打造世界 Mod 工具商店离线回归。所有读写均由内存 IPC 替身处理。"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures, stock_source


WORLD = dict(pid=123, world_session="b" * 64)


class ShopEntry(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = fixtures()
        data["connection_status"].update(build=27594712, writable=True, read_only_build=27594712)
        rows = [dict(id=f"ore_{i:04d}", name=f"矿石 {i}", stock=i, price=i+1, pack=4,
                     category="资源/材料" if i % 2 == 0 else "工具", _order=i) for i in range(2539)]
        rows[1].update(price=0)
        rows[2].update(pack=0)
        rows[-1].update(id="Glow_Snail", name="夜光蜗牛 <稀有>")
        offers = [r for r in rows if r["price"] and r["pack"]]
        data["get_procurement_catalog"] = dict(WORLD, ok=True, rows=offers, total=len(offers))
        data["read_items"].update(stock_source(123), slots=len(rows), stocked=len(rows)-1, items=[
            dict(name_en=r["id"], name_cn=r["name"], category=r["category"], slot=hex(4096+i),
                 qty=r["stock"], shop_price=r["price"], shop_qty=r["pack"])
            for i, r in enumerate(rows)])
        data["get_locked_items"].update(stock_source(123), locked=[])
        data["item_icons"] = dict(ok=True, icons={})
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1100, height=680))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4500)
        self.errors = []
        self.page.on("pageerror", lambda e: self.errors.append(str(e)))
        shop_write = """
        {const invoke=__TAURI__.core.invoke;
            __TAURI__.core.invoke=async(name,args)=>{
              if(name==='get_shop_entry'){
                const item=__F.read_items.items.find(r=>r.name_en===args.name_en);
                return {ok:true,id:item.name_en.toLowerCase(),pid:__F.read_items.pid,price:item.shop_price,qty:item.shop_qty};
              }
              if(name!=='modify_shop_entry'||__defer[name])return invoke(name,args);
              __calls.push(name);__callArgs.push({name,args});
              const {name_en:id,price,qty}=args,catalog=__F.get_procurement_catalog;
              const item=__F.read_items.items.find(r=>r.name_en===id);
              const before={price:item.shop_price,qty:item.shop_qty};
              item.shop_price=price;item.shop_qty=qty;
              catalog.rows=catalog.rows.filter(r=>r.id!==id);
              if(price && qty)catalog.rows.push({id,name:item.name_cn,category:item.category,stock:item.qty,price,pack:qty});
              catalog.total=catalog.rows.length;
              return {ok:true,pid:catalog.pid,world_session:catalog.world_session,verified:true,
                      id:id.toLowerCase(),before,after:{price,qty}};
            }}"""
        self.mock = INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)) + shop_write
        self.page.add_init_script(self.mock)
        self.loc, self.js = self.page.locator, self.page.evaluate
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=items&view=shop")
        self.js("()=>{navigate('items','shop');return CTWLive.refresh()}")
        self.rows = self.loc("[data-shop-product]")
        self.search = self.loc("#shop-filter")
        self.selected = self.loc("#shop-entry-id")
        self.price, self.qty = self.loc("#shop-entry-price"), self.loc("#shop-entry-qty")
        self.status, self.save = self.loc("#shop-entry-status"), self.loc("[data-live-shop-entry-save]")
        expect(self.rows).to_have_count(50)

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.js("window.__CTW_ERRORS"), [])
        self.assertFalse(self.js("__calls.some(k=>/procurement_(recipe|cart)|export_procurement/.test(k))"))

    def calls(self):
        return self.js("__callArgs.filter(c=>c.name==='modify_shop_entry').map(c=>c.args)")

    def test_catalog_filters_icons_selection_and_paging(self):
        self.assertTrue(self.js("__callArgs.filter(c=>c.name==='get_procurement_catalog').every(c=>c.args.include_all)"))
        expect(self.loc("#shop-count")).to_contain_text("2539 / 2539")
        expect(self.loc(".shop-layout select")).to_have_count(1)
        self.assertEqual(self.loc("#shop-category option").all_text_contents(), ["全部分类", "资源/材料", "工具"])
        self.assertNotRegex(self.loc("#main").inner_text(), "采购|清单|缺料|预算")
        expect(self.loc("[data-shop-tab],#shop-entry-name,[data-live-cart-add],[data-procure-check]")).to_have_count(0)
        for width, height in [(1000, 620), (1100, 680), (1600, 1000)]:
            self.page.set_viewport_size(dict(width=width, height=height))
            self.assertTrue(self.js("""()=>[...document.querySelectorAll('#main,.shop-scroll,#shop-editor,#shop-panel')]
                .every(e=>e.scrollWidth<=e.clientWidth+1) &&
                document.querySelector('.shop-scroll').clientHeight>120 &&
                document.querySelector('[data-live-shop-entry-save]').getBoundingClientRect().bottom <=
                    document.querySelector('#shop-editor').getBoundingClientRect().bottom &&
                document.querySelector('#main').scrollHeight<=document.querySelector('#main').clientHeight+1"""))
        expect(self.selected).to_have_text("ore_0000")
        self.rows.nth(3).locator("[data-item-art]").click()
        expect(self.loc(".item-image-dialog")).to_be_visible()
        expect(self.selected).to_have_text("ore_0000")
        self.page.keyboard.press("Escape")
        self.rows.nth(3).locator("td").nth(1).click()
        expect(self.selected).to_have_text("ore_0003")
        expect(self.rows.nth(3).locator("button")).to_have_attribute("aria-pressed", "true")
        self.loc('[data-shop-page="1"]').click()
        expect(self.selected).to_have_text("ore_0050")
        self.js("""()=>{for(let i=1;i<50;i++) document.querySelector('[data-shop-page="1"]').click()}""")
        expect(self.rows).to_have_count(39)
        expect(self.loc('[data-shop-page="1"]')).to_be_disabled()
        expect(self.loc("#shop-pages")).to_contain_text("51 / 51")
        self.loc("#shop-category").select_option("工具")
        self.search.fill("gLoW_sNaIl")
        expect(self.rows).to_have_count(0)
        expect(self.price).to_have_value("")
        expect(self.save).to_be_disabled()
        self.loc("#shop-category").select_option("资源/材料")
        expect(self.selected).to_have_text("Glow_Snail")
        expect(self.loc("#shop-entry-info h2")).to_have_text("夜光蜗牛 <稀有>")
        expect(self.loc("#shop-entry-info")).to_contain_text("库存 2,538")
        self.search.fill("夜光")
        self.qty.fill("19")
        self.js("()=>CTWLive.refresh()")
        expect(self.qty).to_have_value("19")
        self.js("()=>{navigate('items');return CTWLive.refresh()}")
        self.loc("#item-search").fill("ore_0001")
        self.loc('#items-body [data-item] b').first.click()
        self.loc('[data-shop-target="ore_0001"]').click()
        expect(self.selected).to_have_text("ore_0001")
        expect(self.price).to_have_value("0")
        expect(self.loc("#shop-category")).to_have_value("")
        self.assertFalse(self.calls())

    def test_catalog_zero_values_and_duplicate_guard(self):
        self.js("""()=>{
            const d=__F.get_procurement_catalog,s=__F.read_items;
            d.rows[0].price=0;
            d.rows[1].pack=0;
            s.items.push({...s.items[1],slot:'0xabcde'});
            s.stocked++;s.slots++;
            return CTWLive.refresh();
        }""")
        expect(self.price).to_have_value("0")
        self.search.fill("ore_0003")
        expect(self.qty).to_have_value("0")
        expect(self.rows).to_contain_text("无标价")
        self.search.fill("ore_0001")
        expect(self.rows).to_have_count(0)
        self.js("""()=>{
            const d=__F.get_procurement_catalog;
            d.rows.push({...d.rows[0],id:'ORE_0000'});d.total++;
            return CTWLive.refresh();
        }""")
        expect(self.loc("#shop-panel")).to_contain_text("重名商品")
        expect(self.save).to_be_disabled()

    def test_zero_and_restore_in_same_world(self):
        self.rows.nth(1).locator("button").press("Enter")
        expect(self.price).to_have_value("0")
        expect(self.loc("#shop-entry-info")).to_contain_text("无标价")
        self.rows.nth(2).click()
        expect(self.qty).to_have_value("0")
        self.search.fill("Glow_Snail")
        for field, value in [(self.price, ""), (self.qty, "-1"), (self.qty, "0.5"),
                             (self.price, "100000001"), (self.qty, "1000001")]:
            old = field.input_value()
            field.fill(value)
            self.save.click()
            expect(self.status).to_contain_text("有效整数")
            field.fill(old)
        self.save.click()
        expect(self.status).to_contain_text("没有变化")
        self.assertFalse(self.calls())
        self.price.fill("0")
        self.qty.fill("0")
        self.save.click()
        expect(self.status).to_contain_text("已更新并回读")
        expect(self.rows).to_have_count(1)
        expect(self.selected).to_have_text("Glow_Snail")
        expect(self.price).to_have_value("0")
        expect(self.qty).to_have_value("0")
        expect(self.loc("#shop-entry-info")).to_contain_text("无标价")
        self.loc("[data-shop-restore]").click()
        expect(self.price).to_have_value("2539")
        expect(self.qty).to_have_value("4")
        self.assertEqual(len(self.calls()), 1)
        self.save.click()
        expect(self.status).to_contain_text("已更新并回读")
        expect(self.rows.first).to_contain_text("2,539 G")
        self.assertEqual(self.calls(), [
            dict(name_en="Glow_Snail", price=0, qty=0, expected=dict(WORLD, price=2539, qty=4)),
            dict(name_en="Glow_Snail", price=2539, qty=4, expected=dict(WORLD, price=0, qty=0))])

    def test_desktop_script_with_mock_ipc(self):
        page = self.browser.new_page(offline=True)
        self.addCleanup(page.close)
        script = (APP / "tests/desktop_shop_entry.js").read_text(encoding="utf-8")
        page.add_init_script(self.mock + "\n" + script)
        page.goto((APP / "dist/index.html").as_uri())
        page.wait_for_function("document.title.startsWith('CTW_TEST_RESULT:')", timeout=7000)
        result = json.loads(page.title().split(":", 1)[1])
        self.assertTrue(result["ok"], result)
        self.assertEqual(result["after"], result["before"])
        self.assertNotEqual(result["target"], result["before"])

    def test_reject_stale_writes_and_incomplete_catalog(self):
        self.js("__defer.modify_shop_entry=true")
        self.price.fill("51")
        self.save.evaluate("b=>{b.click();b.click()}")
        self.page.wait_for_function("()=>__pending.modify_shop_entry?.length===1")
        self.assertEqual(len(self.calls()), 1)
        expect(self.save).to_be_disabled()
        self.js("""()=>{__F.get_procurement_catalog.world_session=__F.read_items.world_session='c'.repeat(64);
            return CTWLive.refresh()}""")
        self.js("""s=>__pending.modify_shop_entry.shift().resolve({...s,id:'ore_0000',ok:true,verified:true,
            before:{price:1,qty:4},after:{price:51,qty:4}})""", WORLD)
        expect(self.save).to_be_enabled()
        expect(self.price).to_have_value("1")
        expect(self.loc("[data-shop-restore]")).to_be_hidden()
        self.assertNotIn("已更新", self.loc("#toast-root").inner_text())
        self.js("""()=>{__F.read_items.world_session='d'.repeat(64);return CTWLive.refresh()}""")
        expect(self.loc("#shop-panel")).to_contain_text("不同世界")
        expect(self.save).to_be_disabled()
        self.js("""()=>{__F.get_procurement_catalog.total++;return CTWLive.refresh()}""")
        expect(self.loc("#shop-panel")).to_contain_text("目录不完整")
        expect(self.rows).to_have_count(0)
        self.js("""()=>{__F.get_procurement_catalog.total--;__F.get_procurement_catalog.world_session='d'.repeat(64);
            __F.connection_status.writable=false;return CTWLive.refresh()}""")
        expect(self.rows).to_have_count(50)
        expect(self.save).to_be_disabled()
        expect(self.price).to_be_disabled()
        expect(self.loc("[data-shop-copy]")).to_be_enabled()
        self.js("()=>{__F.connection_status.connected=false;return CTWLive.refresh()}")
        expect(self.rows).to_have_count(0)
        expect(self.qty).to_have_value("")
        expect(self.save).to_be_disabled()


if __name__ == "__main__":
    unittest.main()
