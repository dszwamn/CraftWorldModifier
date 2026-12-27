"""宠物管理的离线回归。运行 python -B -X utf8 app/tests/test_pet_lifecycle.py -v。

默认使用 dist。加 --source 时只在离线浏览器响应中替换宠物模板、play-record.js 和 live-data.js。
"""
import hashlib
import json
import re
import sys
import unittest

from playwright.sync_api import expect, sync_playwright
from test_live_data import APP, CHROME, INIT, fixtures


PID = 123
WORLD = "b" * 64
OTHER = "d" * 64
SESSION = dict(pid=PID, world_session=WORLD)
FROG = "basilisk_pet"
OWL = "catowl_pet"
GATE = dict(col=4, row=6)
POINT = dict(col=22, row=6)
LIST = "get_pet_houses"
RECORD = "get_recent_play_record"
SAVE_BUTTON = '[data-play-record="pets"]'
SPAWN = "spawn_direct_pets"
HEALTH = "set_pet_health"
HEAL = "heal_all_pets"
REMOVE = "remove_pet"
REFILL = "set_pet_replenish"
WRITES = (SPAWN, HEALTH, HEAL, REMOVE, REFILL)
GENERATE = '[data-v2="spawn-pets"]'
HEAL_ALL = '[data-v2="heal-pets"]'
EDIT = '[data-pet-edit="1"]'
APPLY = "[data-live-pet-health]"
DELETE = '[data-pet-remove="1"]'
CONFIRM = "[data-pet-remove-confirm]"
TOGGLE = "[data-pet-refill-toggle]"
ENABLE = "[data-pet-refill-confirm]"
BACK = '[data-go="creatures"][data-view=""]'
PANEL = "[data-pet-panel]"
NOTE = "#pet-generation-note"
SOURCE = "--source" in sys.argv


def pet(serial, address, kind=FROG, *, explored=True, col=6, row=3):
    return dict(address=address, serial=serial, pet_type=kind, explored=explored,
                identity_state="verified", hp_state="verified", hp=5, hp_max=12,
                map_coords_state="verified", map_col=col, map_row=row)


def identity(row):
    return dict(SESSION, **{k: row[k] for k in ("address", "serial", "pet_type")})


def refill(enabled=False, count=0, target=None, generated=0, phase=None, error=None):
    return dict(enabled=enabled, pet_type=FROG, target_count=count, target=target,
                generated=generated, phase=phase or ("watching" if enabled else "off"), error=error)


def catalog(pets, **changes):
    return dict(dict(SESSION, ok=True, direct_only=True, spawn_gate=dict(GATE, explored=True),
                     pets=pets, pet_count=len(pets), houses=[], house_count=0,
                     auto_replenish=refill()), **changes)


def saved_record(pets, **changes):
    rows = sorted([[p["serial"], p["pet_type"]] for p in pets])
    result = dict(SESSION, ok=True, topic="pets", source="current_save", slot="slot6",
                  file="game1.sav", key="a"*64, written=1798088488769, unchanged=False,
                  data=dict(pets=rows))
    result.update(changes)
    result.setdefault("tag", hashlib.sha256(json.dumps(result, sort_keys=True).encode()).hexdigest())
    return result


def spawn_result(rows, requested, target=None):
    cell = target or GATE
    partial = requested != len(rows)
    results = [dict(identity(row), ok=True, state="verified", spawn_x=cell["col"],
                    spawn_y=cell["row"], spawn_source="map_cell" if target else "world_main_gate",
                    map_col=row["map_col"], map_row=row["map_row"]) for row in rows]
    return dict(SESSION, ok=not partial, state="partial" if partial else "verified",
                requested=requested, generated=len(rows), pet_type=FROG, results=results,
                submitted=True, retry_safe=False, error="后续生成中止" if partial else None)


def source_html():
    html = (APP / "dist/index.html").read_text(encoding="utf-8")
    script = (APP / "live-data.js").read_text(encoding="utf-8")
    prototype = (APP.parent / "docs/rust-port/ui-prototype-v6.html").read_text(encoding="utf-8")
    # 只替换已有区段。缺少边界时直接失败，避免误测旧包。
    record = (APP / "play-record.js").read_text(encoding="utf-8")
    start = html.index("window.CTWPlayRecord =")
    end = html.index("\n};", start) + 3
    html = html[:start] + record + html[end:]
    start = html.index("/* 科技树右栏固定")
    end = html.index("</script>", start)
    if "window.__CTW_LIVE_VERSION" not in html[start:end]:
        raise AssertionError("dist 中未定位到 live-data.js")
    html = html[:start] + script + "\n" + html[end:]
    first, following = "function petsView()", "function quickItems()"
    return (html[:html.index(first)] + prototype[prototype.index(first):prototype.index(following)]
            + html[html.index(following):])


