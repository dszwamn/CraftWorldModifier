"""Verify wave catalog refresh, numeric choices, stale replies and compact layouts."""
import argparse
from pathlib import Path
import json
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright, check_wave_catalog


def check_editor(browser, output, width, height):
    f = fixtures()
    f["connection_status"].update(pid=789, read_only_build=27408575)
    rows = f["get_wave_catalog"]["editable"]
    changes = [dict({k: v for k, v in r.items() if k != "integer"}, after=after)
               for r, after in [(rows[0], "51"), (rows[3], "11.25")]]
    files = [dict(file=c["file"], original=c["file_revision"], copy=str(i+1)*64, fields=1, bytes=600)
             for i, c in enumerate(changes)]
    project = dict(format="ctw-wave-copy/1", files=files, changes=changes, fields=2)
    report = dict(ok=True, applied=False, verified_rollback=True, read_only=True,
                  document=dict(project=project, revision="4"*64))
    f["preview_wave_copy"] = report
    page = browser.new_page(viewport={"width": width, "height": height})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_default_timeout(6000)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    loc = page.locator
    el = lambda name: loc("#wc-"+name)
    op = '[data-v2="wave-catalog"]'
    close = lambda: loc('.dialog-head [data-action="close-dialog"]').click()

    def fits(label):
        if output:
            page.screenshot(path=str(output / f'wave-{label}-{width}.png'))
        bad = page.evaluate("""()=>[...document.querySelectorAll('.dialog,.wc-line,.wc-table,.dialog button,#wave-copy')]
          .filter(n=>n.clientWidth&&(n.scrollWidth>n.clientWidth+1||(!n.classList.contains('wc-table')&&n.scrollHeight>n.clientHeight+1)))
          .map(n=>n.id||n.className)""")
        assert not bad, (label, bad)

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=world&view=director")
        page.wait_for_selector(op)
        page.evaluate("__defer.get_wave_catalog=true")
        loc(op).click()
        page.wait_for_function("()=>__pending.get_wave_catalog?.length===1")
        close()
        page.evaluate("__defer.get_wave_catalog=false")
        loc(op).click()
        page.wait_for_selector("#wave-catalog-copy:enabled")
        page.evaluate("__pending.get_wave_catalog.shift().resolve({ok:false,error:'旧回复'})")
        assert "旧回复" not in loc("#wave-catalog").inner_text()
        fits("catalog")
        loc("#wave-catalog-copy").click()
        page.wait_for_selector("[data-parameter]")
        field = loc('[data-parameter="spawns_max_count"] input')
        assert field.count() == 1 and el("stage").is_disabled() and el("review").is_disabled()
        field.fill("0.5")
        el("review").click()
        assert "正整数" in el("status").inner_text() and not page.evaluate("__calls.includes('preview_wave_copy')")
        field.fill("51")
        assert el("source").is_enabled()
        el("source").select_option("data/wave.xml")
        loc('[data-parameter="weight"] input').fill("11.25")
        el("undo").click()
        assert "草稿 1 项" == el("total").inner_text()
        el("redo").click()
        assert "草稿 2 项" == el("total").inner_text()
        page.evaluate("__F.preview_wave_copy.document.project.changes[0].after='22'")
        el("review").click()
        assert "不一致" in el("status").inner_text() and el("stage").is_disabled()
        page.evaluate("r=>__F.preview_wave_copy=r", report)
        el("review").click()
        assert not el("stage").is_disabled(), el("status").inner_text()
        assert page.evaluate("__callArgs.filter(c=>c.name==='preview_wave_copy').at(-1).args.changes")==changes
        assert loc("[data-edited]").count()==2
        fits("draft")
        el("stage").click()
        field.fill("75")
        assert el("stage").is_disabled()
        close()
        page.evaluate("async()=>{navigate('tools','data');await CTWLive.refresh()}")
        loc("[data-xml-bundle]").click()
        assert "1 类 · 2 份 XML" in loc("#xb-total").inner_text()
        loc("[data-xb-resume]").click()
        page.wait_for_function("()=>document.getElementById('wave-copy')?.getAttribute('aria-busy')==='false'")
        assert el("load").is_visible(),el("status").inner_text()
        assert field.input_value()=="75"
        fits("resume")
        el("load").click()
        assert field.input_value()=="51" and el("load").is_hidden()
        el("undo").click()
        assert field.input_value()=="75"
        loc("[data-edited] button").first.click()
        assert el("total").inner_text()=="草稿 1 项"
        assert not errors and not page.evaluate("window.__CTW_ERRORS||[]")
        assert not page.evaluate("__calls.includes('export_xml_bundle')")
        print("OK wave", width, height, "catalog, stale response, undo, numeric edits, resume")
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    output = parser.parse_args().output
    if output:
        output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        errors = []
        def check(name, passed):
            assert passed, name
        check_wave_catalog(browser, check, errors, output)
        assert not errors, errors
        for w, h in [(1100, 680), (1280, 760), (1600, 1000)]:
            check_editor(browser, output, w, h)
        browser.close()
