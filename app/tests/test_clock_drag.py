"""离线时钟拖动回归。用 Playwright 路由加载源码，所有 IPC 均为内存替身。"""
import json
import unittest

from test_clock_session import APP, CHROME, CTX, INIT, fixtures, sync_playwright


def source_html():
    html = (APP / "dist/index.html").read_text(encoding="utf-8")
    start = html.index("/* 科技树右栏固定")
    end = html.index("</script>", start)
    if "window.__CTW_LIVE_VERSION" not in html[start:end]:
        raise AssertionError("未定位到 live-data.js")
    return html[:start] + (APP / "live-data.js").read_text(encoding="utf-8") + "\n" + html[end:]


MOCK = """
const fallback = __TAURI__.core.invoke;
window.sim = {writes: [], reads: 0, delay: 0, hold: false, waiting: []};
window.addEventListener('pointerdown',e=>{sim.id=e.pointerId},true);
__TAURI__.core.invoke = async (name, args) => {
  if (name === 'read_time') {
    sim.reads++;
    const delay = sim.readDelay || (sim.reads===1 && window.slowBoot);
    if (delay) {
      sim.readDelay = 0;
      const snapshot = structuredClone(__F.read_time);
      sim.readStart = performance.now();
      sim.reading = true;
      await new Promise(resolve => setTimeout(resolve,delay));
      sim.reading = false;
      sim.elapsed = performance.now()-sim.readStart;
      return snapshot;
    }
    if (sim.stale) return sim.stale;
  }
  if (name === 'write_speed') {
    const r=__F.read_time;
    r.day_count++;
    Object.assign(r,{speed:args.speed,active_speed:args.speed,current:5,phase:'白天'});
    return structuredClone(r);
  }
  if (name !== 'write_time') return fallback(name, args);
  const r = __F.read_time;
  sim.writes.push({...args, at: performance.now()});
  if (sim.hold) await new Promise(resolve => sim.waiting.push(resolve));
  if (sim.delay) await new Promise(resolve => setTimeout(resolve, sim.delay));
  if (sim.fail) throw Error(sim.fail);
  if (args.world_session !== r.world_session) throw Error('本局已变化');
  if (args.expected_day !== r.day_count || args.expected_bounds.cycle !== r.cycle)
    throw Error('天数或昼夜周期已变化，请重新选择时刻');
  const b = r.bounds;
  const short = Array.from({length:9},(_,i)=>+args.seconds.toPrecision(i+1))
    .find(n=>Math.fround(n)===args.seconds);
  sim.shortened = sim.short && short!==args.seconds && Math.fround(short)===args.seconds;
  r.current = sim.shortened ? short : args.seconds;
  r.phase = r.current<b.day_end?'白天':r.current<b.night_begin?'黄昏':r.current<b.night_end?'夜晚':'黎明';
  return structuredClone(r);
};
window.pos = () => parseFloat(document.querySelector('.day-cycle').style.getPropertyValue('--cycle-pos'));
window.scrub = () => document.querySelector('#time-next').textContent;
"""


