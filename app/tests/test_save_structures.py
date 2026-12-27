"""Replay disk room data in the desktop UI and test mismatches without live access."""
import argparse
import hashlib
import json
from pathlib import Path

from rust_checks import run_sample
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def capture():
    raw = run_sample("save_structures::tests::configured_room_replay", CTW_SAVE_STRUCTURE_FIXTURES="1")
    value = next(line for line in raw.splitlines() if line.startswith("CTW_DISK_ROOMS="))
    return json.loads(value.partition("=")[2])


def review_area(page, sample, args, fit):
    """A rectangle only changes the manual list after a second explicit click."""
    view=sample["area_review"]
    assert view and view["can_delete"] is False and view["ownership_confirmed"] is False
    L=page.locator
    button=lambda k:L('[data-area="'+k+'"]')
    candidates=[n for n,why in view["rows"] if why=="ready"]
    assert candidates and len(candidates)<len(view["rows"])
    objs=sample["structure"]["report"]["objects"]
    picked=lambda:[objs[int(b.get_attribute("data-sr-pick"))]["serial"] for b in L("[data-sr-pick]:checked").all()]
    def setbox(a):
        for k,v in a.items():
            button(k).fill(str(v))
    def report(value):
        page.evaluate("v=>__F.review_saved_object_area=v",value)
    count=page.evaluate("__calls.filter(k=>k==='rehearse_save_objects').length")
    assert not button("map").count() and not page.evaluate("__calls.includes('review_saved_object_area')")
    L("#sr-area").click()
    assert button("check").is_disabled() and button("add").is_disabled() and not picked()
    canvas=button("map").bounding_box()
    assert canvas and canvas["height"]>65
    # Drag backwards across the full extent. Do not send a box on pointer up.
    x,y=canvas["x"],canvas["y"]
    # Use cell centres so that device pixel rounding cannot miss the canvas.
    dx=canvas["width"]/(2*view["width"])
    dy=canvas["height"]/(2*view["height"])
    for edge_x in (x+dx,x+canvas["width"]-dx):
        for edge_y in (y+dy,y+canvas["height"]-dy):
            assert button("map").evaluate("(el,[x,y])=>document.elementFromPoint(x,y)===el",[edge_x,edge_y])
    page.mouse.move(x+canvas["width"]-dx,y+canvas["height"]-dy)
    page.mouse.down()
    page.mouse.move(x+dx,y+dy,steps=4)
    page.mouse.up()
    assert button("check").is_enabled() and not page.evaluate("__calls.includes('review_saved_object_area')"), (canvas,button("note").inner_text())
    assert button("left").input_value()==str(view["width"]-1) and button("bottom").input_value()=="0"
    report(view)
    button("check").click()
    assert button("add").is_enabled() and not picked(),button("note").inner_text()
    call=page.evaluate("__callArgs.filter(x=>x.name==='review_saved_object_area').at(-1).args")
    assert call==dict(source=args,area=view["area"],visible=[v[0] for v in view["rows"]])
    assert button("rows").locator(":scope > div").count()==len(view["rows"])
    assert button("add").bounding_box()["y"]==button("check").bounding_box()["y"]
    assert L("#sr-detail").evaluate("e=>e.scrollWidth<=e.clientWidth+1 && e.scrollHeight<=e.clientHeight+1")
    assert button("rows").bounding_box()["height"]>=60
    a,b=L("#sr-area").bounding_box(),L("#sr-load-plan").bounding_box()
    assert a["y"]==b["y"] and a["height"]==b["height"]
    fit("area-checked")
    button("left").fill(str(view["width"]))
    assert button("check").is_disabled() and button("add").is_disabled() and not button("rows").inner_text()
    setbox(view["area"])
    for expr in ["v.area.right--","v.inside++","v.source_sha256='0'.repeat(64)","v.captured_ms++",
                 "v.executed=true","v.ownership_confirmed=true","v.rows.reverse()","v.rows.pop()",
                 "v.rows[0][0]++","v.rows.find(x=>x[1]!=='ready')[1]='ready'","v.protected['4294967295']='bad'"]:
        page.evaluate("v=>{__F.review_saved_object_area=v;"+expr+"}",view)
        button("check").click()
        assert button("add").is_disabled() and "不一致" in button("note").inner_text(),expr
    report(view)
    button("check").click()
    button("add").click()
    assert not button("map").count() and L("#sr-filter").input_value()=="picked"
    assert sorted(picked())==sorted(candidates) and not L("#sr-proof").count()
    assert page.evaluate("__calls.filter(k=>k==='rehearse_save_objects').length")==count
    L("#sr-discard").click()
    # A hidden record cannot be added. Existing picks outside the filter survive.
    other=next(n for n,reason in view["rows"] if n!=candidates[0] and reason!="moving")
    L("#sr-query").fill("#"+str(other))
    L("[data-sr-pick]").check()
    L("#sr-query").fill("#"+str(candidates[0]))
    L("#sr-area").click()
    setbox(view["area"])
    subset=dict(view,rows=[[candidates[0],"ready"]],protected={})
    report(view)
    button("check").click()
    assert button("add").is_disabled() and "不一致" in button("note").inner_text()
    report(subset)
    button("check").click()
    button("add").click()
    assert sorted(picked())==sorted([other,candidates[0]]) and not L("#sr-proof").count()
    L("#sr-discard").click()
    # A selection change invalidates a pending request and later IPC cannot arm it.
    L("#sr-area").click()
    setbox(view["area"])
    page.evaluate("__defer.review_saved_object_area=true")
    button("check").click()
    page.wait_for_function("__pending.review_saved_object_area?.length===1")
    button("left").fill("")
    page.evaluate("v=>__pending.review_saved_object_area.shift().resolve(v)",view)
    assert button("add").is_disabled() and not button("rows").inner_text()
    setbox(view["area"])
    button("check").click()
    page.wait_for_function("__pending.review_saved_object_area?.length===1")
    L("#sr-filter").select_option("matched")
    page.evaluate("v=>{__pending.review_saved_object_area.shift().resolve(v);__defer.review_saved_object_area=false}",view)
    assert not picked() and not button("map").count()
    L("#sr-filter").select_option("")
    L("#sr-area").click()
    button("close").click()
    assert not button("map").count() and not picked()


def review_intersection(page, sample, args, target, fit):
    """A shared registration can only be narrowed on a separate, explicit draft."""
    loc = page.locator
    offer = sample["split"].get("intersection")
    if not offer:
        assert not loc("#sr-joint-cross").count()
        return
    evidence = offer["evidence"]
    resp = sample["intersection_plan"]
    ids = resp["serials"]
    assert not evidence["can_delete"] and not evidence["ownership_confirmed"]
    assert not loc("#sr-picked-room").evaluate("e=>e.open")
    assert not loc("#sr-cross-view canvas").count()
    loc("#sr-picked-room > summary").click()
    toggle = loc("#sr-joint-cross")
    assert toggle.is_visible() and not toggle.is_checked()
    view = loc("#sr-cross-view")
    view.locator("summary").click()
    chart = view.locator("canvas")
    chart.wait_for()
    assert all(str(evidence[k]) in view.inner_text() for k in ["retained", "displaced", "portal_only", "absent"])
    assert "前景" in view.inner_text() and "内层" in view.inner_text()
    chart.press("ArrowLeft")
    chart.scroll_into_view_if_needed()
    fit("intersection-layers")
    view.locator("summary").click()
    page.wait_for_function("()=>!document.querySelector('#sr-cross-view canvas')")
    if not ids:
        return
    assert resp["preview"]["ok"],resp["preview"].get("error")
    boxes = [loc(f'[data-sr-joint="{s}"]') for s in ids]
    check, save = loc("#sr-joint-check"), loc("#sr-joint-save")
    original = loc("#sr-layers-note").inner_text()
    assert not loc("[data-sr-joint]:checked").count()
    toggle.check()
    assert check.is_disabled() and save.is_disabled() and not loc("[data-sr-joint]:checked").count()
    assert all(box.is_enabled() for box in boxes)
    assert str(evidence["retained"]) in loc("#sr-joint-detail").inner_text()
    for box in boxes:
        box.check()
    assert check.is_enabled() and save.is_disabled()
    assert loc("#sr-layers-note").inner_text() == original
    for action in ["e.can_delete=true","e.ownership_confirmed=true","e.registration++","e.area.left++",
                   "e.revision='f'.repeat(64)","e.displaced++","e.retained++","e.portal_key='0'.repeat(64)",
                   "e.template_sha256='a'.repeat(64)","e.drawing[0]=''","delete r.intersection","e.other=1"]:
        page.evaluate("v=>{__F.preview_picked_room=v;const r=v.project.plan.map.picked_room,e=r.intersection;"+action+"}",resp["preview"])
        check.click()
        assert save.is_disabled() and "不一致" in loc("#sr-joint-note").inner_text(),action
    page.evaluate("v=>__F.preview_picked_room=v",resp["preview"])
    check.click()
    assert save.is_enabled(),loc("#sr-joint-note").inner_text()
    result = resp["preview"]["project"]["plan"]["map"]
    assert "仅地图副本" in original and "合并副本" in loc("#sr-joint-note").inner_text()
    assert f'清空 {result["front"]+result["inner"]} 层' in loc("#sr-joint-note").inner_text()
    expected = dict(source=args,template_key=target["template_key"],scope="both",serials=ids,intersection=evidence["revision"])
    assert page.evaluate("__callArgs.filter(c=>c.name==='preview_picked_room').at(-1).args")==expected
    fit("intersection-ready")
    toggle.uncheck()
    assert check.is_disabled() and save.is_disabled() and not loc("[data-sr-joint]:checked").count()
    assert all(box.is_disabled() for box, s in zip(boxes, ids) if str(s) in sample["split"]["room_protection"])
    toggle.check()
    for box in boxes:
        box.check()
    check.click()
    assert save.is_enabled()
    loc("#sr-scope").select_option("inner")
    assert save.is_disabled()
    loc("#sr-scope").select_option("both")
    toggle.uncheck()
    loc("#sr-picked-room > summary").click()
    # An inconsistent diagram never removes the original protection.
    for action in ["e.can_delete=true","e.retained++","e.area.top++","e.registration=999",
                   "e.drawing[0]=''","e.template_sha256=null","v.intersection.blocked=null"]:
        page.evaluate("v=>{__F.rehearse_save_objects=v;const e=v.intersection.evidence;"+action+"}",sample["split"])
        loc(f'#sr-list [data-sr-room="{target["index"]}"]').click()
        loc("#sr-room-try").click()
        assert loc("#sr-picked-room").count() and not toggle.count()
        assert save.is_disabled() and all(box.is_disabled() for box, s in zip(boxes, ids)
                                          if str(s) in sample["split"]["room_protection"]),action
    page.evaluate("v=>__F.rehearse_save_objects=v",sample["split"])
    loc(f'#sr-list [data-sr-room="{target["index"]}"]').click()
    loc("#sr-room-try").click()


