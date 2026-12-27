"""潘多拉状态、计时和事件预设的会话保护回归。

只加载本地 dist 页面和替身 IPC，不连接游戏进程。
"""
from pathlib import Path
import copy
import json
import sys

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_live_data import CHROME, INIT, fixtures  # noqa: E402


def prepare():
    fixture = fixtures()
    fixture["connection_status"] = {"connected": True, "pid": 789, "reason": "离线回归替身"}
    fixture["get_pandora_status"].update(pid=789, world_session="d" * 64)
    return fixture


def open_pandora_page(page, fixture):
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))
    page.goto((ROOT / "dist/index.html").as_uri() + "?page=world&view=pandora")
    page.evaluate("() => CTWLive.refresh()")
    page.wait_for_selector('[data-live-pandora-apply]')
    page.wait_for_function("() => __calls.includes('get_pandora_status')")


def current_world(browser):
    fixture = prepare()
    token = "d" * 64
    fixture["connection_status"].update(build=27594712, writable=True)
    fixture["get_pandora_status"].update(
        phase="countdown", generator_serial=321, build=27594712, executed=False,
        read_only=False, chests=[], can_set_timer=True, can_set_next=True, restart_required=False,
    )
    fixture["set_pandora_spawn_timer"].update(pid=789, world_session=token, readback_ok=True)
    fixture["get_pandora_queue"]["keys"] = ["miner_luck#2", "evil_nest"]
    fixture["apply_pandora_queue_head"] = dict(ok=True, queue=["evil_nest"], restart_required=False,
        pid=789, world_session="e"*64, target_key="miner_luck#2", generator_serial=322)
    page = browser.new_page(viewport={"width": 1280, "height": 760})
    page.set_default_timeout(6500)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    open_pandora_page(page, fixture)
    loc = page.locator
    def calls(command):
        return page.evaluate("(n)=>__callArgs.filter(c=>c.name===n).map(c=>c.args)", command)
    def wait_for(selector):
        page.wait_for_function("s=>!!document.querySelector(s)", arg=selector)
    def refresh(**fields):
        page.evaluate("v=>Object.assign(__F.get_pandora_status,v)", fields)
        wait_for("[data-live-pandora-refresh]:enabled")
        page.evaluate("()=>document.querySelector('[data-live-pandora-refresh]').click()")
        wait_for("[data-live-pandora-refresh]:enabled")
    def accept_once():
        loc("[data-live-pandora-confirm]").evaluate("b=>{b.click(); b.click()}")
        page.wait_for_function("()=>!document.querySelector('[data-live-pandora-confirm]')")

    wait_for("[data-live-pandora-apply]:enabled")
    assert "无需重启" in loc("#pandora-timer-hint").inner_text()
    loc("#pandora-seconds").fill("60")
    loc("[data-live-pandora-apply]").evaluate("b=>{b.click();b.click()}")
    wait_for("[data-live-pandora-apply]:enabled")
    assert calls("set_pandora_spawn_timer") == [
        dict(seconds=60, expected_pid=789, expected_world_session=token)]
    loc('[data-live-pandora-event="miner_luck#2"]').click()
    wait_for("[data-live-pandora-force]:enabled")
    loc("[data-live-pandora-force]").click()
    assert "无需重启" in loc(".dialog").inner_text()
    # While the confirmation is open a replacement generator must invalidate it.
    refresh(generator_serial=322)
    assert loc("#pandora-seconds").input_value() == ""
    accept_once()
    assert not calls("force_pandora_event")
    wait_for("[data-live-pandora-force]:enabled")
    loc("[data-live-pandora-force]").click()
    refresh(world_session="e"*64)
    accept_once()
    assert not calls("force_pandora_event")

    loc("[data-live-pandora-force]").click()
    page.evaluate("""()=>{
       __F.get_pandora_override_status={ok:true,state:'active',target_key:'miner_luck#2'};
       __F.force_pandora_event={ok:true,pid:789,world_session:'e'.repeat(64),generator_serial:322,
          restart_required:false,target_key:'miner_luck#2'};
    }""")
    accept_once()
    wait_for("[data-live-pandora-restore]:enabled")
    assert calls("force_pandora_event") == [
        dict(event_key="miner_luck#2", expected_pid=789, expected_world_session="e"*64,
             expected_round=dict(generator=322,seconds=123.5))]
    assert "miner_luck#2" in loc("#pandora-override-status").inner_text()
    assert loc("[data-live-pandora-force]").is_disabled()
    loc("[data-live-pandora-restore]").click()
    assert "不改变当前盒子" in loc(".dialog").inner_text()
    page.evaluate("""()=>{
        __F.get_pandora_override_status={ok:true,state:'ready'};
        __F.restore_pandora_events={ok:true,restart_required:false};
    }""")
    accept_once()
    wait_for("[data-live-pandora-force]:enabled")
    assert calls("restore_pandora_events") == [{}]

    refresh(phase="chest", chest_count=1, chest_exists=True, can_set_timer=False, can_set_next=False,
            chests=[dict(serial=909,col=139,row=51,opening=False)])
    assert "139, 51" in loc("#pandora-status").inner_text()
    assert loc("[data-pandora-locate]").is_visible()
    for s in ["[data-live-pandora-apply]", "[data-live-pandora-force]", '[data-pq="dispatch"]']:
        assert loc(s).is_disabled()
    # A new countdown is picked up by the same page without a manual refresh.
    page.evaluate("""()=>Object.assign(__F.get_pandora_status,{
      phase:'countdown',chest_count:0,chest_exists:false,chests:[],can_set_timer:true,can_set_next:true,
      countdown_seconds:77.5
    })""")
    wait_for('[data-pq="dispatch"]:enabled')
    assert "77.5" in loc("#pandora-status").inner_text()
    assert loc("[data-pandora-locate]").is_hidden()
    page.evaluate("()=>document.querySelector('#pandora-plan').open=true")
    loc('[data-pq="dispatch"]').click()
    accept_once()
    assert calls("apply_pandora_queue_head") == [
        dict(expected=["miner_luck#2","evil_nest"], event_key="miner_luck#2",
             expected_pid=789, expected_world_session="e"*64,
             expected_round=dict(generator=322, seconds=77.5))]
    assert "1 项" in loc("#pandora-plan-size").inner_text()
    refresh(phase="spawning", countdown_seconds=0, can_set_timer=False, can_set_next=False)
    assert loc("[data-live-pandora-apply]").is_disabled()
    assert loc("[data-live-pandora-force]").is_disabled()
    refresh(phase="countdown", countdown_seconds=70, can_set_timer=True, can_set_next=True, build=999)
    assert loc("[data-live-pandora-apply]").is_disabled()
    assert loc("[data-live-pandora-force]").is_disabled()
    refresh(build=27594712)
    wait_for("[data-live-pandora-apply]:enabled")
    page.evaluate("()=>navigate('world','multipliers')")
    page.wait_for_function("()=>!document.querySelector('#pandora-list')")
    prior = len(calls("get_pandora_status"))
    page.wait_for_timeout(1500)
    assert len(calls("get_pandora_status")) == prior
    assert not errors, errors
    page.close()
    print("Steam 27594712 countdown, generator, world, preset, restore, box, queue and poll passed")


