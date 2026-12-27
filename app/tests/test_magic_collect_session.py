"""收集魔法入口的会话保护回归。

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
    fixture["get_magic_items"].update(pid=789, world_session="m" * 64)
    return fixture


def open_magic_page(page, fixture):
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))
    page.goto((ROOT / "dist/index.html").as_uri() + "?page=magic")
    page.evaluate("() => CTWLive.refresh()")
    page.wait_for_selector('[data-live-magic-collect-open]')


def main():
    fixture = prepare()
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 760})
        page.set_default_timeout(6000)
        open_magic_page(page, fixture)
        page.locator('[data-live-magic-collect-open]').click()
        page.locator("#magic-collect-col").fill("12")
        page.locator("#magic-collect-row").fill("8")
        page.locator('[data-live-magic-collect-run]').click()
        page.wait_for_function("() => __callArgs.some(c => c.name === 'cast_magic_collect')")
        page.locator('[data-live-magic-collect-full]').click()
        page.wait_for_function(
            "() => __callArgs.some(c => c.name === 'cast_magic_collect_full_map')"
        )
        calls = page.evaluate(
            "() => __callArgs.filter(c => ['cast_magic_collect','cast_magic_collect_full_map']"
            ".includes(c.name))"
        )
        assert calls[0]["args"] == {
            "col": 12,
            "row": 8,
            "expected_pid": 789,
            "expected_world_session": "m" * 64,
        }, calls
        assert calls[1]["args"] == {
            "expected_pid": 789,
            "expected_world_session": "m" * 64,
        }, calls

        read_only = copy.deepcopy(fixture)
        read_only["connection_status"]["read_only_build"] = 27408575
        page2 = browser.new_page(viewport={"width": 1280, "height": 760})
        page2.set_default_timeout(6000)
        open_magic_page(page2, read_only)
        assert page2.locator(
            '[data-live-magic-collect-open],[data-live-magic-collect-full]'
        ).evaluate_all("nodes => nodes.every(node => node.disabled)")
        browser.close()
    print("F042 magic collect session checks passed")


if __name__ == "__main__":
    main()