def review_history(page, sample, fit):
    loc = page.locator
    detail = loc('#sr-history')
    original = sample["history"]
    assert not page.evaluate("__calls.includes('review_save_room_changes')")
    if not sample["structure"]["backup"]["ok"]:
        assert detail.is_hidden()
        return
    assert original["ok"], original.get("error")
    page.evaluate("v=>__F.review_save_room_changes=v", original)
    detail.click()
    loc("#rh-scope:enabled,#rh-summary.gold").first.wait_for()
    assert loc("#rh-scope").is_enabled(), loc("#rh-summary").inner_text()
    assert not loc("#rh-rows details[open]").count()
    assert page.evaluate("__callArgs.find(r=>r.name==='review_save_room_changes').args")=={
        k:original[k] for k in ("source","backup")
    }
    loc("#rh-scope").select_option("")
    assert loc("#rh-rows details").count()==len(original["rooms"]["rows"])
    loc("#rh-query").fill("#4294967295")
    assert not loc("#rh-rows article").count()
    r = next(r for r in original["rooms"]["rows"] if r["after_index"] is not None)
    loc("#rh-query").fill("#"+str(r["objects"][0]["after"][0]))
    b = loc(f'[data-rh-room="{r["after_index"]}"]')
    assert b.is_visible()
    b.locator("..").locator("summary").click()
    assert loc("#rh-rows details[open]").count()==1
    assert b.evaluate("""b=>{
      const r=b.getBoundingClientRect(), t=b.parentElement.querySelector('summary').getBoundingClientRect();
      return Math.abs(t.top-r.top)<5 && document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)===b;
    }""")
    fit("changes")
    b.click()
    assert loc("#sr-list .active").get_attribute("data-sr-room")==str(r["after_index"])
    for change in ["v.backup.modified_ms++","v.source.size++","v.ownership_confirmed=true",
                   "v.template_keys[r.after_index]='bad'","r.total++","r.objects[0].after[0]++"]:
        page.evaluate("""v=>{const r=v.rooms.rows.find(r=>r.after_index!==null);
            __F.review_save_room_changes=v;"""+change+"}",original)
        detail.click()
        loc("#rh-summary.gold").wait_for()
        assert loc("#rh-scope").is_disabled() and not loc("[data-rh-room]").count()
        loc("#rh-back").click()
    page.evaluate("__defer.review_save_room_changes=true")
    detail.click()
    loc("#rh-back").click()
    page.evaluate("""v=>{__defer.review_save_room_changes=false;
        __pending.review_save_room_changes.shift().resolve(v);}""",original)
    assert not loc("#sr-recent").count() and detail.is_visible()
    assert loc("#sr-list .active").get_attribute("data-sr-room")==str(r["after_index"])
    assert not page.evaluate("__calls.some(n=>/export_|create_slot_session|preview_added_room/.test(n))")


