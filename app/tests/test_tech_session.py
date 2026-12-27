"""F035 科技树前端回归，验证整树结果的分项统计会被用户看到。"""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def exercise(browser, width, height, output):
    data = fixtures()
    data["get_tech_tree"].update(
        pid=123, world_session="b" * 64, tree_key="a" * 64
    )
    data["unlock_all_technology"] = {
        "ok": False,
        "pid": 123,
        "world_session": "b" * 64,
        "tree_key": "a" * 64,
        "tech_count": 3,
        "pending_count": 2,
        "already_done_count": 1,
        "attempted_count": 2,
        "completed_count": 2,
        "changed": 1,
        "completed": ["steel_work"],
        "already_done": ["forge_basic"],
        "failed": [{"id": "magic_core", "error": "配方未确认"}],
        "unprocessed": [],
    }
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_default_timeout(4800)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=items")
        page.evaluate("()=>navigate('items','tech')")
        page.wait_for_function(
            "() => document.querySelectorAll('.tech-tree-grid [data-tech-node]').length === 3"
        )
        page.locator('[data-v2="complete-tech"]').click()
        page.locator("[data-live-complete-tech-confirm]").click()
        page.wait_for_function(
            "() => __calls.includes('unlock_all_technology')"
        )
        text = page.locator("#toast-root").inner_text()
        assert "已完成 1 个" in text and "已跳过 1 个" in text and "1 个失败" in text, text
        assert not errors, errors
        if output:
            output.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=str(output / f"tech-{width}.png"))
        print(f"OK {width}x{height}: complete-tree counts and failure stop")
    finally:
        page.close()


def exercise_single_write_identity(browser):
    """The live node write must carry the same read snapshot back to Rust."""
    data = fixtures()
    data["get_tech_tree"].update(
        pid=123, world_session="b" * 64, tree_key="a" * 64
    )
    page = browser.new_page(viewport={"width": 1280, "height": 760})
    page.set_default_timeout(4800)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=items")
        page.evaluate("() => navigate('items','tech')")
        page.wait_for_selector('[data-tech-node="1"]')
        page.locator('[data-tech-node="1"]').click()
        page.wait_for_function(
            "() => document.querySelector('[data-v2=apply-tech-node]') && "
            "!document.querySelector('[data-v2=apply-tech-node]').disabled"
        )
        page.locator('[data-tech-state="2"]').click()
        page.locator('[data-v2="apply-tech-node"]').click()
        page.wait_for_function(
            "() => __callArgs.some(call => call.name === 'set_tech_node_state')"
        )
        request = page.evaluate(
            "() => __callArgs.find(call => call.name === 'set_tech_node_state').args"
        )
        assert request == {
            "node_id": "steel_work",
            "state": 2,
            "expected_pid": 123,
            "expected_world_session": "b" * 64,
            "expected_tree_key": "a" * 64,
        }, request
        assert not errors, errors
        print("OK single tech write: process, world and tree identity forwarded")
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    folder = parser.parse_args().output
    with sync_playwright() as playwright:
        chrome = playwright.chromium.launch(executable_path=CHROME, headless=True)
        for size in [(1100, 680), (1280, 760), (1600, 1000)]:
            exercise(chrome, *size, folder)
        exercise_single_write_identity(chrome)
        chrome.close()
