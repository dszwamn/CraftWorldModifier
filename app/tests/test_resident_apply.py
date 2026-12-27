"""F017. The page runs against an in-memory command stub. No game session."""
import argparse
import json
from pathlib import Path

from test_live_data import APP, CHROME, INIT, sync_playwright
from test_resident_quests import NAME, REV, STAMP, sample


def replay(browser, width, height, read_only, output=None):
    f = sample()
    if read_only:
        f["connection_status"].update(writable=False,build=27408575,read_only_build=27408575)
    else:
        f["connection_status"].update(writable=True,build=27594712,read_only_build=27594712)
    frame = f["read_resident_plan"]["frame"]
    frame["slots"][-1]["unavailable"] = False
    frame["unresolved"] = 0
    r = f["preview_resident_plan"]
    r.update(can_apply=True, apply_key="abc-2-3",
             plan=dict(skills=[["0", 0]], equipment=[["0", "hat"]]))
    r["changes"] = [dict(r["changes"][0], op="set", after=0), r["changes"][-1]]
    r["rehearsal"]["stock"][0].update(available=2, remaining=1, missing=0)
    reply = dict(ok=True, executed=True, pid=123, name_key=NAME, key=r["apply_key"],
                 revision=REV, attempted=3, verified=3, changed=2, restored=False)
    f["apply_resident_plan"] = reply
    page = browser.new_page(viewport={"width": width, "height": height}, device_scale_factor=1.25)
    page.set_default_timeout(4500)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    loc = page.locator
    calls = lambda: page.evaluate("__callArgs.filter(c=>c.name==='apply_resident_plan').map(c=>c.args)")

    def check_layout(stage):
        if output:
            page.screenshot(path=str(output / f"resident-{stage}-{width}.png"), scale="css")
        assert page.evaluate("""()=>Array.from(document.querySelectorAll('.dialog, #resident-plan .rp-line, #resident-plan .btn'))
            .every(e=>!e.clientWidth||(e.scrollWidth<=e.clientWidth+1&&e.scrollHeight<=e.clientHeight+1))"""), stage

    def stage():
        page.fill('[data-rp-skill="0"]', "0")
        loc('[data-rp-slot="0"]').select_option("hat")
        page.click("#rp-review")
        page.wait_for_function("()=>!document.getElementById('rp-export').disabled")

    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=creatures")
        page.evaluate("async()=>{navigate('creatures');await CTWLive.refresh()}")
        page.click('tr[data-dwarf="0"]')
        assert loc("[data-resident-plan]").count() == 1
        page.click("[data-resident-plan]")
        assert loc("#rp-apply").is_hidden() and loc("#rp-confirm").is_hidden()
        stage()
        if read_only:
            assert loc("#rp-apply").is_hidden() and loc("#rp-confirm").is_hidden()
            page.evaluate("()=>{document.querySelector('#rp-apply').click();document.querySelector('#rp-confirm').click()}")
            assert not calls() and not errors, errors
            print("OK read-only world refuses a stale editable reply")
            return
        check_layout("review")
        assert not calls()
        page.click("#rp-apply")
        check_layout("confirm")
        assert "库存 1 种" in loc("#rp-status").inner_text()
        assert loc("#rp-review").is_hidden() and loc("#rp-export").is_hidden()
        page.click("#rp-cancel")
        assert loc("#rp-apply").is_visible() and not calls()
        page.click("#rp-apply")
        page.fill('[data-rp-skill="0"]', "5")
        assert loc("#rp-confirm").is_hidden() and loc("#rp-apply").is_hidden() and not calls()
        page.evaluate("()=>__F.preview_resident_plan.apply_blocked='技能需单独确认'")
        stage()
        assert loc("#rp-apply").is_hidden() and "单独确认" in loc("#rp-status").inner_text()
        page.evaluate("()=>{delete __F.preview_resident_plan.apply_blocked;__F.preview_resident_plan.can_apply=false}")
        page.click("#rp-review")
        assert loc("#rp-apply").is_hidden()
        page.evaluate("()=>__F.preview_resident_plan.can_apply=true")
        page.click("#rp-review")
        page.click("#rp-apply")
        page.evaluate("()=>__defer.apply_resident_plan=true")
        page.click("#rp-confirm")
        page.wait_for_function("()=>__pending.apply_resident_plan?.length===1")
        page.evaluate("()=>document.getElementById('rp-confirm').click()")
        assert calls() == [dict(key=r["apply_key"], pid=123, name_key=NAME, revision=REV, count=2)]
        page.evaluate("()=>{__defer.apply_resident_plan=false;__pending.apply_resident_plan.shift().resolve(__F.apply_resident_plan)}")
        page.wait_for_function("()=>document.getElementById('rp-status').textContent.includes('已应用并回读 2 项')")
        assert loc("#rp-apply").is_hidden() and loc("#rp-tabs").is_hidden()
        assert loc("#rp-export").is_disabled() and loc("#rp-review").is_disabled()
        for result, text in [(dict(reply, verified=2), "回读与本次方案不符"),
                             (dict(reply, name_key='other'), "回读与本次方案不符"),
                             (dict(ok=False, executed=True, restored=True, error='装备冲突'), "恢复先前变更"),
                             (dict(ok=False, executed=True, restored=False, error='读数丢失'), "勿直接重试")]:
            page.evaluate("r=>__F.apply_resident_plan=r", result)
            page.click("#rp-refresh")
            stage()
            page.click("#rp-apply")
            page.click("#rp-confirm")
            page.wait_for_function("t=>document.getElementById('rp-status').textContent.includes(t)", arg=text)
            assert loc("#rp-confirm").is_hidden() and loc("#rp-export").is_disabled()
        assert len(calls()) == 5
        assert not errors, errors
        print(f"OK {width}x{height} editable fixture, cancel, invalidation, one-shot, recovery, reply identity")
    except Exception:
        print(errors, loc(".dialog").all_inner_texts()[:1].__str__()[-300:])
        raise
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    folder = parser.parse_args().output
    if folder:
        folder.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=CHROME, headless=True)
        replay(browser, 1280, 760, True, folder)
        for w, h in [(1100, 680), (1280, 760), (1600, 1000)]:
            replay(browser, w, h, False, folder)
        browser.close()
