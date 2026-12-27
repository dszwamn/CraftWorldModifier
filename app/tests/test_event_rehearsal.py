"""Event rehearsal layout and invalid/stale IPC responses, isolated browser profile."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def scenario(browser, output, width, height):
    f = fixtures()
    f["connection_status"]["read_only_build"] = 27313933
    keys = ["miner_luck", "miner_luck#2", "miner_luck#2", "evil_nest"] * 25
    f["get_pandora_queue"]["keys"] = keys
    catalog = {row["key"]: row for row in f["get_pandora_events"]["events"]}

    def step(k):
        return dict(key=k, index=list(catalog).index(k), weight=catalog[k]["original_weight"], total=3, changed=3, suppressed=2,
                    place="air", include="winter,usual_medium,dlc_temples,underground", exclude=None,
                    copy_sha256=("1" if "#" in k else "2") * 64)

    def installed(k):
        row = step(k)
        path = "data/pandora_events.xml"
        file = dict(file=path, original="e"*64, copy=row["copy_sha256"], bytes=14700)
        change = dict(file=path, file_revision=file["original"], id=k, index=row["index"],
                      field="事件预设", before="权重 4", after="权重 1")
        project = dict(format="ctw-pandora-copy/1", files=[file], changes=[change], fields=row["changed"])
        return dict(row, document=dict(revision=str(row["index"])*64, project=project))

    report = dict(ok=True, read_only=True, queued=True, verified_rollback=True, interruption_checked=True,
                  conflict_preserved=True, source="installed", source_sha256="e" * 64, bytes=14724,
                  steps=[installed(k) for k in keys])
    f["rehearse_pandora_events"] = report
    errors = []
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_default_timeout(7000)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    page.on("pageerror", lambda e: errors.append(str(e)))
    loc = page.locator
    op = '[data-pq="review"]'
    close = '.dialog-head [data-action="close-dialog"]'

    def set_result(result):
        page.evaluate("r=>__F.rehearse_pandora_events=r", result)

    def fits(s):
        issues = page.evaluate("""s=>Array.from(document.querySelectorAll(s))
          .filter(e=>e.clientWidth && (e.scrollWidth>e.clientWidth+1||e.scrollHeight>e.clientHeight+1||
               e.getBoundingClientRect().bottom>innerHeight+1||e.getBoundingClientRect().right>innerWidth+1))
          .map(e=>[e.className,e.clientWidth,e.scrollWidth,e.clientHeight,e.scrollHeight])""", s)
        assert not issues, (width, issues)

    try:
        page.goto((APP / "dist/index.html").as_uri()+"?page=world")
        page.evaluate("async()=>{navigate('world','pandora');await CTWLive.refresh()}")
        page.wait_for_selector(op+":enabled")
        assert not loc("#event-rehearsal").count()
        assert not loc("#pt-review").count() and not page.evaluate("__calls.includes('review_pandora_timer')")
        loc("[data-pt-review]").click()
        assert loc("#pt-records").is_hidden()
        assert not loc("#pt-target,#pt-track").count()
        sample=dict(elapsed_ms=0,seconds=13.75,chests=0,event="first",projected=None,preview=None)
        second=dict(sample,elapsed_ms=420,seconds=13.25,event="decreased")
        third=dict(second,elapsed_ms=892,event="unchanged")
        clock=dict(ok=True,pid=123,build=27313933,target=None,read_only=True,executed=False,lock_active=False,
                   rows=[sample,second,third])
        def review_timer(payload):
            page.evaluate("v=>__F.review_pandora_timer=v",payload)
            loc("#pt-start").click()
            page.wait_for_selector("#pt-start:enabled")
        review_timer(clock)
        assert loc("#pt-records tbody tr").count()==3 and "13.25 秒" in loc("#pt-records").inner_text()
        assert page.evaluate("__callArgs.filter(v=>v.name==='review_pandora_timer').at(-1).args")==dict(pid=123,build=27313933,target=None)
        assert loc("[data-live-pandora-apply]").is_disabled()
        fits(".dialog,#pt-review,#pt-review .sr-tools,#pt-records,[data-pt-review]")
        if output and width in [1100,1280]: page.screenshot(path=str(output/f"clock-{width}.png"))
        assert "副本推进" not in loc("#pt-records").inner_text() and "减少" in loc("#pt-records").inner_text()
        review_timer(dict(clock,target=60))
        assert "不一致" in loc("#pt-message").inner_text() and loc("#pt-records").is_hidden()
        for tag,seconds,chests,word in [("chest",10,1,"盒子"),("unknown",-1,0,"未确认"),("expired",0,0,"到零"),("restart",20,0,"回升")]:
            row=dict(second,chests=chests,seconds=seconds,event=tag,preview=None,projected=None)
            review_timer(dict(clock,rows=[sample,row]))
            assert word in loc("#pt-message").inner_text() and loc("#pt-records tbody tr").count()==2
        for invalid in [dict(clock,lock_active=True),dict(clock,pid=44),dict(clock,build=27408575),
                        dict(clock,read_only=False),dict(clock,executed=True),dict(clock,rows=[sample]),
                        dict(clock,rows=[sample,second,second]),dict(clock,rows=[sample,dict(second,projected=61),third]),
                        dict(clock,rows=[sample,second,dict(third,preview=10)]),dict(clock,rows=[sample,row,third])]:
            review_timer(invalid)
            assert "不一致" in loc("#pt-message").inner_text() and loc("#pt-records").is_hidden()
        review_timer(dict(ok=False,error="地图切换"))
        assert "地图切换" in loc("#pt-message").inner_text() and loc("#pt-records").is_hidden()
        page.evaluate("__defer.review_pandora_timer=true")
        loc("#pt-start").click()
        page.wait_for_function("__pending.review_pandora_timer?.length===1")
        assert loc("#pt-start").is_disabled() and not loc("#pt-target").count()
        page.click(close)
        loc("[data-pt-review]").click()
        page.evaluate("v=>{__pending.review_pandora_timer.shift().resolve(v);__defer.review_pandora_timer=false}",clock)
        assert loc("#pt-records").is_hidden() and loc("#pt-start").is_enabled()
        page.click(close)
        page.click("#pandora-plan summary")
        # The rows are created by the details toggle event, after click.
        page.wait_for_function("""n=>document.querySelector('#pandora-plan').open &&
            document.querySelectorAll('#pandora-plan-rows .pandora-plan-row').length===n""",arg=len(keys))
        assert loc("#pandora-plan-rows button").count()==len(keys)*3
        fits(".plan-bar,.plan-bar .btn,.plan-body,.plan-body > .row-between .btn")
        assert page.evaluate("""()=>{
          const rows=document.querySelector('#pandora-plan-rows');
          const all=[...rows.querySelectorAll('button')];
          if(!all.every(e=>e.scrollWidth<=e.clientWidth+1 && e.scrollHeight<=e.clientHeight+1))return false;
          rows.scrollTop=rows.scrollHeight;
          const last=all.at(-1).getBoundingClientRect(), bounds=rows.getBoundingClientRect();
          rows.scrollTop=0;
          return last.top>=bounds.top && last.bottom<=bounds.bottom+1;
        }""")
        if output:
            page.screenshot(path=str(output / f"event-queue-{width}.png"))
        page.click(op)
        assert loc("#er-single").is_disabled() and loc("#er-table").is_hidden()
        assert not page.evaluate("__calls.includes('rehearse_pandora_events')")
        page.click("#er-queue")
        page.wait_for_selector("#er-table tbody tr")
        assert loc("#er-table tbody tr").count() == len(keys) and "100 项已还原" in loc("#er-status").inner_text()
        assert loc("#er-table small").all_text_contents()[::3] == keys
        assert loc("#er-choice").is_visible() and loc("#er-bundle").is_disabled()
        assert loc("#er-choice option").count() == 101
        page.select_option("#er-choice", "99")
        assert loc("#er-bundle").is_enabled()
        fits(".dialog,.dialog .btn,.er-bar,#er-status,#er-checks")
        assert page.evaluate("document.querySelector('#er-table').clientWidth>=document.querySelector('#er-table').scrollWidth")
        if output:
            page.screenshot(path=str(output / f"event-review-{width}.png"))
        swapped = dict(report["steps"][0], document=report["steps"][1]["document"])
        for bad in [dict(report, verified_rollback=False), dict(report, conflict_preserved=False),
                    dict(report, steps=[swapped] + report["steps"][1:]), dict(report, source="embedded"),
                    dict(report, steps=report["steps"][::-1]), dict(report, queued=False),
                    dict(report, steps=[dict(report["steps"][0], weight=100)] + report["steps"][1:])]:
            set_result(bad)
            page.click("#er-queue")
            assert "不一致" in loc("#er-status").inner_text() and loc("#er-table").is_hidden()
            assert not loc("#er-table tbody tr").count()
            assert loc("#er-export").is_hidden() and loc("#er-bundle").is_disabled()
        set_result(dict(report, steps=[step(k) for k in keys]))
        page.click("#er-queue")
        assert loc("#er-table").is_visible() and loc("#er-export").is_hidden()
        set_result(dict(ok=False, error="队列已有变化，请刷新后重试"))
        page.click("#er-queue")
        assert "队列已有变化" in loc("#er-status").inner_text()
        page.click(close)
        chosen = keys[1]
        page.click('[data-live-pandora-event="'+chosen+'"]')
        page.click(op)
        single = dict(report, steps=[step(chosen)], source="embedded", queued=False)
        set_result(single)
        page.click("#er-single")
        assert "内嵌目录" in loc("#er-status").inner_text()
        assert loc("#er-export").is_hidden()
        assert page.evaluate("__callArgs.filter(x=>x.name==='rehearse_pandora_events').at(-1).args") == {
            "expected": None, "event_key": chosen}
        assert loc("#er-table tbody tr").count()==1
        page.evaluate("__defer.rehearse_pandora_events=true")
        page.click("#er-queue")
        assert loc("#er-queue").is_disabled() and loc("#er-single").is_disabled()
        page.click(close)
        page.click(op)
        page.evaluate("r=>__pending.rehearse_pandora_events[0].resolve(r)", report)
        assert loc("#er-table").is_hidden() and not loc("#er-table tbody tr").count()
        assert page.evaluate("""!__calls.some(k=>['force_pandora_event','restore_pandora_events',
          'set_pandora_spawn_timer','set_timer_lock','apply_pandora_queue_head','save_pandora_queue'].includes(k))""")
        assert not errors, errors
        print("OK", width, height, "event rehearsal, 100 steps, stale, interrupted, embedded, no write")
    except Exception:
        if output:
            page.screenshot(path=str(output / "event-failure.png"))
        print(errors, loc("#er-status").all_text_contents())
        raise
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
        for width, height in [(1280, 760), (1100, 680), (1600, 1000)]:
            scenario(browser, output, width, height)
        browser.close()
