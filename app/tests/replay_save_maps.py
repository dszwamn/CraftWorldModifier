"""Capture the local Rust read-only save catalog and replay the selected disk maps."""
import argparse
import json
from rust_checks import run_sample
from pathlib import Path

from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def capture():
    text = run_sample("save_map::tests::configured_save_map_views", CTW_SAVE_MAP_FIXTURES="1")
    for line in text.splitlines():
        if line.startswith("CTW_SAVE_MAPS="):
            return json.loads(line.partition("=")[2])
    raise AssertionError("未读取存档地图样本")


def replay(result, output):
    if output:
        output.mkdir(exist_ok=True, parents=True)
    catalog, views = result["catalog"], result["views"]
    first = views[0]
    selected = next(i for i, r in enumerate(catalog["slots"]) if r["slot"] == first["slot"]
                    and r["profile"] == first["profile"])
    errors = []
    fixture = fixtures()
    fixture.update(connection_status={"connected": False}, get_save_manager_catalog=catalog)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 760})
        page.set_default_timeout(6000)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))

        def fit():
            assert page.locator("#main").evaluate(
                "e=>e.scrollHeight<=e.clientHeight+1 && e.scrollWidth<=e.clientWidth+1")
            assert page.locator(".saved-viewport").evaluate(
                "e=>e.scrollWidth<=e.clientWidth+1 && e.scrollHeight<=e.clientHeight+1")

        def shot(name):
            if output:
                page.screenshot(path=str(output / (name + ".png")))

        def calls():
            return page.evaluate("__callArgs.filter(c=>c.name==='get_offline_save_map').map(c=>c.args)")

        def load(sample):
            page.evaluate("s=>__F.get_offline_save_map=s", sample)
            page.locator("#saved-load").click()
            page.wait_for_selector("#saved-canvas")

        try:
            page.goto((APP / "dist/index.html").as_uri() + "?page=saves")
            page.evaluate("() => CTWLive.refresh()")
            page.locator(f'[data-live-slot="{selected}"]').click()
            page.locator('.snapshots [data-view="maps"]').click()
            page.wait_for_selector("#saved-file")
            assert page.locator("#saved-slot").input_value() == str(selected)
            assert not calls() and page.locator("#saved-canvas").is_hidden()
            assert page.locator("#saved-file option").count() == len(views)
            assert not page.locator('[data-v2="prepare-offline"]').count()
            fit()
            shot("save-map-empty")
            for i, sample in enumerate(views):
                page.select_option("#saved-file", sample["file"])
                assert page.locator("#saved-canvas").is_hidden()
                assert len(calls()) == i
                load(sample)
                expected = {key: sample[key] for key in ("profile", "slot", "file", "size", "modified_ms")}
                assert calls()[-1] == expected, "所选地图文件或来源不一致"
                assert f"{sample['width']} × {sample['height']}" in page.locator("#saved-size").inner_text()
                assert sample["sha256"][:12] in page.locator("#saved-stamp").inner_text()
                assert len(sample["materials"]) == page.locator("[data-grid-mat]").count()
                w, h = sample["width"], sample["height"]
                canvas = page.locator("#saved-canvas")
                box = canvas.bounding_box()
                assert abs(box["width"]/box["height"] - w/h) < .015
                assert canvas.evaluate("c=>c.getContext('2d').getImageData(0,0,c.width,c.height).data.some(x=>x>0)")
                fit()
                shot(f"save-map-{i}")
                # The most common entry usually has several hits on both layers.
                m = max(sample["materials"], key=lambda row: row["front"]+row["inner"])
                row = page.locator(f'[data-grid-mat="{m["id"]}"]')
                page.fill("#saved-filter", m["title"])
                assert row.count() == 1
                page.fill("#saved-filter", m["name"].upper())
                assert row.count() == 1
                page.fill("#saved-filter", f"#{m['id']}")
                assert page.locator("[data-grid-mat]").count() == 1
                row.click()
                for name, layers in [("all", (0, 1)), ("front", (0,)), ("inner", (1,))]:
                    hits = [k for k, tile in enumerate(sample["tiles"]) if any(tile[l] == m["id"] for l in layers)]
                    page.locator(f'[data-grid-layer="{name}"]').click()
                    if not hits:
                        assert not page.locator("[data-grid-mat]").count()
                        continue
                    if row.get_attribute("aria-pressed") != "true":
                        row.click()
                    loc = page.locator("#saved-cell")
                    assert f"({hits[0]%w}, {hits[0]//w})" in loc.inner_text()
                    assert page.locator("#saved-match").inner_text().replace(",","") == f"1 / {len(hits)} 格"
                    if len(hits) > 1:
                        page.locator("#saved-prev").click()
                        assert f"({hits[-1]%w}, {hits[-1]//w})" in loc.inner_text()
                        page.locator("#saved-next").click()
                        assert f"({hits[0]%w}, {hits[0]//w})" in loc.inner_text()
                shot(f"save-map-highlight-{i}")
                page.locator('[data-grid-layer="all"]').click()
                page.locator("#saved-clear").click()
                canvas.click(position={"x": box["width"]*.4, "y": box["height"]*.6})
                assert "(" in page.locator("#saved-cell").inner_text()
                canvas.press("ArrowLeft")
                assert len(calls()) == i+1
                print(f"{sample['file']}: {w}x{h}, {len(sample['materials'])} materials, v{sample['version']}, 3 layers OK")

            # A changed catalog invalidates the selected map, even in the same slot.
            page.evaluate("""() => {
                const row=__F.get_save_manager_catalog.slots[Number(document.querySelector('#saved-slot').value)];
                row.files.find(f=>f.name===document.querySelector('#saved-file').value).modified_ms++;
                return CTWLive.refresh();
            }""")
            assert page.locator("#saved-canvas").is_hidden()
            assert "已更新" in page.locator("#saved-hint").inner_text()
            page.locator("#saved-load").click()
            page.wait_for_function("document.querySelector('#saved-hint').innerText.includes('不一致')")
            assert page.locator("#saved-canvas").is_hidden()
            page.evaluate("s=>__F.get_save_manager_catalog=s", catalog)
            page.evaluate("() => CTWLive.refresh()")
            page.select_option("#saved-file", first["file"])
            page.evaluate("()=>{__defer.get_offline_save_map=true; __pending.get_offline_save_map=[]}")
            page.locator("#saved-load").click()
            page.wait_for_function("__pending.get_offline_save_map.length===1")
            if len(views) > 1:
                page.select_option("#saved-file", views[1]["file"])
            else:
                page.evaluate("navigate('saves')")
                page.evaluate("navigate('saves','maps')")
            page.evaluate("x=>{__defer.get_offline_save_map=false;__pending.get_offline_save_map[0].resolve(x)}", first)
            assert page.locator("#saved-canvas").is_hidden()
            assert not page.locator("[data-grid-mat]").count()
            page.select_option("#saved-file", first["file"])
            page.evaluate("""x=>{x.tiles[0][0]=77777; __F.get_offline_save_map=x}""", first)
            page.locator("#saved-load").click()
            page.wait_for_function("document.querySelector('#saved-hint').innerText.includes('未知方块')")
            assert page.locator("#saved-canvas").is_hidden()
            load(first)
            if len(catalog["slots"]) > 1:
                page.select_option("#saved-slot", str((selected+1) % len(catalog["slots"])))
                assert page.locator("#saved-canvas").is_hidden()
                assert not page.locator("[data-grid-mat]").count()
            assert page.evaluate("!__calls.some(c=>/prepare_offline|confirm_offline|restore_save|backup_save|get_offline_save_data|map_scan/.test(c))")
            assert not errors, errors
            assert not page.evaluate("window.__CTW_ERRORS")
            print(f"save grids OK: {len(catalog['slots'])} slots, {len(views)} selected files, stale and invalid reads rejected")
        finally:
            browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path)
    replay(capture(), parser.parse_args().output)
