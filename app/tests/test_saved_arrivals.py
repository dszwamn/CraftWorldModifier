"""Drive the offline new-resident comparison, including ambiguous names."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def replay(browser, w, h, out):
    f = fixtures()
    f["connection_status"] = {"connected": False}
    f["get_dwarf_spawn_options"] = dict(ok=True, catalog_only=True, source="embedded",
        names=dict(male=[dict(index=i, name="同名") for i in range(2)], female=[dict(index=0, name="风铃")]),
        skills=[dict(id=k, name=n) for k, n in [("miner", "采矿"), ("swordsman", "剑术"), ("carpenter", "木工")]])
    skills = [dict(id=k, value=n) for k, n in [("miner", 12.5), ("swordsman", 0), ("carpenter", 10)]]
    candidate = dict(name="同名", index=1, gender="男", skills=skills)
    rows = [dict(serial=i+123, name_key=str(i)*64, name="同名", index=i, gender="男", same_name=2,
                 exact=i == 1, custom=False, arrival_days=[3, 3, 9] if i else [], skills=[
                    dict(id=s["id"], target=s["value"], actual=a, changed=a != s["value"])
                    for s, a in zip(skills, (2.5, None, 10))]) for i in range(2)]
    source = dict(profile="x", slot="slot2", file="game1.sav", sha256="a"*64)
    record = dict(ok=True, applied=False, read_only=True, live=False, same_world_confirmed=False,
                  before=4, after=5, common=2, left=1, conflicts=1, source=source,
                  rows=rows, candidate=candidate, backup_sha256="b"*64, stamp="d"*64, selection=None)
    f["review_saved_arrival"] = record
    page = browser.new_page(viewport=dict(width=w, height=h))
    page.set_default_timeout(6000)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    l = page.locator

    def check():
        l("#an-read").click()
        l("#an-read:enabled").wait_for()

    def reset():
        page.evaluate("v=>__F.review_saved_arrival=v", record)

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=creatures")
        page.evaluate("async()=>{navigate('creatures');await CTWLive.refresh()}")
        l("[data-dwarf-catalog]").click()
        l("#arrival-open").click()
        assert not l("#ar-plan").is_visible() and not l("#ar-compare").is_visible()
        l("#ar-name").select_option("1")
        for i, s in enumerate(skills):
            l(f"#ar-key{i}").select_option(s["id"])
            l(f"#ar-value{i}").fill(str(s["value"]))
        l("#ar-files").click()
        l("#an-world").select_option("0")
        assert not page.evaluate("__calls.includes('review_saved_arrival')")
        check()
        assert l("[data-an-pick]").count() == 2, l("#an-list").inner_text()
        assert l("#an-use").is_disabled() and "同号资料不同 1" in l("#an-list").inner_text()
        for i in (0, 1):
            l(f'[data-an-pick="{i}"]').click()
            assert l("#an-use").is_disabled() and not l("[data-an-skill]:checked").count()
            assert ("符合方案" in l("#an-detail").inner_text()) == (i == 1)
            assert ("最近在第 9 天" in l("#an-detail").inner_text()) == (i == 1)
            assert l('[data-an-skill="2"]').is_disabled()
            l('[data-an-skill="1"]').check()
            assert l("#an-use").is_enabled()
        if out:
            page.screenshot(path=str(out/f"saved-arrivals-{w}.png"))
        assert page.evaluate("""()=>[...document.querySelectorAll('.dialog,#arrival-files,#an-detail,.an-line,.dialog .btn')]
            .every(e=>e.scrollWidth<=e.clientWidth+1 && e.scrollHeight<=e.clientHeight+1 && e.getBoundingClientRect().bottom<=innerHeight+1)""")
        doc = dict(format="ctw-resident-plan/1", sha256="f"*64,
                   changes=dict(skills=[["swordsman", 0]], equipment=[["helmet", None]]))
        wrong = dict(record, selection=dict(serial=124, fields=[1], document=json.dumps(doc)))
        page.evaluate("v=>__F.review_saved_arrival=v", wrong)
        l("#an-use").click()
        l("#an-status.gold").wait_for()
        assert l("#an-use").is_disabled() and not l("#resident-plan").count()
        assert page.evaluate("__callArgs.filter(c=>c.name==='review_saved_arrival').at(-1).args.selection") == {
            "serial": 124, "fields": [1], "stamp": "d"*64}
        for expr in ("same_world_confirmed=true", "applied=true", "after++", "rows[0].exact=true", "rows[1].arrival_days=[6,4]",
                     "rows[1].serial=123", "rows[0].skills[1].changed=false", "source.slot='slot9'"):
            reset()
            page.evaluate("__F.review_saved_arrival."+expr)
            check()
            assert not l("[data-an-pick]").count() and l("#an-use").is_disabled()
        reset()
        page.evaluate("__defer.review_saved_arrival=true")
        l("#an-find").click()
        page.wait_for_function("__pending.review_saved_arrival?.length===1")
        l("#an-back").click()
        page.evaluate("""()=>{__defer.review_saved_arrival=false;
          __pending.review_saved_arrival.shift().resolve(__F.review_saved_arrival)}""")
        assert l("#ar-name").input_value() == "1" and l("#ar-value1").input_value() == "0"
        assert not l("#arrival-files").count() and not errors, errors
        assert not page.evaluate("""__calls.some(k=>['preview_arrival','compare_arrival','spawn_native_dwarf',
            'read_saved_resident_plan','create_slot_session','change_slot_session'].includes(k))""")
        print("OK", w, h, "offline, duplicate names, same-serial conflict, explicit skills, zero vs absent, delayed reply")
    except Exception:
        if out:
            page.screenshot(path=str(out/f"saved-arrivals-failure-{w}.png"))
        print(errors, l("#an-status,#ar-note").all_text_contents())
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
        for x, y in [(1100, 680), (1280, 760), (1600, 1000)]:
            replay(chrome, x, y, folder)
        chrome.close()
