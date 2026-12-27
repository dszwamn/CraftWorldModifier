"""活动魔法门操作的会话保护回归。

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
    fixture["get_portals"].update(pid=789, world_session="o" * 64)
    return fixture


def open_portal_page(page, fixture):
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))
    page.goto((ROOT / "dist/index.html").as_uri() + "?page=magic")
    page.evaluate("() => navigate('magic','portals')")
    page.evaluate("() => CTWLive.refresh()")
    page.wait_for_selector('[data-live-portal-set="1048576"]')


def main():
    fixture = prepare()
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 760})
        page.set_default_timeout(6000)
        open_portal_page(page, fixture)

        page.locator('[data-portal-seconds="1048576"]').fill("180")
        page.locator('[data-live-portal-set="1048576"]').click()
        page.wait_for_function(
            "() => __callArgs.some(c => c.name === 'set_portal_timer')"
        )
        page.locator('[data-live-portal-add="1048576"]').click()
        page.wait_for_function("() => __callArgs.some(c => c.name === 'add_portal_time')")
        page.locator('[data-live-portal-lock="1048576"]').click()
        page.wait_for_function("() => __callArgs.some(c => c.name === 'toggle_portal_lock')")
        page.locator('[data-live-portal-close="1048576"]').click()
        page.locator('[data-live-portal-close-confirm]').click()
        page.wait_for_function("() => __callArgs.some(c => c.name === 'close_portal')")

        calls = page.evaluate(
            "() => __callArgs.filter(c => ['set_portal_timer','add_portal_time',"
            "'toggle_portal_lock','close_portal'].includes(c.name))"
        )
        assert calls[0]["args"] == {
            "object_addr": 1048576,
            "seconds": 180,
            "expected_pid": 789,
            "expected_world_session": "o" * 64,
        }, calls
        for call in calls[1:]:
            assert call["args"]["object_addr"] == 1048576
            assert call["args"]["expected_pid"] == 789
            assert call["args"]["expected_world_session"] == "o" * 64

        read_only = copy.deepcopy(fixture)
        read_only["connection_status"]["read_only_build"] = 27408575
        page2 = browser.new_page(viewport={"width": 1280, "height": 760})
        page2.set_default_timeout(6000)
        open_portal_page(page2, read_only)
        assert page2.locator('#portal-rows input, #portal-rows button').evaluate_all(
            "nodes => nodes.every(node => node.disabled)"
        )
        browser.close()
    print("F041 portal object session checks passed")


if __name__ == "__main__":
    main()
