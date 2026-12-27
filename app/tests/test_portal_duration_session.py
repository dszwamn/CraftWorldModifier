"""魔法门持续时间倍率的会话保护回归。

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
    for name in ("get_portals", "get_magic_items", "get_magic_portal_duration_multiplier",
                 "set_magic_portal_duration_multiplier"):
        fixture[name].update(pid=789, world_session="b" * 64)
    fixture["set_magic_portal_duration_multiplier"].update(value=2.5)
    return fixture


def open_portal_page(page, fixture):
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))
    page.goto((ROOT / "dist/index.html").as_uri() + "?page=magic")
    page.evaluate("() => navigate('magic','portals')")
    page.evaluate("() => CTWLive.refresh()")
    page.wait_for_selector("#portal-multiplier")
    page.wait_for_timeout(700)
    page.evaluate("() => CTWLive.refresh()")
    page.wait_for_function(
        "() => window.__calls.includes('get_magic_portal_duration_multiplier')"
    )
    page.wait_for_function(
        "() => document.querySelector('[data-v2=apply-portal-multiplier]') && "
        "!document.querySelector('[data-v2=apply-portal-multiplier]').hidden"
    )


def main():
    fixture = prepare()
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 760})
        page.set_default_timeout(6000)
        open_portal_page(page, fixture)
        page.locator("#portal-multiplier").fill("2.5")
        page.locator('[data-v2="apply-portal-multiplier"]').click()
        calls = page.evaluate(
            "() => window.__callArgs.filter(v => v.name === 'set_magic_portal_duration_multiplier')"
        )
        assert calls[-1]["args"] == {
            "value": 2.5,
            "enabled": True,
            "expected_pid": 789,
            "expected_world_session": "b" * 64,
        }, calls

        page.wait_for_function("""() => document.querySelector('[data-live-portal-duration]').textContent.includes('×2.5')""")
        page.locator('[data-portal-multiplier="1"]').click()
        page.evaluate("()=>{Object.assign(__F.set_magic_portal_duration_multiplier,{value:1,enabled:false})}")
        page.locator('[data-v2="apply-portal-multiplier"]').click()
        page.wait_for_function("""() => document.querySelector('[data-live-portal-duration]').textContent.includes('未启用')""")
        reset = page.evaluate("() => __callArgs.filter(r=>r.name==='set_magic_portal_duration_multiplier').at(-1).args")
        assert reset == dict(expected_pid=789, expected_world_session="b"*64, value=1, enabled=False)
        read_only = copy.deepcopy(fixture)
        read_only["connection_status"]["read_only_build"] = 27408575
        page2 = browser.new_page(viewport={"width": 1280, "height": 760})
        page2.set_default_timeout(6000)
        page2.add_init_script(INIT.replace("FIXTURE", json.dumps(read_only, ensure_ascii=False)))
        page2.goto((ROOT / "dist/index.html").as_uri() + "?page=magic")
        page2.evaluate("() => navigate('magic','portals')")
        page2.evaluate("() => CTWLive.refresh()")
        page2.wait_for_selector("#portal-multiplier")
        page2.wait_for_timeout(700)
        page2.evaluate("() => CTWLive.refresh()")
        page2.wait_for_function(
            "() => document.querySelector('#portal-copy-duration') && "
            "!document.querySelector('#portal-copy-duration').hidden"
        )
        assert page2.locator('[data-v2="apply-portal-multiplier"]').is_hidden()
        assert page2.locator("#portal-copy-duration").is_visible()
        browser.close()
    print("F040 portal duration session checks passed")


if __name__ == "__main__":
    main()
