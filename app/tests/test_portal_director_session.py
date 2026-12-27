"""红门状态、倒计时和整场操作的会话保护回归。"""
from pathlib import Path
import json
import sys

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_live_data import CHROME, INIT, fixtures  # noqa: E402


def prepare():
    fixture = fixtures()
    fixture["connection_status"] = {
        "connected": True,
        "pid": 789,
        "read_only_build": 27408575,
        "reason": "离线回归替身",
    }
    fixture["get_monster_portal_event_state"] = {
        "ok": True,
        "read_only": True,
        "pid": 789,
        "world_session": "b" * 64,
        "state": "进行中",
        "verification": "已读取",
        "detail": {
            "enabled": 1,
            "state": 1,
            "portal_count": 2,
            "countdown": 252.5,
            "signature": "world-r",
            "wave_count": 4,
            "manager": "0x700000",
        },
    }
    fixture["get_wave_countdown_state"] = {
        "ok": True,
        "pid": 789,
        "world_session": "b" * 64,
        "read_only": True,
        "countdown_seconds": 252.5,
        "wave_entities": 4,
        "manager": "0x700000",
    }
    return fixture


def editable_director(width=24, height=16):
    fixture = prepare()
    fixture["connection_status"].pop("read_only_build")
    fixture["connection_status"].update(build=27594712, writable=True)
    wave = fixture["get_monster_portal_event_state"]
    wave["state"] = "等待下一波"
    wave["detail"].update(build=27594712, state=0, portal_count=0, wave_count=0,
                          spawn_tasks=0, signature="terrain-r", sites=[])
    fixture["get_wave_countdown_state"].update(wave_entities=0)
    fixture["write_timer"] = dict(ok=True)
    fixture["end_current_monster_portal_event"] = dict(ok=True)
    world = dict(ok=True, pid=789, signature="terrain-r", world_session="b" * 64)
    ground = height * 3 // 4
    cells = width * height
    fixture["get_portal_director_grid_map"] = dict(
        world, width=width, height=height, grid_width=width, grid_height=height,
        rows=["0" * width] * ground + ["1" * width] * (height - ground),
        surface_rows=[ground - 1] * width, surface_water=[0] * width, phase="夜晚",
    )
    fixture["map_scan"] = dict(
        world, width=width, height=height, cells=cells, front=[65535] * cells,
        w2=[65535] * (width * ground) + [0] * (cells - width * ground),
        water=[0] * cells, bg=[0] * cells, explored=[1] * cells,
    )
    fixture["map_block_catalog"] = dict(world, blocks=[
        dict(id=0, name="dirt", title="泥土", simple=True, group="earth"),
        dict(id=1, name="gold", title="金矿", simple=True, group="ore"),
    ])
    return fixture


def open_director(page, fixture):
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))
    page.goto((ROOT / "dist/index.html").as_uri() + "?page=world&view=director")
    page.evaluate("() => CTWLive.refresh()")
    page.wait_for_selector('[data-v2="wave-time"]', state="attached")
    page.wait_for_function("() => __calls.includes('get_monster_portal_event_state')")


def check_minute_second_input(page):
    open_director(page, editable_director())
    launch = page.locator('[data-v2="wave-time"]')
    minutes = page.locator("#wave-time-minutes")
    seconds = page.locator("#wave-time-seconds")
    apply = page.locator("[data-live-wave-time]")
    writes = lambda: page.evaluate("__callArgs.filter(c=>c.name==='write_timer').map(c=>c.args)")
    launch.click()
    assert (minutes.input_value(), seconds.input_value()) == ("4", "13")
    for m, s in [("", "30"), ("3", ""), (" 2", "0"), ("1e2", "5"), ("0", "1.0"),
                 ("0", "-1"), ("+1", "0"), ("0", "60"), ("1440", "1"), ("1441", "0")]:
        minutes.fill(m)
        seconds.fill(s)
        assert apply.is_disabled(), (m, s)
        assert page.locator("#director-time-feedback").get_attribute("data-invalid") is not None
    assert not writes()
    for i, (m, s, expected) in enumerate([("02", "09", 129), ("0", "0", 0), ("1440", "0", 86400)]):
        if i:
            # The event value has changed since the last view was painted.
            page.evaluate("__F.get_monster_portal_event_state.detail.countdown=59.5")
            launch.click()
            assert (minutes.input_value(), seconds.input_value()) == ("1", "0")
        minutes.fill(m)
        seconds.fill(s)
        assert apply.is_enabled()
        apply.evaluate("b=>{b.click();b.click()}")
        apply.wait_for(state="detached")
        assert len(writes()) == i + 1
        assert writes()[-1] == dict(seconds=expected, expected_pid=789, expected_world_session="b" * 64)
    before = writes()
    for change in [dict(timer_lock=dict(enabled=True)), dict(timer_lock=dict(pending=True)),
                   dict(world_session="c" * 64)]:
        launch.click()
        apply.wait_for()
        apply.evaluate("(b,v)=>{Object.assign(__F.get_monster_portal_event_state,v);b.click()}", change)
        page.wait_for_function("()=>document.querySelector('#director-time-feedback')?.hasAttribute('data-invalid')")
        assert apply.is_disabled() and writes() == before
        page.locator('[data-action="close-dialog"]').click()
        page.evaluate("""()=>{Object.assign(__F.get_monster_portal_event_state,
          {timer_lock:{enabled:false,pending:false},world_session:'b'.repeat(64)});return CTWLive.refresh()}""")
    assert not page.evaluate("__calls.includes('set_timer_lock')")


