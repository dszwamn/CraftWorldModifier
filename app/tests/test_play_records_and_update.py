"""No live writes or network. Exercise the embedded UI with explicit IPC receipts."""
import json
import unittest
from playwright.sync_api import expect, sync_playwright

from test_live_data import APP, CHROME, INIT, fixtures
from test_pet_lifecycle import catalog, pet, OWL, FROG, SESSION

STAMP = 1798111123456
SOURCE = dict(ok=True, key="a"*64, tag="b"*64, slot="slot6", file="game1.sav",
              source="recent_save", written=STAMP, unchanged=False)
ROWS = [[101, OWL], [102, FROG]]
UPD = dict(ok=True, current_version="2.1.0", channel="rust", target="windows-x86_64",
           trust=dict(configured=True))
STAGE = dict(version="2.2.0", bytes=123, sha256="d"*64, channel="rust", target="windows-x86_64")
CHECK = dict(UPD, latest_version="2.2.0", reference_release=dict(tag="v2.2.0"),
             package_ready=True, available=True)
READY = dict(UPD, staged=dict(STAGE, verified=True), package_ready=True)
STAGED = dict(STAGE, ok=True, staged=True, package_ready=True)


class Panels(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        p = sync_playwright().start()
        cls.addClassCleanup(p.stop)
        cls.browser = p.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def launch(self, route, view, overrides, before=''):
        data = fixtures()
        data['connection_status'].update(build=27594712, writable=True, play_records=True)
        data.update(overrides)
        page = self.browser.new_page(offline=True, viewport=dict(width=1100, height=680))
        self.addCleanup(page.close)
        page.set_default_timeout(4800)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        self.addCleanup(self.assertEqual, errors, [])
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)) + before)
        self.page = page
        self.loc = page.locator
        self.js = page.evaluate
        page.goto((APP / "dist/index.html").as_uri() + "?page=" + route + "&view=" + view)
        self.js("() => CTWLive.refresh()")

    def calls(self, name):
        return self.js("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)",name)

    def open_pets(self, rows=ROWS, before=''):
        self.launch('creatures','pets',dict(
            get_pet_houses=catalog([pet(101,"0x10100",OWL),pet(102,"0x10200",FROG)]),
            get_recent_play_record=dict(SOURCE,topic="pets",data=dict(pets=rows))),before)
        return self.loc('[data-play-record="pets"]')

    def test_pets_rejoin_match_survives_tool_reopen_and_exact_identity_only(self):
        previous = dict(pid=555, world='c'*64, written=STAMP-1000, pets=[[101, OWL],[102, OWL]])
        init = "localStorage.setItem('ctw:pet-roster:1:" + SOURCE['key'] + "',JSON.stringify(" + json.dumps(previous) + "));"
        button = self.open_pets(before=init)
        expect(button).to_contain_text('名单一致 · 2 只')
        button.click()
        expect(self.loc('.dialog')).to_contain_text("游戏进程变化后")
        expect(self.loc('.dialog')).to_contain_text("有 1 只")
        expect(self.loc('.play-record-detail .row-between')).to_have_count(2)
        for name in ['set_pet_replenish','spawn_direct_pets','remove_pet']:
            self.assertEqual(self.calls(name), [])

    def test_same_count_replaced_pet_does_not_match(self):
        button = self.open_pets([[101,OWL],[103,FROG]])
        expect(button).to_contain_text("名单差异 · 2 项")
        button.click()
        expect(self.loc('.play-record-detail')).to_contain_text('#102仅本局')
        expect(self.loc('.play-record-detail')).to_contain_text('#103仅存档')

    def test_old_pet_read_is_ignored_after_same_process_changes_world(self):
        button = self.open_pets(before="__defer.get_recent_play_record=true;")
        self.page.wait_for_function("()=>__pending.get_recent_play_record?.length===1")
        self.js("""() => {
            __defer.get_recent_play_record=false;
            __F.get_pet_houses.world_session='f'.repeat(64);
            __F.get_recent_play_record.slot='slot4';
            return CTWLive.refresh();
        }""")
        expect(button).to_contain_text("槽位 4")
        self.js("r=>__pending.get_recent_play_record[0].resolve(r)",
                dict(SOURCE,topic='pets',data=dict(pets=ROWS)))
        expect(button).to_contain_text("槽位 4")
        self.assertEqual(len(self.calls('get_recent_play_record')),2)

    def test_recognized_event_from_history_does_not_claim_specific_duplicate(self):
        status=dict(SESSION,ok=True,phase="countdown",generator_serial=321,build=27594712,executed=False,
                    read_only=False,chest_exists=False,chest_count=0,chests=[],can_set_next=True,can_set_timer=True,
                    countdown_seconds=240,spawner="0x100000",restart_required=False)
        record=dict(SOURCE,topic='pandora',data=dict(day=101,events=[
            dict(index=5,id='miner_luck',day=100,variant=0)],history_count=9,chests=[]))
        self.launch('world','pandora',dict(get_pandora_status=status,get_recent_play_record=record))
        button=self.loc('[data-play-record="pandora"]')
        expect(button).to_contain_text('矿工好运')
        button.click()
        expect(self.loc('.play-record-detail')).to_contain_text("第 100 天")
        expect(self.loc('.play-record-detail')).to_contain_text("同名事件")
        self.assertNotIn('miner_luck#2', self.loc('.dialog').inner_text())
        self.assertEqual(self.calls("force_pandora_event"), [])

    def reserve(self):
        status = dict(SESSION,ok=True,phase="chest",generator_serial=321,build=27594712,executed=False,
            chest_exists=True,chest_count=1,chests=[dict(serial=15,col=139,row=51,opening=False)],
            read_only=False,can_set_next=False,can_set_timer=False,countdown_seconds=-1,
            spawner="0x100000",restart_required=False)
        self.launch("world","pandora",dict(get_pandora_status=status,
            force_pandora_event=dict(SESSION,ok=True,target_key="miner_luck#2",generator_serial=321,
                                     restart_required=False)))
        self.loc('[data-live-pandora-event="miner_luck#2"]').click()
        defer=self.loc('[data-pandora-defer]')
        defer.click()
        self.assertEqual(self.calls("force_pandora_event"),[])
        self.loc("[data-book-confirm]").click()
        expect(defer).to_have_text("取消预约")
        self.assertEqual(self.calls("force_pandora_event"),[])
        return defer

    def next_timer(self, **extra):
        snapshot=dict(phase="countdown",chest_count=0,chest_exists=False,chests=[],
                      countdown_seconds=88.5,can_set_next=True,can_set_timer=True)
        snapshot.update(extra)
        self.js("args=>Object.assign(__F.get_pandora_status,args)",snapshot)
        self.loc('[data-live-pandora-refresh]').click()
        expect(self.loc('[data-live-pandora-refresh]')).to_be_enabled()
        expect(self.loc('#pandora-status')).to_contain_text("88.5")

    def test_pending_preset_consumed_only_once_after_first_chest(self):
        self.reserve()
        self.loc('[data-live-pandora-event="evil_nest"]').click()
        self.loc('[data-live-pandora-refresh]').click()
        self.assertEqual(self.calls("force_pandora_event"),[])
        self.js("""() => { __F.get_pandora_override_status={ok:true,state:'active',target_key:'miner_luck#2'}; }""")
        self.next_timer()
        expect(self.loc("#pandora-override-status")).to_contain_text("miner_luck#2")
        self.next_timer()
        self.assertEqual(self.calls("force_pandora_event"), [dict(
            event_key="miner_luck#2",expected_pid=SESSION["pid"],expected_world_session=SESSION["world_session"],
            expected_round=dict(generator=321,seconds=88.5))])
        self.assertFalse(self.calls("apply_pandora_queue_head"))

    def test_cancel_prevents_later_dispatch(self):
        self.reserve().click()
        self.next_timer()
        self.assertFalse(self.calls("force_pandora_event"))

    def test_world_change_cancels_preset(self):
        self.reserve()
        self.next_timer(world_session="e"*64)
        self.assertFalse(self.calls("force_pandora_event"))

    def test_generator_replacement_cancels_preset(self):
        self.reserve()
        self.next_timer(generator_serial=101)
        self.assertFalse(self.calls("force_pandora_event"))

    def test_leaving_page_discards_reservation(self):
        self.reserve()
        self.js("()=>navigate('basics')")
        expect(self.loc("#pandora-list")).to_have_count(0)
        self.js("()=>navigate('world','pandora')")
        expect(self.loc("[data-pandora-defer]")).to_have_text("开盒后设置…")
        self.next_timer()
        self.assertFalse(self.calls("force_pandora_event"))

    def test_failed_dispatch_is_not_retried(self):
        self.reserve()
        self.js("()=>__F.force_pandora_event={ok:false,error:'expired'}")
        self.next_timer()
        self.next_timer()
        self.assertEqual(len(self.calls("force_pandora_event")),1)

    def open_updates(self, info, check):
        self.launch('tools','updates',dict(get_update_info=info, check_for_update=check,
                                          stage_update=STAGED,apply_staged_update=dict(ok=True,installing=True,restarting=True)))
        self.stage=self.loc('[data-v2="stage-update"]')
        self.install=self.loc('[data-v2="apply-staged-update"]')
        self.check=self.loc('[data-v2="check-update"]')
        expect(self.stage).to_be_disabled()
        # A previously verified local package is ready before any network check.
        if info.get('package_ready') and info.get('staged',{}).get('verified'):
            expect(self.install).to_be_enabled()
        else:
            expect(self.install).to_be_disabled()
        self.assertEqual(self.calls("check_for_update"), [])
        self.check.click()
        self.page.wait_for_function("()=>__calls.includes('check_for_update')")
        expect(self.check).to_be_enabled()

    def test_first_stage_and_confirmed_install_are_different_steps(self):
        self.open_updates(dict(UPD, package_ready=False, staged=None), CHECK)
        expect(self.stage).to_be_enabled()
        expect(self.install).to_be_disabled()
        self.js("r=>__F.get_update_info=r", READY)
        self.stage.evaluate("b=>{b.click();b.click()}")
        expect(self.install).to_be_enabled()
        self.assertEqual(self.calls('stage_update'),[dict(expected_version='2.2.0',channel='rust',target='windows-x86_64')])
        expect(self.stage).to_be_disabled()
        self.install.click()
        self.assertEqual(self.calls('apply_staged_update'),[])
        self.loc('[data-install-confirm]').click()
        self.assertEqual(self.calls('apply_staged_update'),[dict(expected_version='2.2.0',expected_sha256='d'*64)])
        expect(self.install).to_be_disabled()

    def test_local_verified_package_is_usable_when_release_check_fails(self):
        self.open_updates(READY,dict(ok=False,error='网络不可用'))
        expect(self.install).to_be_enabled()
        expect(self.stage).to_be_disabled()
        self.install.click()
        self.loc('.dialog [data-action="close-dialog"]').first.click()
        self.assertEqual(self.calls('apply_staged_update'),[])

    def test_wrong_package_after_stage_stays_unavailable(self):
        self.open_updates(dict(UPD,package_ready=False), CHECK)
        self.js("r=>__F.get_update_info=r",dict(READY,staged=dict(STAGE,verified=True,sha256='a'*64)))
        self.stage.click()
        expect(self.loc("#update-package-status")).to_contain_text('不符')
        expect(self.install).to_be_disabled()
        self.assertEqual(self.calls('apply_staged_update'),[])

    def test_startup_announces_unsigned_version_without_starting_download(self):
        # A newer tag and a valid, installable signed package are separate facts.
        upcoming=dict(CHECK, available=False, package_ready=False,
                      version_state="newer",reference_is_newer=True,
                      reference_release=dict(tag='v2.2.0',notes='- 新地图\n![x](https://example.invalid/i)\n- 批量整理'))
        self.launch('tools','',dict(get_update_info=UPD,check_for_update=upcoming),
                    "localStorage.removeItem('ctw.updates.onStartup');")
        expect(self.loc('.up-notify')).to_contain_text("有新版本 v2.2.0",timeout=9000)
        self.loc('.up-notify').click()
        expect(self.loc('#update-status')).to_contain_text("有新版本")
        expect(self.loc('#update-auto')).to_be_checked()
        expect(self.loc('[data-release-notes] li')).to_have_count(2)
        expect(self.loc('[data-release-notes] img')).to_have_count(0)
        expect(self.loc('[data-v2=stage-update]')).to_be_disabled()
        expect(self.loc('[data-v2=update-now]')).to_be_hidden()
        self.assertEqual(len(self.calls('check_for_update')),1)
        self.assertEqual(self.calls('stage_update')+self.calls('apply_staged_update'),[])
        self.loc('button[data-v2=release-page]').click()
        self.page.wait_for_function("()=>__calls.includes('open_project_releases')")
        self.assertEqual(len(self.calls('open_project_releases')),1)

    def test_setting_persists_and_manual_check_cancels_pending_startup(self):
        self.launch('tools','updates',dict(get_update_info=UPD,check_for_update=CHECK),
                    "localStorage.removeItem('ctw.updates.onStartup');")
        self.loc('[data-v2=check-update]').click()
        expect(self.loc('#update-status')).to_contain_text('有新版本')
        self.loc('#update-auto').uncheck()
        self.assertEqual(self.js("localStorage.getItem('ctw.updates.onStartup')"),"0")
        self.page.wait_for_timeout(2950)
        self.assertEqual(len(self.calls('check_for_update')),1)
        self.js("navigate('base','')")
        self.loc('.up-version').click()
        expect(self.loc('#update-auto')).not_to_be_checked()
        expect(self.loc('#update-status')).to_contain_text('有新版本')

    def test_one_click_requires_confirmation_and_matches_readback(self):
        self.open_updates(dict(UPD,package_ready=False), CHECK)
        self.loc('[data-v2=update-now]').click()
        self.assertFalse(self.calls('stage_update') or self.calls('apply_staged_update'))
        self.loc('.dialog [data-action="close-dialog"]').first.click()
        self.assertFalse(self.calls('stage_update') or self.calls('apply_staged_update'))
        self.js("r=>__F.get_update_info=r", READY)
        self.loc('[data-v2=update-now]').click()
        self.loc('[data-install-confirm]').click()
        self.page.wait_for_function("()=>__calls.includes('apply_staged_update')")
        self.assertEqual(len(self.calls('stage_update')),1)
        self.assertEqual(self.calls('apply_staged_update'),[dict(expected_version='2.2.0',expected_sha256='d'*64)])
        self.assertLess(self.js("__calls.indexOf('stage_update')"),self.js("__calls.lastIndexOf('get_update_info')"))
        self.assertLess(self.js("__calls.lastIndexOf('get_update_info')"),self.js("__calls.indexOf('apply_staged_update')"))

    def test_one_click_never_restarts_when_reread_changes(self):
        self.open_updates(dict(UPD,package_ready=False),CHECK)
        self.js("r=>__F.get_update_info=r",dict(READY,staged=dict(STAGE,verified=True,bytes=124)))
        self.loc('[data-v2=update-now]').click()
        self.loc('[data-install-confirm]').click()
        expect(self.loc('#update-package-status')).to_contain_text('不符')
        self.assertEqual(self.calls('apply_staged_update'),[])
        expect(self.check).to_be_enabled()

    def test_old_and_equal_tags_do_not_invite_downgrade(self):
        prior=dict(CHECK,latest_version='2.0.0',reference_release=dict(tag='v2.0.0'),
                   version_state='ahead',available=False,package_ready=False)
        self.open_updates(dict(UPD,package_ready=False),prior)
        expect(self.loc("#update-status")).to_contain_text('本机版本较新')
        expect(self.loc(".up-notify")).to_be_hidden()
        expect(self.stage).to_be_disabled()
        current=dict(prior,latest_version='2.1.0',reference_release=dict(tag='v2.1.0'),
                     version_state='current',checked_via='github_page',notice='GitHub API 暂时限流，已改用 GitHub 发布页。')
        self.js("r=>__F.check_for_update=r",current)
        self.check.click()
        expect(self.loc("#update-status")).to_contain_text('已是最新版本')
        expect(self.loc("#update-info")).to_contain_text('暂时限流')
        expect(self.loc("#update-channel")).to_contain_text('发布页')
        expect(self.loc(".up-notify")).to_be_hidden()
        expect(self.stage).to_be_disabled()

    def test_background_network_never_holds_navigation_or_game_queue(self):
        self.launch('tools','updates',dict(get_update_info=UPD,check_for_update=CHECK),
                    "__defer.check_for_update=true;")
        self.loc('[data-v2=check-update]').click()
        self.page.wait_for_function("()=>__pending.check_for_update?.length===1")
        expect(self.loc('#update-status')).to_contain_text("正在检查")
        self.js("navigate('features')")
        expect(self.loc('.launch-card').first).to_be_visible()
        self.js("r=>__pending.check_for_update.shift().resolve(r)",CHECK)
        expect(self.loc('.up-notify')).to_be_visible()
        expect(self.loc('.launch-card').first).to_be_visible()
        self.loc('.up-version').click()
        expect(self.loc('#update-status')).to_contain_text("有新版本")
        self.assertEqual(len(self.calls('check_for_update')),1)

    def test_network_or_markup_cannot_trigger_installation(self):
        response=dict(CHECK,version_state='newer',available=False,package_ready=False,
                      reference_release={'tag':'v2.2.0','notes':'- <img src=x onerror="window.injected=1">\n- 安全显示 <b>内容</b>\n- [说明](https://example.invalid)'})
        self.open_updates(UPD,response)
        expect(self.loc("[data-release-notes] img,[data-release-notes] b,[data-release-notes] a")).to_have_count(0)
        self.assertFalse(self.js("!!window.injected"))
        self.js("()=>__F.check_for_update={ok:false,error:'暂时离线'}")
        self.check.click()
        expect(self.loc('#update-status')).to_contain_text('检查失败')
        expect(self.loc('#update-info')).to_contain_text('暂时离线')
        expect(self.stage).to_be_disabled()
        expect(self.loc('button[data-v2=release-page]')).to_be_enabled()
        self.assertEqual(self.calls('stage_update')+self.calls('apply_staged_update'),[])


if __name__ == "__main__":
    unittest.main()
