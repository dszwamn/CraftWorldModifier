"""离线回归，使用现有 dist、独立浏览器上下文及内存 IPC。"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright

from test_live_data import APP, CHROME, INIT

WORLD = dict(pid=123, world_session="b" * 64)
STOCK = dict(WORLD, catalog_token="c" * 64)
EQUIP = "write_dwarf_equipment"
SKILL = "save_dwarf_skills"
PACK = "set_dwarf_backpack_capacity"
QUANTITY = "modify_item_qty"


def resident_data(world, name, address, roster_key):
    person = dict(index=0, address=address, name=name, native_name=name, gender="男",
                  name_key=roster_key, hp=8, max_hp=10, satiety=7, x=110, y=40)
    roster = dict(world, ok=True, count=1, skipped=0, roster_key=roster_key, dwarves=[person])
    identity = dict(ok=True, pid=world["pid"], idx=0, address=address, native_name=name)
    skill = dict(id="miner", title="采矿", value=15, record="0x100")
    armor = {"class": "armor", "value": 41, "id": "armor_iron", "name": "铁甲"}
    helmet = {"class": "helmet", "value": 42, "id": "helmet_iron", "name": "铁头盔"}
    catalog = dict(ok=True, pid=world["pid"], read_only=False,
                   by_index={"41": armor, "42": helmet}, by_class={"armor": [armor], "helmet": [helmet]},
                   matched_definitions=2, class_count=2, file_only=[])
    keys = ["item_1", "helmet", "pick", "armor", "weapon", "boots", "item_2", "axe"]
    slots = [dict(key=k, title=k, value=41 if k == "armor" else -1) for k in keys]
    return dict(read_dwarves=roster, get_dwarf_equipment_catalog=catalog,
                read_dwarf_skills=dict(identity, skills=[skill]),
                read_dwarf_equipment=dict(identity, slots=slots),
                get_dwarf_backpack=dict(identity, count=0, items=[], capacity=8, base_capacity=8))


class NonMapSessionEdges(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def open_page(self, route, data):
        data["connection_status"] = dict(connected=True, writable=True, pid=WORLD["pid"],
                                         build=27594712, read_only_build=27594712, reason="离线模拟")
        self.page = self.browser.new_page(offline=True, viewport=dict(width=1100, height=680))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4000)
        errors = []
        self.page.on("pageerror", lambda error: errors.append(str(error)))
        self.addCleanup(self.assertEqual, errors, [])
        self.loc = self.page.locator
        self.js = self.page.evaluate
        init = INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False))
        pending = dict.fromkeys([EQUIP, SKILL, PACK, QUANTITY], True)
        self.page.add_init_script(init + "window.__defer = " + json.dumps(pending) + ";")
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=" + route)
        self.js("() => CTWLive.refresh()")

    def calls(self, command):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", command)

    def open_resident(self):
        self.open_page("creatures", resident_data(WORLD, "利奥", "0x10000", "a" * 64))
        expect(self.loc("#creature-inspector .dwarf-title h2")).to_have_text("利奥")
        expect(self.loc("#creature-inspector .equip-slot b").nth(3)).to_have_text("铁甲")

    def test_f017_equipment_editor_opens_with_valid_catalog(self):
        self.open_resident()
        error = self.loc('#shell-error[data-command="get_dwarf_equipment_catalog"]')
        self.assertEqual(error.count(), 0)
        self.loc("[data-equip-edit]").click()
        helmet = self.loc("#equip-helmet")
        expect(helmet.or_(error).first).to_be_visible()
        self.assertEqual(error.all_text_contents(), [], "已读到装备目录，点击编辑却报告目录失败")
        expect(helmet.locator('option[value="42"]')).to_have_text("铁头盔")
        expect(self.loc('[data-action="confirm-equip-edit"]')).to_be_visible()
        self.assertEqual(self.calls(EQUIP), [])

    def test_equipment_keeps_existing_slots_and_sends_only_the_selected_change(self):
        self.open_resident()
        self.loc("[data-equip-edit]").click()
        expect(self.loc("#equip-armor")).to_have_value("41")
        expect(self.loc("#equip-helmet")).to_have_value("-1")
        button = self.loc('[data-action="confirm-equip-edit"]')
        button.click()
        self.assertEqual(self.calls(EQUIP), [])
        self.loc("#equip-helmet").select_option("42")
        button.evaluate("b=>{b.click(); b.click()}")
        self.page.wait_for_function("()=>__pending.write_dwarf_equipment?.length===1")
        calls=self.calls(EQUIP)
        self.assertEqual(len(calls),1)
        request=calls[0]
        self.assertEqual(request["slots"],[["helmet",42]])
        self.assertEqual(len(request["expected"]),8)
        expected=dict(request["expected"])
        self.assertEqual(expected["armor"],41)
        self.assertEqual(request["owner"],dict(WORLD,roster_key="a"*64))
        self.js("r=>__pending.write_dwarf_equipment[0].resolve(r)",
                dict(request["owner"],ok=True,readback_ok=True,address="0x10000",
                     changed=["helmet"],written=1,after=dict(expected,helmet=42)))
        expect(button).to_have_count(0)

    def test_equipment_dialog_cannot_submit_old_slots_after_world_change(self):
        self.open_resident()
        self.loc("[data-equip-edit]").click()
        self.loc("#equip-helmet").select_option("42")
        replacement=resident_data(dict(WORLD,world_session="d"*64),"利奥","0x10000","f"*64)
        self.js("r=>{Object.assign(__F,r);return CTWLive.refresh()}",replacement)
        expect(self.loc("#equip-helmet")).to_have_count(0)
        self.assertFalse(self.calls(EQUIP))

    def test_equipment_incomplete_readback_keeps_dialog(self):
        self.open_resident()
        self.loc("[data-equip-edit]").click()
        self.loc("#equip-helmet").select_option("42")
        self.loc('[data-action="confirm-equip-edit"]').click()
        self.page.wait_for_function("()=>__pending.write_dwarf_equipment?.length===1")
        r=self.calls(EQUIP)[0]
        self.js("r=>__pending.write_dwarf_equipment.shift().resolve(r)",
                dict(r["owner"],ok=True,readback_ok=True,address="0x10000",
                     written=1,after=dict(helmet=42)))
        expect(self.loc("#shell-error")).to_contain_text("八个装备槽")
        expect(self.loc("#equip-helmet")).to_have_value("42")

    def edit_skill(self, text):
        self.open_resident()
        self.loc('[data-edit-skill][data-skill-id="miner"]').click()
        field = self.loc("#skill-target")
        self.assertEqual(field.evaluate("el => el.valueAsNumber"), 15)
        apply = self.loc('[data-action="confirm-skill-value"]')
        expect(apply).to_be_enabled()
        field.fill(text)
        if apply.is_visible() and apply.is_enabled():
            apply.click()
        return self.calls(SKILL)

    def test_f017_explicit_skill_zero(self):
        requests = self.edit_skill("0")
        self.assertEqual(len(requests), 1)
        self.assertEqual(requests[0]["skills"], [dict(id="miner", expected=15, value=0)])

    def test_f017_blank_skill_does_not_submit_zero(self):
        self.assertEqual(self.edit_skill(""), [], "清空技能输入不应把采矿值从 15 改成 0")

    def open_pack(self):
        self.open_resident()
        self.loc("[data-backpack-cap]").click()
        field = self.loc("#backpack-cap-input")
        expect(field).to_have_value("8")
        field.fill("24")
        apply = self.loc('[data-action="confirm-backpack-cap"]')
        expect(apply).to_be_visible()
        expect(apply).to_be_enabled()
        return apply

    def test_f018_current_resident_capacity(self):
        self.open_pack().click()
        requests = self.calls(PACK)
        self.assertEqual([(r["idx"], r["target"]) for r in requests], [(0, 24)])

    def test_f018_old_dialog_cannot_target_reused_index(self):
        apply = self.open_pack()
        # 同一 PID 换局，新的 0 号居民有不同姓名、身份和地址。
        new = resident_data(dict(WORLD, world_session="d" * 64), "托德", "0x20000", "e" * 64)
        self.js("data => { Object.assign(__F, data); return CTWLive.refresh(); }", new)
        expect(self.loc("#creature-inspector .dwarf-title h2")).to_have_text("托德")
        if apply.is_visible() and apply.is_enabled():
            apply.click()
        self.assertEqual(self.calls(PACK), [], "利奥的背包弹窗仍能提交托德正在使用的索引")

    def submit_stock(self, text, increment=True):
        item = dict(name_en="wood", name_cn="木材", qty=450, slot="0x20030",
                    category="资源/材料", shop_price=10, shop_qty=5)
        self.open_page("items", dict(
            read_items=dict(STOCK, ok=True, slots=1, stocked=1, items=[item]),
            get_locked_items=dict(ok=True, pid=WORLD["pid"], locked=[]),
            get_item_states=dict(ok=True, fav=[], scrap=[], world=[], proof={}),
            get_category_catalog=dict(ok=True, automatic=[], custom=[], overrides={})))
        field = self.loc("#item-amount")
        expect(field).to_have_value("450")
        plus = self.loc('[data-item-add="100"]')
        apply = self.loc('[data-action="apply-item"]')
        expect(plus).to_be_enabled()
        expect(apply).to_be_enabled()
        field.fill(text)
        if increment and plus.is_enabled():
            plus.click()
        if apply.is_enabled():
            apply.click()
        return self.calls(QUANTITY)

    def test_f025_valid_increment_and_readback(self):
        requests = self.submit_stock("450")
        self.assertEqual(requests, [dict(STOCK, name_en="wood", slot="0x20030", before=450, qty=550)])
        before = len(self.calls("read_items"))
        row = dict(name_en="wood", slot="0x20030", before=450, qty=550)
        reply = dict(STOCK, ok=True, readback_ok=True, verified=[row], applied=1, missing=[],
                     locked=0, changed_values=1, before=450, after=550, changed=True, enabled=False)
        self.js("""r => {
            __F.read_items.items[0].qty = r.after;
            __pending.modify_item_qty.shift().resolve(r);
        }""", reply)
        expect(self.loc("#item-amount")).to_have_value("550")
        expect(self.loc('[data-action="apply-item"]')).to_be_enabled()
        self.assertGreater(len(self.calls("read_items")), before)
        current = self.loc("#item-inspector .detail-key").filter(has_text="当前库存")
        expect(current.locator("b")).to_have_text("550")
        expect(self.loc("#toast-root")).to_contain_text("450 → 550")

    def test_f025_blank_without_increment_is_rejected(self):
        self.assertEqual(self.submit_stock("", increment=False), [])

    def test_f025_empty_increment_must_not_reduce_stock(self):
        # 空输入可提示重填或从当前库存开始增加，不能把加量操作变成减量。
        requests = self.submit_stock("")
        self.assertEqual([(r["before"],r["qty"]) for r in requests], [(450,550)])


if __name__ == "__main__":
    unittest.main()
