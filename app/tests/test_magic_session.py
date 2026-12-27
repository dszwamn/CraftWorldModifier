"""法术参数页面的会话保护回归。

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


def main():
    fixture = fixtures()
    fixture["connection_status"] = {"connected": True, "pid": 789, "reason": "离线回归替身"}
    fixture["get_magic_items"] = {
        "ok": True,
        "state": "ready",
        "count": 1,
        "located_count": 1,
        "pid": 789,
        "world_session": "b" * 64,
        "items": [{
            "id": "magic_collect",
            "title": "收集魔法",
            "located": True,
            "record": "0x100",
            "score": 2,
            "fields": [
                {"name": "use_mana", "label": "法力", "type": "int", "value": 5,
                 "default": 5, "located": True},
                {"name": "radius", "label": "范围", "type": "int", "value": 10,
                 "default": 10, "located": True},
            ],
        }],
    }
    fixture["set_magic_value"] = dict(ok=True, verified=True, pid=789, world_session="b"*64,
                                      magic_id="magic_collect", field="use_mana", before=5, after=7)
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 760})
        page.set_default_timeout(6000)
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))
        page.goto((ROOT / "dist/index.html").as_uri() + "?page=magic")
        page.evaluate("() => CTWLive.refresh()")
        page.wait_for_selector('[data-spell-index]')
        page.locator('[data-spell-index]').first.click()
        page.wait_for_selector('[data-magic-apply]')
        page.locator('[data-magic-field="use_mana"]').fill("7")
        page.locator('[data-magic-apply]').click()
        calls = page.evaluate("() => window.__callArgs.filter(v => v.name === 'set_magic_value')")
        # The unchanged radius must not be rewritten when adjusting mana.
        assert [row["args"] for row in calls] == [dict(magic_id="magic_collect",
            field="use_mana", value=7, expected_pid=789, expected_world_session="b"*64)], calls
        page.wait_for_function("""() => document.querySelector('[data-magic-apply]')?.disabled === false""")
        page.locator('[data-magic-field="use_mana"]').fill("0")
        page.locator('[data-magic-field="radius"]').fill("4")
        page.evaluate("()=>{__F.set_magic_value.after=0; __F.set_magic_value.ok=false;}")
        page.locator('[data-magic-apply]').click()
        page.wait_for_function("""() => document.querySelector('[data-magic-apply]')?.disabled === false""")
        calls = page.evaluate("() => __callArgs.filter(v => v.name === 'set_magic_value')")
        assert [r["args"]["value"] for r in calls] == [7,0], calls
        assert all(r["args"]["field"] == "use_mana" for r in calls), calls

        read_only = copy.deepcopy(fixture)
        read_only["connection_status"]["read_only_build"] = 27408575
        page2 = browser.new_page(viewport={"width": 1280, "height": 760})
        page2.set_default_timeout(6000)
        page2.add_init_script(INIT.replace("FIXTURE", json.dumps(read_only, ensure_ascii=False)))
        page2.goto((ROOT / "dist/index.html").as_uri() + "?page=magic")
        page2.evaluate("() => CTWLive.refresh()")
        page2.wait_for_selector('[data-spell-index]')
        page2.locator('[data-spell-index]').first.click()
        assert page2.locator('[data-magic-apply]').count() == 0
        browser.close()
    print("F039 magic session checks passed")


if __name__ == "__main__":
    main()