class ClockDrag(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pw = sync_playwright().start()
        cls.browser = cls.pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.html = source_html()

    @classmethod
    def tearDownClass(cls):
        cls.browser.close()
        cls.pw.stop()

    def setUp(self):
        data = fixtures()
        for key in ('read_time', 'get_timer_locks', 'read_basics'):
            data[key].update(CTX)
        data['read_time'].update(speed=2, active_speed=2)
        data['connection_status'].update(build=27594712, writable=True)
        page = self.page = self.browser.new_page(viewport=dict(width=1280, height=760), has_touch=True)
        self.errors = []
        page.set_default_timeout(5000)
        page.on("pageerror", lambda err: self.errors.append(str(err)))
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)) + MOCK)
        self.url = "https://clock.test/index.html?page=basics"
        page.route("**/*", lambda route: route.fulfill(body=self.html, content_type="text/html")
                   if route.request.url == self.url else route.abort())
        page.goto(self.url)
        self.js, self.wait, self.mouse = page.evaluate, page.wait_for_function, page.mouse
        self.js("()=>{navigate('basics');return CTWLive.refresh()}")
        self.bar = page.locator(".day-cycle")
        self.box = self.bar.bounding_box()
        self.assertEqual(self.js("pos()"), 50)

    def tearDown(self):
        self.page.close()
        self.assertFalse(self.errors)

    def xy(self, ratio):
        b = self.box
        return b['x'] + ratio * b['width'], b['y'] + b['height'] / 2

    def start(self, ratio):
        self.mouse.move(*self.xy(ratio))
        self.mouse.down()

    def drop(self, ratio, steps=4):
        self.mouse.move(*self.xy(ratio), steps=steps)
        self.mouse.up()

    def settle(self):
        self.wait("()=>!/(拖动|同步|确认)/.test(scrub()) && !sim.waiting.length")

    def test_fast_release_and_regrab(self):
        self.js("sim.hold=true")
        self.start(.12)
        self.wait("()=>sim.waiting.length===1")
        self.drop(.96)
        self.mouse.move(*self.xy(.23))
        self.assertAlmostEqual(self.js("pos()"), 96, delta=.02)
        self.start(.90)
        self.drop(.07)
        self.assertAlmostEqual(self.js("pos()"), 7, delta=.02)
        self.js("()=>{sim.hold=false;sim.waiting.shift()()}")
        self.settle()
        self.assertEqual(self.js("sim.writes.length"), 2)
        self.assertAlmostEqual(self.js("sim.writes.at(-1).seconds"), 43.4, delta=.02)
        self.assertAlmostEqual(self.js("pos()"), 7, delta=.02)

    def test_fast_stream_and_mouse_fallback(self):
        self.start(.08)
        self.mouse.move(*self.xy(.89), steps=32)
        held = self.js("sim.writes")
        self.assertGreater(len(held), 1)
        self.assertTrue(all(b["at"] - a["at"] >= 105 for a,b in zip(held,held[1:])), held)
        self.mouse.up()
        self.settle()
        self.assertAlmostEqual(self.js("pos()"), 89, delta=.02)
        self.assertEqual(self.js("sim.writes.filter(w=>Math.abs(w.seconds-551.8)<.1).length"), 1)
        # WebView2 仅派发鼠标事件时，释放后的移动不能改写目标。
        self.bar.evaluate("""bar=>{
          const r=bar.getBoundingClientRect();
          window.mouseOnly=(type,x)=>bar.dispatchEvent(new MouseEvent(type,
            {bubbles:true,cancelable:true,clientX:r.left+r.width*x,clientY:r.top+3}));
          mouseOnly('mousedown',.15); mouseOnly('mousemove',.8);
          mouseOnly('mouseup',.65); mouseOnly('mousemove',.3);
        }""")
        self.settle()
        self.assertAlmostEqual(self.js("pos()"), 65, delta=.2)
        self.js("mouseOnly('click',.22)")
        self.wait("()=>Math.abs(pos()-22)<.2")

    def test_slow_ipc_and_refresh(self):
        self.js("sim.delay=145")
        self.start(.06)
        self.wait("()=>sim.writes.length>0")
        for target in (.35, .48, .65, .88):
            self.mouse.move(*self.xy(target), steps=7)
            self.js("()=>{void CTWLive.refresh()}")
        self.wait("()=>sim.writes.length>=2")
        self.js("()=>CTWLive.refresh()")
        self.assertAlmostEqual(self.js("pos()"), 88, delta=.02)
        self.drop(.99)
        self.mouse.move(*self.xy(.5))
        self.assertAlmostEqual(self.js("pos()"), 99, delta=.02)
        self.settle()
        writes = self.js("sim.writes")
        self.assertAlmostEqual(writes[-1]["seconds"], .99*620, delta=.02)
        self.assertTrue(all(b["seconds"] > a["seconds"] and b["at"]-a["at"] >= 100
                            for a, b in zip(writes, writes[1:])), writes)
        self.assertAlmostEqual(self.js("pos()"), 99, delta=.02)
        self.page.locator('[data-time="午夜"]').click()
        self.wait("()=>sim.writes.at(-1).seconds===460 && !document.querySelector('[data-time]').disabled")

    def test_day_rollover_and_edges(self):
        self.start(.93)
        self.mouse.move(*self.xy(1.08))
        self.wait("()=>pos()===100")
        self.assertEqual(self.page.locator("#time-clock").inner_text(), "05:59")
        self.wait("()=>sim.writes.at(-1)?.seconds>619")
        self.js("()=>{__F.read_time.day_count++;__F.read_time.current=1;return CTWLive.refresh()}")
        self.assertEqual(self.js("pos()"), 100)
        self.drop(-.04)
        self.settle()
        writes = self.js("sim.writes")
        self.assertTrue(all(0 <= w["seconds"] < 620 for w in writes))
        self.assertEqual((writes[-1]["expected_day"], writes[-1]["seconds"]), (12, 0))
        self.assertEqual(self.page.locator("#time-clock").inner_text(), "06:00")

    def test_touch_and_cancel(self):
        cdp = self.page.context.new_cdp_session(self.page)
        def touch(kind, ratio=None):
            points = [dict(zip(("x","y"), self.xy(ratio)))] if ratio is not None else []
            cdp.send("Input.dispatchTouchEvent", {"type": "touch"+kind, "touchPoints": points})
        self.js("sim.hold=true")
        touch("Start", .82)
        self.wait("()=>sim.waiting.length===1")
        touch("Move", .18)
        touch("End")
        self.assertAlmostEqual(self.js("pos()"), 18, delta=.3)
        self.js("()=>{sim.hold=false;sim.waiting.shift()()}")
        self.settle()
        self.assertAlmostEqual(self.js("pos()"), 18, delta=.3)
        self.js("sim.hold=true")
        self.start(.3)
        self.wait("()=>sim.waiting.length===1")
        self.mouse.move(*self.xy(.8))
        self.page.keyboard.press("Escape")
        self.mouse.up()
        self.js("()=>{sim.hold=false;sim.waiting.shift()();return CTWLive.refresh()}")
        self.settle()
        self.assertEqual(self.js("sim.writes.length"), 3)

    def test_two_second_clock_read(self):
        # 首次没有会话，不缓存未核对的操作。
        self.page.add_init_script("window.slowBoot=2000")
        self.page.goto(self.url)
        self.js("()=>{navigate('basics')}")
        self.wait("()=>sim.reading")
        self.assertEqual(self.bar.get_attribute("aria-disabled"), "true")
        self.bar.click()
        self.wait("()=>!sim.reading && pos()===50")
        self.assertEqual(self.js("sim.writes.length"), 0)
        self.assertGreaterEqual(self.js("sim.elapsed"), 1950)
        # 此后读数耗时两秒，已有会话上的预览仍逐帧响应。
        self.box = self.bar.bounding_box()
        self.js("()=>{sim.readDelay=2000;void CTWLive.refresh()}")
        self.wait("()=>sim.reading")
        self.start(.04)
        for percent in (25, 50, 74, 97):
            self.mouse.move(*self.xy(percent/100), steps=4)
            self.wait("n=>Math.abs(pos()-n)<.03", arg=percent)
        self.mouse.up()
        self.settle()
        self.assertTrue(self.js("sim.reading"))
        writes = self.js("sim.writes")
        self.assertGreaterEqual(len(writes), 2)
        self.assertAlmostEqual(writes[-1]["seconds"], 601.4, delta=.02)
        self.assertAlmostEqual(self.js("pos()"), 97, delta=.02)
        self.wait("()=>!sim.reading")
        self.assertAlmostEqual(self.js("pos()"), 97, delta=.02)
        self.assertEqual(self.js("sim.writes.length"), len(writes))

    def test_auto_poll_and_float_round_trip(self):
        # 等页面自身的三秒轮询，不主动 refresh。旧的时钟读数不能打断拖动。
        self.js("sim.stale=structuredClone(__F.read_time);sim.short=true")
        self.start(.37)
        self.wait("()=>sim.writes.length===1")
        self.wait("n=>sim.reads>n", arg=self.js("sim.reads"), timeout=8000)
        self.assertEqual(self.js("sim.writes.length"), 1)
        self.assertTrue(self.js("sim.shortened"))
        self.assertAlmostEqual(self.js("pos()"), 37, delta=.02)
        self.js("sim.stale=null")
        self.mouse.up()
        self.settle()
        self.assertAlmostEqual(self.js("pos()"), 37, delta=.02)
        self.assertEqual(self.js("sim.writes.length"), 2)

    def test_day_race_retries_latest_only(self):
        self.js("sim.hold=true")
        self.start(.99)
        self.wait("()=>sim.waiting.length===1")
        self.drop(.14)
        self.js("""()=>{__F.read_time.day_count++;__F.read_time.current=1;
          sim.hold=false;sim.waiting.shift()()}""")
        self.settle()
        self.assertEqual(self.js("sim.writes.map(w=>w.expected_day)"), [11,12])
        self.assertAlmostEqual(self.js("pos()"), 14, delta=.02)
        self.assertFalse(self.page.locator("#shell-error").is_visible())

    def test_cancel_and_preset_override(self):
        for mode in ("blur", "lostpointercapture", "pointercancel"):
            before = self.js("sim.writes.length")
            self.js("sim.hold=true")
            self.start(.31)
            self.wait("()=>sim.waiting.length===1")
            self.mouse.move(*self.xy(.64))
            if mode == "blur":
                self.js("window.dispatchEvent(new Event('blur'))")
            elif mode == "lostpointercapture":
                self.bar.evaluate("bar=>bar.releasePointerCapture(sim.id)")
                self.mouse.move(*self.xy(.68))
            else:
                self.bar.evaluate("""bar=>bar.dispatchEvent(new PointerEvent(
                  'pointercancel',{pointerId:sim.id,bubbles:true}))""")
            self.mouse.up()
            self.js("()=>{sim.hold=false;sim.waiting.shift()();return CTWLive.refresh()}")
            self.settle()
            self.assertEqual(self.js("sim.writes.length"), before+1, mode)
        self.js("sim.hold=true")
        self.start(.63)
        self.wait("()=>sim.waiting.length===1")
        self.drop(.84)
        self.page.locator('[data-time="白天"]').click()
        self.js("()=>{sim.hold=false;sim.waiting.shift()()}")
        self.wait("()=>!document.querySelector('[data-time]').disabled")
        self.assertEqual(self.js("sim.writes.at(-1).seconds"), 150)
        self.assertEqual(self.js("sim.writes.length"), 5)

    def test_old_read_and_clock_failure(self):
        # 快捷跳转和拖动共用确认逻辑。旧刷新失败不应清空已确认的时钟。
        self.js("()=>{__defer.read_time=true;sim.refresh=CTWLive.refresh()}")
        self.wait("()=>__pending.read_time?.length===1")
        self.page.locator('[data-time="黎明"]').click()
        self.wait("()=>!document.querySelector('[data-time]').disabled")
        self.assertAlmostEqual(self.js("pos()"), 590/620*100, delta=.02)
        self.start(.91)
        self.drop(.81)
        self.settle()
        self.js("""()=>{__defer.read_time=false;
          __pending.read_time.shift().reject(Error('旧刷新失败'));return sim.refresh}""")
        before = self.js("sim.writes.length")
        self.assertAlmostEqual(self.js("pos()"), 81, delta=.02)
        self.js("sim.fail='模拟时钟错误'")
        self.bar.click()
        self.wait("()=>document.getElementById('shell-error')?.textContent.includes('模拟时钟错误')")
        self.settle()
        self.assertAlmostEqual(self.js("pos()"), 81, delta=.02)
        self.js("sim.fail=null")
        self.bar.click()
        self.settle()
        self.assertEqual(self.js("sim.writes.length"), before+2)
        self.assertFalse(self.page.locator("#shell-error").is_visible())

    def test_speed_at_day_boundary(self):
        self.page.locator("#speed-preview").click()
        self.page.locator("#speed-next").fill("3.25")
        self.page.locator('[data-speed-apply]').click()
        self.wait("()=>document.querySelector('#time-day-phase').textContent.includes('第 12 天')")
        self.assertTrue(self.page.locator("#speed-next").is_hidden())
        self.assertIn("3.25×", self.page.locator("#clock-rate").inner_text())
        self.assertEqual(self.js("sim.writes.length"), 0)

    def test_changed_bounds_cancel_pending(self):
        self.js("sim.hold=true")
        self.start(.11)
        self.wait("()=>sim.waiting.length===1")
        self.drop(.97)
        self.js("""()=>{__F.read_time.cycle=__F.read_time.bounds.cycle=700;
          sim.hold=false;sim.waiting.shift()()}""")
        self.settle()
        self.assertEqual(self.js("sim.writes.length"), 1)
        self.assertAlmostEqual(self.js("pos()"), 310/700*100, delta=.02)

    def test_world_change_and_lock(self):
        self.js("sim.hold=true")
        self.start(.2)
        self.wait("()=>sim.waiting.length===1")
        self.drop(.8)
        self.js("""()=>{for (const k of ['read_time','get_timer_locks','read_basics'])
          __F[k]={...__F[k],world_session:'c'.repeat(64)};
          __F.read_time.current=155;
          const refresh=CTWLive.refresh();sim.hold=false;sim.waiting.shift()();return refresh}""")
        self.settle()
        self.assertAlmostEqual(self.js("pos()"), 25)
        self.js("()=>{__F.get_timer_locks.locks.game_time.enabled=true;return CTWLive.refresh()}")
        self.start(.45)
        self.drop(.3)
        self.js("()=>CTWLive.refresh()")
        self.assertEqual(self.js("sim.writes.length"), 1)
        self.assertEqual(self.bar.get_attribute("aria-disabled"), "true")


if __name__ == "__main__":
    unittest.main()
