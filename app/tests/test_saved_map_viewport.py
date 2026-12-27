"""离线存档地图交互与材质回归。仅使用合成数据和替身 IPC。"""
import json
from collections import Counter

from test_live_data import APP, CHROME, INIT, sync_playwright


def sample(file="game1.sav", name="dirt1", width=120, height=60):
    tiles = [[7, 91] for _ in range(width * height)]
    for i in (0, len(tiles) - 1):
        tiles[i][0] = 21
    tiles[height // 2 * width + width // 2] = [33, 91]
    tiles[height // 2 * width + width // 2 + 1] = [47, 65535]
    front, inner = (Counter(t[n] for t in tiles) for n in (0, 1))
    materials = [dict(id=k, name=v, title=t, front=front[k], inner=inner[k])
                 for k, v, t in [(7, name, "泥土"), (21, "edge", "边界"), (33, "lamp", "灯"),
                                 (47, "gold", "金"), (91, "stone", "石块")]]
    return dict(ok=True, read_only=True, profile="test", slot="slot2", file=file,
                size=12345, modified_ms=1700000000000, width=width, height=height,
                magic="CTW", version=1, sha256="a" * 64, tiles=tiles, materials=materials)


def fixture(world):
    files = [dict(name=f"game{n}.sav", size=world["size"], modified_ms=world["modified_ms"]) for n in (1, 2)]
    slots = [dict(slot=f"slot{n}", folder="test", profile="test", files=files, total_bytes=24690,
                  modified_ms=world["modified_ms"], difficulty="usual_medium", mods=[]) for n in (2, 3)]
    return dict(connection_status={"connected": False}, get_save_manager_catalog=dict(ok=True, current="slot2", slots=slots),
                get_offline_save_map=world)


def test_saved_map_viewport():
    errors = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 760}, device_scale_factor=1.5)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.set_default_timeout(5000)
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture(sample()), ensure_ascii=False)))
        page.goto((APP / "dist/index.html").as_uri() + "?page=saves")
        page.evaluate("""() => {
          window.tile=(name,color,cutout=false)=>{
            const c=document.createElement('canvas'); c.width=c.height=32;
            const g=c.getContext('2d');g.fillStyle=color;g.fillRect(0,0,cutout?16:32,32);
            return {name,src:c.toDataURL(),cutout};
          };
          __F.map_block_tiles={ok:true,tiles:[tile('dirt1','#ee2200'),tile('stone','#0044ee'),
            tile('lamp','#00ff00',true),{name:'gold',src:'data:image/png;base64,eA=='},tile('wrong','#ffffff')]};
          __F.item_icons={ok:true,icons:{dirt1:tile('dirt1','#aa6600').src}};
          window.pixel=(dx,dy)=>{
            const c=document.querySelector('#saved-canvas'),b=c.getBoundingClientRect();
            const x=Math.floor((.5+dx/b.width)*c.width),y=Math.floor((.5+dy/b.height)*c.height);
            return [...c.getContext('2d').getImageData(x,y,1,1).data];
          };
          navigate('saves','maps');return CTWLive.refresh();
        }""")
        canvas = page.locator("#saved-canvas")
        click = page.click
        read = page.evaluate

        def flush():
            read("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r())))")

        def load(world=None):
            if world:
                read("w=>{__F.get_offline_save_map=w}", world)
                page.select_option("#saved-file", world["file"])
            click("#saved-load")
            canvas.wait_for()
            flush()

        def point(x, y):
            value = page.inner_text("#saved-cell")
            assert value.startswith(f"({x}, {y})"), value

        def center():
            box = canvas.bounding_box()
            return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2

        def zoom(times):
            for _ in range(times):
                click("#saved-in")
            flush()

        assert page.is_disabled("#saved-in") and page.is_disabled("#saved-edit")
        assert not read("__calls.includes('get_offline_save_map')")
        load()
        page.wait_for_function("document.querySelector('[data-grid-mat=\"7\"] .saved-art')?.shadowRoot?.querySelector('img')")
        assert not read("__calls.includes('map_block_tiles')")
        box = canvas.bounding_box()
        x = round(box["x"] + box["width"] * 37.5 / 120)
        y = round(box["y"] + box["height"] * 21.5 / 60)
        page.mouse.click(x, y)
        point(37, 21)
        for _ in range(5):
            page.mouse.wheel(0, -100)
            flush()
        page.wait_for_function("document.querySelector('#saved-fit').innerText.startsWith('305%')")
        page.mouse.click(x, y)
        point(37, 21)
        click("#saved-out")
        click("#saved-in")
        flush()
        page.mouse.click(x, y)
        point(37, 21)
        scale = box["width"] / 120 * 1.25 ** 5
        page.mouse.down()
        page.mouse.move(x + 5 * scale, y - 2 * scale, steps=5)
        page.mouse.up()
        flush()
        point(37, 21)
        page.mouse.click(x, y)
        point(32, 23)
        canvas.press("ArrowRight")
        canvas.press("ArrowUp")
        point(33, 22)
        click("#saved-edit")
        assert page.input_value("#mc-left") == "33" and page.input_value("#mc-top") == "22"
        page.keyboard.press("Escape")
        page.wait_for_selector("#map-copy", state="detached")
        point(33, 22)
        click("#saved-fit")
        flush()
        assert page.is_disabled("#saved-out")
        zoom(6)
        # Check actual canvas pixels. Only the transparent half shows the dimmed wall.
        page.wait_for_function("pixel(-31,-10)[0]===238 && pixel(5,10)[1]===255")
        assert read("pixel(-31,-10)") == [238, 34, 0, 255]
        wall = read("pixel(15,10)")
        assert 110 < wall[2] < 180 and wall[0] < 20, wall
        assert read("pixel(30,10)") == [240, 200, 91, 255]
        click('[data-grid-layer="inner"]')
        assert read("pixel(15,10)") == [0, 68, 238, 255]
        click('[data-grid-layer="front"]')
        assert read("pixel(15,10)") != wall
        click('[data-grid-layer="all"]')
        point(33, 22)
        assert max(abs(a-b) for a,b in zip(read("pixel(15,10)"), wall)) <= 1
        assert set(read("__callArgs.filter(c=>c.name==='map_block_tiles').flatMap(c=>c.args.names)")) == {
            "dirt1", "stone", "lamp", "gold"}
        click('[data-grid-mat="21"]')
        point(0, 0)
        click("#saved-prev")
        point(119, 59)
        page.mouse.click(*center())
        point(119, 59)
        canvas.press("ArrowRight")
        point(119, 59)
        click("#saved-next")
        point(0, 0)
        page.mouse.click(*center())
        point(0, 0)
        click("#saved-clear")
        page.mouse.click(*center())
        point(0, 0)
        for _ in range(24):
            page.keyboard.press("ArrowRight")
        point(24, 0)
        assert read("""()=>{const c=document.querySelector('#saved-canvas'),ctx=c.getContext('2d');
          const a=ctx.getImageData(c.width-55,0,55,c.height).data;
          return a.some((v,i)=>i%4===0&&v===255&&a[i+1]===255&&a[i+2]===255)}""")
        for w, h in [(1100, 700), (1440, 900)]:
            page.set_viewport_size({"width": w, "height": h})
            flush()
            assert read("""['#main','.saved-viewport','.saved-navigation','.saved-grid'].every(k=>{
                const n=document.querySelector(k);
                return n.scrollWidth<=n.clientWidth+1 && n.scrollHeight<=n.clientHeight+1})""")
        click("#saved-fit")
        flush()
        page.mouse.click(*[int(v + 4) for v in center()])
        point(60, 30)

        # A delayed tile batch must not block or repaint a second map reusing ID 7.
        read("__defer.map_block_tiles=true")
        load()
        zoom(2)
        page.wait_for_function("__pending.map_block_tiles?.length>0")
        read("""()=>{__defer.map_block_tiles=false;
          __F.map_block_tiles={ok:true,tiles:[tile('sand','#00cc44')]}}""")
        load(sample("game2.sav", "sand"))
        assert page.inner_text("#saved-fit").startswith("100%") and "(" not in page.inner_text("#saved-cell")
        zoom(2)
        page.wait_for_function("pixel(-20,-20)[1]===204")
        read("__pending.map_block_tiles[0].resolve({ok:true,tiles:[tile('dirt1','#ff0000')]})")
        flush()
        assert read("pixel(-20,-20)") == [0, 204, 68, 255]
        # At the maximum map size the backing canvas stays viewport-sized. Offscreen
        # blocks should not join the tile batch, even when the provider has no PNG.
        start = read("""()=>{
          const m=__F.get_offline_save_map;
          m.width=1000;m.height=200;m.tiles=Array.from({length:200000},()=>[7,65535]);
          m.tiles[0][0]=21;m.materials=m.materials.filter(t=>[7,21].includes(t.id));
          for (const t of m.materials) { t.front=t.id===7?199999:1;t.inner=0; }
          __F.map_block_tiles={ok:true,tiles:[]};
          return __callArgs.length;
        }""")
        load()
        read("()=>{for(let i=0;i<25;i++)document.querySelector('#saved-in').click()}")
        flush()
        assert page.is_disabled("#saved-in") and page.inner_text("#saved-fit").startswith("6400%")
        assert canvas.evaluate("c=>c.width<=3072 && c.height<=2160")
        assert read("n=>__callArgs.slice(n).filter(c=>c.name==='map_block_tiles').flatMap(c=>c.args.names)", start) == ["sand"]
        assert read("pixel(-20,-20)") == [214, 181, 121, 255]
        page.select_option("#saved-slot", "1")
        assert canvas.is_hidden() and page.is_disabled("#saved-edit") and page.is_disabled("#saved-in")
        assert page.inner_text("#saved-fit").startswith("100%")
        assert not read("__calls.some(n=>/map_scan|map_block_catalog|prepare_offline|confirm_offline|save_map_copy/.test(n))")
        assert not errors and not read("__CTW_ERRORS"), errors
        browser.close()


if __name__ == "__main__":
    test_saved_map_viewport()
    print("saved map viewport OK")
