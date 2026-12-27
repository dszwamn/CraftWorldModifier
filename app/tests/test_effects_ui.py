"""World controls in a routed browser. All Tauri calls use the offline fixture."""
from contextlib import contextmanager
import json

from playwright.sync_api import sync_playwright

from test_live_data import APP, CHROME, INIT, fixtures

BUILD = 27594712
PID = 789
WORLD = "a" * 64
READ = "get_other_features"
TOGGLE = "toggle_other_feature"
SWITCHES = ".live-world .switch"
REFRESH = '#main .heading-actions [data-action="refresh"]'
KEYS = {
    "无限物品": "infinite_items", "法力不减": "infinite_mana", "科技瞬间完成": "instant_tech",
    "超级经验": "mega_xp", "矮人无敌": "infinite_health", "不会饥饿": "no_hunger",
    "快速攀爬": "fast_climb", "传送门法力不减": "portal_mana", "全图可见": "reveal_map",
}


def world_data(build=BUILD):
    data = fixtures()
    # Rust returns read_only_build even for builds with a positive write capability.
    data["connection_status"].update(pid=PID, writable=True, build=build, read_only_build=build)
    data[READ] = dict(ok=True, pid=PID, build=build, world_session=WORLD, writable=True,
                      features=[dict(key=k, status="off") for k in KEYS.values()])
    data["get_ctw_enhancement_state"].update(
        pid=PID, world_session=WORLD, build=build, writable=True, read_only=False)
    return data


def world_html():
    return (APP / "dist/index.html").read_text(encoding="utf-8")


@contextmanager
def world_page(data):
    html = world_html()
    errors = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        try:
            page = browser.new_page(viewport={"width": 1280, "height": 760})
            page.set_default_timeout(5000)
            page.route("**/*", lambda route: route.fulfill(
                content_type="text/html; charset=utf-8", body=html)
                if route.request.resource_type == "document" else route.abort())
            page.on("pageerror", lambda exc: errors.append(str(exc)))
            page.add_init_script(INIT.replace("FIXTURE", json.dumps(data, ensure_ascii=False)))
            page.goto("https://world-ui.invalid/index.html?page=world")
            page.evaluate("() => CTWLive.refresh()")
            yield page
            assert not errors, errors
            assert not page.evaluate("window.__CTW_ERRORS")
        finally:
            browser.close()


def calls(page, name):
    return page.evaluate("k => __callArgs.filter(c => c.name === k).map(c => c.args)", name)


def test_effects_ui():
    data = world_data()
    data[READ]["features"][0]["status"] = "on"
    data[READ]["features"][6].update(status="unknown", note="本项与当前版本不符")
    with world_page(data) as page:
        loc, run = page.locator, page.evaluate
        item = loc('[aria-label="无限物品"]')
        climb = loc('[aria-label="快速攀爬"]')
        status = loc("#world-read-status")
        refresh = loc(REFRESH)
        assert str(BUILD) in loc("#world-build").inner_text()
        assert item.get_attribute("aria-checked") == "true"
        assert "10 / 11" in status.inner_text()
        assert climb.is_disabled() and "版本不符" in climb.get_attribute("title")
        assert not loc(".live-world .ctw-loading-text").count()
        assert not calls(page, TOGGLE)
        for label, key in KEYS.items():
            actual = loc(f'.live-world [aria-label="{label}"]').get_attribute("data-patch-key")
            assert actual == (None if label == "快速攀爬" else key)

        run("""() => {
            __calls.length = __callArgs.length = 0;
            __defer.get_other_features = true;
            const button = document.querySelector('#main [data-action="refresh"]');
            button.click(); button.click();
        }""")
        page.wait_for_function("__pending.get_other_features?.length === 1")
        assert refresh.is_disabled() and item.is_disabled()
        run("""() => {
            __defer.get_other_features = false;
            __F.get_other_features.features[0].status = 'off';
            __pending.get_other_features[0].resolve(structuredClone(__F.get_other_features));
        }""")
        page.wait_for_selector(REFRESH + ":enabled")
        assert len(calls(page, READ)) == 1 and item.get_attribute("aria-checked") == "false"

        run("""() => {
            __defer.toggle_other_feature = true;
            const button = document.querySelector('.live-world [aria-label="无限物品"]');
            button.click(); button.click();
        }""")
        page.wait_for_function("__pending.toggle_other_feature?.length === 1")
        assert item.is_disabled() and refresh.is_disabled()
        assert item.get_attribute("aria-checked") == "true" and item.get_attribute("aria-busy") == "true"
        assert "正在确认" in status.inner_text()
        run("""() => {
            __F.get_other_features.features[0].status = 'on';
            __defer.toggle_other_feature = false;
            __pending.toggle_other_feature[0].resolve({
                ok:true, verified:true, key:'infinite_items', enabled:true,
                pid:789, world_session:'a'.repeat(64)});
        }""")
        page.wait_for_selector(REFRESH + ":enabled")
        assert item.get_attribute("aria-checked") == "true"
        assert calls(page, TOGGLE) == [dict(key="infinite_items", enabled=True, expected_pid=PID,
                                            expected_world_session=WORLD)]
        assert len(calls(page, READ)) == 2

        # A success flag alone, or a different final state, cannot confirm the toggle.
        run("__F.toggle_other_feature = {ok:true, verified:false, key:'infinite_items', enabled:false, pid:789, world_session:'a'.repeat(64)}")
        item.click()
        assert "未确认" in loc("#shell-error").inner_text()
        assert item.get_attribute("aria-checked") == "true"
        run("__F.toggle_other_feature.verified = true; __F.toggle_other_feature.world_session = 'b'.repeat(64)")
        item.click()
        assert "未确认" in loc("#shell-error").inner_text()
        assert item.get_attribute("aria-checked") == "true"
        run("__F.toggle_other_feature.world_session = 'a'.repeat(64)")
        item.click()
        page.wait_for_function("document.querySelector('#shell-error')?.textContent.includes('读回不一致')")
        assert item.is_enabled() and item.get_attribute("aria-checked") == "true"

        run("__F.get_other_features = {ok:false, error:'模拟读取失败'}")
        refresh.click()
        page.wait_for_selector(REFRESH + ":enabled")
        assert "模拟读取失败" in status.inner_text()
        assert loc(SWITCHES + ":disabled").count() == 11
        assert not loc(SWITCHES + ".on, [data-patch-key], .live-world .ctw-loading-text").count()


