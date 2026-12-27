"""The retired offline rule dialog must not replace live controls or touch saves."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def run(browser, width, height, output):
    f = fixtures()
    f["connection_status"].update(build=27408575, read_only_build=27408575, writable=False)
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    errors = []
    page.on("pageerror", lambda exc: errors.append(str(exc)))
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    page.set_default_timeout(6000)
    retired = ["rule_trial_catalog", "run_rule_trial", "preview_save_rules", "preview_game_speed",
               "preview_backpack_capacity", "replay_timer_readings", "compare_shop_copy_budget"]
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=basics")
        page.wait_for_function("()=>!!window.CTWLive && !!window.navigate")
        assert page.evaluate("typeof window.CTWRuleTrial==='undefined' && typeof window.CTWRuleSaves==='undefined'")
        for name, view in [("basics", "rules"), ("world", ""), ("creatures", "pets"),
                           ("world", "rates"), ("basics", "")]:
            page.evaluate("async a=>{navigate(...a);await CTWLive.refresh()}", [name, view])
            assert not page.locator("[data-rule-trial],[data-trial],#rt-group,#rt-save,#rs-use,#rs-export").count()
            assert "试算" not in page.locator("#main").inner_text()
            if name != "basics":
                continue
            assert not page.locator('.secondary-nav [data-view="rules"]').count()
            assert page.locator(".inline-lock .switch").count() == 8
            assert page.locator("#v2-gold-direct-target" if view else "#gold-target").count() == 1
            assert page.locator("#live-xp-balance" if view else "[data-xp-detail]").count() == 1
            clipped = page.evaluate("""()=>Array.from(document.querySelectorAll('.inline-lock .switch'))
               .filter(n=>{const b=n.getBoundingClientRect();return b.width<1 || b.x<0 || b.right>innerWidth+1})
               .map(n=>n.getAttribute('aria-label'))""")
            assert not clipped, clipped
            if output:
                page.screenshot(path=str(output/f"inline-{view or 'basics'}-{width}.png"))
        forbidden = retired + ["plan_save_basics", "export_save_project", "set_timer_lock",
                               "set_vital_lock", "toggle_gold_lock", "toggle_mana_lock"]
        assert not page.evaluate("keys=>__calls.filter(k=>keys.includes(k))", forbidden)
        assert not errors, errors
        print("OK", width, height, "old and new routes, eight inline locks, no retired controls or save actions")
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    out = parser.parse_args().output
    if out:
        out.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        chrome = pw.chromium.launch(executable_path=CHROME, headless=True)
        for w, h in [(1100, 680), (1280, 760), (1600, 1000)]:
            run(chrome, w, h, out)
        chrome.close()
