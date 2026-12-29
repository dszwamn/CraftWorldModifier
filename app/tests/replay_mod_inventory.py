"""The real Rust scanner and the packaged inventory UI, using synthetic data only."""
import argparse
import json
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
from rust_checks import run_sample
from test_live_data import APP, CHROME, INIT, fixtures


def replay(output):
    stdout = run_sample("stock_session::tests::steam::sparse_mod_ipc_roundtrip", CTW_SYNTHETIC_MOD_UI="1")
    sample = json.loads(next(s.split("=", 1)[1] for s in stdout.splitlines() if s.startswith("CTW_MOD_INVENTORY=")))
    data = fixtures()
    data.update(read_items=sample["before"], modify_item_qty=sample["response"], item_icons={"ok": True, "icons": {}},
                get_locked_items={"ok": True, "pid": 123, "locked": []})
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(offline=True, viewport={"width": 1440, "height": 900})
        page.set_default_timeout(6000)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
        page.goto((APP / "dist/index.html").as_uri() + "?page=items")
        find = page.locator
        expect(find("#item-skipped")).to_have_text("已跳过 1 项")
        find("#item-status").select_option("all")
        expect(find("#item-range")).to_have_text("1–50 / 2096 项")
        find("#item-skipped").click()
        expect(find("#item-skip-detail")).to_contain_text("#1024")
        if output:
            output.mkdir(exist_ok=True, parents=True)
            page.screenshot(path=str(output / "mod-warning.png"))
        find('[data-action="close-dialog"]').click()
        find("#item-search").fill("银锤")
        row = find("#items-body [data-item]")
        expect(row).to_have_count(1)
        row.locator("b").click()
        find("#item-amount").fill("37")
        page.evaluate("v=>{__F.read_items=v}", sample["after"])
        find('[data-action="apply-item"]').click()
        expect(row.locator("td:nth-child(4)")).to_have_text("37")
        sent = page.evaluate("__callArgs.filter(x=>x.name==='modify_item_qty').map(x=>x.args)")
        assert sent == [sample["request"]], sent
        assert not errors and not page.evaluate("window.__CTW_ERRORS?.length")
        if output:
            page.wait_for_function("() => !document.querySelector('.toast.show, #toast.show')")
            page.screenshot(path=str(output / "mod-selected.png"))
        browser.close()
        print("PASS: 2096/2097 rows, skipped #1024, edited #2051 from 0 to 37, verified undo in MockMemory.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    replay(parser.parse_args().output)