class PetLifecycle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.html = source_html() if SOURCE else None
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        # 首行折叠，首张可见卡片的真实下标为 1。同种未探索宠物也计入补足目标。
        self.hidden = pet(7101, "0x19100", explored=False, col=2)
        self.frog = pet(7102, "0x19200")
        self.owl = pet(7103, "0x19300", OWL, col=9)
        self.pets = [self.hidden, self.frog, self.owl]
        data = fixtures()
        data["connection_status"].update(pid=PID, build=27594712, writable=True, play_records=True)
        data[RECORD] = saved_record(self.pets)
        for command in ("read_dwarves", "get_creature_list", "map_scan"):
            data[command].update(SESSION)
        data[LIST] = catalog(self.pets)
        terrain = ["." * 32 for _ in range(12)]
        terrain[6] = "+" * 32
        terrain[7] = "#" * 32
        data["get_pet_spawn_map"] = dict(SESSION, ok=True, width=32, height=12,
                                         terrain="".join(terrain), available=32)
        self.errors = []
        self.page = self.browser.new_page(offline=True, viewport={"width": 1600, "height": 1000})
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(3000)
        self.page.on("pageerror", lambda error: self.errors.append(str(error)))
        # 页面脚本在 DOMContentLoaded 之前就读取宠物，重开用的替身也必须提前装好。
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)) + """
            if(sessionStorage.reopenRecord) __F.get_recent_play_record=JSON.parse(sessionStorage.reopenRecord);
        """)
        self.loc = self.page.locator
        url = (APP / "dist/index.html").as_uri() + "?page=creatures&view=pets"
        if SOURCE:
            served = []

            def intercept(route):
                if route.request.is_navigation_request() and route.request.url == url:
                    served.append(url)
                    route.fulfill(content_type="text/html; charset=utf-8", body=self.html)
                else:
                    route.abort()

            self.page.route("**/*", intercept)
        self.page.goto(url)
        if SOURCE:
            self.assertEqual(served, [url])
        expect(self.card(self.frog)).to_be_visible(timeout=3000)

    def tearDown(self):
        self.assertEqual(self.errors, [])
        self.assertEqual(self.page.evaluate("window.__CTW_ERRORS || []"), [])

    def card(self, row):
        return self.loc(f'[data-live-pet="{row["address"]}"]')

    def calls(self, command):
        return self.page.evaluate("key=>__callArgs.filter(c=>c.name===key).map(c=>c.args)", command)

    def update(self, command, result):
        self.page.evaluate("([key,value])=>{__F[key]=value}", [command, result])

    def refresh(self, **changes):
        if changes:
            self.update(LIST, catalog(changes.pop("pets", self.pets), **changes))
        self.page.evaluate("()=>CTWLive.refresh()")

    def defer(self, command):
        self.page.evaluate("k=>{__defer[k]=true; __pending[k]=[]}", command)

    def pending(self, command):
        self.page.wait_for_function("k=>__pending[k]?.length===1", arg=command)

    def release(self, command, result, latest=None):
        # 原有 invokeQueue 串行执行。在操作抵达替身后才换快照，让下一次真实读取拿到新状态。
        self.page.evaluate("""([key,reply,latest])=>{
            if (latest) __F.get_pet_houses=latest;
            __defer[key]=false;
            __pending[key].shift().resolve(reply);
        }""", [command, result, latest])

    def submit_twice(self, selector, command, args):
        self.defer(command)
        button = self.loc(selector)
        expect(button).to_be_enabled(timeout=2000)
        button.evaluate("el=>{el.click(); el.click()}")
        self.pending(command)
        # 若按钮仍在页面上，再模拟一次排队期间到达的事件。
        if button.count():
            button.dispatch_event("click")
        self.assertEqual(self.calls(command), [args])

    def assert_once(self, command, args):
        # 等已排队的调用实际进入替身，不能只检查第一个挂起的请求。
        self.refresh()
        self.assertEqual(self.calls(command), [args])

    def assert_no_writes(self):
        self.refresh()
        for command in WRITES:
            self.assertEqual(self.calls(command), [], command)

    def choose_point(self):
        self.loc("#pet-pick").click()
        expect(self.loc("#pet-map-canvas")).to_be_visible()
        self.loc("#pet-point-x").fill(str(POINT["col"]))
        self.loc("#pet-point-y").fill(str(POINT["row"]))
        self.loc("#pet-point-use").click()
        expect(self.loc("#pet-birth")).to_contain_text("22, 6")

    def save_badge(self, row):
        return self.card(row).locator("[data-pet-save]")

    def reread_save(self, response):
        self.update(RECORD, response)
        # 仅推进离线页面的轮询时钟，不等待游戏保存。
        self.page.evaluate("""() => {
          const now=Date.now;
          Date.now=()=>now()+8500;
        }""")
        self.refresh()

    def test_save_new_pets_and_folded_rows_follow_current_world(self):
        button = self.loc(SAVE_BUTTON)
        expect(button).to_contain_text("已保存 3 只")
        self.assertEqual(self.calls(RECORD)[0], dict(
            topic="pets", known=None, expected_pid=PID, expected_world_session=WORLD))
        self.loc("[data-pet-fold]").click()
        expect(self.save_badge(self.hidden)).to_have_attribute("data-pet-save", "saved")
        first = pet(265925, "0x21500", OWL)
        second = pet(265926, "0x21600", OWL)
        live = self.pets + [first, second]
        self.refresh(pets=live)
        expect(button).to_contain_text("仅本局 2")
        for row in [first, second]:
            expect(self.save_badge(row)).to_have_text("· 仅本局")
        expect(self.save_badge(self.owl)).to_have_attribute("data-pet-save", "saved")
        button.click()
        detail = self.loc("[data-pet-save-detail]")
        expect(detail).to_contain_text("本局 5 只，上次保存 3 只")
        expect(detail).to_contain_text("#265925仅本局")
        self.reread_save(saved_record(live))
        expect(detail).to_contain_text("#265925已保存")
        expect(detail).to_contain_text("#265926已保存")
        expect(button).to_contain_text("已保存 5 只")
        self.assert_no_writes()

    def test_save_refill_same_count_replaces_one_serial_and_reuses_address(self):
        # 历史回执中，265925 和 265926 同批出现，后续 265927 补上前者。
        original = pet(265925, "0x21500", OWL)
        kept = pet(265926, "0x21600", OWL)
        added = pet(265927, original["address"], OWL)
        self.update(RECORD, saved_record(self.pets + [original, kept]))
        self.refresh(pets=self.pets + [original, kept])
        expect(self.save_badge(original)).to_have_attribute("data-pet-save", "saved")
        current = self.pets + [kept, added]
        self.refresh(pets=current, auto_replenish=dict(refill(True, 3, generated=1), pet_type=OWL))
        expect(self.save_badge(added)).to_have_attribute("data-pet-save", "live-only")
        expect(self.save_badge(kept)).to_have_attribute("data-pet-save", "saved")
        self.loc(SAVE_BUTTON).click()
        detail = self.loc("[data-pet-save-detail]")
        expect(detail).to_contain_text("本局 5 只，上次保存 5 只")
        expect(detail).to_contain_text("#265925仅存档")
        expect(detail).to_contain_text("#265927仅本局")
        expect(detail).to_contain_text("自动补足仅在本局开启")
        self.reread_save(saved_record(current))
        expect(detail).not_to_contain_text("#265925")
        expect(self.save_badge(added)).to_have_attribute("data-pet-save", "saved")
        self.assert_no_writes()

    def test_save_tool_reopen_without_file_does_not_reuse_browser_match(self):
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "saved")
        self.page.evaluate("""rows=>localStorage.setItem('ctw:pet-roster:1:'+'a'.repeat(64),
            JSON.stringify({pid:1,world:'c'.repeat(64),written:100,pets:rows}))""",
            saved_record(self.pets)["data"]["pets"])
        self.page.evaluate("""() => sessionStorage.reopenRecord=JSON.stringify({
            ok:false,source:'current_save',error:'无法确认本世界的存档'})""")
        self.page.reload()
        expect(self.loc(SAVE_BUTTON)).to_have_text("保存状态未确认")
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "unknown")
        self.assertIsNone(self.calls(RECORD)[0]["known"])
        self.reread_save(saved_record(self.pets))
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "saved")
        self.assert_no_writes()

    def test_save_restart_rebinds_moved_pets_and_does_not_restore_rules(self):
        expect(self.loc(SAVE_BUTTON)).to_contain_text("已保存 3 只")
        self.page.evaluate("""() => localStorage.setItem('ctw:pet-roster:1:'+'a'.repeat(64),
            JSON.stringify({pid:1,world:'c'.repeat(64),written:100,pets:[[7102,'catowl_pet']]}))""")
        self.loc(SAVE_BUTTON).click()
        moved = dict(self.frog, address="0x33300", hp=9, map_col=11)
        other = dict(pid=682, world_session=OTHER)
        self.update("connection_status", dict(connected=True, pid=682, writable=True,
                                              build=27594712, play_records=True))
        self.update(RECORD, saved_record(self.pets, **other, file="game2.sav"))
        self.refresh(pets=[moved, self.owl, self.hidden], **other)
        expect(self.loc("[data-pet-save-detail]")).to_have_count(0)
        expect(self.save_badge(moved)).to_have_attribute("data-pet-save", "saved")
        self.assertEqual(self.calls(RECORD)[-1], dict(topic="pets", known=None, expected_pid=682,
                                                     expected_world_session=OTHER))
        self.loc(SAVE_BUTTON).click()
        expect(self.loc("[data-pet-save-detail]")).to_contain_text("game2.sav")
        expect(self.loc("[data-pet-save-detail]")).not_to_contain_text("游戏进程变化后")
        expect(self.loc(TOGGLE)).to_have_attribute("aria-pressed", "false")
        self.assert_no_writes()

    def test_save_same_serial_other_species_is_two_different_entries(self):
        self.refresh(pets=[self.hidden, dict(self.frog, pet_type=OWL), self.owl])
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "live-only")
        self.loc(SAVE_BUTTON).click()
        rows = self.loc(".play-record-detail")
        expect(rows).to_contain_text("猫头鹰宠物 #7102仅本局")
        expect(rows).to_contain_text("青蛙人 #7102仅存档")
        self.assert_no_writes()

    def test_save_cache_only_for_the_same_file_and_verified_session(self):
        known = saved_record(self.pets)
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "saved")
        cached = dict(known, unchanged=True, data=None)
        self.reread_save(cached)
        self.assertEqual(self.calls(RECORD)[-1]["known"], known["tag"])
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "saved")
        for invalid in (dict(cached, file="game2.sav"), dict(cached, key="f"*64),
                        dict(known, world_session=OTHER), dict(known, pid=999),
                        dict(known, slot="slot0"), dict(known, file="game5.sav"),
                        dict(known, data=dict(pets=[[7102, FROG], [7102, OWL]])),
                        dict(known, data=dict(pets=[[4294967295, OWL]])),
                        dict(known, data=dict(pets=[[7102, "unknown"]])),
                        dict(ok=False, error="存档正在更新")):
            with self.subTest(invalid=invalid):
                self.reread_save(invalid)
                expect(self.loc(SAVE_BUTTON)).to_have_text("保存状态未确认")
                expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "unknown")
                self.reread_save(known)
                expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "saved")
                self.assertIsNone(self.calls(RECORD)[-1]["known"])
        self.assert_no_writes()

    def test_save_unbound_snapshot_does_not_assert_saved_or_seed_cache(self):
        legacy = saved_record(self.pets, source="recent_save")
        legacy.pop("pid")
        legacy.pop("world_session")
        self.refresh(world_session=OTHER)
        self.reread_save(legacy)
        expect(self.loc(SAVE_BUTTON)).to_contain_text("未确认")
        expect(self.loc('[data-pet-save="saved"]')).to_have_count(0)
        self.loc(SAVE_BUTTON).click()
        expect(self.loc("[data-pet-save-detail]")).to_contain_text("未核实所属世界")
        self.assertIsNone(self.page.evaluate("()=>localStorage.getItem('ctw:pet-roster:1:'+'a'.repeat(64))"))
        self.assert_no_writes()

    def test_save_late_old_world_reply_cannot_replace_reentered_list(self):
        expect(self.loc(SAVE_BUTTON)).to_contain_text("已保存 3 只")
        self.defer(RECORD)
        self.loc(SAVE_BUTTON).click()
        self.pending(RECORD)
        self.page.evaluate("k=>__defer[k]=false", RECORD)
        self.update(RECORD, saved_record([], world_session=OTHER, slot="slot4", file="game3.sav"))
        self.refresh(world_session=OTHER)
        expect(self.loc(SAVE_BUTTON)).to_contain_text("槽位 4 · 仅本局 3")
        self.release(RECORD, saved_record(self.pets))
        expect(self.loc("[data-pet-save-detail]")).to_have_count(0)
        expect(self.save_badge(self.owl)).to_have_attribute("data-pet-save", "live-only")
        self.assert_no_writes()

    def test_save_invalid_live_roster_clears_badges_and_open_details(self):
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "saved")
        self.loc(SAVE_BUTTON).click()
        self.refresh(pets=[self.frog, dict(self.owl, serial=self.frog["serial"])])
        expect(self.loc(SAVE_BUTTON)).to_be_hidden()
        expect(self.loc("[data-pet-save]")).to_have_count(0)
        expect(self.loc("[data-pet-save-detail]")).to_have_count(0)
        self.refresh(pets=self.pets)
        expect(self.save_badge(self.frog)).to_have_attribute("data-pet-save", "saved")
        self.refresh(pending_error="尚未确认")
        expect(self.loc("[data-pet-save]")).to_have_count(0)
        self.assert_no_writes()

    def test_fold_retains_source_index_and_native_serial(self):
        expect(self.loc("#pet-kind option").first).to_have_text("青蛙人")
        expect(self.loc(".pet-card")).to_have_count(2)
        expect(self.card(self.hidden)).to_have_count(0)
        expect(self.card(self.frog)).to_contain_text("#7102", timeout=1500)
        expect(self.card(self.frog).locator(DELETE)).to_be_enabled()
        self.loc("[data-pet-fold]").click()
        expect(self.loc(".pet-card")).to_have_count(3)
        for i, row in enumerate(self.pets):
            expect(self.card(row)).to_contain_text(f'#{row["serial"]}')
            expect(self.card(row).locator(f'[data-pet-remove="{i}"]')).to_be_visible()
        self.loc("[data-pet-fold]").click()
        expect(self.card(self.hidden)).to_have_count(0)
        self.assert_no_writes()

    def test_blank_coordinates_restore_main_gate_and_single_spawn(self):
        self.choose_point()
        self.refresh()
        expect(self.loc("#pet-birth")).to_contain_text("22, 6")
        self.loc("#pet-pick").click()
        x, y, use = self.loc("#pet-point-x"), self.loc("#pet-point-y"), self.loc("#pet-point-use")
        # dialog() 异步聚焦关闭按钮，等它完成，避免 clear() 的 Delete 发给按钮。
        expect(self.loc('.dialog-head [data-action="close-dialog"]')).to_be_focused()
        expect(x).to_have_value("22")
        expect(y).to_have_value("6")
        x.clear()
        expect(use).to_be_disabled()
        x.fill("0")
        y.fill("0")
        expect(use).to_be_disabled()
        y.clear()
        expect(use).to_be_disabled()
        x.clear()
        expect(use).to_have_text("使用主门")
        use.click()
        expect(self.loc("#pet-birth")).to_contain_text("主传送门")
        self.assertEqual(self.calls("get_pet_spawn_map"), [SESSION, SESSION])
        self.assertEqual(self.calls(SPAWN), [])
        args = dict(SESSION, pet_type=FROG, count=1, target=None)
        self.submit_twice(GENERATE, SPAWN, args)
        new = pet(7301, "0x21100", col=4, row=6)
        self.release(SPAWN, spawn_result([new], 1), catalog(self.pets + [new]))
        expect(self.card(new)).to_have_attribute("data-recent", "")
        expect(self.save_badge(new)).to_have_attribute("data-pet-save", "live-only")
        expect(self.loc(NOTE)).to_have_attribute("data-result", "confirmed")
        self.assert_once(SPAWN, args)

    def assert_partial_batch(self, confirmed, requested):
        note = self.loc(NOTE)
        expect(note).to_contain_text("部分生成")
        expect(note).to_contain_text(f"已确认 {confirmed} 只青蛙人")
        expect(note).to_contain_text(f"请求 {requested} 只")
        expect(note).to_contain_text("后续生成中止")
        expect(note).not_to_have_attribute("data-result", "confirmed")
        expect(self.loc("[data-live-pet][data-recent]")).to_have_count(confirmed)

    def test_partial_batch_keeps_only_verified_results_without_retry(self):
        self.choose_point()
        self.loc("#pet-count").fill("3")
        args = dict(SESSION, pet_type=FROG, count=3, target=POINT)
        self.submit_twice(GENERATE, SPAWN, args)
        new = [pet(7301+i, hex(0x21100+i*128), **POINT) for i in range(2)]
        self.release(SPAWN, spawn_result(new, 3, POINT), catalog(self.pets + new))
        self.assert_partial_batch(2, args["count"])
        for row in new:
            expect(self.card(row)).to_have_attribute("data-recent", "")
        self.assert_once(SPAWN, args)

    def test_partial_batch_does_not_count_a_reused_address(self):
        self.loc("#pet-count").fill("3")
        args = dict(SESSION, pet_type=FROG, count=3, target=None)
        self.submit_twice(GENERATE, SPAWN, args)
        first = pet(7401, "0x22100", col=4, row=6)
        second = pet(7402, "0x22200", col=4, row=6)
        replacement = dict(second, serial=9402)
        self.release(SPAWN, spawn_result([first, second], 3), catalog(self.pets + [first, replacement]))
        self.assert_partial_batch(1, args["count"])
        expect(self.card(first)).to_have_attribute("data-recent", "")
        expect(self.card(replacement)).to_contain_text("#9402")
        self.assert_once(SPAWN, args)

    def test_spawn_receipt_requires_world_type_address_and_serial(self):
        new = pet(7301, "0x21100", col=4, row=6)
        for field, wrong in (("serial", 9999), ("address", "0x23100"),
                             ("pet_type", OWL), ("world_session", OTHER)):
            with self.subTest(field=field):
                self.refresh(pets=self.pets)
                self.defer(SPAWN)
                self.loc(GENERATE).click()
                self.pending(SPAWN)
                result = spawn_result([new], 1)
                result["results"][0][field] = wrong
                self.release(SPAWN, result, catalog(self.pets + [new]))
                expect(self.card(new)).to_be_visible()
                expect(self.loc(GENERATE)).to_be_enabled()
                expect(self.loc("[data-recent]")).to_have_count(0, timeout=1000)
                expect(self.loc(NOTE)).not_to_have_attribute("data-result", "confirmed")
        self.assertEqual(len(self.calls(SPAWN)), 4)

    def test_refresh_clears_highlight_after_address_reuse(self):
        new = pet(7301, "0x21100", col=4, row=6)
        self.defer(SPAWN)
        self.loc(GENERATE).click()
        self.pending(SPAWN)
        self.release(SPAWN, spawn_result([new], 1), catalog(self.pets + [new]))
        expect(self.loc("[data-recent]")).to_have_count(1)
        self.refresh(pets=self.pets + [dict(new, serial=7302)])
        expect(self.loc("[data-recent]")).to_have_count(0, timeout=1000)
        self.assertEqual(len(self.calls(SPAWN)), 1)

    def test_cancel_then_confirm_removal_refreshes_exact_serial(self):
        active = refill(True, 2)
        self.refresh(auto_replenish=active)
        self.loc(DELETE).click()
        dialog = self.loc("#overlay-root .dialog")
        for label in ("青蛙人", "#7102", re.compile(r"6\s*[,，]\s*3"),
                      re.compile("不可撤销|无法撤销|不能撤销"), re.compile("补足|补回")):
            expect(dialog).to_contain_text(label)
        self.assertEqual(self.calls(REMOVE), [])
        dialog.locator('[data-action="close-dialog"]').first.click()
        expect(self.loc(CONFIRM)).to_have_count(0)
        self.assertEqual(self.calls(REMOVE), [])
        self.loc(DELETE).click()
        args = identity(self.frog)
        self.submit_twice(CONFIRM, REMOVE, args)
        latest = catalog([self.hidden, self.owl], auto_replenish=active)
        self.release(REMOVE, dict(args, ok=True, removed=True), latest)
        expect(self.card(self.frog)).to_have_count(0)
        expect(self.card(self.owl)).to_be_visible()
        expect(self.loc(CONFIRM)).to_have_count(0)
        self.assert_once(REMOVE, args)
        self.assertEqual(self.calls(REFILL), [])
        self.assertEqual(self.calls(HEAL), [], "单只移除不能触发全体恢复")
        self.assertEqual(self.calls(HEALTH), [], "单只移除不能写入其他宠物的生命")

    def test_remove_success_is_not_confirmed_while_serial_still_present(self):
        self.loc(DELETE).click()
        args = identity(self.frog)
        self.submit_twice(CONFIRM, REMOVE, args)
        self.release(REMOVE, dict(args, ok=True, removed=True), catalog(self.pets))
        expect(self.loc(".pet-confirm-error")).to_contain_text(re.compile(r"未能确认|仍在|仍存在|未消失|勿重复"))
        expect(self.loc(NOTE)).to_have_attribute("data-result", "error")
        expect(self.card(self.frog)).to_contain_text("#7102")
        self.assert_once(REMOVE, args)

    def test_remove_rejects_wrong_receipt_even_if_original_disappeared(self):
        self.loc(DELETE).click()
        args = identity(self.frog)
        self.submit_twice(CONFIRM, REMOVE, args)
        self.release(REMOVE, dict(args, ok=True, removed=True, serial=9999),
                     catalog([self.hidden, self.owl]))
        expect(self.card(self.frog)).to_have_count(0)
        expect(self.loc(NOTE)).to_have_attribute("data-result", "error")
        expect(self.loc(".pet-confirm-error")).not_to_be_empty()
        self.assert_once(REMOVE, args)

    def test_remove_error_is_visible_and_never_auto_retried(self):
        self.loc(DELETE).click()
        args = identity(self.frog)
        self.submit_twice(CONFIRM, REMOVE, args)
        self.release(REMOVE, dict(SESSION, ok=False, removed=False, error="移除核对失败，请刷新"))
        expect(self.loc(".pet-confirm-error")).to_contain_text("移除核对失败，请刷新")
        expect(self.card(self.frog)).to_be_visible()
        self.assert_once(REMOVE, args)

    def check_stale_confirmation(self, opener, confirm, latest):
        self.loc(opener).click()
        expect(self.loc(confirm)).to_be_visible()
        self.update(LIST, latest)
        # 确认前不主动刷新，让应用自行核对刚才看到的身份。
        before = len(self.calls(LIST))
        self.loc(confirm).click()
        self.page.wait_for_function("""n=>__calls.filter(k=>k==='get_pet_houses').length>n ||
            __calls.some(k=>['set_pet_health','remove_pet','set_pet_replenish'].includes(k))""", arg=before)
        self.assert_no_writes()

    def test_removal_rejects_same_address_new_serial(self):
        replacement = dict(self.frog, serial=8102)
        self.check_stale_confirmation(DELETE, CONFIRM, catalog([self.hidden, replacement, self.owl]))
        expect(self.card(replacement)).to_contain_text("#8102")

    def test_removal_rejects_new_world_with_same_pet(self):
        self.check_stale_confirmation(DELETE, CONFIRM, catalog(self.pets, world_session=OTHER))

    def test_health_edit_rejects_reused_address(self):
        self.check_stale_confirmation(EDIT, APPLY,
                                      catalog([self.hidden, dict(self.frog, serial=8102), self.owl]))

    def test_health_edit_rejects_replaced_world(self):
        self.check_stale_confirmation(EDIT, APPLY, catalog(self.pets, world_session=OTHER))

    def test_recovery_does_not_confirm_replacement_on_readback(self):
        args = dict(identity(self.frog), value=12)
        self.submit_twice('[data-v2="pet-heal-1"]', HEALTH, args)
        replaced = dict(self.frog, serial=8102)
        self.release(HEALTH, dict(args, ok=True, readback_ok=True, after=12),
                     catalog([self.hidden, replaced, self.owl]))
        expect(self.card(replaced)).to_contain_text("#8102")
        expect(self.card(replaced)).to_contain_text("5 / 12")
        expect(self.loc(NOTE)).to_have_attribute("data-result", "error")
        self.assert_once(HEALTH, args)

    def test_positive_health_only_and_readback(self):
        self.loc(EDIT).click()
        field = self.loc("#pet-health-target")
        for invalid in ("0", "-1", "13"):
            field.fill(invalid)
            self.loc(APPLY).evaluate("button=>button.click()")
            self.assertEqual(self.calls(HEALTH), [])
            expect(field).to_be_visible()
        field.fill("8")
        args = dict(identity(self.frog), value=8)
        self.submit_twice(APPLY, HEALTH, args)
        latest = catalog([self.hidden, dict(self.frog, hp=8), self.owl])
        self.release(HEALTH, dict(args, ok=True, readback_ok=True, before=5, after=8), latest)
        expect(self.loc(APPLY)).to_have_count(0)
        expect(self.card(self.frog)).to_contain_text("8 / 12")
        self.assert_once(HEALTH, args)

    def test_single_and_all_recovery_send_only_their_own_targets(self):
        args = dict(identity(self.frog), value=self.frog["hp_max"])
        self.submit_twice('[data-v2="pet-heal-1"]', HEALTH, args)
        latest = catalog([self.hidden, dict(self.frog, hp=12), self.owl])
        self.release(HEALTH, dict(args, ok=True, readback_ok=True, before=5, after=12), latest)
        expect(self.card(self.frog)).to_contain_text("12 / 12")
        expect(self.card(self.owl)).to_contain_text("5 / 12")
        self.assert_once(HEALTH, args)
        self.submit_twice(HEAL_ALL, HEAL, SESSION)
        latest = catalog([dict(row, hp=12) for row in self.pets])
        self.release(HEAL, dict(SESSION, ok=True, count=3, skipped=0, readback_ok=True), latest)
        expect(self.card(self.owl)).to_contain_text("12 / 12")
        self.loc("[data-pet-fold]").click()
        expect(self.card(self.hidden)).to_contain_text("12 / 12")
        self.assert_once(HEAL, SESSION)
        self.assertEqual(self.calls(HEALTH), [args])

    def test_unverified_identity_health_and_invalid_serial_block_individual_actions(self):
        for bad in (dict(identity_state="unverified"), dict(hp_state="unverified"),
                    dict(serial=0), dict(serial=None), dict(serial=-1), dict(serial=1.5)):
            with self.subTest(bad=bad):
                self.refresh(pets=[self.hidden, dict(self.frog, **bad), self.owl])
                expect(self.card(self.frog)).to_be_visible()
                for selector in (EDIT, DELETE, '[data-v2="pet-heal-1"]'):
                    expect(self.card(self.frog).locator(selector + ":enabled:visible")).to_have_count(0)
        self.assert_no_writes()

    def test_invalid_world_or_read_failure_disables_operations_and_recovers(self):
        for change in (dict(world_session=""), dict(pid=999),
                       dict(ok=False, error="宠物名单不可用", pets=None, pet_count=None)):
            with self.subTest(change=change):
                if change.get("pets", []) is None:
                    self.update(LIST, dict(catalog([]), **change))
                    self.refresh()
                else:
                    self.refresh(**change)
                for selector in (GENERATE, TOGGLE, HEAL_ALL, DELETE, EDIT):
                    expect(self.loc(selector + ":visible:enabled")).to_have_count(0, timeout=1500)
        self.assert_no_writes()
        self.refresh(pets=self.pets)
        expect(self.loc(DELETE)).to_be_enabled()
        expect(self.loc(GENERATE)).to_be_enabled()

    def test_unknown_build_does_not_enable_direct_operations(self):
        self.update("connection_status", dict(connected=True, pid=PID, build=99999999, writable=True))
        self.refresh()
        for selector in (GENERATE, TOGGLE, HEAL_ALL, DELETE, EDIT):
            expect(self.loc(selector + ":visible:enabled")).to_have_count(0, timeout=1500)
        self.assert_no_writes()

    def test_legacy_panel_keeps_old_controls_without_current_only_actions(self):
        self.update("connection_status", dict(connected=True, pid=PID, build=27501645, writable=True))
        old_pet = dict(self.frog)
        old_pet.pop("serial")
        self.refresh(pets=[old_pet], direct_only=False, spawn_gate=None, auto_replenish=None)
        expect(self.card(old_pet)).to_contain_text("5 / 12")
        expect(self.loc(".pet-houses")).to_be_visible()
        expect(self.loc('[data-pet-edit="0"]')).to_be_visible()
        expect(self.loc("#pet-pick")).to_be_hidden()
        expect(self.loc(TOGGLE)).to_be_hidden()
        expect(self.loc("[data-pet-remove]:visible")).to_have_count(0)
        self.assert_no_writes()

    def test_refill_custom_target_counts_unexplored_then_stops_once(self):
        self.choose_point()
        self.loc("#pet-count").fill("7")
        self.loc("#pet-refill-count").fill("5")
        self.loc(TOGGLE).click()
        dialog = self.loc("#overlay-root .dialog")
        expect(dialog).to_contain_text("青蛙人")
        expect(dialog).to_contain_text(re.compile(r"补.{0,8}3\s*只"))
        expect(dialog).to_contain_text("22, 6")
        self.assertEqual(self.calls(REFILL), [])
        args = dict(SESSION, enabled=True, pet_type=FROG, target_count=5, target=POINT)
        self.submit_twice(ENABLE, REFILL, args)
        active = refill(True, 5, POINT, generated=3)
        self.release(REFILL, dict(SESSION, ok=True, auto_replenish=active),
                     catalog(self.pets, auto_replenish=active))
        expect(self.loc(TOGGLE)).to_contain_text("停止")
        status = self.loc("[data-pet-refill-status]")
        for text in ("青蛙人", "5", "3", "22, 6"):
            expect(status).to_contain_text(text)
        expect(self.loc("#pet-count")).to_have_value("7")
        expect(self.loc("#pet-refill-help")).to_contain_text("仅本局有效")
        self.loc("#pet-kind").select_option(OWL)
        expect(status).to_contain_text("青蛙人")
        expect(status).not_to_contain_text("猫头鹰宠物")
        stop = dict(SESSION, enabled=False)
        self.defer(REFILL)
        self.loc(TOGGLE).evaluate("el=>{el.click();el.click()}")
        self.pending(REFILL)
        self.assertEqual(self.calls(REFILL), [args, stop])
        stopped = refill(False, 5, POINT, generated=3, phase="stopped")
        self.release(REFILL, dict(SESSION, ok=True, auto_replenish=stopped),
                     catalog(self.pets, auto_replenish=stopped))
        expect(self.loc(TOGGLE)).to_contain_text("启用")
        self.refresh()
        self.assertEqual(self.calls(REFILL), [args, stop])
        self.assertEqual(self.calls(SPAWN), [])

    def test_refill_at_target_uses_gate_without_extra_confirmation(self):
        field = self.loc("#pet-refill-count")
        for value in ("0", "21", "1.5", ""):
            field.fill(value)
            self.loc(TOGGLE).evaluate("el=>el.click()")
            self.assertEqual(self.calls(REFILL), [])
            expect(self.loc(ENABLE)).to_have_count(0)
        field.fill("2")
        args = dict(SESSION, enabled=True, pet_type=FROG, target_count=2, target=None)
        self.submit_twice(TOGGLE, REFILL, args)
        expect(self.loc(ENABLE)).to_have_count(0)
        active = refill(True, 2)
        self.release(REFILL, dict(SESSION, ok=True, auto_replenish=active),
                     catalog(self.pets, auto_replenish=active))
        expect(self.loc("[data-pet-refill-status]")).to_contain_text("主传送门")
        self.assert_once(REFILL, args)
        self.assertEqual(self.calls(SPAWN), [])

    def test_refill_confirmation_rejects_world_change(self):
        self.loc("#pet-refill-count").fill("5")
        self.check_stale_confirmation(TOGGLE, ENABLE, catalog(self.pets, world_session=OTHER))

    def test_refill_confirmation_rejects_changed_deficit(self):
        self.loc("#pet-refill-count").fill("5")
        self.check_stale_confirmation(TOGGLE, ENABLE, catalog(self.pets + [pet(8201, "0x22100")]))
        expect(self.loc(".pet-confirm-error")).to_contain_text("数量")

    def test_refill_rejects_receipt_from_other_world(self):
        self.loc("#pet-kind").select_option(OWL)
        self.loc("#pet-refill-count").fill("3")
        self.loc(TOGGLE).click()
        expect(self.loc("#overlay-root .dialog")).to_contain_text("猫头鹰宠物")
        args = dict(SESSION, enabled=True, pet_type=OWL, target_count=3, target=None)
        self.submit_twice(ENABLE, REFILL, args)
        wrong = dict(refill(True, 3), pet_type=OWL)
        self.release(REFILL, dict(pid=PID, world_session=OTHER, ok=True, auto_replenish=wrong))
        expect(self.loc(".pet-confirm-error")).not_to_be_empty()
        expect(self.loc(TOGGLE)).to_have_attribute("aria-pressed", "false")
        self.assert_once(REFILL, args)

    def test_stopping_refill_does_not_send_another_stop(self):
        self.refresh(auto_replenish=refill(True, 5, POINT, generated=2, phase="stopping"))
        expect(self.loc("[data-pet-refill-status]")).to_contain_text("正在停止")
        expect(self.loc(TOGGLE)).to_be_disabled()
        self.loc(TOGGLE).dispatch_event("click")
        self.assert_no_writes()

    def test_refill_polls_in_place_and_stops_polling_on_exit(self):
        self.refresh(auto_replenish=refill(True, 5, generated=1))
        expect(self.loc(TOGGLE)).to_contain_text("停止")
        count = self.loc("#pet-count")
        count.fill("17")
        count.focus()
        original = count.element_handle()
        reads = len(self.calls(LIST))
        self.update(LIST, catalog(self.pets, auto_replenish=refill(True, 5, generated=4)))
        self.page.wait_for_function("n=>__calls.filter(k=>k==='get_pet_houses').length>n",
                                    arg=reads, timeout=2800)
        expect(self.loc("[data-pet-refill-status]")).to_contain_text("已补 4 只")
        expect(count).to_have_value("17")
        self.assertTrue(original.evaluate("el=>el.isConnected && document.activeElement===el"))
        self.loc(BACK).click()
        expect(self.loc("#dwarf-body [data-dwarf]")).to_have_count(6)
        reads = len(self.calls(LIST))
        # 超过一次补足轮询周期。在其他页仍有全局定时刷新，但不得读取宠物或触发启停。
        self.page.wait_for_timeout(2600)
        self.assertEqual(len(self.calls(LIST)), reads)
        self.assert_no_writes()

    def test_refill_failure_shows_error_without_restart(self):
        self.refresh(auto_replenish=refill(False, 5, generated=2, phase="failed", error="主门已不可用"))
        expect(self.loc("[data-pet-refill-status]")).to_contain_text("主门已不可用")
        expect(self.loc(TOGGLE)).to_contain_text("启用")
        self.assert_no_writes()

    def test_compact_window_fits_controls_and_open_refill_status(self):
        for width,height in [(1120,720),(1280,760),(1600,1000)]:
            self.page.set_viewport_size({"width":width,"height":height})
            for rule in [refill(),refill(True,5,POINT,generated=3)]:
                self.refresh(auto_replenish=rule)
                expect(self.loc("#pet-refill-help")).to_be_visible()
                self.assertTrue(self.page.evaluate("""() => {
                  const main=document.querySelector('#main');
                  const bottom=main.getBoundingClientRect().bottom;
                  const panel=document.querySelector('.pet-side');
                  return main.scrollHeight<=main.clientHeight+1 && main.scrollWidth<=main.clientWidth+1 &&
                    panel.getBoundingClientRect().bottom<=bottom+1 && panel.scrollWidth<=panel.clientWidth+1 &&
                    [...document.querySelectorAll('[data-pet-refill-toggle], #pet-kind, #pet-count, [data-pet-remove]')]
                      .every(el=>el.getBoundingClientRect().bottom<=bottom && el.getBoundingClientRect().width>20);
                }"""),(width,height,rule))
        self.assert_no_writes()

    def test_leave_pets_during_inflight_read(self):
        self.defer(LIST)
        self.page.evaluate("()=>{void CTWLive.refresh()}")
        self.pending(LIST)
        self.loc(BACK).click()
        expect(self.loc('[data-creature-tab="矮人"]')).to_be_visible()
        self.release(LIST, catalog(self.pets, auto_replenish=refill(True, 4)))
        expect(self.loc("#dwarf-body [data-dwarf]")).to_have_count(6)
        expect(self.loc(PANEL)).to_have_count(0)
        expect(self.loc("#overlay-root .dialog")).to_have_count(0)
        self.assert_no_writes()


if __name__ == "__main__":
    unittest.main(argv=[arg for arg in sys.argv if arg != "--source"])
