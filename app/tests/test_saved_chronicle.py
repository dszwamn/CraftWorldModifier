"""Check the event history from both entry points, with no game connection."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def replay(browser, width, height, out):
    f = fixtures()
    f["connection_status"] = {"connected": False}
    f["get_world_diagnostics"] = dict(ok=True, tasks=dict(game_root="示例", definitions=[], errors=[]))
    catalog = f["get_save_manager_catalog"]["slots"]
    s = catalog[0]
    file = s["files"][0]
    s["files"].append(dict(file, name="game2.sav"))
    catalog.append(dict(s, profile="y", files=[file]))
    source = dict(profile="x", slot=s["slot"], file=file["name"], sha256="a"*64,
                  size=file["size"], modified_ms=file["modified_ms"])
    types = [dict(id=i, title=t, standard=g != "pandora", group=g, keys=k) for i, t, g, k in [
        ("monster_wave_good", "波次记录 · 良好", "waves", []), ("dwarf_new", "矮人到达", "people", []),
        ("miner_luck", "<em>好运</em>", "pandora", ["miner_luck", "miner_luck#2"])]]
    wave = dict(id=types[0]["id"], day=2, standard=True, variant=0, name_index=None, female=None)
    resident = dict(wave, id="dwarf_new", day=3, name_index=1, female=False)
    event = dict(wave, id="miner_luck", day=4, standard=False, variant=1)
    current = dict(day=4, sha256=source["sha256"], residents=1, roster_matches=True,
                   rows=[wave]*102+[resident, event])
    old = dict(current, sha256="b"*64, residents=2, roster_matches=False, rows=[wave]*102+[event])
    report = dict(source=source, ok=True, read_only=True, live=False, same_world_confirmed=False,
                  types=types, names=[dict(index=1, female=False, name="阿尔")], current=current,
                  backup=old, common=102, reason=None)
    f["read_saved_chronicle"] = report
    page = browser.new_page(viewport=dict(width=width, height=height))
    page.set_default_timeout(5500)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    loc = page.locator

    def read():
        loc("#sc-read").click()
        loc("#sc-read:enabled").wait_for()

    def update(v):
        page.evaluate("v=>__F.read_saved_chronicle=v", v)

    def fit():
        assert page.evaluate("""()=>[...document.querySelectorAll('.dialog,#saved-chronicle,.sc-tools,.sc-tools .btn')]
            .every(n=>n.scrollWidth<=n.clientWidth+1 && n.scrollHeight<=n.clientHeight+1 &&
                n.getBoundingClientRect().bottom<=innerHeight+1)""")

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=saves")
        page.evaluate("async()=>{navigate('saves');await CTWLive.refresh()}")
        page.click('[data-live-slot="0"]')
        page.click('[data-chronicle-log="slot"]')
        loc("#sc-world:enabled").wait_for()
        assert loc("#sc-world").input_value() == "1" and loc("#sc-world option").count() == 4
        assert loc("#sc-body").is_hidden() and not page.evaluate("__calls.includes('read_saved_chronicle')")
        read()
        assert loc("[data-sc-row]").count() == 50 and "共 104 条" in loc("#sc-count").inner_text()
        assert "miner_luck#2" in loc("#sc-list").inner_text() and not loc("#sc-list em").count()
        assert "收支吻合" in loc("#sc-note").inner_text()
        assert page.evaluate("__callArgs.filter(c=>c.name==='read_saved_chronicle').at(-1).args.world") == {
            k: v for k, v in source.items() if k != "sha256"}
        fit()
        if out:
            page.screenshot(path=str(out/f"saved-chronicle-{width}.png"))
        loc("#sc-next").click()
        loc("#sc-next").click()
        assert loc("[data-sc-row]").count() == 4 and loc("#sc-next").is_disabled()
        loc("#sc-order").click()
        assert loc("[data-sc-row]").first.get_attribute("data-sc-row") == "1"
        for key, n in [("waves", 102), ("people", 1), ("pandora", 1), ("other", 0)]:
            loc("#sc-kind").select_option(key)
            assert f"共 {n} 条" in loc("#sc-count").inner_text()
        loc("#sc-kind").select_option("")
        for text, index in [("#10", 10), ("阿尔", 103), ("miner_luck#2", 104), ("第3天", 103)]:
            loc("#sc-find").fill(text)
            assert loc("[data-sc-row]").count() == 1 and loc(f'[data-sc-row="{index}"]').count()
        loc("#sc-find").fill("")
        loc("#sc-view").select_option("backup")
        assert "有差异" in loc("#sc-note").inner_text()
        loc("#sc-view").select_option("changes")
        assert loc("[data-sc-row]").count() == 3 and loc('[data-sc-row="103"]').count() == 2
        fit()
        loc("#sc-world").select_option("2")
        assert loc("#sc-body").is_hidden() and not loc("[data-sc-row]").count()
        read()
        assert loc("#sc-body").is_hidden() and loc("#sc-status.gold").count()
        single = dict(report, backup=None, common=None, reason="没有可核对的备份",
                      source=dict(source, file="game2.sav"))
        update(single)
        read()
        assert loc("#sc-body").is_visible() and "仅显示当前" in loc("#sc-status").inner_text()
        assert loc("#sc-view option:disabled").count() == 2
        fit()
        loc("#sc-world").select_option("1")
        for key, val in [("live", True), ("read_only", False), ("common", 103), ("same_world_confirmed", True),
                         ("names", []), ("types", types[:2]), ("source", dict(source, profile="y")),
                         ("current", dict(current, rows=[resident, wave])), ("current", dict(current, sha256="c"*64))]:
            update(dict(report, **{key: val}))
            read()
            assert loc("#sc-body").is_hidden() and not loc("[data-sc-row]").count(), key
        page.evaluate("__defer.read_saved_chronicle=true")
        loc("#sc-read").click()
        page.wait_for_function("__pending.read_saved_chronicle?.length===1")
        page.evaluate("""()=>{const s=document.querySelector('#sc-world');s.value='3';s.dispatchEvent(new Event('change'));
           __pending.read_saved_chronicle.shift().resolve(__F.read_saved_chronicle);__defer.read_saved_chronicle=false;}""")
        assert loc("#sc-body").is_hidden() and "切换" in loc("#sc-status").inner_text()
        update(dict(report, source=dict(source, profile="y")))
        read()
        assert loc("#sc-body").is_visible()
        loc("#sc-refresh").click()
        assert loc("#sc-body").is_hidden() and loc("#sc-world").input_value() == "3"
        page.click('[data-action="close-dialog"]')
        page.evaluate("()=>navigate('tools','data')")
        page.click("#main [data-world-diag]")
        page.click('[data-chronicle-log="definitions"]')
        loc("#sc-world:enabled").wait_for()
        assert loc("#sc-read").is_disabled() and not loc("#sc-world").input_value()
        loc("#sc-back").click()
        loc("#quest-browser").wait_for()
        assert not errors and not loc("#saved-chronicle").count(), errors
        assert not page.evaluate("""__calls.some(k=>['create_slot_session','change_slot_session','get_live_quest_log',
            'review_saved_arrival','get_save_quest_log'].includes(k))""")
        print("OK", width, height, "104 rows, repeats, both tails, ambiguous IDs, no backup, stale replies, two entries")
    except Exception:
        if out:
            page.screenshot(path=str(out/f"saved-chronicle-failure-{width}.png"))
        print(errors, loc("#sc-status,#sc-note").all_text_contents())
        raise
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    folder = parser.parse_args().output
    if folder:
        folder.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        chrome = pw.chromium.launch(executable_path=CHROME, headless=True)
        for size in [(1100, 680), (1280, 760), (1600, 1000)]:
            replay(chrome, *size, folder)
        chrome.close()
