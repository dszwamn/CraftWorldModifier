"""F009. A running clock can advance between selection and submission."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright

CTX = dict(pid=123, world_session="b"*64)
TIME, SPEED = "write_time", "write_speed"


def exercise(browser, width, height, output):
    f = fixtures()
    for key in ["get_timer_locks", "get_gold_economy_state", "get_xp_control_state", "read_time"]:
        f[key].update(CTX)
    f["read_time"].update(speed=2, active_speed=2)
    page = browser.new_page(viewport=dict(width=width, height=height))
    page.set_default_timeout(4800)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    init = INIT.replace("    if (name==='get_tech_node_detail'", """
    if (name==='write_time' || name==='write_speed') {
      const r=__F.read_time;
      if (name==='write_time') {
        r.current=args.seconds;
        const b=r.bounds;
        r.phase=r.current<b.day_end?'白天':r.current<b.night_begin?'黄昏':r.current<b.night_end?'夜晚':'黎明';
      } else r.speed=args.speed;
      return Promise.resolve(structuredClone({...r,...window.__clockReply}));
    }
    if (name==='get_tech_node_detail'""")
    page.add_init_script(init.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    check, loc = page.evaluate, page.locator
    calls = lambda name: check("k=>__callArgs.filter(c=>c.name===k).map(c=>c.args)", name)
    refresh = lambda: check("()=>CTWLive.refresh()")
    time = lambda name: loc(f'[data-time="{name}"]')
    rate = lambda name: loc(f'[data-speed="{name}×"]')
    custom = loc('[data-action="custom-time"]')
    bar, clock = loc(".day-cycle"), loc("#time-clock")
    draft, hm = loc("#clock-sec"), loc("#clock-hm")
    submit, speeds = loc("#clock-apply"), loc("#speed-preview")
    close = loc('.dialog-head [data-action="close-dialog"]')
    mouse = page.mouse

    def timed(n, seconds):
        writes = calls(TIME)
        assert len(writes) == n, writes
        assert writes[-1] == dict(**CTX, expected_day=11, expected_bounds=f["read_time"]["bounds"], seconds=seconds)

    def fits():
        return check("""()=>[...document.querySelectorAll('.dialog,.dialog .sb-row,.speed-row,.basics-bottom .chip,.dialog button')].every(el=>!el.clientWidth||el.scrollWidth<=el.clientWidth+1)""")

    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=basics")
        check("()=>{navigate('basics');return CTWLive.refresh()}")
        assert clock.inner_text()=="18:00" and bar.get_attribute("aria-disabled")=="false"
        for n, (label, value) in enumerate([("黎明",590),("白天",150),("黄昏",330),("午夜",460)], 1):
            time(label).click()
            timed(n, value)
        custom.click()
        draft.fill("620")
        assert submit.is_disabled()
        draft.fill("0")
        assert hm.input_value()=="06:00" and submit.is_enabled()
        hm.fill("00:00")
        assert draft.input_value()=="465" and fits()
        if output:
            page.screenshot(path=str(output/f"time-{width}.png"))
        submit.click()
        timed(5,465)
        assert clock.inner_text()=="00:00" and submit.is_hidden()
        rect=bar.bounding_box()
        pos=lambda ratio:(rect["x"]+rect["width"]*ratio, rect["y"]+rect["height"]/2)
        mouse.move(*pos(.1))
        mouse.down()
        mouse.move(*pos(.8),steps=9)
        # Dragging commits the latest pointer position while the button is
        # held. This is the intended desktop behavior, so the request count
        # must advance before mouseup.
        assert len(calls(TIME))>5
        page.keyboard.press("Escape")
        mouse.up()
        after_cancel = len(calls(TIME))
        assert after_cancel>5
        mouse.move(*pos(.1))
        mouse.down()
        mouse.move(*pos(.35),steps=8)
        assert len(calls(TIME))>=after_cancel
        mouse.up()
        assert len(calls(TIME))>after_cancel and abs(calls(TIME)[-1]["seconds"]-217)<3
        after_drag = len(calls(TIME))
        check("__F.get_timer_locks.locks.game_time.enabled=true")
        refresh()
        assert custom.is_disabled() and time("黄昏").is_disabled() and not rate(2).is_disabled()
        check("__F.get_timer_locks.locks.game_time.enabled=false")
        refresh()
        custom.click()
        check("__F.read_time.day_count++")
        refresh()
        submit.click()
        assert "已变化" in loc("#clock-choice output").inner_text() and len(calls(TIME))==after_drag
        close.click()
        rate(0.5).click()
        assert calls(SPEED)==[dict(**CTX, expected_speed=2, expected_paused=False, speed=0.5)]
        check("__F.read_time.active_speed=0")
        refresh()
        speeds.click()
        edit=loc("#speed-next")
        apply=loc('[data-speed-apply]')
        edit.fill("20.01")
        apply.click()
        assert len(calls(SPEED))==1
        edit.fill("3.25")
        assert fits()
        if output:
            page.screenshot(path=str(output/f"speed-{width}.png"))
        apply.click()
        assert calls(SPEED)[-1]==dict(**CTX, expected_speed=0.5, expected_paused=True, speed=3.25)
        assert apply.is_hidden() and "已暂停" in loc("#clock-rate").inner_text()
        check("__F.get_timer_locks.locks.game_speed.enabled=true")
        refresh()
        assert rate(3).is_disabled() and custom.is_enabled()
        assert speeds.is_disabled()
        speeds.evaluate('b=>b.click()')
        assert not apply.count() and not loc('#speed-draft').count()
        assert not calls("preview_game_speed")
        check("__F.get_timer_locks.locks.game_speed.enabled=false;__clockReply={speed:1.25}")
        refresh()
        rate(5).click()
        assert "未确认" in loc("#shell-error").inner_text()
        check("__clockReply=null;__defer.write_time=true")
        time("黄昏").click()
        assert len(calls(TIME))==after_drag+1 and custom.is_disabled() and rate(1).is_disabled()
        # 独立读取必须能在旧写入返回前显示新世界。限时等待，避免串行队列回归时测试挂起。
        check("""()=>{for(const k of ['read_time','read_basics','get_timer_locks']) __F[k].world_session='c'.repeat(64);
          __F.read_time.current=155;void CTWLive.refresh()}""")
        page.wait_for_function("()=>document.querySelector('#time-clock').textContent==='12:00'")
        check("""()=>{__defer.write_time=false;__pending.write_time.shift().resolve({...__F.read_time,
           world_session:'b'.repeat(64),current:330})}""")
        page.wait_for_function("()=>!document.querySelector('[data-time]').disabled")
        assert clock.inner_text()=="12:00"
        check("__F.connection_status.read_only_build=27408575")
        refresh()
        assert custom.is_disabled() and rate(1).is_disabled() and speeds.is_disabled()
        bar.click()
        assert len(calls(TIME))==after_drag+1 and len(calls(SPEED))==3 and not errors, errors
        print(f"OK {width}x{height}: 4 phases, midnight, cancel, one drag, locks, pause, day/world change and read-only")
    except Exception:
        print(errors, calls(TIME)[-1:], calls(SPEED)[-1:])
        if output:
            page.screenshot(path=str(output/f"clock-failed-{width}.png"))
        raise
    finally:
        page.close()


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    folder=parser.parse_args().output
    if folder:
        folder.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as playwright:
        chrome=playwright.chromium.launch(executable_path=CHROME, headless=True)
        for size in [(1100,680),(1280,760),(1600,1000)]:
            exercise(chrome,*size,folder)
        chrome.close()