def replay(browser, sample, w, h, scale, output, changes_only=False):
    page = browser.new_page(viewport={"width": w, "height": h}, device_scale_factor=scale)
    page.set_default_timeout(9000)
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    data, world, catalog = sample["structure"], sample["map"], sample["catalog"]
    report = data["report"]
    if not data["backup"]["ok"]:
        print("selected backup unavailable:", data["backup"].get("error"))
    selected = next(i for i, row in enumerate(catalog["slots"]) if row["slot"] == world["slot"]
                    and row["profile"] == world["profile"])
    setup = fixtures()
    setup.update(connection_status={"connected": False}, get_save_manager_catalog=catalog,
                 get_offline_save_map=world, get_save_structure_review=data)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(setup, ensure_ascii=False)))
    loc = page.locator

    def fit(name):
        issues = page.evaluate("""() => ['#main','.dialog','.saved-map','.saved-grid','.saved-grid .row-between',
              '#sr-list','#sr-detail','#sr-main','#save-structures','#sr-recent','#rh-rows'].flatMap(key=>{
            const n=document.querySelector(key);
            if(!n||!n.clientWidth)return [];
            return n.scrollWidth>n.clientWidth+1 ||
              (!['#sr-list','#sr-detail','#rh-rows'].includes(key) && n.scrollHeight>n.clientHeight+1)?
                [[key,n.scrollWidth,n.clientWidth,n.scrollHeight,n.clientHeight]]:[];
        })""")
        if output and (w == 1280 or name in ("room","room-picked","added-draft","area-checked","intersection-ready","intersection-layers") or issues):
            page.screenshot(path=str(output / f"disk-{name}-{w}.png"))
        assert not issues, (w, name, issues)
        assert not errors, errors

    def open_panel():
        loc("#saved-structures").click()
        page.wait_for_selector("#sr-main:not([hidden]), #sr-status.gold")
        assert not loc("#sr-main").is_hidden(), loc("#sr-status").inner_text()
        assert not loc("#sr-mask").count()
        assert loc("#sr-status").get_attribute("title") == world["sha256"]

    def close():
        loc('.dialog [data-action="close-dialog"]').click()
        assert not loc("#save-structures").count()

    def panel_failure(js):
        page.evaluate(js)
        loc("#saved-structures").click()
        page.wait_for_selector("#sr-status.gold")
        assert loc("#sr-main").is_hidden() and not loc("#sr-mask").count()
        close()
        page.evaluate("s=>__F.get_save_structure_review=s", data)

    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=saves")
        page.evaluate("() => CTWLive.refresh()")
        loc(f'[data-live-slot="{selected}"]').click()
        loc('.snapshots [data-view="maps"]').click()
        assert loc("#saved-structures").is_disabled()
        page.select_option("#saved-file", world["file"])
        loc("#saved-load").click()
        page.wait_for_selector("#saved-canvas")
        assert not page.evaluate("__calls.includes('get_save_structure_review')")
        fit("map")
        open_panel()
        fit("overview")
        assert loc("#sr-list [data-sr-room]").count() == len(report["rooms"])
        review_history(page, sample, fit)
        close()
        if changes_only:
            assert sample['history'] and not errors, errors
            print(f"OK {w}x{h} room comparison, exact search, six invalid results, late response and navigation")
            return
        open_panel()
        args = page.evaluate("__callArgs.find(c=>c.name==='get_save_structure_review').args")
        assert args == {k: world[k] for k in ("profile", "slot", "file", "size", "modified_ms", "sha256")}
        target = next((r for r in report["rooms"] if r.get("template", {}).get("file") == "portal.map"),
                      next(r for r in report["rooms"] if r["state"] == "matched"))
        idx, tpl = target["index"], target["template"]
        page.select_option("#sr-filter", "matched")
        assert loc("#sr-list [data-sr-room]").count() == report["matches"]
        loc(f'#sr-list [data-sr-room="{idx}"]').click()
        assert tpl["file"] in loc("#sr-detail").inner_text()
        assert f"{tpl['other_layers']} 层未计入" in loc("#sr-detail").inner_text()
        fit("room")
        if len(target["members"]) <= 3:
            assert loc("#sr-detail").evaluate("e=>e.scrollHeight<=e.clientHeight+1"), "room controls clipped"
        assert loc("#sr-go").is_visible()
        assert loc("#sr-choose").is_visible() and loc("#sr-baseline").is_visible()
        assert not page.evaluate("__calls.some(n=>['review_save_room_pair','export_save_world_baseline'].includes(n))")
        assert loc("#sr-room-try").is_visible() and not loc("#sr-proof").count()
        assert not page.evaluate("__calls.includes('rehearse_save_objects')")
        page.evaluate("v=>__F.rehearse_save_objects=v",sample["split"])
        loc("#sr-room-try").click()
        page.wait_for_selector("#sr-proof")
        assert "字节完全一致" in loc("#sr-proof").inner_text()
        layers=sample["split"]["layers"]
        assert layers["separate_tables"] and layers["restored"] and layers["preserved_layers"]==tpl["other_layers"]
        assert layers["hole_layers"]+layers["opposite_layers"]==tpl["other_layers"]
        assert all(label in loc("[data-sr-layers]").inner_text() for label in
                   [f'保留 {layers["preserved_layers"]} 层',f'模板留白 {layers["hole_layers"]}',
                    f'同格另一层 {layers["opposite_layers"]}',f'{layers["cells"]} 格'])
        loc("[data-sr-layers] summary").first.click()
        assert "水位与探索" in loc("[data-sr-layers]").inner_text()
        loc("[data-sr-layers] summary").first.click()
        assert set(int(n.get_attribute("data-sr-object")) for n in loc("#sr-proof [data-sr-object]").all())>=set(target["anchors"])
        called=page.evaluate("__callArgs.filter(c=>c.name==='rehearse_save_objects').at(-1).args")
        assert called==dict(source=args,selection=dict(kind="matched",template_key=target["template_key"]))
        fit("record-room")
        assert not page.evaluate("__calls.includes('preview_room_layer_copy')")
        full = sample["layer_copy"]
        projected = full["outline"]["selection"]
        assert projected["registration"] == idx and projected["scope"] == "both"
        assert projected["front"]+projected["inner"]+projected["overlap"]+projected["occupied"] == layers["front"]+layers["inner"]
        assert loc("#sr-layers-copy").is_enabled() and loc("#sr-scope").input_value()=="both"
        assert not loc("#sr-picked-room").evaluate("e=>e.open")
        assert not loc("[data-sr-joint]:checked").count()
        assert loc("#sr-joint-save").is_disabled()
        if sample.get("paired"):
            pair=sample["paired"]
            page.evaluate("v=>__F.rehearse_save_objects=v",pair["split"])
            loc(f'#sr-list [data-sr-room="{pair["room"]}"]').click()
            loc("#sr-room-try").click()
            loc("#sr-picked-room > summary").click()
            check=loc("#sr-joint-check")
            save=loc("#sr-joint-save")
            box=loc(f'[data-sr-joint="{pair["serial"]}"]')
            assert check.is_disabled() and save.is_disabled() and not box.is_checked()
            assert not page.evaluate("__calls.includes('preview_picked_room')")
            box.check()
            assert check.is_enabled() and save.is_disabled()
            for action in ["d.picked_room.can_delete=true","d.picked_room.released_layers++",
                           "v.coverage.opposite++","v.coverage.masks.pop()","v.coverage.rim_layers++",
                           "v.coverage.retained_serials.push(0)","v.coverage.outside_cells++",
                           "d.picked_room.selection.occupied++","d.steps[0].left++","d.steps[0].filter.only++",
                           "d.picked_room.object_sha256='0'.repeat(64)","p.plan.objects.selected=[]","p.object_removal.removed++"]:
                page.evaluate("v=>{__F.preview_picked_room=v;const p=v.project,d=p.plan.map;"+action+"}",pair["preview"])
                check.click()
                assert save.is_disabled() and "不一致" in loc("#sr-joint-note").inner_text()
            page.evaluate("v=>__F.preview_picked_room=v",pair["preview"])
            check.click()
            assert save.is_enabled(),loc("#sr-joint-note").inner_text()
            expected=dict(source=args,template_key=report["rooms"][pair["room"]]["template_key"],scope="both",serials=[pair["serial"]])
            assert page.evaluate("__callArgs.filter(c=>c.name==='preview_picked_room').at(-1).args")==expected
            fit("room-picked")
            def check_picked_layout():
                clipped=page.evaluate("""() => {
                   const bounds=document.querySelector('#sr-detail').getBoundingClientRect();
                   return ['#sr-scope','#sr-picked-room > summary','#sr-joint-check','#sr-joint-keep',
                           '#sr-joint-save','#sr-joint-note','.sr-joint-list'].filter(key=>{
                     const n=document.querySelector(key),r=n.getBoundingClientRect();
                     return !r.height||r.top<bounds.top||r.bottom>bounds.bottom||n.scrollWidth>n.clientWidth+1;
                   });
                }""")
                assert not clipped,(w,h,'clipped selection or result',clipped)
            check_picked_layout()
            diagram=loc("#sr-coverage")
            assert diagram.is_visible() and not diagram.locator("canvas").count()
            diagram.locator("summary").click()
            diagram.locator("canvas").wait_for(state="visible")
            assert "含紧邻外圈" in diagram.inner_text() and "内层" in diagram.locator("small").inner_text()
            fit("room-coverage")
            loc("#sr-scope").select_option("inner")
            assert save.is_disabled() and diagram.is_hidden() and not diagram.locator("canvas").count()
            loc("#sr-scope").select_option("both")
            check.click()
            box.uncheck()
            assert save.is_disabled() and check.is_disabled()
            box.check()
            check.click()
            loc("#sr-joint-keep").check()
            exported=dict(pair["preview"],project_path="test/save-project.json",save_path="test/"+world["file"],
                          original_path="test/original/"+world["file"])
            page.evaluate("v=>__F.export_save_project=v",exported)
            save.click()
            assert save.is_disabled() and "已保留原档" in loc("#sr-joint-note").inner_text()
            check_picked_layout()
            page.evaluate("v=>__F.rehearse_save_objects=v",sample["split"])
            loc(f'#sr-list [data-sr-room="{idx}"]').click()
            loc("#sr-room-try").click()
        review_intersection(page,sample,args,target,fit)
        loc("#sr-anchor-list").click()
        assert loc("#sr-filter").input_value() == f"room-{idx}"
        assert sorted(int(n.get_attribute("data-sr-pick")) for n in loc("#sr-list [data-sr-pick]").all())==sorted(target["anchors"])
        assert not loc("[data-sr-pick]:checked").count()
        loc('[data-sr-mode="rooms"]').click()
        page.select_option("#sr-filter","matched")
        loc(f'#sr-list [data-sr-room="{idx}"]').click()
        def open_copy(expr):
            page.evaluate("v=>{__F.preview_room_layer_copy=v;"+expr+"}",full)
            loc("#sr-room-try").click()
            loc("#sr-layers-copy").click()
            page.wait_for_function("()=>['error','warn'].includes(document.querySelector('#mc-status')?.dataset.state)")
            assert page.evaluate("__callArgs.filter(c=>c.name==='preview_room_layer_copy').at(-1).args")==dict(
                source=args, template_key=target["template_key"], scope="both")
        def back():
            loc("#mc-return").click()
            page.wait_for_selector("#sr-mask")
            assert loc("#sr-filter").input_value()=="matched"
        for expr in ["v.outline.ownership_confirmed=true","v.outline.objects_edited=1",
                     "delete v.project.room_source","v.project.room_source.scope='front'",
                     "v.project.room_source.template_key='a'.repeat(64)","v.project.room_source.extra=1",
                     "v.verified_room.label='fake'","v.verified_room.selection.registration++",
                     "v.verified_room.selection.area.left++","v.verified_room.selection.overlap++",
                     "v.outline.selection.registration++","v.outline.template_key='0'.repeat(64)",
                     "v.outline.selection.occupied++","v.outline.selection.overlap++",
                     "v.outline.selection.scope='inner'","v.outline.selection.area.left++",
                     "v.changes.cells.pop()","v.project.steps[0].filter='any'"]:
            open_copy(expr)
            assert loc("#mc-status").get_attribute("data-state")=="error"
            assert all(loc("#mc-"+s).is_disabled() for s in ("save","draft","undo","redo"))
            back()
        open_copy("")
        assert "匹配轮廓" in loc("#mc-history").inner_text() and "未确认结构归属" in loc("#mc-status").inner_text()
        assert loc("#mc-save").is_enabled() and loc("#mc-pan").get_attribute("aria-pressed")=="true"
        assert all(not loc("#mc-"+s).input_value() for s in ("left","top","right","bottom"))
        fit("layer-copy")
        page.once("dialog", lambda d:d.dismiss())
        loc("#mc-return").click()
        assert loc("#mc-save").is_enabled()
        page.once("dialog", lambda d:d.accept())
        back()
        loc("#sr-room-try").click()
        assert not page.evaluate("__calls.includes('export_save_map_copy')")
        shared=layers["shared"]
        assert len(shared)==layers["opposite_layers"] and sum(d["keep_front"] for d in shared)==layers["protected_front"]
        assert bool(loc("[data-sr-shared]").count())==bool(shared)
        corrupt=["v.layers.shared=null","v.layers.protected_front++"]
        if shared:
            assert not loc("[data-sr-shared]").evaluate("e=>e.open")
            loc("[data-sr-shared] summary").click()
            links=loc('[data-diff-kind="shared"]')
            labels={m["id"]:m["title"] for m in world["materials"]}
            assert links.count()==len(shared)
            for link,d in zip(links.all(),shared):
                x,y=d["col"],d["row"]
                bits=tpl["layers"][y-target["bounds"]["row"]][x-target["bounds"]["col"]]
                assert bits in "12" and d["keep_front"]==(bits=="2")
                assert link.get_attribute("data-sr-locate")==f"{x},{y}"
                assert world["tiles"][y*world["width"]+x]==[d["front"],d["inner"]]
                assert ("保留前景" if d["keep_front"] else "保留内层") in link.inner_text()
                assert ("演练取出内层" if d["keep_front"] else "演练取出前景") in link.inner_text()
                assert all((labels.get(d[k]) or f"#{d[k]}") in link.inner_text() for k in ("front","inner"))
            fit("shared-layers")
            links.first.click()
            assert not loc("#save-structures").count()
            assert f'({shared[0]["col"]}, {shared[0]["row"]})' in loc("#saved-cell").inner_text()
            open_panel()
            page.select_option("#sr-filter","matched")
            loc(f'#sr-list [data-sr-room="{idx}"]').click()
            corrupt+=["v.layers.shared.pop()","v.layers.shared[0]=null","v.layers.shared[0].col++",
                      "v.layers.shared[0].inner++","v.layers.shared[0].front++",
                      "v.layers.shared[0].keep_front=!v.layers.shared[0].keep_front",
                      "v.layers.shared[0].keep_front=Number(v.layers.shared[0].keep_front)"]
            if len(shared)>1:
                corrupt+=["v.layers.shared.reverse()","v.layers.shared[1]=v.layers.shared[0]"]
        else:
            loc("#sr-detail [data-sr-room]").click()
        assert loc("#sr-mask").count()
        for expr in corrupt+["v.layers=null","v.scope='object_table_only'","v.layers.restored=false","v.layers.separate_tables=false",
                     "v.layers.opposite_layers++;v.layers.hole_layers--","v.layers.front++;v.layers.inner--",
                     "v.layers.preserved_in_room++","v.layers.unchanged_outside++","v.layers.overlapping_anchors++",
                     "v.result.selected[0].serial++","v.result.kept++","v.executed=true",
                     "v.result.restored_sha256='0'.repeat(64)","v.result.same_cell_kept=v.result.selected"]:
            page.evaluate("v=>{__F.rehearse_save_objects=v;"+expr+"}",sample["split"])
            loc("#sr-room-try").click()
            page.wait_for_function("document.querySelector('#sr-foot').innerText.includes('不一致')")
            assert not loc("#sr-proof").count()
        # Send a small synthetic file through the real file-input path. The
        # response comes from Rust's one-layer replay of a local copy.
        test_bytes = b"fixture-early"
        pair = dict(sample["pair"], earlier_sha256=hashlib.sha256(test_bytes).hexdigest())
        assert pair["changes"]["added"] == 1 and not pair["changes"]["added_objects"]
        page.evaluate("p=>__F.review_save_room_pair=p", pair)

        def send_file(timestamp, name="game1.sav"):
            page.evaluate("""([stamp,name])=>{
                const dt=new DataTransfer();
                dt.items.add(new File(['fixture-early'],name,{lastModified:stamp}));
                const input=document.querySelector('#sr-earlier');
                input.files=dt.files;input.dispatchEvent(new Event('change'));
            }""", [timestamp, name])

        send_file(world["modified_ms"])
        page.wait_for_function("document.querySelector('#sr-foot').innerText.includes('早于')")
        send_file(world["modified_ms"]-1000, "bad.txt")
        page.wait_for_function("document.querySelector('#sr-foot').innerText.includes('64 MB')")
        assert not page.evaluate("__calls.includes('review_save_room_pair')")
        send_file(pair["before"]["captured_ms"])
        page.wait_for_selector('.room-history[data-disk]')
        if loc(".sr-added").count():
            assert not loc(".sr-added").evaluate("e=>e.open")
            assert loc("[data-sa-mode]").input_value()=="layers" and loc("[data-sa-mode]").is_disabled()
        else:
            assert "全部保留" in loc(".room-history").inner_text()
        assert "从空新增 1" in loc(".room-legend").inner_text()
        assert "较早存档" in loc(".room-history").inner_text()
        assert not loc(".disk-records").evaluate("e=>e.open")
        assert not loc("[data-disk-proof]").count()
        loc(".disk-records summary").click()
        expected_serials={report["objects"][i]["serial"] for i in target["anchors"]}
        assert {int(v.get_attribute("data-disk-serial")) for v in loc("[data-disk-serial]").all()}==expected_serials
        assert "原位同号" in loc(".disk-records").inner_text()
        for frame in ("before","info"):
            assert f".{pair[frame]['captured_ms']%1000:03d}" in loc(".room-history .help").first.inner_text()
        assert not loc("[data-rf-choose]").count() and loc("[data-room-pair-export]").is_visible()
        assert loc("[data-room-return]").inner_text() == "返回存档结构"
        header, body = page.evaluate("""()=>{
            const bytes=__callArgs.find(c=>c.name==='review_save_room_pair').args;
            const start=new DataView(bytes.buffer).getUint32(0,true)+4;
            return [JSON.parse(new TextDecoder().decode(bytes.subarray(4,start))),[...bytes.subarray(start)]];
        }""")
        assert bytes(body) == test_bytes and header == dict(source=args,template_key=target["template_key"],
            earlier=dict(sha256=pair["earlier_sha256"],size=len(test_bytes),backup=False,
                         modified_ms=pair["before"]["captured_ms"]))
        fit("pair")
        loc("[data-room-return]").click()
        page.wait_for_selector("#sr-mask")
        assert loc("#sr-filter").input_value() == "matched"
        assert loc("#sr-list .active").get_attribute("data-sr-room") == str(idx)
        def select_pair_room(v):
            room=next(x for x in report["rooms"] if x.get("template_key")==v["template_key"])
            loc(f'#sr-list [data-sr-room="{room["index"]}"]').click()
            assert loc("#sr-mask").count()
        if sample.get("added_draft"):
            replay=sample["added_draft"]
            stamp=replay["pair"]["before"]["captured_ms"]
            value=dict(replay["pair"],earlier_sha256=pair["earlier_sha256"])
            preview=replay["preview"]
            preview["summary"]["earlier_sha256"]=value["earlier_sha256"]
            expected_copy=bytes(preview["summary"]["size"])
            preview["summary"]["copy_sha256"]=hashlib.sha256(expected_copy).hexdigest()
            select_pair_room(value)
            page.evaluate("v=>__F.review_save_room_pair=v",value)
            send_file(stamp)
            page.wait_for_selector('.room-history[data-disk]')
            box,check,save,note=[loc("[data-sa-"+key+"]") for key in ["serial","check","export","note"]]
            assert not loc(".sr-added").evaluate("e=>e.open")
            assert loc("[data-sa-verify]").is_hidden()
            loc(".sr-added summary").click()
            assert check.is_disabled() and save.is_disabled() and not box.is_checked()
            keep=loc("[data-sa-keep]")
            assert not keep.is_checked()
            assert not page.evaluate("__calls.includes('preview_added_room_copy')")
            box.check()
            assert check.is_enabled() and save.is_disabled()
            for expr in ["s.can_delete=true","s.ownership_confirmed=true","s.earlier_sha256='0'.repeat(64)",
                         "s.steps[0].left++","s.steps[0].target=0","s.steps[0].filter.only++",
                         "s.steps.push(s.steps[0])","s.selection.front++","s.proof.retained++",
                         "s.proof.restored_sha256=s.source_sha256","s.serials[0]++","s.size--"]:
                page.evaluate("v=>{__F.preview_added_room_copy=v;const s=v.summary;"+expr+"}",preview)
                check.click()
                assert save.is_disabled() and "不一致" in note.inner_text(),(expr,note.inner_text())
            page.evaluate("v=>__F.preview_added_room_copy=v",preview)
            check.click()
            assert save.is_enabled() and "仅清空新增" in note.inner_text(),note.inner_text()
            fit("added-draft")
            assert loc(".sr-added").evaluate("e=>e.scrollWidth<=e.clientWidth+1")
            mode=loc("[data-sa-mode]")
            assert mode.input_value()=="joint" and mode.locator("option").count()==3
            for kind in ("objects","layers"):
                mode.select_option(kind)
                objects_only=kind=="objects"
                assert save.is_disabled() and loc("[data-sa-verify]").is_hidden()
                assert box.is_checked()==objects_only and box.is_visible()==objects_only
                assert loc("[data-sa-scope]").is_hidden()==objects_only
                check.click()
                assert save.is_disabled() and "不一致" in note.inner_text()
                branch=replay[kind]["mixed"]
                branch["summary"]["earlier_sha256"]=value["earlier_sha256"]
                corrupt=["s.mode='joint'","s.released_layers++","s.preserved_objects++","s.selection.unselected++",
                         "s.grid_sha256=s.copy_sha256" if objects_only else "s.grid_sha256=s.source_sha256",
                         "s.steps.push({})" if objects_only else "s.proof={removed:0}"]
                for expr in corrupt:
                    page.evaluate("v=>{__F.preview_added_room_copy=v;const s=v.summary;"+expr+"}",branch)
                    check.click()
                    assert save.is_disabled() and "不一致" in note.inner_text(),(expr,note.inner_text())
                page.evaluate("v=>__F.preview_added_room_copy=v",branch)
                check.click()
                assert save.is_enabled(),note.inner_text()
                assert ("全部图层保留" if objects_only else "保留全部对象") in note.inner_text()
                fit("added-mixed-"+kind)
            mode.select_option("joint")
            assert not box.is_checked() and check.is_disabled() and save.is_disabled()
            page.evaluate("v=>__F.preview_added_room_copy=v",preview)
            box.check()
            loc("[data-sa-scope]").select_option("inner")
            assert save.is_disabled()
            loc("[data-sa-scope]").select_option("both")
            check.click()
            box.uncheck()
            assert save.is_disabled() and check.is_disabled()
            box.check()
            check.click()
            export=dict(preview,plan_path="sample/added-room.json",save_path="sample/"+world["file"])
            page.evaluate("v=>__F.export_added_room_copy=v",dict(export,plan_path="other/added-room.json"))
            save.click()
            assert save.is_disabled() and "不一致" in note.inner_text()
            page.evaluate("v=>__F.export_added_room_copy=v",export)
            check.click()
            save.click()
            assert save.is_disabled() and "已导出并读回" in note.inner_text()
            sent,raw=page.evaluate("""()=>{
                const a=__callArgs.filter(x=>x.name==='export_added_room_copy').at(-1).args;
                const size=new DataView(a.buffer).getUint32(0,true)+4;
                return [JSON.parse(new TextDecoder().decode(a.slice(4,size))),[...a.slice(size)]];
            }""")
            assert bytes(raw)==test_bytes and sent==dict(scope="both",serials=preview["summary"]["serials"],
                revision=preview["revision"],pair=dict(source=args,template_key=value["template_key"],
                    earlier=dict(sha256=value["earlier_sha256"],size=len(test_bytes),backup=False,modified_ms=stamp)))
            assert loc("[data-sa-verify]").is_enabled()
            for body,want in [(expected_copy[:15],"长度与预览不符"),(b"1"+expected_copy[1:],"与预览不一致"),
                              (expected_copy,"SHA-256 与两份存档重算结果一致")]:
                loc("[data-sa-file]").set_input_files(dict(name=world["file"],mimeType="application/octet-stream",buffer=body))
                page.wait_for_function("s=>document.querySelector('[data-sa-note]').textContent.includes(s)",arg=want)
                assert save.is_disabled() and loc("[data-sa-verify]").is_enabled()
            page.evaluate("v=>{v.revision='f'.repeat(64);__F.preview_added_room_copy=v}",preview)
            loc("[data-sa-file]").set_input_files(dict(name=world["file"],mimeType="application/octet-stream",buffer=expected_copy))
            page.wait_for_function("document.querySelector('[data-sa-note]').textContent.includes('重算结果不一致')")
            assert save.is_disabled() and loc("[data-sa-verify]").is_hidden()
            page.evaluate("v=>__F.preview_added_room_copy=v",preview)
            keep.check()
            check.click()
            save.click()
            assert "保留来源的结果" in note.inner_text()
            page.evaluate("v=>__F.export_added_room_copy=v",dict(export,kept_sources=True))
            check.click()
            save.click()
            assert keep.is_disabled() and "已保留两份来源" in note.inner_text()
            assert page.evaluate("""()=>{
                const bytes=__callArgs.filter(x=>x.name==='export_added_room_copy').at(-1).args;
                const n=new DataView(bytes.buffer).getUint32(0,true);
                return JSON.parse(new TextDecoder().decode(bytes.slice(4,4+n))).keep_sources===true;
            }""")
            fit("added-retained")
            loc("[data-room-return]").click()
            page.wait_for_selector("#sr-mask")
            assert loc("#sr-list .active").get_attribute("data-sr-room")==str(replay["room"])
            for kind in ("objects","layers"):
                only=replay[kind]
                isolated=dict(only["pair"],earlier_sha256=pair["earlier_sha256"])
                single=only["preview"]
                single["summary"]["earlier_sha256"]=isolated["earlier_sha256"]
                page.evaluate("p=>__F.review_save_room_pair=p",isolated)
                send_file(isolated["before"]["captured_ms"])
                page.wait_for_selector('.room-history[data-disk]')
                assert not loc(".sr-added").evaluate("e=>e.open")
                loc(".sr-added summary").click()
                assert mode.input_value()==kind and mode.is_hidden() and mode.is_disabled() and mode.locator("option").count()==1
                assert "0 / 0" not in loc(".sr-added summary").inner_text() and "0 层" not in loc(".sr-added summary").inner_text()
                assert save.is_disabled() and not keep.is_checked()
                if kind=="objects":
                    assert isolated["changes"]["added"]==0 and check.is_disabled()
                    assert loc("[data-sa-scope]").is_hidden() and not box.is_checked()
                    box.check()
                else:
                    assert isolated["records"]["split"] is None and not box.count()
                    assert loc("[data-sa-scope]").is_visible()
                assert check.is_enabled()
                page.evaluate("v=>__F.preview_added_room_copy=v",single)
                check.click()
                assert save.is_enabled(),note.inner_text()
                fit("added-"+kind)
                page.evaluate("v=>__F.export_added_room_copy=v",dict(single,plan_path="isolated/added-room.json",
                                                                  save_path="isolated/"+world["file"]))
                save.click()
                assert save.is_disabled() and "已导出并读回" in note.inner_text()
                payload=page.evaluate("""()=>{
                    const a=__callArgs.filter(x=>x.name==='export_added_room_copy').at(-1).args;
                    return JSON.parse(new TextDecoder().decode(a.slice(4,4+new DataView(a.buffer).getUint32(0,true))));
                }""")
                assert payload["mode"]==kind and payload["scope"]=="both"
                assert payload["serials"]==single["summary"]["serials"] and payload["revision"]==single["revision"]
                loc("[data-room-return]").click()
                page.wait_for_selector("#sr-mask")
        overlap=sample["overlap_pair"]
        if overlap:
            select_pair_room(overlap)
            page.evaluate("p=>__F.review_save_room_pair=p",overlap)
            send_file(overlap["before"]["captured_ms"])
            page.wait_for_selector('.room-history[data-disk]')
            assert "新增演练 0 / 1" in loc(".disk-records summary").inner_text()
            loc(".disk-records summary").click()
            assert "登记范围重叠" in loc(".disk-records").inner_text()
            assert "保留记录" in loc(".disk-records").inner_text()
            assert not loc("[data-disk-proof]").count()
            fit("pair-overlap")
            loc("[data-room-return]").click()
            page.wait_for_selector("#sr-mask")
        added=sample["added_pair"]
        select_pair_room(added)
        assert len(added["changes"]["added_objects"])==1 and added["earlier_sha256"]==pair["earlier_sha256"]
        page.evaluate("p=>__F.review_save_room_pair=p",added)
        send_file(added["before"]["captured_ms"])
        page.wait_for_selector('.room-history[data-disk]')
        assert "新增演练 1 / 1" in loc(".disk-records summary").inner_text()
        assert loc("[data-disk-proof]").is_hidden()
        loc(".disk-records summary").click()
        assert "字节完全一致" in loc("[data-disk-proof]").inner_text()
        only=added["records"]["split"]["selected"][0]["serial"]
        assert "已演练取出" in loc(f'[data-disk-serial="{only}"]').inner_text()
        assert loc(".disk-records").inner_text().count("已演练取出")==1
        fit("pair-added")
        loc("[data-room-return]").click()
        page.wait_for_selector("#sr-mask")
        for expr in ["p.records.executed=true","p.records.ownership_confirmed=true",
                     "p.records.rows.pop()", "p.records.rows[0].marker='fake'", "p.records.rows.find(t=>!t.previous.length).marker='elsewhere'", "p.records.rows[0].current.serial++",
                     "p.records.rows[0].previous=[8,8]","p.records.rows[0].missing_elsewhere++",
                     "p.records.rows[0].other_after++","p.records.split.kept++",
                     "p.records.split.selected[0].serial++","p.records.split.table_sha256='0'.repeat(64)",
                     "p.records.split=null","p.comparable=false"]:
            page.evaluate("p=>{__F.review_save_room_pair=p;"+expr+"}",added)
            send_file(added["before"]["captured_ms"])
            page.wait_for_function("document.querySelector('#sr-foot').innerText.includes('不一致')")
            assert not loc(".room-history").count()
        select_pair_room(pair)
        for field in ("source_sha256", "template_key", "earlier_sha256", "live", "backup"):
            page.evaluate("p=>__F.review_save_room_pair=p", {**pair,field:True})
            send_file(pair["before"]["captured_ms"])
            page.wait_for_function("document.querySelector('#sr-foot').innerText.includes('不一致')")
            assert not loc(".room-history").count()
        for change in ({"id":"unknown_marker"},{"col":world["width"]}):
            altered=json.loads(json.dumps(pair))
            altered["changes"]["matched_objects"][0].update(change)
            page.evaluate("p=>__F.review_save_room_pair=p", altered)
            send_file(pair["before"]["captured_ms"])
            page.wait_for_function("document.querySelector('#sr-foot').innerText.includes('不一致')")
            assert not loc(".room-history").count()
        page.evaluate("""()=>{__F.review_save_room_pair=null;__defer.review_save_room_pair=true;}""")
        send_file(pair["before"]["captured_ms"])
        page.wait_for_function("__pending.review_save_room_pair?.length===1")
        loc('[data-sr-mode="objects"]').click()
        page.evaluate("p=>{__defer.review_save_room_pair=false;__pending.review_save_room_pair.shift().resolve(p)}", pair)
        assert not loc(".room-history").count() and loc(".sr-group").count()
        loc('[data-sr-mode="rooms"]').click()
        loc(f'#sr-list [data-sr-room="{idx}"]').click()
        mask = loc("#sr-mask")
        bounds = mask.bounding_box()
        assert bounds and abs(bounds["width"] / bounds["height"] - target["bounds"]["width"] / target["bounds"]["height"]) < .025
        mask.focus()
        for _ in range(target["bounds"]["width"]):
            page.keyboard.press("ArrowLeft")
        for _ in range(target["bounds"]["height"]):
            page.keyboard.press("ArrowUp")
        x, y = target["bounds"]["col"], target["bounds"]["row"]
        assert f"({x}, {y})" in loc("#sr-point").inner_text()
        loc("#sr-go").click()
        assert f"({x}, {y})" in loc("#saved-cell").inner_text()
        assert not loc("#save-structures").count()
        open_panel()
        if report["near"]:
            page.select_option("#sr-filter", "candidate")
            assert loc("#sr-list [data-sr-room]").count() == report["near"]
            loc("#sr-list [data-sr-room]").first.click()
            if loc(".sr-candidate").count():
                assert not loc(".candidate-grid").count()
                loc(".sr-candidate summary").first.click()
                page.wait_for_selector(".candidate-grid")
                entry=loc(".sr-candidate").first
                info=next(r for r in report["rooms"] if r["state"]=="candidate")["candidates"][0]
                assert "同格另有 "+str(info["shared_extras"]) in entry.inner_text()
                assert "留白另有 "+str(info["gap_extras"]) in entry.inner_text()
                assert not loc("#sr-room-try, #sr-joint-check, #sr-layers-copy").count()
                if info["differences"]:
                    d=info["differences"][0]
                    x,y=d["col"],d["row"]
                    point=entry.locator(".candidate-point small")
                    assert f"({x}, {y})" in point.inner_text() and "差异" in point.inner_text()
                    step=-1 if x>info["bounds"]["col"] else 1
                    entry.locator("canvas").press("ArrowLeft" if step<0 else "ArrowRight")
                    assert f"({x+step}, {y})" in point.inner_text()
                    fit("candidate-point")
                    entry.locator(".candidate-point button").click()
                    assert not loc("#save-structures").count()
                    assert f"({x+step}, {y})" in loc("#saved-cell").inner_text()
                    open_panel()
                    page.select_option("#sr-filter","candidate")
                    loc("#sr-list [data-sr-room]").first.click()
                    loc(".sr-candidate summary").first.click()
                    page.wait_for_selector(".candidate-grid")
            assert not loc("#sr-mask").count()
            fit("candidate")
            for room in report["rooms"]:
                for k,c in enumerate(room["candidates"]):
                    if not c["object_review"]["expected"]:
                        loc(f'#sr-list [data-sr-room="{room["index"]}"]').click()
                        card=loc(".sr-candidate").nth(k)
                        assert not card.evaluate("e=>e.open")
                        card.locator("summary").click()
                        assert "无固定锚点，仅核对图层" in card.inner_text() and "0 / 0" not in card.inner_text()
                        assert not loc("#sr-mask, #sr-room-try").count()
                        fit("unanchored")
            for kind in ("layer","object"):
                row=next(((r,k) for r in report["rooms"] for k,c in enumerate(r["candidates"])
                          if (c["differences"] if kind=="layer" else any(x["state"]!="matched" for x in c["object_review"]["details"]))),None)
                if not row:
                    continue
                r,k=row
                page.select_option("#sr-filter","candidate")
                loc(f'#sr-list [data-sr-room="{r["index"]}"]').click()
                card=loc(".sr-candidate").nth(k)
                assert not card.evaluate("e=>e.open")
                card.locator("summary").click()
                links=card.locator(f'[data-diff-kind="{kind}"]')
                c=r["candidates"][k]
                expected=c["differences"] if kind=="layer" else [x for x in c["object_review"]["details"] if x["state"]!="matched"]
                assert links.count()==len(expected)
                for link,entry in zip(links.all(),expected):
                    assert link.get_attribute("data-sr-locate")==f'{entry["col"]},{entry["row"]}'
                if kind=="layer" and data["backup"]["ok"]:
                    assert "备份" in links.first.inner_text()
                assert not loc("#sr-room-try").count() and not loc("#sr-mask").count()
                links.first.click()
                assert not loc("#save-structures").count()
                assert f'({expected[0]["col"]}, {expected[0]["row"]})' in loc("#saved-cell").inner_text()
                open_panel()
        loc('[data-sr-mode="objects"]').click()
        assert not loc(".sr-group[open]").count()
        assert loc(".sr-group").count() == len(set(o["id"] for o in report["objects"]))
        if 0 < sum(o["on_map"] for o in report["objects"]) <= 512:
            review_area(page,sample,args,fit)
        o = report["objects"][target["anchors"][0]]
        page.fill("#sr-query", f"{o['id']} #{o['serial']}")
        assert loc(".sr-group [data-sr-object]").count() == 1
        assert loc("#sr-picks").is_hidden()
        page.evaluate("v=>__F.rehearse_save_objects=v",sample["single"])
        loc(".sr-group [data-sr-pick]").first.check()
        assert loc("#sr-try").inner_text()=="演练取出 1 项"
        assert loc("#sr-copy").is_disabled() and not loc("#sr-copy-proof").count()
        count=page.evaluate("__calls.filter(n=>n==='rehearse_save_objects').length")
        loc("#sr-left").fill(str(o["col"]))
        loc("#sr-top").fill(str(o["row"]))
        assert loc("#sr-copy").is_disabled() and "已有" in loc("#sr-copy-result").inner_text()
        loc("#sr-left").fill(str(world["width"]))
        assert loc("#sr-copy").is_disabled()
        t=sample["copy"]["result"]["targets"][0]
        loc("#sr-left").fill(str(t["col"]))
        loc("#sr-top").fill(str(t["row"]))
        assert loc("#sr-copy").is_enabled() and page.evaluate("__calls.filter(n=>n==='rehearse_save_objects').length")==count
        page.evaluate("v=>__F.rehearse_save_objects=v",sample["copy"])
        loc("#sr-copy").click()
        page.wait_for_selector("#sr-copy-proof")
        assert "原表逐字节还原" in loc("#sr-copy-proof").inner_text() and loc("#sr-origins").is_hidden()
        assert loc("#sr-copy-proof [data-sr-locate]").first.get_attribute("data-sr-locate")==f'{t["col"]},{t["row"]}'
        called=page.evaluate("__callArgs.filter(c=>c.name==='rehearse_save_objects').at(-1).args")
        assert called==dict(source=args,selection=dict(kind="copy",serials=[o["serial"]],left=t["col"],top=t["row"]))
        assert loc("#sr-load-plan").is_visible() and loc("#sr-save-plan").inner_text()=="保存复制方案"
        left,right=(loc("#sr-"+k).bounding_box() for k in ("load-plan","baseline"))
        assert left["y"]==right["y"] and left["height"]==right["height"] and left["x"]+left["width"]<right["x"]
        assert not page.evaluate("__calls.includes('export_save_object_plan')||__calls.includes('read_save_object_plan')")
        saved=sample["copy_plan"]
        def receipt(obj):
            page.evaluate("v=>__F.export_save_object_plan=v",dict(obj["result"],path="temporary/save-object-plan.json"))
        receipt(saved)
        loc("#sr-save-plan").click()
        assert "方案已回读" in loc("#sr-foot").inner_text() and loc("#sr-save-plan").is_disabled()
        assert page.evaluate("__callArgs.filter(c=>c.name==='export_save_object_plan').at(-1).args")==called
        fit("copy-position")
        for expr in ["v.result.restored=false","v.result.preserved--","v.result.total++","v.result.targets[0].col++",
                      "v.result.targets[0].id='changed'","v.result.copied_bytes++","v.result.table_bytes++",
                      "v.result.extra_fields=-1","v.result.selection.original++","v.executed=true","v.source_sha256='e'.repeat(64)"]:
            page.evaluate("v=>{__F.rehearse_save_objects=v;"+expr+"}",sample["copy"])
            loc("#sr-copy").click()
            assert "不一致" in loc("#sr-copy-result").inner_text() and not loc("#sr-copy-proof").count()
        page.evaluate("__defer.rehearse_save_objects=true")
        loc("#sr-copy").click()
        page.wait_for_function("__pending.rehearse_save_objects?.length===1")
        loc("#sr-left").fill("")
        page.evaluate("p=>{__defer.rehearse_save_objects=false;__pending.rehearse_save_objects.shift().resolve(p)}",sample["copy"])
        assert not loc("#sr-copy-proof").count() and loc("#sr-copy").is_disabled() and loc("#sr-try").is_enabled()
        page.evaluate("v=>__F.rehearse_save_objects=v",sample["single"])
        loc("#sr-try").click()
        page.wait_for_selector("#sr-proof")
        called=page.evaluate("__callArgs.filter(c=>c.name==='rehearse_save_objects').at(-1).args")
        assert called==dict(source=args,selection=dict(kind="picked",serials=[o["serial"]]))
        assert loc("#sr-save-plan").inner_text()=="保存取出方案"
        receipt(sample["take_plan"])
        loc("#sr-save-plan").click()
        assert "方案已回读" in loc("#sr-foot").inner_text()
        assert page.evaluate("__callArgs.filter(c=>c.name==='export_save_object_plan').at(-1).args")==called
        fit("record-single")
        assert sample["single"]["whole_copy"] is not None
        assert sample["copy"].get("whole_copy") is None and sample["split"].get("whole_copy") is None
        assert not page.evaluate("__calls.includes('export_save_object_copy')")
        r=sample["single"]["result"]
        whole=sample["single"]["whole_copy"]
        if not whole["ready"]:
            assert not loc("#sr-whole-export").count() and "整批未导出" in loc("#sr-whole").inner_text()
            # A separate synthetic success exercises the renderer when the
            # first real anchor happens to carry a protected reference.
            whole=dict(ready=True,revision="e"*64,plan_sha256="a"*64,source_sha256=world["sha256"],
                       copy_sha256="b"*64,serials=[o["serial"]],size=world["size"]-r["selected_bytes"],
                       inventory=321,technology=62,proof=dict(removed=1,retained=r["kept"],
                       same_cell_kept=len(r["same_cell_kept"]),tiles=world["width"]*world["height"],
                       rooms=len(report["rooms"]),removed_bytes=r["selected_bytes"],residents=3,
                       creatures=5,quests=6,globals=8,relocated_links=88,restored_sha256=world["sha256"]))
            page.evaluate("v=>__F.rehearse_save_objects=v",dict(sample["single"],whole_copy=whole))
            loc("#sr-try").click()
        assert loc("#sr-whole-export").is_enabled() and loc("#sr-whole-verify").is_enabled()
        assert loc("#sr-whole-keep").is_visible() and not loc("#sr-whole-keep").is_checked()
        fit("whole-copy")
        response=dict(ok=True,live=False,executed=False,can_delete=False,read_only=True,ownership_confirmed=False,
                      whole_copy=whole,save_path="temp/game1.sav",plan_path="temp/save-object-plan.json")
        page.evaluate("v=>__F.export_save_object_copy=v",dict(response,executed=True))
        loc("#sr-whole-export").click()
        assert "不一致" in loc("#sr-foot").inner_text() and loc("#sr-whole-export").is_enabled()
        assert "keep_original" not in page.evaluate("__callArgs.filter(c=>c.name==='export_save_object_copy').at(-1).args")
        loc("#sr-whole-keep").check()
        for path in [None,"other/original/game1.sav","temp/game1.sav","temp/original/game2.sav"]:
            page.evaluate("v=>__F.export_save_object_copy=v",dict(response,original_path=path))
            loc("#sr-whole-export").click()
            assert "不一致" in loc("#sr-foot").inner_text() and loc("#sr-whole-export").is_enabled()
            assert loc("#sr-whole-keep").is_checked()
        response.update(original_path="temp/original/game1.sav")
        page.evaluate("v=>__F.export_save_object_copy=v",response)
        loc("#sr-whole-export").click()
        assert "已导出独立副本" in loc("#sr-foot").inner_text() and loc("#sr-whole-export").is_disabled()
        assert page.evaluate("__callArgs.filter(c=>c.name==='export_save_object_copy').at(-1).args")==dict(
            source=args,serials=[o["serial"]],revision=whole["revision"],keep_original=True)
        assert "已保留原档" in loc("#sr-foot").inner_text() and loc("#sr-whole-keep").is_disabled()
        page.evaluate("v=>__F.verify_save_object_copy=v",dict(response,whole_copy=dict(whole,revision="f"*64)))
        loc("#sr-whole-verify").click()
        assert "不一致" in loc("#sr-foot").inner_text()
        page.evaluate("v=>__F.verify_save_object_copy=v",response)
        loc("#sr-whole-verify").click()
        assert "副本复核通过" in loc("#sr-foot").inner_text()
        assert "已保留原档" in loc("#sr-foot").inner_text()
        assert "keep_original" not in page.evaluate("__callArgs.filter(c=>c.name==='verify_save_object_copy').at(-1).args")
        page.evaluate("__defer.verify_save_object_copy=true")
        loc("#sr-whole-verify").click()
        page.wait_for_function("__pending.verify_save_object_copy?.length===1")
        loc("#sr-back-copy").click()
        page.evaluate("v=>{__defer.verify_save_object_copy=false;__pending.verify_save_object_copy.shift().resolve(v)}",response)
        assert not loc("#sr-whole").count() and "副本复核通过" not in loc("#sr-foot").inner_text()
        for invalid in [dict(whole,source_sha256="f"*64),dict(whole,serials=[]),
                        dict(whole,proof=dict(whole["proof"],removed_bytes=0))]:
            page.evaluate("v=>__F.rehearse_save_objects=v",dict(sample["single"],whole_copy=invalid))
            loc("#sr-try").click()
            assert "不一致" in loc("#sr-foot").inner_text() and not loc("#sr-whole-export").count()
        blocked=dict(ready=False,reason="无法排除引用",blocked={str(o["serial"]):"关联记录"})
        page.evaluate("v=>__F.rehearse_save_objects=v",dict(sample["single"],whole_copy=blocked))
        loc("#sr-try").click()
        assert "需保留 1 项" in loc("#sr-whole").inner_text() and not loc("#sr-whole-export").count()
        assert not loc("#sr-unpick-blocked").count()
        fit("whole-protected")
        page.evaluate("__defer.rehearse_save_objects=true")
        loc("#sr-try").click()
        page.wait_for_function("__pending.rehearse_save_objects?.length===1")
        loc("#sr-discard").click()
        page.evaluate("p=>{__defer.rehearse_save_objects=false;__pending.rehearse_save_objects.shift().resolve(p)}",sample["single"])
        assert not loc("#sr-proof").count() and loc("#sr-picks").is_hidden()
        assert "演练对象表" not in loc("#sr-foot").inner_text()
        assert not loc("#sr-save-plan").count()
        def load_plan(value, wait=True, name="save-object-plan.json"):
            loc("#sr-plan-file").set_input_files(dict(name=name,mimeType="application/json",
                buffer=json.dumps(value,ensure_ascii=False).encode("utf8")))
            if wait:
                page.wait_for_function("!document.querySelector('#sr-load-plan').disabled")
        page.evaluate("v=>__F.read_save_object_plan=v",saved["result"])
        load_plan(saved["document"],name="wrong.txt")
        assert "JSON" in loc("#sr-foot").inner_text() and not page.evaluate("__calls.includes('read_save_object_plan')")
        load_plan(saved["document"])
        assert "已恢复 1 项" in loc("#sr-foot").inner_text(),loc("#sr-foot").inner_text()
        assert loc("#sr-filter").input_value()=="picked" and loc("[data-sr-pick]:checked").count()==1
        assert loc("#sr-left").input_value()==str(t["col"]) and loc("#sr-top").input_value()==str(t["row"])
        assert loc("#sr-copy").is_enabled() and not loc("#sr-copy-proof, #sr-proof, #sr-save-plan").count()
        page.fill("#sr-query","none_here")
        page.fill("#sr-query","")
        assert loc("#sr-copy").is_enabled() and loc("#sr-left").input_value()==str(t["col"])
        fit("loaded-copy")
        for expr in ["v.targets[0].col++","v.action.left++","v.source[0].id='other'","v.serials[0]++","v.executed=true",
                     "v.source_sha256='1'.repeat(64)","v.sha256='d'.repeat(64)","v.moving++","v.fixed--"]:
            page.evaluate("v=>{__F.read_save_object_plan=v;"+expr+"}",saved["result"])
            load_plan(saved["document"])
            assert "不一致" in loc("#sr-foot").inner_text()
            assert loc("[data-sr-pick]:checked").count()==1 and loc("#sr-copy").is_enabled()
        page.evaluate("v=>__F.read_save_object_plan=v",sample["take_plan"]["result"])
        load_plan(sample["take_plan"]["document"])
        assert loc("#sr-copy").is_disabled() and loc("#sr-left").input_value()==""
        assert not loc("#sr-proof, #sr-copy-proof").count()
        page.evaluate("__defer.read_save_object_plan=true")
        load_plan(saved["document"],False)
        page.wait_for_function("__pending.read_save_object_plan?.length===1")
        loc("#sr-discard").click()
        page.evaluate("v=>{__defer.read_save_object_plan=false;__pending.read_save_object_plan.shift().resolve(v)}",saved["result"])
        page.wait_for_function("!document.querySelector('#sr-load-plan').disabled")
        assert not loc("[data-sr-pick]:checked").count() and loc("#sr-picks").is_hidden()
        page.fill("#sr-query",f"{o['id']} #{o['serial']}")
        loc(".sr-group [data-sr-object]").first.click()
        assert str(o["serial"]) in loc("#sr-detail").inner_text()
        fit("object")
        loc("#sr-detail [data-sr-room]").first.click()
        assert loc("#sr-mask").count() == 1
        page.fill("#sr-query", "no_such_object")
        assert not loc("#sr-mask").count() and not loc("#sr-go").count()
        close()
        page.evaluate("""()=>{
          const r=__F.get_save_structure_review,p=r.report;
          let col=0;
          for(const [id,name] of [['dwarf_ghost','矮人幽灵'],['goblin_airship','地精飞艇'],['alien_spaceshuttle','外星飞船']]){
            while(p.objects.some(o=>o.col===col&&o.row===0))col++;
            p.objects.push({name,id,row:0,col,moving:true,serial:4294967293-p.moving,
                  on_map:true,same:1,at_cell:1,rooms:[],matched:[]});
            p.moving++;
          }
          r.backup={ok:false,error:'备份读取期间发生变化'};
        }""")
        open_panel()
        assert "移动对象" in loc("#sr-foot").inner_text()
        loc('[data-sr-mode="objects"]').click()
        page.select_option("#sr-filter","moving")
        assert loc("#sr-list [data-sr-object]").count()==report["moving"]+3
        assert not loc("#sr-list [data-sr-pick]").count()
        for entry in loc("#sr-list [data-sr-object]").all():
            entry.evaluate("e=>e.closest('details').open=true")
            entry.click()
            assert "不作为结构锚点" in loc("#sr-detail").inner_text()
            assert not loc("#sr-detail [data-sr-room]").count()
        fit("ghost")
        close()
        page.evaluate("v=>__F.get_save_structure_review=v", data)
        page.evaluate("()=>{__F.get_save_structure_review.backup={ok:false,error:'备份读取期间发生变化'}}")
        open_panel()
        loc('[data-sr-mode="changes"]').click()
        assert "备份读取期间发生变化" in loc("#sr-detail").inner_text()
        assert not loc("[data-sr-change]").count()
        close()
        # Reuse the candidate comparison that belongs to this exact map.
        page.evaluate("v=>__F.get_save_structure_review=v", data)
        # Combine true disk data and deliberately constructed same-cell changes.
        page.evaluate("""()=>{
          const b=__F.get_save_structure_review.backup;
          const p=__F.get_save_structure_review.report;
          Object.assign(b,{ok:true,sha256:'b'.repeat(64),added:1,removed:1,renumbered:1,marker_changes:1,
             before_count:p.objects.length,after_count:p.objects.length,before_rooms:p.rooms.length,
             after_rooms:p.rooms.length,rooms_changed:true});
          if(!b.candidate_layers){
            b.candidate_layers={};
            for(const c of p.rooms.flatMap(r=>r.candidates))for(const d of c.differences)
              b.candidate_layers[(d.row*__F.get_save_structure_review.width+d.col)*2+Number(d.layer==='inner')]=d.actual;
          }
          const names=['<img src=x>','goblin_airship','test_b'];
          b.rows=names.map((name,i)=>({id:name,name,col:1,row:2,on_map:true,moving:i===1,
            before:i===1?[]:[11+i],after:i===2?[]:[14+i]}));
          b.rows.push({id:'portal',name:'主传送门',col:2,row:1,on_map:true,moving:false,before:[29],after:[29],changed_markers:[29]});
        }""")
        open_panel()
        loc('[data-sr-mode="changes"]').click()
        assert loc("[data-sr-change]").count() == 4
        page.select_option("#sr-filter", "marker")
        loc("[data-sr-change]").click()
        assert "同号标记变化 #29" in loc("#sr-detail").inner_text()
        page.select_option("#sr-filter", "plus")
        loc("[data-sr-change]").click()
        assert "不作为结构锚点" in loc("#sr-detail").inner_text()
        page.select_option("#sr-filter", "serial")
        loc("[data-sr-change]").click()
        s = loc("#sr-detail").inner_text()
        assert all(v in s for v in ["<img src=x>", "#11", "#14"]) and not loc("#save-structures img").count()
        fit("backup")
        close()
        page.evaluate("v=>__F.get_save_structure_review=v", data)
        panel_failure("()=>{__F.get_save_structure_review.sha256='0'.repeat(64)}")
        panel_failure("()=>{__F.get_save_structure_review.report.layers++}")
        panel_failure("()=>{__F.get_save_structure_review.report.moving++}")
        panel_failure("()=>{__F.get_save_structure_review.report.objects[0].moving=true;__F.get_save_structure_review.report.moving++}")
        if any(c["differences"] for r in report["rooms"] for c in r["candidates"]):
            if data["backup"]["ok"]:
                panel_failure("()=>{delete __F.get_save_structure_review.backup.candidate_layers}")
                panel_failure("()=>{__F.get_save_structure_review.backup.candidate_layers={}}")
            for expr in ["c.differences[0].col=-1","c.matched++","c.differences[0].actual_id=65536",
                         "c.differences[0].layer='water'","c.object_review.matched++","c.record_index++",
                         "c.drawing=null","c.drawing[0]='?'","c.shared_extras++","c.gap_extras++",
                         "c.drawing=c.drawing.map(l=>l.replaceAll('!','+'))"]:
                panel_failure("()=>{const c=__F.get_save_structure_review.report.rooms.flatMap(r=>r.candidates).find(c=>c.differences.length);"+expr+"}")
        panel_failure("()=>{__F.get_save_structure_review.report.rooms.find(r=>r.template).template_key='bad'}")
        panel_failure("()=>{__F.get_save_structure_review.report.objects[0].on_map=!__F.get_save_structure_review.report.objects[0].on_map}")
        panel_failure("()=>{__F.get_save_structure_review.report.rooms.find(r=>r.template).template.layers[0]='99'}")
        panel_failure("()=>{__F.get_save_structure_review.can_delete=true}")
        panel_failure("()=>{__F.get_save_structure_review.backup={ok:true,rows:[],added:3,removed:1}}")
        page.evaluate("__defer.get_save_structure_review=true")
        loc("#saved-structures").click()
        page.wait_for_function("__pending.get_save_structure_review?.length===1")
        page.evaluate("""()=>{
            const s=document.querySelector('#saved-slot');
            s.selectedIndex=(s.selectedIndex+1)%s.options.length;
            s.dispatchEvent(new Event('change',{bubbles:true}));
            __pending.get_save_structure_review.shift().resolve(__F.get_save_structure_review);
        }""")
        assert not loc("#save-structures").count() and loc("#saved-structures").is_disabled()
        assert not page.evaluate("__calls.some(n=>/confirm_offline|restore_save|backup_save|map_scan|delete_structure|export_map/.test(n))")
        assert not errors and not page.evaluate("window.__CTW_ERRORS?.length"), errors
        print(f"OK {w}x{h} scale {scale} {len(report['rooms'])} rooms {len(report['objects'])} objects")
    finally:
        page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    parser.add_argument("--changes-only", action="store_true")
    args = parser.parse_args()
    if args.output:
        args.output.mkdir(exist_ok=True, parents=True)
    result = capture()
    with sync_playwright() as pw:
        chromium = pw.chromium.launch(executable_path=CHROME, headless=True)
        try:
            for width, height, factor in [(1280, 760, 1), (1100, 680, 1.5), (1600, 1000, 1.25)]:
                replay(chromium, result, width, height, factor, args.output, args.changes_only)
        finally:
            chromium.close()