def main():
    fixture = prepare()
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 760})
        page.set_default_timeout(7000)
        open_pandora_page(page, fixture)
        page.locator("#pandora-seconds").fill("60")
        page.locator('[data-live-pandora-apply]').click()
        page.wait_for_function(
            "() => __callArgs.some(c => c.name === 'set_pandora_spawn_timer')"
        )
        timer = page.evaluate(
            "() => __callArgs.filter(c => c.name === 'set_pandora_spawn_timer').at(-1).args"
        )
        assert timer == {
            "seconds": 60,
            "expected_pid": 789,
            "expected_world_session": "d" * 64,
        }, timer

        page.wait_for_selector('[data-live-pandora-event]')
        page.locator('[data-live-pandora-event]').first.click()
        page.wait_for_function("() => !document.querySelector('[data-live-pandora-force]').disabled")
        page.locator('[data-live-pandora-force]').click()
        page.locator('[data-live-pandora-confirm]').click()
        page.wait_for_function("() => __callArgs.some(c => c.name === 'force_pandora_event')")
        force = page.evaluate(
            "() => __callArgs.filter(c => c.name === 'force_pandora_event').at(-1).args"
        )
        assert force["expected_pid"] == 789
        assert force["expected_world_session"] == "d" * 64

        read_only = copy.deepcopy(fixture)
        read_only["connection_status"]["read_only_build"] = 27408575
        page2 = browser.new_page(viewport={"width": 1280, "height": 760})
        page2.set_default_timeout(7000)
        open_pandora_page(page2, read_only)
        assert page2.locator('[data-live-pandora-apply]').is_disabled()
        assert page2.locator('[data-live-pandora-force]').is_disabled()
        current_world(browser)
        browser.close()
    print("F049 pandora session checks passed")


if __name__ == "__main__":
    main()