def main():
    fixture = prepare()
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(offline=True, viewport={"width": 1280, "height": 760})
        page.set_default_timeout(7000)
        open_director(page, fixture)
        assert page.locator('[data-v2="wave-time"]').is_disabled()
        assert page.locator('[data-v2="wave-plus"]').is_disabled()
        assert page.locator('[data-v2="generate-director"]').is_disabled()
        page.close()
        timer_page = browser.new_page(offline=True, viewport={"width": 1280, "height": 760})
        timer_page.set_default_timeout(7000)
        check_minute_second_input(timer_page)
        timer_page.close()

        editable = editable_director()
        page2 = browser.new_page(offline=True, viewport={"width": 1280, "height": 760})
        page2.set_default_timeout(7000)
        open_director(page2, editable)
        page2.evaluate("""() => {
          __defer.spawn_monster_portal=true;
          __F.spawn_monster_portal = {ok:true,confirmed:true,count:1,points:[[4,11]],
            points_confirmed:true,world_session:'b'.repeat(64),signature:'terrain-r',duration_readback:60};
        }""")
        page2.locator("#director-strategy").select_option("手动选点")
        page2.locator("#director-manual").fill("4, 11")
        page2.locator("#director-duration").fill("60")
        page2.locator('[data-v2="preview-director"]').click()
        page2.wait_for_selector("#director-canvas")
        generate = page2.locator('[data-v2="generate-director"]')
        generate.click()
        assert "(4, 11)" in page2.locator(".director-confirm-list").inner_text()
        assert "60" in page2.locator(".dialog").inner_text()
        page2.locator("[data-live-director-cancel]").click()
        assert not page2.evaluate("__calls.includes('spawn_monster_portal')")
        generate.click()
        page2.locator("[data-live-director-confirm]").evaluate("b=>{b.click();b.click()}")
        page2.wait_for_function("()=>__pending.spawn_monster_portal?.length===1")
        assert generate.is_disabled()
        page2.evaluate("""()=>{
          const w=__F.get_monster_portal_event_state;
          w.state="进行中";
          Object.assign(w.detail,{state:1,portal_count:1,sites:[{col:4,row:11,pending:0}]});
          __pending.spawn_monster_portal.shift().resolve(__F.spawn_monster_portal);
        }""")
        assert page2.evaluate("__calls.filter(name=>name==='spawn_monster_portal').length") == 1
        spawned = page2.evaluate(
            "() => __callArgs.filter(c => c.name === 'spawn_monster_portal').at(-1).args"
        )
        assert spawned["expected_pid"] == 789
        assert spawned["expected_world_session"] == "b" * 64
        assert spawned["expected_signature"] == "terrain-r"
        assert spawned["points"] == [[4,11]] and spawned["duration"] == 60
        page2.wait_for_function("()=>document.querySelector('#director-event-state')?.textContent==='进行中'")
        assert page2.locator('[data-v2="generate-director"]').is_disabled()

        page2.locator('[data-v2="wave-plus"]').evaluate("el=>{el.click();el.click()}")
        page2.wait_for_function("() => __callArgs.some(c => c.name === 'write_timer')")
        timer = page2.evaluate(
            "() => __callArgs.filter(c => c.name === 'write_timer').at(-1).args"
        )
        assert page2.evaluate("()=>__calls.filter(c=>c==='write_timer').length") == 1
        assert timer == {
            "seconds": 282.5,
            "expected_pid": 789,
            "expected_world_session": "b" * 64,
        }, timer

        page2.locator('[data-v2="end-wave"]').click()
        page2.locator('[data-live-end-wave-confirm]').click()
        page2.wait_for_function(
            "() => __callArgs.some(c => c.name === 'end_current_monster_portal_event')"
        )
        ended = page2.evaluate(
            "() => __callArgs.filter(c => c.name === 'end_current_monster_portal_event').at(-1).args"
        )
        assert ended == {
            "expected_pid": 789,
            "expected_world_session": "b" * 64,
        }, ended
        browser.close()
    print("F050 portal director session checks passed")


if __name__ == "__main__":
    main()