def test_effects_version_and_session():
    data = world_data(27501645)
    with world_page(data) as page:
        loc, run = page.locator, page.evaluate
        assert loc(SWITCHES + ":enabled").count() == 11
        for reply in ({"pid": PID + 1}, {"build": BUILD}, {"read_only": True}, {"writable": False}, {"writable": None},
                      {"world_session": None}, {"world_session": "X" * 64}, {"world_session": "a" * 63}):
            run("""async extra => {
                __F.get_other_features = {ok:true, pid:789, build:27501645, writable:true, world_session:'a'.repeat(64),
                    features:[{key:'infinite_items',status:'on'}], ...extra};
                await CTWLive.refresh();
            }""", reply)
            assert loc(SWITCHES + ":disabled").count() == 11
            assert not loc(SWITCHES + ".on").count()
        run("""async () => {
            __F.get_other_features = {ok:true, pid:789, build:27501645, writable:true, world_session:'a'.repeat(64), features:[
              {key:'infinite_items',status:'on'}, {key:'infinite_items',status:'off'},
              null, {key:'fast_climb',status:'off'}]};
            await CTWLive.refresh();
        }""")
        assert loc(SWITCHES + ":enabled").count() == 3
        assert loc('[aria-label="快速攀爬"]').is_enabled()
        run("""async () => {
            __F.get_other_features.world_session = 'b'.repeat(64);
            await CTWLive.refresh();
            __F.toggle_other_feature = {ok:false, error:'世界已变化'};
        }""")
        loc('[aria-label="快速攀爬"]').click()
        assert calls(page, TOGGLE)[-1]["expected_world_session"] == "b" * 64
        assert "世界已变化" in loc("#shell-error").inner_text()
        assert loc('[aria-label="快速攀爬"]').get_attribute("aria-checked") == "false"
        for build, writable in [(27501645, False), (27408575, False), (99999999, True), (None, True)]:
            run("""async ([build,writable]) => {
                __callArgs.length = 0;
                Object.assign(__F.connection_status, {build, read_only_build:build, writable});
                await CTWLive.refresh();
            }""", [build, writable])
            assert loc(SWITCHES + ":disabled").count() == 11
            assert "未验证" in loc("#world-read-status").inner_text()
            assert not calls(page, READ) and not calls(page, TOGGLE)
            assert calls(page, "get_monster_portal_event_state")
        run("""async () => {
            __F.connection_status.connected = false;
            await CTWLive.refresh();
        }""")
        assert "未连接游戏" in loc("#world-build").inner_text()
        assert not loc("[data-patch-key]").count()


def test_effects_unknown_and_late_reply():
    data = world_data()
    rows = data[READ]["features"]
    for row in rows:
        row.update(status="unknown", note="尚未确认 " + row["key"])
    rows.reverse()
    with world_page(data) as page:
        loc, run = page.locator, page.evaluate
        assert "2 / 11" in loc("#world-read-status").inner_text()
        assert loc(SWITCHES + ":disabled").count() == 9
        assert not loc("[data-patch-key], .live-world .ctw-loading-text").count()
        for label, key in KEYS.items():
            assert key in loc(f'.live-world [aria-label="{label}"]').get_attribute("title")
        assert not calls(page, TOGGLE)
        run("""async () => {
            for (const row of __F.get_other_features.features) Object.assign(row, {status:'off',note:'已关闭'});
            __defer.toggle_other_feature = true;
            await CTWLive.refresh();
        }""")
        item = loc('[aria-label="无限物品"]')
        item.click()
        page.wait_for_function("__pending.toggle_other_feature?.length === 1")
        assert item.get_attribute("aria-checked") == "true"
        # The readback belongs to another world, even though the PID is unchanged.
        run("""() => {
            __F.get_other_features.world_session = 'b'.repeat(64);
            __pending.toggle_other_feature[0].resolve({ok:true,key:'infinite_items',enabled:true,
                verified:true,pid:789,world_session:'a'.repeat(64)});
        }""")
        page.wait_for_selector(REFRESH + ":enabled")
        assert item.get_attribute("aria-checked") == "false"
        assert not loc("#shell-error").count()
        item.click()
        page.wait_for_function("__pending.toggle_other_feature.length === 2")
        assert calls(page, TOGGLE)[-1]["expected_world_session"] == "b" * 64
        run("__pending.toggle_other_feature[1].reject(new Error('模拟断开'))")
        page.wait_for_selector(REFRESH + ":enabled")
        assert "模拟断开" in loc("#shell-error").inner_text()
        assert item.get_attribute("aria-checked") == "false"
        assert item.get_attribute("aria-busy") == "false"


if __name__ == "__main__":
    test_effects_ui()
    test_effects_version_and_session()
    test_effects_unknown_and_late_reply()
    print("World effects UI passed")
