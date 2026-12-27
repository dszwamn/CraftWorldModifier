"""python -B app/tests/test_personal_skill_flow.py -v，离线验证打包页面的个人技能读写与生成。"""
import json
import unittest

from playwright.sync_api import expect, sync_playwright

from test_live_data import APP, CHROME, INIT
from test_personal_skill_picker import CATALOG, INITIAL
from test_resident_workflow import CONFIRM, PID, SPAWN, WORLD, workflow_data


OWNER = dict(pid=PID, world_session=WORLD, roster_key="a" * 64)
SAVE = "save_dwarf_personal_skill_slots"
TITLES = {s["id"]: s["name"] for s in CATALOG}


def details(skills):
    return [dict(skill, title=TITLES[skill["id"]]) for skill in skills]


class PersonalSkillFlow(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(
            headless=True, executable_path=CHROME,
            args=["--disable-background-networking", "--disable-component-update",
                  "--host-resolver-rules=MAP * ~NOTFOUND"])
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        data = workflow_data()
        data["read_dwarves"].update(OWNER, skipped=0)
        dwarf = data["read_dwarves"]["dwarves"][0]
        self.address = dwarf["address"]
        data["read_dwarf_skills"].update(
            pid=PID, world_session=WORLD, idx=dwarf["index"], address=self.address,
            native_name=dwarf["name"], skills=[], catalog=CATALOG, slot_edit=True,
            slot_limit=3, slot_capacity=0, slot_revision="s1", growth_mode="native", growth_note="")
        data["get_dwarf_spawn_options"].update(
            spawn_skills_enabled=True, spawn_skill_limit=3, skills=CATALOG,
            growth_mode="native", growth_note="")
        self.arrival = dict(data[SPAWN], pid=PID, world_session=WORLD, confirmed=True,
                            skills_applied=True)

        self.page = self.browser.new_page(offline=True, service_workers="block",
                                          viewport=dict(width=1100, height=680))
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(4000)
        self.page.route("**/*", lambda route: route.continue_()
                        if route.request.url.startswith("file:") else route.abort())
        errors = []
        self.page.on("pageerror", lambda error: errors.append(str(error)))
        self.addCleanup(self.assertEqual, errors, [])
        self.loc, self.js = self.page.locator, self.page.evaluate
        self.page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
        self.page.goto((APP / "dist/index.html").as_uri() + "?page=creatures")
        expect(self.loc("#creature-inspector")).to_contain_text("没有个人技能")
        self.submit = self.loc("[data-submit-slots]")
        self.toast = self.loc("#toast-root")

    def calls(self, command):
        return self.js("k => __callArgs.filter(c => c.name === k).map(c => c.args)", command)

    def open_editor(self, initial=()):
        if initial:
            self.js("""rows => {
                Object.assign(__F.read_dwarf_skills, {skills:rows, slot_capacity:rows.length});
                return CTWLive.refresh();
            }""", details(initial))
            expect(self.loc("#creature-inspector [data-edit-skill]")).to_have_count(len(initial))
        # 即使档案已有缓存，打开编辑器也必须重新读本人。
        before = len(self.calls("read_dwarf_skills"))
        self.loc("[data-personal-slots]").click()
        expect(self.loc("[data-slot-editor] [data-skill-slot]")).to_have_count(3)
        self.assertEqual(self.calls("read_dwarf_skills")[before:], [dict(address=self.address)])
        expect(self.submit).to_be_disabled()

    def choose(self, slot, skill, value):
        self.loc(f'[data-skill-slot="{slot}"]').select_option(skill)
        self.loc(f'[data-slot-value="{slot}"]').fill(str(value))

    def save(self, expected, selected, **changes):
        reply = dict(OWNER, ok=True, address=self.address, readback_ok=True, skills=details(selected),
                     slot_capacity=max(len(expected), len(selected)), expanded=len(selected) > len(expected),
                     cleanup_warning=None)
        reply.update(changes)
        self.js("([k, r]) => { __F[k] = r; }", [SAVE, reply])
        self.submit.click()
        self.assertEqual(self.calls(SAVE), [dict(address=self.address, owner=OWNER, skills=selected,
                                                 expected=expected, revision="s1")])

    def test_native_edit_one_to_three_preserves_values_and_reports_cleanup(self):
        original = INITIAL[:1]
        self.open_editor(original)
        self.choose(1, "cook", 0)
        self.choose(2, "smith", 17.125)
        expect(self.submit).to_be_enabled()
        expect(self.loc("[data-slot-feedback]")).to_contain_text("自动增加")
        expect(self.loc("[data-slot-storage],[data-slot-install]")).to_have_count(0)
        selected = original + [dict(id="cook", value=0), dict(id="smith", value=17.125)]
        self.save(original, selected, slot_capacity=3, expanded=True, cleanup_warning="旧空间清理未确认")
        expect(self.loc("[data-slot-editor]")).to_have_count(0)
        expect(self.toast).to_contain_text("已保存 3 项个人技能")
        expect(self.toast).to_contain_text("旧空间清理未确认")
        rows = self.loc("#creature-inspector [data-edit-skill]")
        expect(rows.locator("span:first-child")).to_have_text(["采矿", "烹饪", "锻造"])
        self.assertEqual(rows.evaluate_all("rs=>rs.map(r=>Number(r.dataset.skillValue))"),
                         [skill["value"] for skill in selected])

    def test_limited_edit_explains_overflow_but_permits_replacement(self):
        self.js("""() => Object.assign(__F.read_dwarf_skills, {
            slot_limit:1, growth_mode:'existing', growth_note:'本局不支持增加技能槽。'
        })""")
        original = [dict(id="miner", value=14)]
        self.open_editor(original)
        self.choose(1, "cook", 13)
        expect(self.submit).to_be_disabled()
        expect(self.loc("[data-slot-feedback]")).to_contain_text("本局不支持增加技能槽")
        expect(self.loc("[data-slot-editor]")).not_to_contain_text("安装")
        self.submit.dispatch_event("click")
        self.assertEqual(self.calls(SAVE), [])
        self.loc('[data-slot-clear="0"]').click()
        expect(self.loc("[data-slot-feedback]")).to_be_hidden()
        expect(self.submit).to_be_enabled()
        self.save(original, [dict(id="cook", value=13)])
        expect(self.toast).to_contain_text("已保存 1 项")

    def test_limited_spawn_explains_overflow_and_still_accepts_one(self):
        self.js("""() => Object.assign(__F.get_dwarf_spawn_options, {
            spawn_skill_limit:1, growth_mode:'existing', growth_note:'本局仅支持指定一项技能。'
        })""")
        self.open_spawn()
        self.choose(0, "archer", 50)
        self.choose(1, "smith", 12.5)
        expect(self.loc(CONFIRM)).to_be_disabled()
        self.loc(CONFIRM).dispatch_event("click")
        self.assertEqual(self.calls(SPAWN), [])
        expect(self.loc("[data-dwarf-spawn-result]")).to_contain_text("仅支持指定一项技能")
        expect(self.loc("[data-dwarf-spawn-skill] .ps-count")).to_have_text("2 / 1")
        expect(self.loc(".dwarf-spawn-dialog")).not_to_contain_text("安装")
        self.loc('[data-slot-clear="1"]').click()
        expect(self.loc(CONFIRM)).to_be_enabled()
        expect(self.loc("[data-dwarf-spawn-result]")).not_to_contain_text("仅支持指定一项技能")
        self.spawn([dict(id="archer", value=50)])
        expect(self.toast).to_contain_text("已生成")

    def test_missing_limit_does_not_infer_growth_or_block_existing_values(self):
        self.js("() => { delete __F.read_dwarf_skills.slot_limit; }")
        self.open_editor(INITIAL[:1])
        self.choose(1, "cook", 12)
        expect(self.submit).to_be_disabled()
        expect(self.loc("[data-slot-feedback]")).to_contain_text("尚未核对")
        self.loc('[data-slot-clear="1"]').click()
        self.loc('[data-slot-value="0"]').fill("0")
        expect(self.submit).to_be_enabled()
        self.save(INITIAL[:1], [dict(id="miner", value=0)])

    def test_unknown_spawn_limit_keeps_random_available(self):
        self.js("() => { delete __F.get_dwarf_spawn_options.spawn_skill_limit; }")
        self.open_spawn()
        self.choose(0, "miner", 20)
        expect(self.loc(CONFIRM)).to_be_disabled()
        expect(self.loc("[data-dwarf-spawn-result]")).to_contain_text("尚未核对")
        self.loc(".ps-clear").click()
        expect(self.loc(CONFIRM)).to_be_enabled()
        self.spawn([], skills_applied=False)
        expect(self.toast).to_contain_text("已生成")

    def test_add_first_skill_with_explicit_zero(self):
        self.open_editor()
        self.choose(2, "mage", "")
        expect(self.submit).to_be_disabled()
        self.loc('[data-slot-value="2"]').fill("0")
        self.save([], [dict(id="mage", value=0)])
        expect(self.loc("[data-slot-editor]")).to_have_count(0)
        expect(self.toast).to_contain_text("已保存 1 项个人技能")
        row = self.loc('#creature-inspector [data-edit-skill][data-skill-id="mage"]')
        expect(row).to_contain_text("法师")
        expect(row).to_have_attribute("data-skill-value", "0")

    def test_replace_preserves_original_precision_and_shows_float32_readback(self):
        self.open_editor(INITIAL)
        expect(self.loc('[data-slot-value="0"]')).to_have_value(str(INITIAL[0]["value"]))
        self.choose(1, "cook", 0.1)
        # 请求保留十进制输入，档案展示后端读回的单精度实际值。
        actual = dict(id="cook", value=0.10000000149011612)
        self.save(INITIAL, [INITIAL[0], dict(id="cook", value=0.1)],
                  skills=details([INITIAL[0], actual]))
        expect(self.loc("[data-slot-editor]")).to_have_count(0)
        rows = self.loc("#creature-inspector [data-edit-skill]")
        expect(rows.locator("span:first-child")).to_have_text(["采矿", "烹饪"])
        expect(rows.nth(1)).to_have_attribute("data-skill-value", str(actual["value"]))

    def test_clear_all_sends_empty_slots_and_original_values(self):
        self.open_editor(INITIAL)
        self.loc("[data-slot-editor] .ps-clear").click()
        expect(self.submit).to_have_text("确认清空")
        self.save(INITIAL, [])
        expect(self.toast).to_contain_text("已清空个人技能")
        expect(self.loc("#creature-inspector")).to_contain_text("没有个人技能")
        expect(self.loc("[data-slot-editor]")).to_have_count(0)

    def test_roster_change_invalidates_draft_even_at_same_address(self):
        self.open_editor()
        self.choose(0, "miner", 42)
        expect(self.submit).to_be_enabled()
        self.js("key => { __F.read_dwarves.roster_key = key; return CTWLive.refresh(); }", "c" * 64)
        expect(self.loc("[data-slot-editor]")).to_have_count(0)
        self.assertEqual(self.calls(SAVE), [])

    def check_rejected_save(self, **changes):
        self.open_editor()
        self.choose(0, "miner", 15.01)
        self.save([], [dict(id="miner", value=15.01)], **changes)
        expect(self.loc("[data-slot-feedback]")).to_contain_text("重新读取")
        expect(self.submit).to_be_disabled()
        expect(self.toast).not_to_contain_text("已保存")
        expect(self.loc("#creature-inspector")).to_contain_text("没有个人技能")

    def test_failed_write_rechecks_revision_without_losing_or_resending_draft(self):
        original = INITIAL[:1]
        selected = original + [dict(id="mage", value=0), dict(id="smith", value=21.125)]
        self.open_editor(original)
        self.choose(1, "mage", 0)
        self.choose(2, "smith", 21.125)
        self.save(original, selected, ok=False, readback_ok=False, error="本次写入失败")
        expect(self.loc("[data-slot-feedback]")).to_contain_text("本次写入失败")
        expect(self.submit).to_be_disabled()
        expect(self.loc('[data-slot-value="1"]')).to_have_value("0")
        expect(self.loc('[data-slot-value="2"]')).to_have_value("21.125")
        self.js("() => { __F.read_dwarf_skills.slot_revision = 's2'; }")
        self.loc("[data-reload-slots]").click()
        expect(self.submit).to_be_enabled()
        self.assertEqual(len(self.calls(SAVE)), 1)
        self.js("k => Object.assign(__F[k], {ok:true, readback_ok:true, error:null})", SAVE)
        self.submit.click()
        expect(self.toast).to_contain_text("已保存 3 项")
        self.assertEqual(self.calls(SAVE)[1:], [dict(address=self.address, owner=OWNER, skills=selected,
                                                     expected=original, revision="s2")])

    def test_failed_write_does_not_overwrite_skills_changed_while_rechecking(self):
        self.check_rejected_save(ok=False, readback_ok=False, error="写入未确认")
        self.js("rows => { __F.read_dwarf_skills.skills = rows; }", details([dict(id="mage", value=8)]))
        self.loc("[data-reload-slots]").click()
        expect(self.loc("[data-slot-feedback]")).to_contain_text("已变化")
        expect(self.loc('[data-skill-slot="0"]')).to_have_value("miner")
        expect(self.loc('[data-slot-value="0"]')).to_have_value("15.01")
        expect(self.submit).to_be_disabled()
        self.submit.dispatch_event("click")
        self.assertEqual(len(self.calls(SAVE)), 1)

    def test_saved_capacity_must_cover_confirmed_skills(self):
        self.check_rejected_save(slot_capacity=0)

    def test_recheck_of_an_applied_draft_never_repeats_the_write(self):
        self.check_rejected_save(readback_ok=False)
        self.js("rows => { __F.read_dwarf_skills.skills = rows; }", details([dict(id="miner", value=15.01)]))
        self.loc("[data-reload-slots]").click()
        expect(self.loc("[data-slot-feedback]")).to_contain_text("无需重复保存")
        expect(self.submit).to_be_disabled()
        self.assertEqual(len(self.calls(SAVE)), 1)

    def test_save_rejects_foreign_roster_reply(self):
        self.check_rejected_save(roster_key="c" * 64)

    def test_save_requires_readback_confirmation(self):
        self.check_rejected_save(readback_ok=False)

    def test_save_rejects_different_value_with_same_display_rounding(self):
        self.check_rejected_save(skills=details([dict(id="miner", value=15.02)]))

    def open_spawn(self):
        self.loc('[data-action="spawn-dwarf"]').click()
        expect(self.loc("[data-dwarf-spawn-skill] [data-skill-slot]")).to_have_count(3)
        self.js("k => { __defer[k] = true; }", SPAWN)

    def spawn(self, selected, *, named=False, select_new=True, refreshed=None, inspector=True, **changes):
        if named:
            self.loc("#dwarf-spawn-gender").select_option("female")
            self.loc("#dwarf-spawn-name").select_option("23")
        confirm = self.loc(CONFIRM)
        confirm.click()
        self.page.wait_for_function("k => __pending[k]?.length === 1", arg=SPAWN)
        expect(confirm).to_be_disabled()
        expect(self.loc("[data-dwarf-spawn-skill] :is(select,input,button):enabled")).to_have_count(0)
        confirm.dispatch_event("click")

        # 居民先到达，技能是否成功由独立的回执字段决定。
        reply = dict(self.arrival, skills=selected)
        reply.update(changes)
        actual = reply["skills"] if refreshed is None else refreshed
        self.js("""([r, skills]) => {
            const list = __F.read_dwarves, idx = list.count;
            list.dwarves.push({...list.dwarves[1], index:idx, address:r.address, name:r.name});
            list.count = list.dwarves.length;
            list.roster_key = 'd'.repeat(64);
            if (skills) Object.assign(__F.read_dwarf_skills, {
                idx, address:r.address, native_name:r.name, skills, slot_capacity:skills.length
            });
            __pending.spawn_native_dwarf.shift().resolve(r);
        }""", [reply, details(actual) if select_new else None])
        if inspector:
            expect(self.loc("#dwarf-body [data-dwarf]")).to_have_count(reply["after_count"])
        self.assertEqual(self.calls(SPAWN), [dict(
            gender="female" if named else "random", name=dict(gender="female", index=23) if named else None,
            skills=selected, expected_pid=PID, expected_world_session=WORLD)])

    def test_spawn_three_skills_selects_new_resident(self):
        self.open_spawn()
        skills = [dict(id="swimmer", value=0), dict(id="miner", value=23.125),
                  dict(id="cook", value=100000)]
        for slot, skill in enumerate(skills):
            self.choose(slot, skill["id"], skill["value"])
        expect(self.loc("[data-slot-storage],[data-slot-install]")).to_have_count(0)
        self.spawn(skills, named=True)
        expect(self.loc(".dwarf-spawn-dialog")).to_have_count(0)
        expect(self.toast).to_contain_text("已生成 贝拉")
        expect(self.loc("#creature-inspector h2")).to_have_text("贝拉")
        expect(self.loc("#creature-inspector [data-edit-skill] span:first-child")).to_have_text(
            ["游泳", "采矿", "烹饪"])

    def test_two_skills_rechecked_outside_resident_tab_with_cleanup_notice(self):
        self.loc('[data-creature-tab="怪物"]').click()
        expect(self.loc("[data-creature-entry]")).to_have_count(4)
        self.open_spawn()
        self.choose(0, "smith", 13.5)
        self.choose(1, "cook", 0)
        self.spawn([dict(id="smith", value=13.5), dict(id="cook", value=0)],
                   inspector=False, cleanup_warning="清理尚未确认")
        expect(self.loc(".dwarf-spawn-dialog")).to_have_count(0)
        expect(self.toast).to_contain_text("已生成 贝拉")
        expect(self.toast).to_contain_text("清理尚未确认")
        self.assertEqual(self.calls("read_dwarf_skills")[-1], dict(address=self.arrival["address"]))
        expect(self.loc("[data-creature-entry]")).to_have_count(4)

    def test_two_skills_require_matching_refreshed_details_before_success(self):
        self.open_spawn()
        selected = [dict(id="miner", value=0), dict(id="smith", value=12.25)]
        self.choose(0, "miner", 0)
        self.choose(2, "smith", 12.25)
        self.spawn(selected, refreshed=[selected[0], dict(id="smith", value=12.26)])
        expect(self.loc("[data-dwarf-spawn-result]")).to_contain_text("刷新后未能确认指定技能")
        expect(self.toast).not_to_contain_text("已生成")
        expect(self.loc('[data-slot-value="2"]')).to_have_value("12.25")
        expect(self.loc(CONFIRM)).to_be_disabled()
        self.loc(CONFIRM).dispatch_event("click")
        self.assertEqual(len(self.calls(SPAWN)), 1)
        self.assertEqual(self.calls("read_dwarf_skills")[-1], dict(address=self.arrival["address"]))
        expect(self.loc('#creature-inspector [data-skill-id="smith"]')).to_have_attribute(
            "data-skill-value", "12.26")

    def test_safe_retry_keeps_named_spawn_and_two_skill_values(self):
        self.open_spawn()
        self.loc("#dwarf-spawn-gender").select_option("female")
        self.loc("#dwarf-spawn-name").select_option("23")
        self.choose(0, "miner", 0)
        self.choose(1, "mage", 2.25)
        self.loc(CONFIRM).click()
        self.page.wait_for_function("k => __pending[k]?.length === 1", arg=SPAWN)
        self.js("""k => __pending[k].shift().resolve({
            ok:false, created:false, queued:false, retry_safe:true, error:'暂时无法生成'
        })""", SPAWN)
        expect(self.loc("[data-dwarf-spawn-result]")).to_have_text("暂时无法生成")
        expect(self.loc(CONFIRM)).to_be_enabled()
        expect(self.loc("#dwarf-spawn-name")).to_have_value("23")
        expect(self.loc('[data-slot-value="0"]')).to_have_value("0")
        expect(self.loc('[data-slot-value="1"]')).to_have_value("2.25")
        self.assertEqual(len(self.calls(SPAWN)), 1)

    def test_spawn_empty_slots_leave_skills_random(self):
        self.open_spawn()
        expect(self.loc("[data-dwarf-spawn-skill]")).to_contain_text("游戏随机")
        self.spawn([], skills_applied=False, skills=[dict(id="archer", value=10)])
        expect(self.loc(".dwarf-spawn-dialog")).to_have_count(0)
        expect(self.toast).to_contain_text("已生成")
        expect(self.loc('#creature-inspector [data-skill-id="archer"]')).to_contain_text("射击")

    def check_uncertain_arrival(self, message="勿重复生成", **changes):
        self.open_spawn()
        self.choose(0, "miner", 15)
        self.spawn([dict(id="miner", value=15)], select_new=False, **changes)
        expect(self.loc("[data-dwarf-spawn-result]")).to_contain_text(message)
        expect(self.toast).not_to_contain_text("已生成")
        expect(self.loc(CONFIRM)).to_be_disabled()
        self.loc(CONFIRM).dispatch_event("click")
        self.loc('.dwarf-spawn-dialog [data-action="close-dialog"]').click()
        expect(self.loc(".dwarf-spawn-dialog")).to_have_count(0)
        self.assertEqual(len(self.calls(SPAWN)), 1)

    def test_arrived_but_skill_failure_cannot_resubmit(self):
        self.check_uncertain_arrival("居民已到达，技能写入失败", ok=False, created=True,
                                     skills_applied=False, skills=[], error="技能写入失败")

    def test_spawn_ok_without_skills_applied_is_not_success(self):
        self.check_uncertain_arrival(skills_applied=False)

    def test_spawn_ok_without_arrival_confirmation_is_not_success(self):
        self.check_uncertain_arrival(confirmed=False)

    def test_spawn_ok_from_another_world_is_not_success(self):
        self.check_uncertain_arrival(world_session="d" * 64)

    def test_spawn_ok_with_wrong_readback_is_not_success(self):
        self.check_uncertain_arrival(skills=[dict(id="miner", value=16)])


if __name__ == "__main__":
    unittest.main()
