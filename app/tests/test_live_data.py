"""真实数据界面的离线回归：使用实际 dist 页面和替身 IPC，不读写游戏进程。

运行：D:\\Python\\python.exe app\\tests\\test_live_data.py --output <结果目录>
依赖本机已有的 Playwright / Chrome，无需安装或启动桌面软件。
"""
from pathlib import Path
import argparse
import copy
import json
import sys
from playwright.sync_api import sync_playwright

APP = Path(__file__).resolve().parents[1]
CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
NAMES = ["雅各布", "利奥", "托德", "戴恩", "阿德莲娜", "丽芙"]


def stock_source(pid):
    return dict(pid=pid, world_session="b"*64, catalog_token="c"*64)


def stock_result(pid, entries, locked=0):
    return dict(stock_source(pid), ok=True, readback_ok=True, missing=[], applied=len(entries), top_up=False,
                changed_values=sum(a != b for _, _, a, b in entries), locked=locked,
                verified=[dict(name_en=name, slot=slot, before=a, qty=b)
                          for name, slot, a, b in entries])


def whole_result(preview):
    return dict(stock_source(789), ok=True, snapshot="d"*64, quantity=777,
                total=14, applied=13, changed=12, changed_values=12, skipped=1,
                added=3, increased=5, decreased=4, cleared=0, unchanged=1,
                readback_ok=not preview, written=0 if preview else 12, preview=preview)


def fixtures():
    structure_snapshot = json.loads((APP / "src-tauri/src/data/structure_templates.json").read_text(encoding="utf-8"))
    structure_rows = [{"file": name, "name": label, "category": category,
                       "width": width, "height": height, "header_ok": header_ok, "bounds": bounds, "template_version": version,
                       "placeable": name.isascii() and len(name) <= 512}
                      for name, width, height, header_ok, _size, label, category, _category_id, bounds, version in structure_snapshot]
    return {
        "connection_status": {"connected": True, "pid": 123, "reason": "离线回归替身"},
        "sync_local_data": {
            "ok": True, "game_root": r"D:\Steam\steamapps\common\CraftTheWorld",
            "source": "已保存的游戏目录",
            "files": {"resource_files": 4, "recipe_files": 6,
                      "other_xml_files": 3, "mod_dirs": 2, "mod_files": 1},
        },
        "choose_local_game_dir": {
            "ok": True, "game_root": r"E:\CraftTheWorld",
            "source": "手动选择", "different_installation": True,
            "files": {"resources": 5, "recipes": 7, "other_xml_files": 2,
                      "mod_dirs": 1, "mod_files": 0, "mod_resources": 2, "mod_recipes": 1,
                      "translations": 17, "mod_translations": 2, "tech_trees": 10, "structure_templates": 1367},
        },
        "read_embedded_data": {
            "ok": True, "features": 71, "translations": 3066,
            "structures": len(structure_rows), "valid_structures": sum(r["header_ok"] for r in structure_rows),
            "pandora_events": True, "tech_trees": 6,
        },
        "get_update_info": {
            "ok": True, "current_version": "2.1.0", "package_ready": False,
            "message": "自动安装需要独立发布并签名的 Rust 更新包。",
        },
        "check_for_update": {
            "ok": True, "available": False, "package_ready": False,
            "reference_release": {"tag": "v9.0.0", "notes": "参考发布说明"},
        },
        "get_procurement_catalog": {
            "ok": True, "gold": 999, "total": 2, "page": 0, "page_size": 80,
            "rows": [
                {"id": "iron_ore", "name": "铁矿石", "price": 480, "pack": 40, "stock": 120},
                {"id": "bread", "name": "面包", "price": 160, "pack": 20, "stock": 30},
            ],
        },
        "modify_shop_entry": {
            "ok": True, "name_en": "iron_ore", "price": 520, "qty": 50,
            "before_price": 480, "before_qty": 40,
        },
        "get_item_quick_settings": {
            "ok": True, **stock_source(789), "choices":{"wood":"木头","iron_ore":"铁矿石","bread":"面包"}, "items": [
                {"id": "iron_ore", "title": "铁矿石", "qty": 200, "current_qty": 120, "available":True, "slot":"0x18", "lock": False},
                {"id": "bread", "title": "面包", "qty": 50, "current_qty": 30, "available":True, "slot":"0x19", "lock": True},
            ],
        },
        "get_ctw_enhancement_state": {
            "ok": True, "features": [
                {"key": "resource_floor", "name": "资源与金币保底", "available": True,
                 "resource_enabled": False, "resource_min": 85,
                 "coins_enabled": True, "coins_min": 850, "state": "installed"},
                {"key": "build_time_multiplier", "name": "建造时间倍率", "available": True,
                 "enabled": True, "value": 0.5, "state": "installed"},
                {"key": "craft_speed_multiplier", "name": "制作速度倍率", "available": True,
                 "enabled": False, "value": 10.0, "state": "installed"},
                {"key": "pyramid_spell_limit", "name": "忽略金字塔法术限制", "available": True,
                 "enabled": False, "value": 1.0, "state": "installed"},
                {"key": "spawn_marker_spell_limit", "name": "忽略召唤标记法术限制", "available": True,
                 "enabled": True, "value": 1.0, "state": "installed"},
            ],
        },
        "set_ctw_enhancement": {
            "ok": True, "key": "build_time_multiplier", "enabled": True,
            "value": 0.25, "verified": True,
        },
        "set_ctw_resource_floor": {
            "ok": True, "resource_enabled": True, "resource_min": 300,
            "coins_enabled": False, "coins_min": 1200, "verified": True,
        },
        "preview_all_item_quantities": whole_result(True),
        "set_all_item_quantities": whole_result(False),
        "get_tech_definitions": {"ok":True,"trees":[
            {"source":"local","file":"data/default_techtree.csv","nodes":[
                {"id":"forge_basic","title":"基础锻造","column":0,"row":0,"level":1,"parents":[],"children":["steel_work"],"recipes":[{"id":"ladder","title":"梯子"}]},
                {"id":"steel_work","title":"钢铁加工","column":0,"row":1,"level":3,"parents":["forge_basic"],"children":[],"recipes":[{"id":"steel_plate","title":"钢板"}]}]},
            {"source":"embedded","file":"default_techtree.csv","nodes":[
                {"id":"forge_basic","title":"<内嵌>","column":1,"row":1,"recipes":[]}]}]},
        "get_tech_tree": {
            "ok": True,"graph_known":True, "count": 3, "completed": 1,
            "group_titles": ["路线 1", "路线 2"],
            "nodes": [
                {"id": "forge_basic", "title": "基础锻造", "group": 0, "index": 0,"parents":[],"children":["steel_work"],
                 "state": 2, "state_text": "已完成", "progress": 1.0},
                {"id": "steel_work", "title": "钢铁加工", "group": 0, "index": 1,"parents":["forge_basic"],"children":["magic_core"],
                 "state": 1, "state_text": "可研究", "progress": 0.0},
                {"id": "magic_core", "title": "魔法核心", "group": 1, "index": 0,"parents":["steel_work"],"children":[],
                 "state": 0, "state_text": "锁定", "progress": 0.0},
            ],
        },
        "get_tech_node_detail": {
            "ok": True, "scope": "本地科技定义（非当前存档解锁状态）",
            "node": {"id": "steel_work", "key": "steel_work", "title": "钢铁加工",
                     "level": 2, "column": 1, "row": 0,
                     "recipes": ["steel_sword", "steel_plate"]},
            "prerequisites": [{"id": "forge_basic", "title": "基础锻造"}],
            "next_nodes": [{"id": "magic_core", "title": "魔法核心"}],
        },
        "set_tech_node_state": {
            "ok": True, "changed": True, "node": "steel_work", "before": 1,
            "after": 2, "message": "节点已更新并同步关联配方",
        },
        "unlock_all_technology": {"ok": True, "changed": 2, "failed": []},
        "get_pandora_events": {"ok": True, "events": [
            {"key": "miner_luck", "id": "miner_luck", "title": "矿工好运",
             "category": "宝藏与资源", "source": "本体", "original_weight": 1,
             "placement": "游戏自动选址", "conditions": []},
            {"key": "miner_luck#2", "id": "miner_luck", "title": "矿工好运",
             "category": "宝藏与资源", "source": "本体", "original_weight": 2,
             "placement": "游戏自动选址", "conditions": ["仅 winter"]},
            {"key": "evil_nest", "id": "evil_nest", "title": "邪恶巢穴",
             "category": "敌对与挑战", "source": "本体", "original_weight": 3,
             "placement": "游戏自动地面选址", "conditions": []},
        ]},
        "get_pandora_status": {"ok": True, "countdown_seconds": 123.5, "verification": "未验证",
                               "chest_exists": False, "chest_count": 0},
        "get_wave_catalog": {
            "ok": True, "read_only": True,
            "game_root": r"D:\Steam\steamapps\common\CraftTheWorld",
            "source_sha256": "a" * 64,
            "ratios_sha256": "d" * 64,
            "editable": [
                dict(file="data/Components/Highland/MonstersWaves.xml",file_revision="b"*64,
                     index=0,id="Highland",field="spawns_max_count",before="50",integer=True),
                dict(file="data/Components/Highland/MonstersWaves.xml",file_revision="b"*64,
                     index=1,id="Highland",field="difficult_ratio",before="0.15",integer=False),
                dict(file="data/Components/PrimalCraft/MonstersWaves.xml",file_revision="c"*64,
                     index=0,id="PrimalCraft",field="spawns_max_count",before="150",integer=True),
                dict(file="data/wave.xml",file_revision="d"*64,
                     index=0,id="skeleton",field="weight",before="15",integer=False),
            ],
            "components": [
                {"name": "Highland", "file": "data/Components/Highland/MonstersWaves.xml",
                 "sha256": "b" * 64,
                 "fields": [
                     {"name": "spawns_max_count", "value": "50", "kind": "integer"},
                     {"name": "difficult_ratio", "value": "0.15", "kind": "number"}],
                 "populations": []},
                {"name": "PrimalCraft", "file": "data/Components/PrimalCraft/MonstersWaves.xml",
                 "sha256": "c" * 64,
                 "fields": [{"name": "spawns_max_count", "value": "150", "kind": "integer"}],
                 "populations": [{"group": "population", "entries": [
                     {"monster": "primal_raptor", "weight": 10},
                     {"monster": "primal_triceratops", "weight": 3}]}]},
            ],
            "ratios": [
                {"name": "skeleton", "weight": 15, "count": None, "level": None,
                 "exclude_planets": None, "necessarily": True},
                {"name": "gargoyley", "weight": 1.5, "count": 4, "level": 8,
                 "exclude_planets": None, "necessarily": False},
            ],
            "warnings": [],
        },
        "get_pandora_queue": {"ok": True, "keys": [], "limit": 100},
        "get_pandora_override_status": {"ok": True, "state": "ready"},
        "force_pandora_event": {"ok": True, "restart_required": True, "message": "已写入预设，请重启"},
        "restore_pandora_events": {"ok": True, "count": 1, "restart_required": True, "message": "已恢复，请重启"},
        "set_pandora_spawn_timer": {"ok": True, "before": 123.5, "after": 60},
        "get_port_status": {
            "counts": {"已接入": 2, "未接入": 1},
            "features": {"F001": "已接入", "F014": "未接入", "F007": "部分接入"},
        },
        "get_save_manager_catalog": {
            "ok": True,
            "current": "slot2",
            "slots": [{"slot": "slot2", "folder": "x", "profile": "x",
                       "files": [{"name": "game1.sav", "size": 1050479, "modified_ms": 1700000000000}],
                       "total_bytes": 2048000, "modified_ms": 1700000000000,
                       "difficulty": "usual_medium", "mods": []}],
        },
        "get_operation_history": {
            "ok": True,
            "history": [
                {"id": 3, "kind": "dwarf_training", "title": "矮人培养预设",
                 "before": "1 名矮人", "after": "目标技能等级 100.00",
                 "at_ms": 1700000002000, "undoable": True, "redoable": False,
                 "scope": "runtime", "verification_state": "pending_reentry"},
                {"id": 2, "kind": "gold", "title": "重进复核金币",
                 "before": "2018", "after": "3018", "at_ms": 1700000001000,
                 "undoable": True, "redoable": False, "scope": "runtime",
                 "verification_state": "pending_reentry",
                 "target": {"kind": "gold", "value": 3018}},
                {"id": 1, "kind": "gold", "title": "金币调整",
                 "before": "1018", "after": "2018", "at_ms": 1700000000000,
                 "undoable": True, "redoable": False}],
        },
        "confirm_runtime_operation_reentry": {
            "ok": True, "kind": "gold", "expected": 3018, "live": 3018,
            "state": "reentry_confirmed", "message": "重进存档后数值与操作快照一致",
        },
        "get_operation_history_state": {
            "ok": True,
            "undo": {"id": 1, "title": "金币调整"},
            "redo": None,
            "history_count": 3,
        },
        "get_dwarf_equipment_catalog": {
            "ok": True,
            "by_class": {},
            "by_index": {"348": {"value": 348, "id": "helmet_iron", "name": "铁头盔", "class": "helmet"}},
        },
        "read_dwarf_equipment": {
            "ok": True,
            "slots": [
                {"key": "helmet", "title": "头盔", "value": 348},
                {"key": "pick", "title": "镐", "value": -1},
            ],
        },
        "read_dwarf_skills": {
            "ok": True,
            "skills": [{"id": "miner", "title": "采矿", "value": 15.0, "record": "0x100"}],
        },
        "get_skills": {
            "ok": True, "base": "0x200", "prod": 1, "harden": 1, "mana": 1, "educ": 1,
        },
        "native_skill_upgrade": {
            "ok": True, "native": 1, "level": 2, "message": "原生升级已完成",
        },
        "get_dwarf_spawn_options": {
            "ok": True,
            "spawn_skills_enabled": True,
            "spawn_skill_limit": 3,
            "growth_mode": "native", "growth_note": "",
            "max_skills": 3,
            "names": {
                "male": [{"index": 0, "name": "阿尔"}],
                "female": [{"index": 0, "name": "贝拉"}],
            },
            "skills": [{"id": "miner", "name": "采矿"}],
        },
        "spawn_native_dwarf": {
            "ok": True, "created": True, "before_count": 6, "after_count": 7,
        },
        "get_dwarf_training_profiles": {
            "ok": True,
            "profiles": [{"id": "miner", "name": "矿工",
                           "skills": [{"id": "miner", "name": "采矿"}]}],
            "equipment_slots": [{"key": "helmet", "title": "头盔",
                                 "options": [{"value": 42, "id": "iron_helmet", "name": "铁头盔"}]}],
        },
        "preview_equipment_loadout": {
            "pid":123,"ok": True, "revision": "a"*64, "changed": 1, "profile": {"id":"equipment_only"},
            "rows": [{"idx": 0, "name": "雅各布", "address":"0x10000", "skill_changes": [],
                      "equipment_changes": [{"key": "helmet", "name": "头盔","before": -1, "after": 42}]}],
            "skipped": [{"idx":i,"name":name,"address":hex(0x10000+i*128),"reason":"装备已符合方案"} for i,name in enumerate(NAMES) if i],
        },
        "apply_equipment_loadout": {
            "ok": True,"pid":123, "changed":1, "revision":"a"*64,"readback_ok":True,"profile":{"id":"equipment_only"},
        },
        "save_dwarf_skills": {
            "ok": True, "failures": [], "written": [{"id": "miner", "value": 42.5}],
            "note": "只改已有技能槽的数值",
        },
        "mana_apply_operation": {
            "pid":789, "world_session":"b"*64, "before_current":20, "before_max":41,
            "ok": True, "changed": True, "readback_ok": True,
            "current": 41.0, "maximum": 41.0,
        },
        "mana_apply_max_operation": {
            "pid":789, "world_session":"b"*64, "before_current":20, "before_max":41,
            "ok": True, "changed": True, "readback_ok": True,
            "current": 20.0, "maximum": 500.0,
        },
        "get_mana_control_state": {
            "ok": True, "state": "verified", "current": 20.0, "maximum": 41.0,
        },
        "get_dwarf_backpack": {            "ok": True, "items": [], "count": 0, "capacity": 8, "base_capacity": 8,
            "capacity_note": "Worker 基础背包上限", "state": "verified",
        },
        "set_dwarf_backpack_capacity": {
            "ok": True, "count": 1, "before": 8, "after": 30,
            "changed": True, "readback_ok": True,
        },
        "set_all_dwarf_backpack_capacity": {
            "ok": True, "target": 30, "count": 6, "changed": [], "failed": [],
        },
        "read_dwarves": {
            "ok": True, "count": 6, "error": None,
            "dwarves": [
                {"index": i, "address": hex(0x10000 + i * 128), "name": name,
                 "gender": "男" if i % 2 == 0 else "女", "hp": i + 1.25, "max_hp": 10.0,
                 "satiety": 7.5, "x": 111 + i, "y": 40 + i}
                for i, name in enumerate(NAMES)
            ]
        },
        "get_map_favorite_blocks": {"ok": True, "ids": [0, 5]},
        "save_map_favorite_blocks": {"ok": True, "ids": [0, 5, 17]},
        "map_scan": {
            "ok": True, "width": 40, "height": 20, "cells": 800, "signature": "map-a",
            "pid": 789, "world_session": "b"*64,
            "front": [8 if i == 420 else (i//40)//4 for i in range(800)],
            "w2": [17 if i == 315 else 65535 for i in range(800)],
            "bg": [12]*800, "water": [132]*800, "explored": [1]*800,
            "dwarves": [{"name": "同名", "address": hex(0x10000+i*128), "row": 2+i*3, "col": 3+i*5}
                        for i in range(6)]
        },
        "map_find_resource": {"ok": True, "signature": "map-a", "resource_id": 17, "truncated": False,
                              "cells": [{"row": 7, "col": 35, "layer": "inner"}]},
        "set_map_write_enabled": {"ok": True, "write_enabled": True, "edit_limit": 128,
                                  "pid": 789, "signature": "map-a", "world_session": "b"*64},
        "get_creature_list": {
            "ok": True, "pid": 123, "world_session": "b"*64,
            "error": None, "dwarves": None, "pets": None,
            "creatures": [
                {"entry": hex(0x30000 + i * 4), "object": hex(0x40000 + i * 64),
                 "vtable": hex(0xBE0270), "id": "zombie", "name": "僵尸",
                 "category": "monster", "hp": 9.0 + i, "secure": True,
                 "creature_token": f"{0x30000 + i * 4:08x}:{0x40000 + i * 64:08x}:{0xBE0270:08x}:zombie"}
                for i in range(4)
            ] + [
                {"entry": hex(0x31000 + i * 4), "object": hex(0x41000 + i * 64),
                 "vtable": hex(0xBBDAC0), "id": "medved", "name": "熊",
                 "category": "other", "hp": 213.5, "secure": False,
                 "creature_token": f"{0x31000 + i * 4:08x}:{0x41000 + i * 64:08x}:{0xBBDAC0:08x}:medved"}
                for i in range(3)
            ]
        },
        "get_item_states": {"ok": True, "fav": ["live_item_12", "live_item_2"], "scrap": [],
                            "world": ["live_item_2"], "proof": {"live_item_2": "<b>原备注</b>"}},
        "get_locked_items": {"ok": True, "locked": [{"name": "live_item_4", "qty": 1500}]},
        "apply_item_quick_selection": stock_result(123, [
            (f"live_item_{i}", hex(0x20000+i*16), 200+i, 0) for i in (2, 12)]),
        "set_proof": {"ok": True},
        "toggle_fav": {"ok": True, "enabled": False},
        "read_items": {
            "ok": True, "slots": 2314, "stocked": 13, "error": None,
            "items": [
                {"name_cn": f"真实物品{i}", "name_en": f"live_item_{i}",
                 "qty": 200 + i, "slot": hex(0x20000 + i * 16)}
                for i in range(13)
            ]
        },
        "read_gold": {"ok": True, "value": 0, "pid": 123, "base": 0x540000, "world_session": "b"*64},
        "read_basics": {
            "ok": False, "pid": 123, "gold": 0, "world_session": "b"*64, "mana_current": 20, "mana_max": 41,
            "level": 6, "xp": 5502, "xp_next": 10000, "timer_seconds": None,
            "errors": ["波次对象尚未初始化"]
        },
        "get_gold_economy_state":{"ok":True,"current":250,"pid":789,"world_session":"b"*64,
            "rule":{"mode":"floor","floor":50},
            "builtins":{"建造档":{"mode":"floor","floor":100000},"测试档":{"mode":"fixed","fixed":999999},
                        "生存档":{"mode":"floor","floor":5000}},
            "presets":{"<建造>":{"mode":"floor","floor":0,"ceiling":800}}},
        "get_xp_control_state": {"ok": True, "pid":789, "world_session":"b"*64, "xp": 150, "level": 2, "next_xp": 200,
            "level_start_xp": 100, "progress_percent": 50, "remaining": 50,
            "target_supported": True, "max_level": 40, "native_pending": False},
        "xp_apply_progress": {"ok":True,"pid":789,"world_session":"b"*64,"changed":True,"native":True,
            "requested_xp":800,"readback_ok":True,"before":{"xp":150,"level":2,"next_xp":200,"level_start_xp":100},
            "after":{"xp":800,"level":5,"level_start_xp":800,"next_xp":1000}},
        "read_time": {
            "ok": True, "day_count": 11, "current": 310.0, "cycle": 620.0,
            "phase": "黄昏",
            "bounds": {"day_end": 300.0, "sunset_mid": 330.0, "night_begin": 360.0,
                       "night_end": 560.0, "sunrise_mid": 590.0, "cycle": 620.0},
            "error": None
        },
        "cast_magic_collect": {"ok": True, "col": 12, "row": 8, "resource": "mcollect"},
        "cast_magic_collect_full_map": {"ok": True, "col": 12, "row": 8, "radius": 240, "resource": "mcollect"},
        "get_magic_portal_duration_multiplier": {
            "ok": True, "state": "verified", "installed": False,
            "enabled": False, "value": 1.0, "available": True,
        },
        "get_portals": {
            "ok": True, "state": "verified",
            "portals": [
                {"object": 1048576, "timer_address": 1049024, "timer": 92.5,
                 "locked": False, "active": True, "slots": [1]},
                {"object": 1049600, "timer_address": 1050048, "timer": 145.0,
                 "locked": True, "active": True, "slots": [2]},
            ],
        },
        "get_monster_portal_event_state": {
            "ok": True, "pid": 789, "world_session":"b"*64, "read_only": True, "state": "进行中",
            "verification": "未验证",
            "detail": {"enabled": 1, "state": 2, "portal_count": 2, "countdown":252.5, "signature":"world-a",
                       "wave_count": 4, "manager": "0x700000"},
        },
        "get_wave_countdown_state": {
            "ok": True, "pid":789, "world_session":"b"*64, "read_only": True, "countdown_seconds": 252.5,
            "wave_entities": 4, "manager": "0x700000",
        },
        "get_timer_locks": {
            "ok": True, "pid":789, "world_session":"b"*64,
            "mana_reserve": {"enabled":False,"low_percent":30,"restore_percent":80},
            "locks": {"gold":{"enabled":False,"target":None},
                       "mana":{"enabled":False,"target":None},
                       "mana_max":{"enabled":False,"target":None},
                       "xp":{"enabled":False,"target":None},
                       "countdown": {"enabled": False, "target": None},
                       "game_time": {"enabled": False, "target": None},
                       "game_speed": {"enabled": False, "target": None},
                       "pandora": {"enabled": False, "target": None}},
        },
        "set_timer_lock": {
            "ok": True, "pid":789, "world_session":"b"*64, "kind": "countdown", "enabled": True, "target": 252.5,
        },
        "get_portal_director_presets": {
            "ok": True, "count": 1,
            "presets": {
                "营地双门夹击": {
                    "strategy": "双门夹击", "duration": 60,
                    "points": [[208, 84], [304, 84]],
                    "options": {"center_col": 256, "center_row": 84,
                                "radius": 48, "count": 2,
                                "height_strategy": "贴合地表"},
                },
            },
        },
        "save_portal_director_preset": {
            "ok": True, "name": "新红门方案",
            "plan": {"strategy": "单门测试", "duration": 90,
                     "points": [[256, 84]], "options": {}},
        },
        "copy_portal_director_preset": {
            "ok": True, "name": "营地双门副本",
            "plan": {"strategy": "双门夹击", "duration": 60,
                     "points": [[208, 84], [304, 84]], "options": {}},
        },
        "rename_portal_director_preset": {
            "ok": True, "name": "营地双门改名",
        },
        "export_portal_director_presets": {
            "ok": True, "file": "C:\\CraftWorldModifier\\config\\portal_director_presets.export.json",
        },
        "import_portal_director_presets": {
            "ok": True, "imported": 1, "count": 2,
        },
        "scan_map_structures": {
            "ok": True, "pid":789, "signature":"map-a", "count": 3, "empty_records": [{"index": 0}],
            "structures": [{"name": "重叠登记区域（归属待确认）", "col": 107, "row": 66,
                "focus_col": 119, "focus_row": 74, "occupancy_state": "estimated",
                "occupied_cells": 163, "linked_objects": [{"id": "portal"}],
                "can_delete": False}],
        },
        "get_structure_catalog": {"ok": True, "count": len(structure_rows), "rows": structure_rows},
        "get_structure_resource_status": {"ok": True, "state": "已验证",
             "game_file_available": True},
        "set_portal_timer": {"ok": True, "state": "verified", "before": 92.5, "timer": 180.0},
        "add_portal_time": {"ok": True, "state": "verified", "before": 92.5, "timer": 152.5},
        "toggle_portal_lock": {"ok": True, "locked": True, "timer": 92.5},
        "close_portal": {
            "ok": True, "state": "verified", "before": 92.5, "timer": 0.0,
            "message": "已请求关闭传送门，游戏恢复运行后会自行清理对象",
        },
        "get_special_entity_catalog": {
            "ok": True, "count": 3,
            "categories": [{"category": "建筑", "count": 2}, {"category": "装饰", "count": 1}],
            "rows": [
                {"id": "dragon_egg", "name": "龙蛋", "category": "装饰", "supported": True,
                 "batch_allowed": True, "note": "孵化由游戏接管", "live_count": 2},
                {"id": "portal", "name": "主传送门", "category": "建筑", "supported": True,
                 "batch_allowed": False, "note": "生成后需重进存档初始化", "live_count": 1},
                {"id": "test_unverified", "name": "未验收实体", "category": "建筑", "supported": False,
                 "note": "尚未通过原生生成验收", "live_count": 0},
            ],
        },
        "spawn_special_entity": {
            "ok": True, "pid": 789, "world_session": "b"*64,
            "created": True, "entity_id": "dragon_egg",
            "col": 10, "row": 20, "address": "0x500000",
        },
        "spawn_special_entity_batch": {
            "ok": True, "pid": 789, "world_session": "b"*64,
            "count": 3, "created_count": 3, "created": [], "failures": [],
        },
        "set_magic_portal_duration_multiplier": {
            "ok": True, "enabled": True, "value": 2.0, "verified": True,
        },
        "get_magic_items": {
            "ok": True, "count": 1, "located_count": 1,
            "items": [{"id": "magic_collect", "title": "收集魔法", "located": True,
                       "record": "0x100", "score": 2,
                       "fields": [{"name": "use_mana", "label": "法力", "type": "int",
                                   "kind": "int", "value": 5, "default": 5, "located": True},
                                  {"name": "radius", "label": "范围", "type": "int",
                                   "kind": "int", "value": 10, "default": 10, "located": True}]}],
        },
    }


INIT = """
try { localStorage.setItem("ctw.updates.onStartup", "0"); } catch {}
window.__F = FIXTURE;
window.__defer = {};
window.__pending = {};
window.__calls = [];
window.__callArgs = [];
window.__TAURI__ = {core: {invoke: (name, args) => {
    __calls.push(name);
    __callArgs.push({name: name, args: args});
    if (__defer[name]) return new Promise((resolve, reject) => {
        (__pending[name] ||= []).push({resolve, reject});
    });
    if (name==='get_tech_node_detail' && args.node_key==='forge_basic') {
        return Promise.resolve({ok:true,scope:'本地科技定义',node:{id:'forge_basic',recipes:['ladder']}});
    }
    return Promise.resolve(structuredClone(__F[name] || {}));
}}};
"""


def _world_controls(data):
    """Only the broad regression uses this session. Keep shared fixtures neutral."""
    session = dict(pid=789, build=27594712, writable=True, read_only=False, world_session="b"*64)
    data["get_ctw_enhancement_state"].update(session)
    data["preview_equipment_loadout"]["pid"] = session["pid"]
    data["apply_equipment_loadout"]["pid"] = session["pid"]
    data["get_other_features"] = dict(session, ok=True, features=[
        dict(key=key, status="on" if key=="infinite_items" else "off")
        for key in ("infinite_items","infinite_mana","instant_tech","mega_xp","infinite_health",
                    "no_hunger","fast_climb","portal_mana","reveal_map")])
    data["set_ctw_enhancement"].update(session)
    return session


def check_game_directory(browser, check, errors, output):
    """One IPC interaction and one delayed reply across game sessions."""
    f = fixtures()
    f["sync_local_data"].update(source="Steam 游戏库", build_id="27408575",
                                game_root=r"J:\游戏库 二\steamapps\common\CraftTheWorld")
    f["choose_local_game_dir"].update(manual_directory=True)
    page = browser.new_page(viewport={"width": 1100, "height": 680})
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_default_timeout(5000)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=tools")
        page.evaluate("() => CTWLive.refresh()")
        page.evaluate("navigate('tools','data')")
        page.wait_for_function("document.querySelector('#local-data-mode')?.textContent.includes('27408575')")
        auto = page.locator('[data-v2="auto-game-folder"]')
        source = page.locator("#local-data-source")
        check("自定义 Steam 库默认自动识别", source.input_value().startswith("J:")
              and auto.is_hidden() and "Steam 游戏库" in page.locator("#local-data-status").inner_text())
        check("数据页无需额外配置个人技能",
              not page.locator("[data-slot-storage],[data-slot-install],[data-install-change]").count()
              and not page.evaluate("__calls.some(k=>['get_slot_storage_status','configure_slot_storage'].includes(k))"))
        page.locator('[data-v2="choose-game-folder"]').click()
        auto.wait_for()
        check("手动目录允许切回当前游戏", source.input_value().startswith("E:")
              and "当前游戏不同" in page.locator("#local-data-warning").inner_text())
        page.evaluate("() => { __F.choose_local_game_dir = {...__F.sync_local_data,source:'当前游戏进程'}; }")
        auto.click()
        auto.wait_for(state="hidden")
        check("自动识别携带明确请求，清除旧安装提示", source.input_value().startswith("J:")
              and not page.locator("#local-data-warning").inner_text().strip()
              and page.evaluate("__callArgs.filter(c=>c.name==='choose_local_game_dir').map(c=>c.args.automatic)") == [False, True])
        page.evaluate("() => {__defer.sync_local_data=true;}")
        page.locator('[data-v2="sync-local"]').click()
        page.wait_for_function("__pending.sync_local_data?.length===1")
        page.evaluate("() => {__F.connection_status.pid++; __F.sync_local_data.game_root='K:/新目录'; __defer.sync_local_data=false;}")
        page.evaluate("()=>CTWLive.refresh()")
        page.evaluate("() => __pending.sync_local_data[0].resolve({...__F.sync_local_data,game_root:'J:/旧目录'})")
        page.wait_for_function("document.querySelector('#local-data-source')?.value==='K:/新目录'")
        check("丢弃上个游戏进程迟到的目录结果", not errors and auto.is_hidden())
    finally:
        page.close()


def check_market_reads(browser, check, errors, output):
    """Catalog completeness, paging, selection and permissions in the actual build."""
    f=fixtures()
    f["connection_status"].update(pid=789,read_only_build=27313933)
    rows=[dict(id=f"item_{i:03d}",name=f"物品 {i}",price=3,pack=4,stock=i,
               category="甲" if i<80 else "乙") for i in range(100)]
    f["get_procurement_catalog"]=dict(ok=True,pid=789,rows=rows,total=len(rows),gold=23)
    f["get_resource_tech_control_state"]=dict(ok=True,pid=789,hidden_count=2,total=150,
        rows=[dict(id="ore",name="矿",index=1,shop_count=5,stock=0,price=None),
              dict(id="soil",name="土",index=4,shop_count=10,stock=20,price=5),
              dict(id="mud",name="泥土",index=45,shop_count=12,stock=None,price=7)],
        inventory_summary=dict(stocked=1,empty=1,unknown=1,priced=2),
        tech_count=3,tech_done=1,tech_state_histogram={"0":1,"1":1,"2":1})
    f["get_resource_tech_control_state"]["hidden_count"]=3
    page=browser.new_page(viewport={"width":1280,"height":760})
    page.set_default_timeout(5000)
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))

    def show(key):
        page.evaluate("k=>navigate('items',k)",key)
        page.evaluate("()=>CTWLive.refresh()")
    def update(key,value):
        page.evaluate("([k,v])=>__F[k]=v",[key,value])
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=items")
        show("quick")
        check("只读常用物资不加载保底或激活规则",
              page.locator('[data-common-item]').count()==2
              and not page.locator('#quick-floor,[data-resource-floor],#resource-min,#coin-min,[data-v2=apply-floor]').count()
              and not page.evaluate("__calls.some(k=>['get_ctw_enhancement_state','set_ctw_resource_floor'].includes(k))"))
        show("hidden")
        check("隐藏资源显示本局科技并隐藏写入入口",
            "可研究 1 项" in page.locator("#hidden-tech").inner_text() and
            page.locator("[data-v2=show-hidden]").is_hidden() and not page.locator("[data-hidden-check]").count())
        check("隐藏资源可有库存，包量与每包标价单列",
              "有库存 1" in page.locator("#hidden-summary").inner_text() and
              page.locator('[data-hidden-row="4"] td').all_inner_texts()[1:]==["10","5","20","#4"])
        for group,expected in [("stocked",[4]),("empty",[1]),("unknown",[45]),("priced",[4,45]),("unpriced",[1])]:
            page.select_option("#hidden-scope",group)
            check("隐藏资源筛选 "+group,page.locator("[data-hidden-row]").evaluate_all(
                "rows=>rows.map(r=>Number(r.dataset.hiddenRow))")==expected)
        page.select_option("#hidden-scope","all")
        page.fill("#hidden-filter","#4")
        check("编号精确查找不误中 45",page.locator("[data-hidden-row]").count()==1)
        page.fill("#hidden-filter","SOIL")
        check("按资源 ID 过滤",page.locator("[data-hidden-row]").count()==1)
        modified=copy.deepcopy(f["get_resource_tech_control_state"])
        modified.update(tech_error="本局科技不完整",tech_count=None,tech_done=None)
        modified["rows"][1].update(name="<新物品>",shop_count=7)
        update("get_resource_tech_control_state",modified)
        page.locator("[data-v2=refresh-hidden]").click()
        check("同数量旧条目刷新，科技失败不影响资源", "<新物品>" in page.locator("[data-hidden-row]").inner_text()
              and not page.locator("新物品").count() and "本局科技不完整" in page.locator("#hidden-tech").inner_text())
        damaged=copy.deepcopy(modified)
        damaged["inventory_summary"]["stocked"]=2
        update("get_resource_tech_control_state",damaged)
        page.locator("[data-v2=refresh-hidden]").click()
        check("库存汇总与逐项不符时撤销旧显示","统计不一致" in page.locator(".hidden-list").inner_text()
              and page.locator("#hidden-summary").is_hidden() and page.locator("#hidden-scope").is_disabled())
        modified["rows"][1]["index"]=1
        update("get_resource_tech_control_state",modified)
        page.locator("[data-v2=refresh-hidden]").click()
        check("重复隐藏编号拒绝显示","编号重复" in page.locator(".hidden-list").inner_text() and
            page.locator("#hidden-count").inner_text()=="—")
        show("shop")
        rows_ui=page.locator("[data-shop-product]")
        check("每页只绘制 50 件商品", page.locator(".shop-scroll").evaluate("e=>e.clientHeight>120") and rows_ui.count()==50)
        page.locator('[data-shop-page="1"]').click()
        check("第二页包含末件商品并禁用下一页",rows_ui.count()==50
              and rows_ui.last.get_attribute("data-shop-product")=="item_099"
              and page.locator('[data-shop-page="1"]').is_disabled())
        page.select_option("#shop-category","乙")
        page.fill("#shop-filter","ITEM_099")
        check("分类和搜索覆盖分页之外的目录",rows_ui.count()==1 and "物品 99" in rows_ui.inner_text())
        rows_ui.click()
        check("只读目录按行选中且不启用本局编辑",page.locator("#shop-entry-id").inner_text()=="item_099"
              and page.locator("#shop-entry-price").input_value()=="3"
              and page.locator("#shop-entry-qty").input_value()=="4"
              and page.locator("[data-live-shop-entry-save]").is_disabled())
        check("不加载商品下拉、预算、采购或配方缺料",not page.locator('#shop-entry-name,#cart-rows,[data-shop-tab],#procure-recipe-select').count()
              and not page.evaluate("__calls.some(k=>/procurement_(cart|recipe)|export_procurement/.test(k))"))
        update("get_procurement_catalog",dict(f["get_procurement_catalog"],total=200))
        page.evaluate("()=>CTWLive.refresh()")
        check("拒绝不完整目录并清空编辑", "目录不完整" in page.locator("#shop-panel").inner_text()
              and not rows_ui.count() and page.locator("#shop-entry-price").input_value()=="")
        update("get_procurement_catalog",f["get_procurement_catalog"])
        page.evaluate("()=>CTWLive.refresh()")
        update("connection_status",dict(connected=False,reason="游戏已关闭"))
        page.evaluate("()=>CTWLive.refresh()")
        check("断开后清除商店和价格并禁止提交",not rows_ui.count() and
              page.locator("#shop-entry-price").input_value()=="" and page.locator("[data-live-shop-entry-save]").is_disabled())
        update("connection_status",f["connection_status"])
        page.evaluate("()=>navigate('tools','diagnostics')")
        page.evaluate("()=>CTWLive.refresh()")
        check("诊断页不再显示采购预算",not page.locator("[data-procure-check]").count())
    finally:
        page.close()


def check_reference_pages(browser, check, errors, output, *, non_map=False):
    """Exercise mismatched versions, late results and offline page switches."""
    f=fixtures()
    f["connection_status"].update(pid=789,read_only_build=27313933)
    f["map_scan"].update(width=50,height=20,cells=1000,signature="equal",pid=789,
        front=[0]*998+[12,12],w2=[65535]*999+[12],water=[0]*1000,bg=[0]*1000,explored=[1]*1000)
    ref=dict(ok=True,source=dict(state="regional",matching=1,different_cells=1,materials=2),
        materials=[dict(id=0,title="土",name="dirt",front=998,inner=0),
                   dict(id=12,title="<石头>",name="stone",front=1,inner=0)],excluded=[999])
    f["compare_map_materials"]=ref
    f["get_port_status"]=json.loads((APP/"src-tauri/src/data/port_status.json").read_text(encoding="utf-8"))
    f["export_port_summary"]=dict(ok=True,count=71,method_count=206,path="reports/test-report.json")
    _world_controls(f)  # A writable response cannot override the read-only connection.
    f["get_dwarf_spawn_options"]=dict(ok=True,catalog_only=True,source="embedded",
        names=dict(male=[dict(index=0,name="小明"),dict(index=1,name="小明")],
                   female=[dict(index=0,name="木兰")]),skills=[dict(id="miner",name="采矿")])
    page=browser.new_page(viewport={"width":1280,"height":760})
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.set_default_timeout(6000)
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    def update(key,value):
        page.evaluate("([k,v])=>__F[k]=v",[key,value])
    def show(page_id,view=""):
        page.evaluate("a=>navigate(...a)",[page_id,view])
        page.evaluate("()=>CTWLive.refresh()")
    def close():
        page.locator('.dialog-head [data-action="close-dialog"]').click()
    def world_read_only():
        page.goto((APP/"dist/index.html").as_uri()+"?page=world")
        show("world")
        check("本局红门状态与世界首页一致",page.locator("#director-countdown").inner_text()=="04:13"
              and "红门 2 个" in page.locator("#director-event-detail").inner_text())
        check("只读版拒绝读取旧版常驻效果并清理示例",page.locator(".live-world .switch:disabled").count()==11
              and not page.locator(".live-world .switch.on").count() and not page.evaluate("__calls.includes('get_other_features')"))
        update("get_monster_portal_event_state",dict(f["get_monster_portal_event_state"],pid=1234))
        page.evaluate("()=>CTWLive.refresh()")
        check("首页没有沿用旧进程的倒计时",page.locator("#director-countdown").inner_text()=="—"
              and "进程" in page.locator("#director-event-detail").inner_text())
        show("world","rates")
        check("当前构建的倍率和两项法术限制不可写",not page.locator(
            ".rate-row .switch:enabled,.rates-bottom .switch:enabled,[data-rate-apply]:enabled,.rate-row .switch.on").count()
              and not page.evaluate("__calls.includes('get_ctw_enhancement_state')"))
    def map_reference():
        show("map")
        check("正常刷新不会读磁盘地图",not page.evaluate("__calls.includes('compare_map_materials')"))
        page.locator("[data-map-names]").click()
        page.wait_for_selector("[data-map-mat]")
        check("双层对照明确提示差异格",page.locator("[data-map-mat]").count()==2
              and "1 格" in page.locator("#map-names-note").inner_text())
        page.locator('[data-map-mat="12"]').click()
        check("同一差异格的两层全部排除",page.locator("[data-map-hit]").count()==1
              and "48, 19" in page.locator("[data-map-hit]").inner_text())
        page.locator("[data-map-hit]").first.click()
        check("选格显示真实名称且转义", "<石头> #12" in page.locator("#map-selection-details").inner_text()
              and "&lt;石头&gt;" in page.locator("#map-selection-details").inner_html())
        page.evaluate("()=>{__F.map_scan.front[100]=1;return CTWLive.refresh()}")
        check("同一地图的方块发生变化后撤下旧名称",not page.locator("[data-map-hit]").count()
              and "石头" not in page.locator("#map-selection-details").inner_text())
        update("compare_map_materials",dict(ref,source=dict(ref["source"],state="conflict")))
        page.locator("[data-map-names]").click()
        page.wait_for_function("document.querySelector('#map-names-note').innerText.includes('冲突')")
        check("存档字典冲突时无名称可选",not page.locator("[data-map-mat]").count())
        page.evaluate("()=>{__defer.compare_map_materials=true}")
        page.locator("#map-names-refresh").click()
        page.wait_for_function("__pending.compare_map_materials.length===1")
        page.evaluate("()=>{__F.map_scan.signature='new'; return CTWLive.refresh()}")
        page.evaluate("x=>{__defer.compare_map_materials=false;__pending.compare_map_materials[0].resolve(x)}",ref)
        check("换地图时关闭未完成的对照",not page.locator("#map-names-list").count() and not page.locator("[data-map-hit]").count())
    def catalog():
        show("features")
        entries=json.loads((APP/"player-features.json").read_text(encoding="utf-8"))["features"]
        check("功能总览完整展示当前玩家入口",page.locator("[data-feature-id]").count()==len(entries)
              and not page.locator("[data-port-status],[data-hub-count]").count())
        for label in sorted(set(row['scope'] for row in entries)):
            page.select_option("#feature-status",label)
            check("按使用范围筛选 "+label,page.locator("[data-feature-id]").count()==sum(row['scope']==label for row in entries))
        page.select_option("#feature-status","全部范围")
        check("功能总览不加载开发验收记录",not page.evaluate("__calls.some(n=>['export_port_summary','get_port_status'].includes(n))"))
        for key,selector in [("F017","[data-resident-plan]"),("F049","[data-pt-disk]"),
                             ("saved-map","#saved-slot"),("copies","[data-test-slots]"),("F067","#log-search")]:
            if non_map and key=="saved-map":continue
            show("features")
            page.fill("#feature-search",key)
            page.locator('[data-feature-id="'+key+'"]').click()
            page.wait_for_selector(selector,state="attached")
            check("玩家功能入口 "+key,page.locator(selector).count()==1)
        check("打开功能目录不会更改存档",not page.evaluate("__calls.some(k=>['create_slot_session','change_slot_session','open_slot_session'].includes(k))"))
        update("connection_status",dict(connected=False))
        show("creatures")
        page.locator("[data-dwarf-catalog]").click()
        page.wait_for_selector("#dwarf-catalog-rows")
        check("离线目录同名分列且不显示生成操作",page.locator("#dwarf-catalog-rows>div").count()==2
              and not page.locator("[data-live-dwarf-spawn-confirm]").count()
              and page.evaluate("__callArgs.find(c=>c.name==='get_dwarf_spawn_options').args.catalog_only===true"))
        close()
        check("读取页面没有发起本局写入",page.evaluate("""!__calls.some(k=>
            ['toggle_other_feature','set_ctw_enhancement','spawn_native_dwarf','set_map_write_enabled'].includes(k))"""))
    try:
        world_read_only()
        if not non_map:
            map_reference()
        catalog()
    except BaseException:
        page.screenshot(path=str(output/"reference-error.png"))
        raise
    finally:
        page.close()


def check_wave_catalog(browser, check, errors, output):
    """红门本地资料目录只读展示、组件切换和返回格式校验。"""
    f = fixtures()
    f["connection_status"].update(pid=789, read_only_build=27408575)
    page = browser.new_page(viewport={"width": 1280, "height": 760})
    page.set_default_timeout(6000)
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=world&view=director")
        page.wait_for_function("document.querySelector('[data-v2=\"wave-catalog\"]')")
        page.locator('[data-v2="wave-catalog"]').click()
        page.wait_for_selector("#wave-catalog")
        check("波次目录展示中文规则与通用怪物",
              "高地" in page.locator("#wave-catalog").inner_text()
              and "每波怪物上限" in page.locator("#wave-catalog").inner_text()
              and "骷髅" in page.locator("#wave-catalog").inner_text()
              and "skeleton" in page.locator("#wave-catalog").inner_text()
              and page.locator("#wave-catalog .detail-key").count() >= 4)
        check("波次目录不暴露绝对安装路径且保持只读",
              "D:\\Steam" not in page.locator("#wave-catalog").inner_text()
              and not page.locator("#wave-catalog input").count()
              and page.locator("#wave-catalog select").count() == 1)
        page.select_option("#wave-catalog-component", "PrimalCraft")
        check("切换地图显示相应入侵怪物，默认折叠原始文件名",
              "迅猛龙" in page.locator("#wave-catalog").inner_text()
              and "primal_raptor" in page.locator("#wave-catalog").inner_text()
              and "data/Components/PrimalCraft/MonstersWaves.xml" in page.locator("#wave-catalog").text_content()
              and not page.locator("#wave-catalog .wave-catalog-file").is_visible())
        check("波次资料窄高页面无外层滚动",
              page.evaluate("() => { const d=document.querySelector('.dialog'); return d.scrollHeight <= d.clientHeight + 1 && document.querySelector('main').scrollHeight <= document.querySelector('main').clientHeight + 1; }"))
        bad = copy.deepcopy(f["get_wave_catalog"])
        bad["components"][0]["sha256"] = "bad"
        page.evaluate("value => { __F.get_wave_catalog = value; }", bad)
        page.locator(".dialog-head [data-action=\"close-dialog\"]").click()
        page.locator('[data-v2="wave-catalog"]').click()
        page.wait_for_selector("#wave-catalog")
        check("异常摘要被拒绝并给出读取失败",
              "返回格式不完整" in page.locator("#wave-catalog").inner_text())
    finally:
        page.close()


def check_object_positions(browser, check, errors, output):
    """单独核对实体面板，不使用实际游戏。"""
    f=fixtures()
    f["connection_status"].update(connected=True,pid=789,read_only_build=27313933)
    f["map_scan"].update(signature="map-a",pid=789)
    f["get_special_entity_catalog"].update(signature="map-a",pid=789,live_scan_ok=True)
    entities=[dict(id="portal",name="主传送门",col=11,row=8,address="0x10003"),
              dict(id="dragon_egg",name="<龙蛋>",col=6,row=8,address="0x10001"),
              dict(id="dragon_egg",name="<龙蛋>",col=12,row=8,address="0x10002")]
    good=dict(ok=True,signature="map-a",world_session="b"*64,state="verified",precise=False,pid=789,
              transient_failures=0,count=len(entities),entities=entities)
    f["scan_map_world_objects"]=good
    page=browser.new_page(viewport={"width":1280,"height":760})
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.set_default_timeout(5500)
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    def update(value):
        page.evaluate("v=>__F.scan_map_world_objects=v",value)
    def close():
        page.locator('.dialog-head [data-action="close-dialog"]').click()
    def choose():
        page.locator('[data-v2="selected-entities"]').click()
        page.wait_for_selector("[data-object-status]")
    try:
        page.goto((APP / "dist/index.html").as_uri()+"?page=map")
        page.evaluate("()=>CTWLive.refresh()")
        page.locator('.secondary-nav [data-go="map"][data-view="entities"]').click()
        page.wait_for_selector("[data-object-type]")
        check("地图实体入口直接打开完整目录",not page.locator(".dialog-overlay").count()
              and not page.locator("[data-entity-create]").count())
        choose()
        page.wait_for_selector("[data-object-map]")
        check("没有选区时不自行扩到全图",not page.evaluate("__calls.includes('scan_map_world_objects')"))
        page.select_option("[data-object-scope]","all")
        page.wait_for_selector(".object-groups summary")
        check("同类实体按 ID 折叠，坐标按需展开",page.locator(".object-groups summary").count()==2
              and "3 个锚点" in page.locator("[data-object-status]").inner_text()
              and not page.locator("[data-object-focus]").count())
        page.fill("[data-object-search]","dragon")
        page.locator(".object-groups summary").click()
        page.wait_for_selector("[data-object-focus]")
        check("筛选后只显示该类型的真实坐标并转义名称",
              page.locator("[data-object-focus]").all_inner_texts()==["6, 8","12, 8"]
              and "<龙蛋>" in page.locator(".object-groups").inner_text())
        page.locator('[data-object-pick]').first.check()
        check("精确勾选仅选择这一项",page.locator('[data-object-selected]').inner_text()=="已选 1 项"
              and not page.locator('[data-object-preview]').is_disabled()
              and page.locator('[data-object-export]').is_hidden())
        page.locator('[data-object-action]').select_option("copy")
        page.locator('[data-object-preview]').click()
        check("复制需要有效落点","坐标" in page.locator('[data-object-result]').inner_text()
              and not page.evaluate("__calls.includes('preview_object_selection')"))
        page.locator('[data-object-action]').select_option("remove")
        area=dict(left=0,top=0,right=f["map_scan"]["width"]-1,bottom=f["map_scan"]["height"]-1)
        target=dict(id="dragon_egg",col=6,row=8)
        projection=dict(ok=True,read_only=True,executed=False,pid=789,signature="map-a",world_session="b"*64,key="selection",action=dict(kind="remove"),
                        area=area,before=3,after=2,source=[target],copies=[],shared=[],inside=2,outside=0)
        # A stray positive capability in an IPC reply cannot override the build.
        page.evaluate("r=>__F.preview_object_selection=r",dict(projection,can_apply=True))
        page.locator('[data-object-preview]').click()
        page.wait_for_selector('[data-object-export]')
        check("只读版本不提供本局应用",page.locator('[data-object-apply]').is_hidden() and
              page.locator('[data-object-confirm]').is_hidden())
        payload=page.evaluate("__callArgs.filter(c=>c.name==='preview_object_selection').at(-1).args")
        check("预览请求绑定来源、区域及单个对象",payload["selected"]==[{**target,"address":"0x10001"}]
              and payload["area"]==area and payload["signature"]=="map-a" and
              payload["world_session"]=="b"*64 and payload["pid"]==789
              and "移除 1 项" in page.locator('[data-object-result]').inner_text())
        page.screenshot(path=str(output / "object-selection.png"))
        page.evaluate("r=>__F.recheck_object_selection=r",dict(projection,same_instances=False,actual=dict(missing=[],unexpected=[]),replaced=[target]))
        page.locator('[data-object-check]').click()
        page.wait_for_function("document.querySelector('[data-object-result]').textContent.includes('实例变化')")
        check("对象被同格替换后不再允许导出",page.locator('[data-object-export]').is_hidden())
        page.fill("[data-object-search]","portal")
        check("筛选移除隐藏选项",page.locator('[data-object-selected]').inner_text()=="已选 0 项"
              and page.locator('[data-object-result]').is_hidden())
        page.fill("[data-object-search]","dragon")
        page.locator(".object-groups summary").click()
        page.wait_for_selector("[data-object-focus]")
        moved=copy.deepcopy(good)
        moved["entities"][1]["col"]=9
        update(moved)
        page.locator("[data-object-focus]").first.click()
        page.wait_for_function("document.querySelector('[data-object-status]')?.textContent.includes('对象已变化')")
        check("定位前移动的对象拒绝沿用旧坐标",not page.locator("[data-object-focus]").count())
        close()
        update(good)
        page.locator('[data-object-type="dragon_egg"]').click()
        page.locator(".object-groups summary").click()
        page.locator("[data-object-focus]").first.click()
        page.wait_for_selector("#coordinate-text")
        check("实体定位只选锚点一格","6, 8" in page.locator("#coordinate-text").inner_text()
              and "· 1 格" in page.locator("#map-selection-details b").inner_text())
        page.locator('.secondary-nav [data-go="map"][data-view="entities"]').click()
        choose()
        page.wait_for_selector(".object-groups summary")
        check("实体管理严格按原地图选区过滤","1 × 1 格 · 1 类 · 1 个锚点" in page.locator("[data-object-status]").inner_text())
        for label,bad in [("缺项",dict(good,count=4)),("不完整",dict(good,transient_failures=1)),
                ("进程",dict(good,pid=123)),("地图",dict(good,signature="map-b")),
                ("重复",dict(good,entities=[entities[0],entities[1],entities[1]])),
                ("越界",dict(good,entities=[entities[0],entities[1],dict(entities[2],col=999)]))]:
            update(bad)
            page.locator("[data-object-refresh]").click()
            page.wait_for_function("!document.querySelector('[data-object-refresh]').disabled")
            check("实体核对失败清空锚点 "+label,not page.locator(".object-groups summary").count()
                  and "重新读取" in page.locator("[data-object-status]").inner_text())
        update(dict(good,entities=[],count=0))
        page.locator("[data-object-refresh]").click()
        page.wait_for_selector(".object-groups .empty-state")
        check("真实空列表与读取失败分开显示","0 个锚点" in page.locator("[data-object-status]").inner_text())
        check("对象核对只读取普通锚点",page.evaluate("__callArgs.filter(c=>c.name==='scan_map_world_objects').every(c=>c.args.precise===false)")
              and not page.evaluate("__calls.some(c=>['delete_special_entities_in_cells','spawn_special_entities','apply_object_selection'].includes(c))"))
        close()
        # Exercise an explicitly editable session entirely in the fake IPC adapter.
        page.evaluate("()=>{__F.connection_status.read_only_build=null;navigate('map');return CTWLive.refresh()}")
        update(good)
        page.locator('[data-map-write-toggle]').click()
        page.wait_for_selector('[data-map-write-toggle][aria-checked="true"]')
        page.locator('.secondary-nav [data-go="map"][data-view="entities"]').click()
        page.locator('[data-object-type="dragon_egg"]').click()
        page.locator('.object-groups summary').click()
        page.locator('[data-object-pick]').first.check()
        L=lambda k: page.locator('[data-object-'+k+']')
        L("preview").click()
        L("apply").click()
        check("移除二次确认前不调用执行命令",L("confirm").inner_text()=="确认移除 1 项" and
              not page.evaluate("__calls.includes('apply_object_selection')"))
        L("cancel").click()
        check("取消保留核对结果且无提交",L("apply").is_visible() and L("confirm").is_hidden() and
              not page.evaluate("__calls.includes('apply_object_selection')"))
        L("apply").click()
        L("action").select_option("copy")
        check("换操作后旧确认失效",L("confirm").is_hidden() and L("apply").is_hidden())
        L("left").fill("0")
        L("top").fill("0")
        moving=dict(projection,action=dict(kind="copy",left=0,top=0),after=4,
                    copies=[dict(target,col=1,row=0)],can_apply=True)
        page.evaluate("r=>__F.preview_object_selection=r",moving)
        L("preview").click()
        check("错误复制落点不可执行",L("apply").is_hidden() and "不一致" in L("result").inner_text())
        moving["copies"][0]["col"]=0
        page.evaluate("r=>__F.preview_object_selection=r",moving)
        L("preview").click()
        L("apply").click()
        check("执行前核对目标与窗口布局",L("confirm").inner_text()=="确认复制 1 项" and
              page.locator('.dialog').evaluate("d=>d.scrollWidth<=d.clientWidth+1&&d.scrollHeight<=d.clientHeight+1"))
        page.evaluate("()=>__defer.apply_object_selection=true")
        L("confirm").click()
        page.wait_for_function("__pending.apply_object_selection?.length===1")
        check("执行请求只允许使用已核对的操作和数量",L("preview").is_disabled() and L("confirm").is_hidden() and
              page.evaluate("__callArgs.filter(c=>c.name==='apply_object_selection').at(-1).args")==
              dict(key="selection",count=1,action=moving["action"]))
        page.evaluate("r=>__pending.apply_object_selection.shift().resolve(r)",dict(ok=True,pid=789,signature="map-a",world_session="b"*64,
            key="selection",requested=1,verified=1,attempted=1,action=moving["action"]))
        page.wait_for_function("document.querySelector('[data-object-status]').textContent.includes('逐项回读')")
        check("应用后不能复用同一份预览",L("apply").is_hidden() and L("preview").is_disabled() and
              not L("pick").count() and page.evaluate("__calls.filter(c=>c==='apply_object_selection').length===1"))
        close()
    except BaseException:
        page.screenshot(path=str(output / "objects-error.png"))
        raise
    finally:
        page.close()


def check_training_read_only(browser, check, errors, output):
    """直接打开培养页，主动打乱名单、预览与背包的返回顺序。"""
    f = fixtures()
    f["connection_status"] = {"connected": True, "pid": 789, "read_only_build": 27313933}
    f["read_dwarves"]["pid"] = 789
    catalog = f["get_dwarf_training_profiles"]
    catalog["pid"] = 789
    catalog["profiles"] += [{"id":key, "name":name, "skills":[]} for key,name in
                            zip(("warrior","builder","farmer","mage"), ("战士","建筑师","农夫","法师"))]
    catalog["equipment_slots"] += [{"key":key, "title":title, "options":[]} for key,title in
                                   zip("armor weapon boots item_1 item_2 axe pick".split(),
                                       "盔甲 武器 鞋子 饰品一 饰品二 斧 镐".split())]
    def pack(i, count, cap):
        return dict(ok=True, pid=789, idx=i, address=f["read_dwarves"]["dwarves"][i]["address"],
                    count=count, capacity=cap, items=[{"id":5, "name":"木材"}]*count)
    f["get_dwarf_backpack"] = pack(0, 2, 6)
    preview = f["preview_equipment_loadout"]
    preview["pid"] = 789
    preview["rows"][0]["address"] = "0x10000"
    page = browser.new_page(viewport={"width":1280, "height":760})
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_default_timeout(5500)
    page.add_init_script(INIT.replace("FIXTURE", json.dumps(f, ensure_ascii=False)))
    def update(key, value):
        page.evaluate("([k,v])=>{__F[k]=v}", [key,value])
    def refresh():
        page.evaluate("()=>CTWLive.refresh()")
    def defer(key):
        page.evaluate("k=>{__defer[k]=true; __pending[k]=[]}", key)
    def resolve(key, value):
        page.evaluate("([k,v])=>{__defer[k]=false; __pending[k][0].resolve(v)}", [key,value])
    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=creatures&view=training")
        page.wait_for_function("document.querySelector('#backpack-cap')?.value==='6'")
        owner = page.locator("#pack-owner")
        cap = page.locator("#backpack-cap")
        pane = page.locator(".preview-pane")
        start = page.locator('[data-v2="preview-training"]')
        check("培养页冷启动直接读名单与背包，初始不请求预览",
              page.locator("[data-live-training-target]").count()==6
              and "已装 2 件" in page.locator("#pack-readout").inner_text()
              and "木材、木材" in page.locator("#pack-readout").inner_text()
              and not page.evaluate("__calls.includes('preview_equipment_loadout')")
              and not page.locator("#population-cap").count())
        check("新版隐藏背包写入入口并保留容量读数",
              cap.is_disabled() and not page.locator(".training-pack button:visible").count())
        check("装备页不再提供职业或全局技能设置", not page.locator('[data-v2="edit-skills"],#training-level,[data-live-training-profile]').count())
        page.locator('[data-v2="training-select-all"]').click()
        page.locator('[data-live-training-equip="helmet"]').select_option("42")
        start.click()
        page.wait_for_selector(".preview-summary")
        check("只读配装按姓名和装备名称展示差异及跳过数",
              "未装备 → 铁头盔" in pane.inner_text() and "将更换 1 人 · 跳过 5 人" in pane.inner_text()
              and "15 → 100" not in pane.inner_text() and pane.locator("button").is_disabled())
        check("最小窗口完整显示八槽与背包栏",page.evaluate("""()=>['#main','.training-main'].every(
            key=>{const el=document.querySelector(key);return el.scrollHeight<=el.clientHeight &&
            el.scrollWidth<=el.clientWidth})""") and page.locator(".equip-picker select").count()==8)
        page.screenshot(path=str(output / "装备与背包-只读.png"))
        update("preview_equipment_loadout",dict(preview,pid=456))
        start.click()
        check("预览拒绝跨进程结果", "进程已变化" in pane.inner_text() and not pane.locator(".preview-summary").count())
        bad=copy.deepcopy(preview)
        bad["rows"][0]["equipment_changes"][0]["after"]=43
        update("preview_equipment_loadout",bad)
        start.click()
        check("预览内容与请求装备不一致时拒绝显示", "字段与目标不一致" in pane.inner_text() and not pane.locator(".preview-summary").count())
        update("preview_equipment_loadout",dict(preview,roster_warning="另有 2 条记录未确认"))
        start.click()
        check("仅个人预览通过时仍显示名单缺失提示","另有 2 条记录未确认" in pane.inner_text()
              and "未装备 → 铁头盔" in pane.inner_text() and pane.locator("button").is_disabled())
        defer("preview_equipment_loadout")
        start.click()
        check("核对装备期间禁用换装与更改方案",page.locator('[data-live-training-equip="helmet"]').is_disabled() and start.is_disabled())
        resolve("preview_equipment_loadout",preview)
        page.locator('[data-live-training-equip="helmet"]').select_option("-1")
        page.locator('[data-live-training-equip="helmet"]').select_option("42")
        check("装备更改后再改回，旧预览失效",not pane.locator(".preview-summary").count())
        update("preview_equipment_loadout",preview)
        start.click()
        page.wait_for_selector(".preview-summary")
        swapped=copy.deepcopy(f["read_dwarves"])
        swapped["dwarves"][0]["name"]="新居民"
        update("read_dwarves",swapped)
        refresh()
        check("名单同址换人时丢弃所选对象和旧预览",
              not page.locator("[data-live-training-target]").first.is_checked()
              and "重新选择并预览" in pane.inner_text() and not pane.locator(".preview-summary").count())
        defer("get_dwarf_backpack")
        owner.select_option(index=1)
        page.wait_for_function("__pending.get_dwarf_backpack.length>=1")
        owner.select_option(index=2)
        page.evaluate("v=>__pending.get_dwarf_backpack[0].resolve(v)",pack(1,1,9))
        page.wait_for_function("__pending.get_dwarf_backpack.length===2")
        check("旧背包已返回而新对象未核对时保持容量为空",cap.input_value()=="")
        update("get_dwarf_backpack",pack(2,1,12))
        page.evaluate("""()=>{__defer.get_dwarf_backpack=false;
            __pending.get_dwarf_backpack[1].resolve(__F.get_dwarf_backpack)}""")
        page.wait_for_function("document.querySelector('#backpack-cap').value==='12'")
        check("快速切换背包对象忽略较早返回的容量",cap.input_value()=="12")
        update("get_dwarf_backpack",pack(1,1,9))
        refresh()
        check("当前背包对象与返回索引不符时清空容量",
              cap.input_value()=="" and "已变化" in page.locator("#pack-readout").inner_text())
        update("get_dwarf_backpack",dict(pack(2,1,12),count=3))
        refresh()
        check("背包件数不符时不能显示为空背包", "数据不完整" in page.locator("#pack-readout").inner_text())
        update("read_dwarves",dict(ok=False,error="名单不可读"))
        refresh()
        check("名单读取失败明确提示且不保留旧背包",not owner.locator("option").count()
              and cap.input_value()=="" and "名单不可读" in page.locator(".training-targets").inner_text())
        update("connection_status",dict(connected=False))
        refresh()
        update("read_dwarves",f["read_dwarves"])
        update("get_dwarf_backpack",pack(0,0,3))
        update("get_dwarf_training_profiles",dict(catalog,equipment_error="装备目录暂不可用",equipment_slots=[]))
        update("connection_status",f["connection_status"])
        refresh()
        page.wait_for_selector("[data-retry-training]")
        page.locator('[data-v2="training-select-all"]').click()
        check("重连清空旧背包和装备，目录缺失时禁止预览",cap.input_value()=="3" and start.is_disabled()
              and not page.locator("[data-live-training-equip]").count())
        update("get_dwarf_training_profiles",catalog)
        page.locator("[data-retry-training]").click()
        page.wait_for_selector("[data-live-training-equip]")
        check("目录重试恢复八个槽位且没有本局写入请求",page.locator("[data-live-training-equip]").count()==8
              and page.evaluate("""()=>!__calls.some(c=>['apply_equipment_loadout','set_dwarf_backpack_capacity',
                  'set_all_dwarf_backpack_capacity','set_dwarf_population_cap','native_skill_upgrade'].includes(c))"""))
    finally:
        page.close()


def check_pet_page(browser, check, errors, output):
    f = fixtures()
    f["connection_status"] = dict(connected=True, pid=789, read_only_build=27313933)
    pets = [
        dict(address="0x17100", pet_type="catowl_pet", hp=0, hp_max=12, hp_state="verified",
             coords_state="verified", x=100.25, y=-8),
        dict(address="0x19200", pet_type="imp_pet", hp=None, hp_max=None,
             hp_state="unverified", coords_state="unverified"),
    ]
    houses = [
        dict(address="0x20100", state="idle", pet_type="catowl_pet", x=101.12, y=6.37),
        dict(address="0x21100", state="empty", pet_type="unknown", x=120.35, y=3.82)
    ]
    sample = dict(ok=True, pid=789, pets=pets, pet_count=2, houses=houses, house_count=2)
    f["get_pet_houses"] = sample
    page = browser.new_page(viewport={"width":1280,"height":760})
    page.on("pageerror", lambda e:errors.append(str(e)))
    page.set_default_timeout(5500)
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    def refresh(result):
        page.evaluate("data=>{__F.get_pet_houses=data;return CTWLive.refresh()}",result)
    try:
        page.goto((APP / "dist/index.html").as_uri() + "?page=creatures&view=pets")
        page.wait_for_selector(".pet-card")
        cards = page.locator(".pet-card")
        panel = page.locator("[data-pet-panel]")
        check("宠物页读取中文类型，已确认的零生命与未知值分开",
              cards.count()==2 and "猫头鹰宠物" in cards.first.inner_text() and "小鬼宠物" in cards.last.inner_text()
              and "0 / 12" in cards.first.inner_text() and "100.25 / -8" in cards.first.inner_text()
              and "未确认" in cards.last.inner_text() and not cards.last.locator(".progress").count())
        check("显示宠物屋位置、生成状态及未知类型",
              page.locator(".house-reading").count()==2 and "101.12 / 6.37" in panel.inner_text()
              and "类型未知" in panel.inner_text() and "已生成 1 座 · 空闲 1 座" in panel.inner_text())
        check("只读宠物页不调用上限查询和本局操作",
              page.locator("#pet-limit-readout").inner_text()=="—" and not panel.locator("button:visible").count()
              and page.locator('[data-v2="heal-pets"]').is_hidden()
              and not page.evaluate("__calls.includes('get_pet_limit_state')"))
        check("最小窗口显示全部宠物区块",page.evaluate("""()=>{const m=document.getElementById('main');
            return m.scrollHeight<=m.clientHeight && m.scrollWidth<=m.clientWidth}"""))
        page.screenshot(path=str(output / "宠物与宠物屋-只读.png"))
        changed=copy.deepcopy(sample)
        changed["pets"][0]["x"]=83.1
        refresh(changed)
        check("生命值未变也能刷新坐标","83.1 / -8" in cards.first.inner_text())
        refresh(dict(sample,ok=False,error="宠物列表不可读",pets=None,pet_count=None))
        check("宠物不可读时保留可信宠物屋并清除旧卡片",
              not cards.count() and "宠物列表不可读" in panel.inner_text()
              and page.locator(".house-reading").count()==2 and page.locator("#live-pet-total").inner_text()=="—")
        refresh(dict(sample,pet_count=3))
        check("数量不匹配时拒绝展示残缺宠物列表","数据不完整" in panel.inner_text() and not cards.count())
        refresh(dict(sample,pid=456))
        check("跨进程宠物与屋均不可用","游戏进程已变化" in panel.inner_text()
              and not cards.count() and not page.locator(".house-reading").count())
        empty=dict(sample,pets=[],houses=[],pet_count=0,house_count=0)
        refresh(empty)
        check("真实空列表展示零只与零座",page.locator("#live-pet-total").inner_text()=="0 只"
              and page.locator("#live-house-total").inner_text()=="0 座" and "布丁" not in panel.inner_text())
        page.evaluate("()=>{__defer.get_pet_houses=true;__pending.get_pet_houses=[];void CTWLive.refresh()}")
        page.wait_for_function("__pending.get_pet_houses.length>=1")
        page.evaluate("()=>{__defer.get_pet_houses=false;__F.connection_status={connected:false};return CTWLive.refresh()}")
        page.evaluate("data=>__pending.get_pet_houses[0].resolve(data)", sample)
        check("断线后晚到宠物列表不能回填",not cards.count() and "请先连接游戏" in panel.inner_text()
              and page.locator("#live-house-total").inner_text()=="—")
        page.evaluate("()=>{__F.connection_status={connected:true,pid:789};__F.get_pet_limit_state={ok:true,pid:789,current_limit:7}}")
        refresh(sample)
        check("具有上限读数的环境使用实际容量",page.locator("#pet-limit-readout").inner_text()=="7"
              and page.locator("#v2-pet-limit").input_value()=="7")
        reordered=dict(sample,pets=list(reversed(pets)))
        page.evaluate("data=>{__F.get_pet_houses=data}",reordered)
        page.locator("[data-pet-edit]").first.click()
        check("宠物列表顺序变化后拒绝在另一只宠物上打开编辑框",
              not page.locator("#pet-health-target").count() and not page.evaluate("__calls.includes('set_pet_health')"))
        page.evaluate("__F.get_pet_limit_state={ok:false,error:'上限未读到'}")
        refresh(sample)
        check("宠物上限读取失败不影响已读取的活动对象",cards.count()==2
              and page.locator("#pet-limit-readout").inner_text()=="—"
              and "上限未读到" in page.locator("#pet-limit-reason").inner_text())
    finally:
        page.close()


def check_dwarf_detail_reads(browser, check, errors, output):
    f=fixtures()
    f["connection_status"]={"connected":True,"pid":789,"read_only_build":27313933}
    f["read_dwarves"]["pid"]=789
    workers=f["read_dwarves"]["dwarves"]
    def identity(i):
        row=workers[i]
        return {"pid":789,"idx":row["index"],"address":row["address"],
                "native_name":row["name"],"gender":row["gender"]}
    def skills(i,value):
        return dict(f["read_dwarf_skills"],**identity(i),
                    skills=[{"id":"miner","title":"采矿","value":value}])
    def equipment(i):
        return dict(f["read_dwarf_equipment"],**identity(i))
    f["read_dwarf_skills"]=skills(0,33)
    f["read_dwarf_equipment"]=equipment(0)
    gear=f["get_dwarf_equipment_catalog"]
    gear.update(pid=789,item_count=400,matched_definitions=1,class_count=2,
                file_only=[{"id":"goggles","name":"护目镜","class":"item"}])
    # Two game numbers can refer to one definition. Count distinct IDs separately.
    gear["by_index"]["349"]=dict(gear["by_index"]["348"],value=349)
    page=browser.new_page(viewport={"width":1280,"height":760})
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.set_default_timeout(5000)
    page.add_init_script(INIT.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
    def update(name,value):
        page.evaluate("([n,v])=>{__F[n]=v}",[name,value])
    try:
        page.goto((APP/"dist/index.html").as_uri()+"?page=creatures")
        page.wait_for_selector("#creature-inspector .equip-slot")
        page.wait_for_selector("[data-edit-skill]")
        check("只读详情绑定首名矮人并显示合法技能",page.locator("[data-edit-skill]").is_disabled()
              and "33.0" in page.locator("[data-edit-skill]").inner_text())
        page.locator("[data-view-equipment]").click()
        page.wait_for_selector("[data-equip-entry]")
        check("本局同名的两个编号均保留，未匹配定义不混入本局",
              page.locator("[data-equip-entry]").count()==2
              and "护目镜" not in page.locator("#equip-rows").inner_text()
              and "另有 1 项仅文件定义" in page.locator("#equip-count").inner_text())
        page.select_option("#equip-class","files")
        page.fill("#equip-search","护目")
        check("仅文件定义可用中文检索，不提供本局编号或已装备标记",
              "goggles" in page.locator("[data-file-equipment]").inner_text()
              and not page.locator("[data-equip-entry], [data-file-equipment] .gold").count()
              and page.locator("[data-file-equipment] .mono").inner_text()=="—")
        page.fill("#equip-search","#348")
        check("编号查询不返回仅文件定义",not page.locator("[data-file-equipment]").count())
        page.select_option("#equip-class","")
        page.fill("#equip-search","#34")
        check("本局装备编号使用精确匹配",not page.locator("[data-equip-entry]").count())
        page.fill("#equip-search","helmet_iron")
        page.select_option("#equip-class","current")
        check("按名称和当前装备筛选目录，不提供提交入口",
              "铁头盔" in page.locator("#equip-rows").inner_text()
              and page.locator("[data-equip-entry]").get_attribute("data-equip-entry")=="348"
              and not page.locator('[data-action="confirm-equip-edit"],[data-equip-edit]').count())
        page.locator('.dialog-head [data-action="close-dialog"]').click()
        broken=copy.deepcopy(gear)
        broken["by_index"]["348"]["name"]="错误映射"
        broken["file_only"][0]["id"]="helmet_iron"
        update("get_dwarf_equipment_catalog",broken)
        page.evaluate("()=>CTWLive.refresh()")
        page.wait_for_selector(".equip-slot")
        page.locator("[data-view-equipment]").click()
        page.wait_for_function("document.querySelector('.equip-catalog')?.innerText.includes('不完整')")
        check("目录定义冲突时档案只保留原编号，不显示错误装备名",
              page.locator(".equip-slot b").first.inner_text()=="348"
              and not page.locator("[data-equip-entry],[data-file-equipment]").count())
        page.locator('.dialog-head [data-action="close-dialog"]').click()
        update("get_dwarf_equipment_catalog",gear)
        page.locator("[data-view-equipment]").click()
        page.wait_for_selector("[data-equip-entry]")
        check("再次打开可重新读取装备目录并恢复档案中的名称",
              page.locator(".equip-slot b").first.inner_text()=="铁头盔"
              and page.locator("[data-equip-entry]").count()==2)
        page.locator('.dialog-head [data-action="close-dialog"]').click()
        update("read_dwarf_skills",dict(skills(1,45),native_name="旧角色"))
        update("read_dwarf_equipment",dict(equipment(1),gender=workers[0]["gender"]))
        page.locator('tr[data-dwarf="1"]').click()
        page.wait_for_function("document.querySelectorAll('[data-retry-detail]').length===2")
        check("同地址姓名或性别变化时拒绝错人详情",not page.locator(".equip-slot,[data-edit-skill]").count()
              and "技能未确认" in page.locator("#creature-inspector").inner_text()
              and "装备未确认" in page.locator("#creature-inspector").inner_text())
        update("read_dwarf_skills",dict(skills(1,45),skills=None))
        page.locator('[data-retry-detail="skills"]').click()
        page.wait_for_selector('[data-retry-detail="skills"]')
        check("缺失技能不按空列表显示","没有个人技能" not in page.locator("#creature-inspector").inner_text())
        update("read_dwarf_skills",skills(1,49))
        update("read_dwarf_equipment",equipment(1))
        for kind in ("skills","slots"):
            page.locator(f'[data-retry-detail="{kind}"]').click()
        page.wait_for_selector("[data-edit-skill]")
        page.wait_for_selector(".equip-slot")
        check("重新读取仅更新当前档案",not page.locator("[data-retry-detail]").count()
              and "49.0" in page.locator("[data-edit-skill]").inner_text()
              and page.locator("[data-edit-skill]").is_disabled())
        update("get_dwarf_backpack",dict(identity(1),ok=True,count=2,capacity=3,
               items=[{"id":9,"name":"木材"},{"id":9,"name":"木材"}]))
        page.locator("[data-backpack-cap]").click()
        page.wait_for_selector('[data-read-pack]')
        check("切换矮人后保留背包内同名物品及件数",page.locator("[data-read-pack] li").all_inner_texts()==["木材"]*2
              and page.locator("[data-read-pack] b").inner_text()=="2 / 3"
              and workers[1]["name"] in page.locator("[data-read-pack]").inner_text())
        page.evaluate("()=>CTWLive.refresh()")
        check("重新读取名单时关闭旧背包详情",not page.locator("[data-read-pack]").count())
        page.evaluate("__defer.get_dwarf_backpack=true")
        page.locator("[data-backpack-cap]").click()
        page.wait_for_function("__pending.get_dwarf_backpack?.length===1")
        page.evaluate("()=>CTWLive.refresh()")
        page.locator("[data-view-equipment]").click()
        check("请求装备目录后不重新打开旧背包",not page.locator("[data-read-pack]").count())
        page.evaluate("""async ()=>{
          __defer.get_dwarf_backpack=false;
          __pending.get_dwarf_backpack.shift().resolve(__F.get_dwarf_backpack);
          await new Promise(requestAnimationFrame);
        }""")
        page.wait_for_selector("[data-equip-entry]")
        check("旧背包响应不能覆盖刷新后打开的装备目录",
              not page.locator("[data-read-pack]").count() and page.locator(".equip-catalog").count()==1)
        page.evaluate("()=>{__pending.read_dwarf_skills=[];__defer.read_dwarf_skills=true; return CTWLive.refresh()}")
        check("刷新档案时清理已显示的旧装备目录",not page.locator(".equip-catalog").count())
        page.wait_for_function("__pending.read_dwarf_skills.length>0")
        page.evaluate("__defer.read_dwarf_skills=false")
        update("read_dwarf_skills",skills(1,61))
        page.evaluate("()=>CTWLive.refresh()")
        page.evaluate("v=>__pending.read_dwarf_skills.forEach(p=>p.resolve(v))",skills(1,22))
        page.wait_for_function("document.querySelector('[data-edit-skill]')?.innerText.includes('61.0')")
        check("同人手动刷新丢弃上一次更慢的结果","61.0" in page.locator("[data-edit-skill]").inner_text())
        all_slots=[dict(key=str(i),title=title,value=348 if i==1 else -1)
                   for i,title in enumerate("头盔 盔甲 饰品1 饰品2 鞋子 镐 斧 武器".split())]
        update("read_dwarf_equipment",dict(equipment(1),slots=all_slots))
        all_skills=[dict(id=str(i),title=title,value=i*21.5) for i,title in enumerate(["矿工","建筑师","厨师"])]
        update("read_dwarf_skills",dict(skills(1,0),skills=all_skills))
        roster=[dict(workers[i%6],index=i,address=hex(0x10000+128*i)) for i in range(14)]
        update("read_dwarves",dict(f["read_dwarves"],count=len(roster),dwarves=roster))
        page.evaluate("()=>CTWLive.refresh()")
        page.wait_for_function("document.querySelectorAll('.equip-slot').length===8 && document.querySelectorAll('[data-edit-skill]').length===3")
        for width,height in [(1600,1000),(1280,760)]:
            page.set_viewport_size({"width":width,"height":height})
            check(f"14 人、3 项技能和 8 个槽位在 {width}×{height} 下只有名单滚动",
                  page.evaluate("""()=> {
                    const panel=document.querySelector('#creature-inspector'), list=document.querySelector('.creature-scroll');
                    return [panel,document.querySelector('main')].every(n=>n.scrollHeight<=n.clientHeight+1 && n.scrollWidth<=n.clientWidth+1)
                      && list.scrollHeight>list.clientHeight && document.querySelectorAll('tr[data-dwarf]').length===14;
                  }"""))
        page.screenshot(path=str(output/"worker-detail.png"))
        check("读取档案全程没有提交游戏操作",not page.evaluate(
            "__calls.some(c=>['save_dwarf_skills','write_dwarf_equipment','write_dwarf_fields','set_dwarf_backpack_capacity'].includes(c))"))
    finally:
        page.close()


def run(output, *, non_map=False):
    from contextlib import ExitStack, contextmanager
    checks, errors, failures = [], [], []
    result = {}
    @contextmanager
    def section(label):
        try:
            yield
        except Exception as exc:
            exc.add_note(label)
            raise

    def require(name, condition):
        # Preserve a failing exit code but finish independent checks for a complete report.
        (checks if condition else failures).append(name)
    fixture = fixtures()
    world = _world_controls(fixture)
    connected = dict(world, connected=True, reason="离线回归替身")
    fixture["connection_status"].update(build=27594712, writable=True, read_only=False, world_session="b"*64)
    expected_session = dict(expected_pid=world["pid"], expected_world_session=world["world_session"])
    for key in ("get_magic_items","get_portals","get_magic_portal_duration_multiplier",
                "cast_magic_collect","cast_magic_collect_full_map","get_pandora_status","set_pandora_spawn_timer"):
        fixture[key].update(pid=world["pid"], world_session=world["world_session"])
    fixture["get_pandora_status"].update(
        build=world["build"], executed=False, read_only=False, generator_serial=321, phase="countdown",
        chests=[], can_set_timer=True, can_set_next=True, restart_required=False)
    fixture["set_pandora_spawn_timer"].update(readback_ok=True)
    for key in ("read_items", "get_locked_items"):
        fixture[key].update(stock_source(123))
    with sync_playwright() as pw, ExitStack() as cleanup:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        cleanup.callback(browser.close)
        page = browser.new_page(viewport={"width": 1600, "height": 1000})
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(INIT.replace("FIXTURE", json.dumps(fixture, ensure_ascii=False)))

        def check(name, condition):
            assert condition, name
            checks.append(name)

        def update(command, value):
            page.evaluate("([key,value]) => { __F[key] = value; }", [command, value])

        def refresh():
            page.evaluate("() => CTWLive.refresh()")

        def defer(command):
            page.evaluate("key => { __defer[key] = true; __pending[key] = []; }", command)

        def request():
            page.evaluate("""() => {
                window.__previousRefresh = window.__requestedRefresh;
                window.__requestedRefresh = CTWLive.refresh();
            }""")

        def finish_request():
            page.evaluate("() => window.__requestedRefresh")

        def resolve(command, index, value):
            page.evaluate("([key,index,value]) => { __pending[key][index].resolve(value); }",
                          [command, index, value])

        def wait_pending(command, count):
            page.wait_for_function("([key,count]) => (__pending[key] || []).length >= count",
                                   arg=[command, count])

        def report():
            error=sys.exc_info()[1]
            if error is not None:
                failures.append(f"{type(error).__name__}: {error}")
            result.update(passed=len(checks), checks=checks, page_errors=errors, failures=failures,
                          ipc_commands=sorted(set(page.evaluate("window.__calls || []"))),
                          version=page.evaluate("window.__CTW_LIVE_VERSION"),
                          scope=("非地图" if non_map else "全流程")+" · 实际 dist 页面 + 替身 IPC，未读写真实游戏")
            (output / "离线回归结果.json").write_text(
                json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
        cleanup.callback(report)

        with section("生物、物品、数值、存档与世界"):
            page.goto((APP / "dist/index.html").as_uri() + "?page=creatures")
            page.wait_for_function("document.querySelector('#creature-inspector h2')?.textContent === '雅各布'")
            check("首次显示 6 位真实矮人与对应详情", page.locator("[data-dwarf]").count() == 6)
            skill_session = dict(pid=123, world_session="b"*64)
            skill_snapshot = dict(skill_session, address=512, levels=[1,1,1,1])
            update("get_skills", dict(fixture["get_skills"], **skill_session, expected=skill_snapshot))
            upgrade = dict(skill_session, ok=True, verified=True, native=False, levels=[2,1,1,1])
            update("native_skill_upgrade", upgrade)
            check("居民详情仅保留个人技能",not page.locator('[data-action="edit-skills"]').count())
            page.evaluate("navigate('items','tech')")
            refresh()
            page.locator('[data-v2="edit-skills"]').click()
            craft = page.locator('[data-native-skill-upgrade="craft"]')
            craft.wait_for()
            check("全局技能显示同一会话的四项初始等级",
                  page.locator('.dialog input[id^="skill-"]').evaluate_all("a=>a.map(e=>e.valueAsNumber)")==skill_snapshot["levels"])
            defer("native_skill_upgrade")
            craft.evaluate("b=>{b.click();b.click()}")
            wait_pending("native_skill_upgrade",1)
            check("升级等待回读期间禁止重复提交",
                  craft.is_disabled() and page.locator('[data-library-fields] input:disabled').count()==4
                  and page.locator('[data-action=confirm-skills]').is_disabled())
            native_calls = page.evaluate("__callArgs.filter(c=>c.name==='native_skill_upgrade').map(c=>c.args)")
            check("全局技能仅提交一次 craft 和升级前的完整会话快照",
                  native_calls==[dict(skill_key="craft",expected=skill_snapshot)])
            update("get_skills", dict(fixture["get_skills"], **skill_session, prod=2,
                                      expected=dict(skill_snapshot, levels=upgrade["levels"])))
            page.evaluate("__defer.native_skill_upgrade=false")
            resolve("native_skill_upgrade",0,upgrade)
            page.wait_for_selector('[data-native-skill-upgrade]',state="detached")
            check("已验证回包才提示全局技能成功",
                  "已核对全局技能等级" in page.locator("#toast-root").inner_text()
                  and page.evaluate("__calls.filter(k=>k==='native_skill_upgrade').length===1"))
            page.locator('[data-v2="edit-skills"]').click()
            craft.wait_for()
            check("已核实的非原生升级后只更新制作等级",
                  page.locator('.dialog input[id^="skill-"]').evaluate_all("a=>a.map(e=>e.valueAsNumber)")==upgrade["levels"])
            page.locator('.dialog-head [data-action="close-dialog"]').click()
            update("get_skills",fixture["get_skills"])
            page.evaluate("navigate('creatures')")
            refresh()
            for i in [4, 2, 5, 0, 4]:
                # 在同一个 JavaScript 任务里检查点击后的结果，防止先回退再补画也算通过。
                value = page.evaluate("""i => {
                    document.querySelector('[data-dwarf="'+i+'"]').click();
                    return {name: document.querySelector('#creature-inspector h2').textContent,
                            rows: document.querySelectorAll('[data-dwarf]').length,
                            text: document.querySelector('#dwarf-body').textContent};
                }""", i)
                assert value["name"] == NAMES[i] and value["rows"] == 6 and "雅各布" in value["text"]
            check("连续点击后同步保留真实行数、姓名与详情，无占位回退", True)
            page.locator('[data-creature-checkall]').check()
            check("全选按真实 6 位计数", page.locator("#dwarf-selected").inner_text() == "6")
            page.locator("#dwarf-search").fill("丽芙")
            check("生物搜索使用真实姓名", page.locator("[data-dwarf]").count() == 1)
            page.locator("#dwarf-search").fill("")
            # 状态筛选：替身里 6 位矮人 hp 都低于 max_hp、饱食度都是 7.5，
            # 所以 健康=0 行、受伤=6 行、饥饿=0 行、全部状态=6 行。
            # 点一次换一档，用轮询等「标签和行数同时到位」，不靠固定延时。
            status_chip = page.locator('[data-action="creature-filter"]')

            def cycle_status(expected_label, expected_rows):
                status_chip.click()
                page.wait_for_function(
                    "([label, rows]) => {"
                    "  const chip = document.querySelector('[data-action=\"creature-filter\"]');"
                    "  return !!chip && chip.textContent.trim() === label"
                    "    && document.querySelectorAll('[data-dwarf]').length === rows;"
                    "}",
                    arg=[expected_label, expected_rows],
                    timeout=8000,
                )

            cycle_status("健康", 0)
            cycle_status("受伤", 6)
            cycle_status("饥饿", 0)
            cycle_status("全部状态", 6)
            check("生物状态筛选按真实生命与饱食度过滤，且标签同步", True)
            page.locator('[data-dwarf="4"]').click()
            reordered = copy.deepcopy(fixture["read_dwarves"])
            reordered["dwarves"].reverse()
            update("read_dwarves", reordered)
            refresh()
            check("刷新重排后按对象地址保留选择和勾选",
                  page.locator("#creature-inspector h2").inner_text() == NAMES[4]
                  and page.locator("#dwarf-selected").inner_text() == "6")
            page.locator('[data-action="theme"]').click()
            page.wait_for_function("document.querySelectorAll('[data-dwarf]').length === 6")
            check("主题切换重画后保留真实数据", page.locator("#creature-inspector h2").inner_text() == NAMES[4])
            page.locator('[data-action="theme"]').click()
            page.screenshot(path=str(output / "修复后-生物管理.png"))

            page.evaluate("navigate('items')")
            page.wait_for_function("document.querySelectorAll('[data-item]').length === 13")
            check("物品完整渲染 13 项，超过原模板 10 行", page.locator("[data-item]").count() == 13)
            page.locator('[data-item="12"]').click()
            check("点击最后一项后详情、库存与物品 ID 来自同一对象",
                  "真实物品12" in page.locator("#item-inspector").inner_text()
                  and "212" in page.locator("#item-inspector").inner_text()
                  and "live_item_12" in page.locator("#item-inspector").inner_text()
                  and "商店单价" in page.locator("#item-inspector").inner_text())
            page.locator("#item-search").fill("LIVE_ITEM_12")
            check("物品按真实 ID 搜索且不区分大小写", page.locator("[data-item]").count() == 1)
            page.locator("#select-all-items").check()
            check("全选只影响筛选结果", page.locator("#bulk-label").inner_text() == "已选 1 项")
            page.locator("#item-search").fill("")
            check("取消筛选后勾选和详情保持", page.locator("[data-check]:checked").count() == 1
                  and page.locator("#item-inspector h2").inner_text() == "真实物品12")
            page.screenshot(path=str(output / "修复后-物品管理.png"))
            page.locator('[data-action="item-options"]').click()
            column = page.locator('[data-inventory-column="prices"]')
            column.click()
            refresh()
            check("自定义列同步隐藏表头和单价且刷新后保留",
                  not page.locator(".data-table th:nth-child(5)").is_visible()
                  and not page.locator("[data-item='0'] td:nth-child(5)").is_visible())
            column.click()
            page.locator('#overlay-root [data-action="close-dialog"]').click()
            check("可重新显示隐藏列", page.locator("[data-item='0'] td:nth-child(5)").is_visible())
            favorites = page.locator('[data-action="item-favorites"]')
            favorites.click()
            check("收藏筛选与详情星标共用真实记录", page.locator("[data-item]").count() == 2
                  and page.locator('[data-action="favorite-item"]').get_attribute("aria-pressed") == "true")
            page.locator("#item-search").fill("live_item_5")
            check("收藏和搜索取交集，空结果无其它详情", not page.locator("[data-item]").count()
                  and not page.locator("#item-inspector h2").count())
            page.locator("#item-search").fill("原备注")
            check("备注可搜索且按纯文本显示", page.locator("[data-item]").count() == 1
                  and page.locator("[data-note-text]").inner_text() == "<b>原备注</b>")
            page.locator("[data-item-note]").click()
            page.locator("#item-note").fill("  新备注  ")
            update("get_item_states", dict(fixture["get_item_states"], proof={"live_item_2": "新备注"}))
            page.locator("[data-save-note]").click()
            check("备注保存绑定真实编号，更新筛选结果",
                  page.evaluate("__callArgs.filter(x=>x.name==='set_proof').at(-1).args")
                  == {"name_en": "live_item_2", "text": "新备注"} and page.locator("[data-item]").count() == 0)
            page.locator("#item-search").fill("")
            defer("toggle_fav")
            page.locator('[data-item="2"] [data-flag-toggle="fav"]').click()
            wait_pending("toggle_fav", 1)
            check("收藏写入等待时禁用重复点击", page.locator('[data-action="favorite-item"]').is_disabled())
            update("get_item_states", dict(fixture["get_item_states"], fav=["live_item_12"]))
            resolve("toggle_fav", 0, fixture["toggle_fav"])
            page.wait_for_function("document.querySelectorAll('[data-item]').length === 1")
            check("取消收藏后详情只显示剩余收藏", "live_item_12" in page.locator("#item-inspector").inner_text())
            page.evaluate("__defer.toggle_fav = false")
            update("get_item_states", dict(fixture["get_item_states"], fav=[]))
            page.locator('[data-action="favorite-item"]').click()
            check("从详情移除最后一项后收藏为空且每次只调用一次",
                  page.locator("[data-item]").count() == 0
                  and page.evaluate("__callArgs.filter(x=>x.name==='toggle_fav').map(x=>x.args.name_en)")
                  == ["live_item_2", "live_item_12"])
            favorites.click()
            page.locator('[data-item="4"]').click()
            check("锁定状态回读且四位数目标可编辑",
                  page.locator('[aria-label="锁定数量"]').get_attribute("aria-checked") == "true"
                  and page.locator("#item-amount").input_value() == "1500")
            update("toggle_item_lock", dict(stock_source(123), ok=True, enabled=False,
                                             name_en="live_item_4", qty=1500))
            update("get_locked_items", dict(ok=True, pid=123, locked=[]))
            page.locator('[aria-label="锁定数量"]').click()
            check("解除物品锁绑定当前会话并明确传递停用",page.evaluate("__callArgs.filter(x=>x.name==='toggle_item_lock').at(-1)?.args")==
                  {**stock_source(123),"name_en":"live_item_4","qty":1500,"enabled":False})
            page.locator('[data-item="3"]').click()
            update("modify_item_qty", dict(stock_result(123, [("live_item_3","0x20030",203,12)]),
                                            before=203, after=12, changed=True))
            page.locator('#item-amount').fill("12")
            page.locator('[data-action="apply-item"]').click()
            check("单项库存提交进程及目标",page.evaluate("__callArgs.filter(x=>x.name==='modify_item_qty').at(-1)?.args")==
                  {**stock_source(123),"name_en":"live_item_3","slot":"0x20030","before":203,"qty":12})
            page.locator('[data-check="2"]').check()
            page.locator("#item-status").select_option("world")
            check("世界标记筛选保留跨筛选勾选", page.locator("[data-item]").count() == 1
                  and page.locator("#bulk-label").inner_text() == "已选 2 项")
            apply_batch = page.locator('[data-action="apply-bulk"]')
            page.locator("#bulk-amount").fill("2.5")
            apply_batch.click()
            check("非整数不进入批量确认", page.locator("[data-confirm-items]").count() == 0)
            page.locator("#bulk-amount").fill("0")
            apply_batch.click()
            check("批量确认列出筛选外勾选项且尚未提交", "1 项在当前筛选外" in page.locator("#overlay-root").inner_text()
                  and "live_item_12" in page.locator("#bulk-review").inner_text()
                  and not page.evaluate("__calls.includes('apply_item_quick_selection')"))
            page.locator('#overlay-root .btn[data-action="close-dialog"]').click()
            check("取消批量操作无写入", not page.evaluate("__calls.includes('apply_item_quick_selection')"))
            apply_batch.click()
            changed_inventory = copy.deepcopy(fixture["read_items"])
            changed_inventory["items"][2]["qty"] += 1
            update("read_items", changed_inventory)
            refresh()
            page.locator("[data-confirm-items]").click()
            check("确认后若原库存已变化则拒绝提交", not page.evaluate("__calls.includes('apply_item_quick_selection')"))
            update("read_items", fixture["read_items"])
            refresh()
            apply_batch.click()
            defer("apply_item_quick_selection")
            page.locator("[data-confirm-items]").click()
            wait_pending("apply_item_quick_selection", 1)
            submitted = page.evaluate("__callArgs.filter(x=>x.name==='apply_item_quick_selection').map(x=>x.args)")
            check("只提交勾选的物品、原值及当前会话，零值有效且不调用全库接口",
                  submitted == [{**stock_source(123), "settings": {
                      f"live_item_{i}": {"qty": 0, "before": 200+i, "slot": hex(0x20000+i*16)}
                      for i in (2, 12)}}] and not page.evaluate("__calls.includes('set_all_item_quantities')")
                  and apply_batch.is_disabled())
            resolve("apply_item_quick_selection", 0, fixture["apply_item_quick_selection"])
            page.wait_for_function("document.querySelector('#bulk-label').innerText === '已选 0 项'")
            check("批量成功后清除已提交的选择，空选不可提交", apply_batch.is_disabled())
            page.locator("#item-status").select_option("")
            page.locator('[data-check="12"]').check()
            page.locator("[data-clear-checked]").click()
            check("清除选择同时清空复选框", not page.locator("[data-check]:checked").count())
            update("get_item_states", fixture["get_item_states"])
            page.locator('[data-check="12"]').check()
            page.evaluate("navigate('basics')")
            page.wait_for_function("document.querySelector('#gold-number')?.textContent.trim() === '0 G'")
            check("合法零值与基础数值部分成功仍可显示",
                  "20.0" in page.locator(".resource-number").nth(1).inner_text()
                  and "5,502" in page.locator(".resource-number").nth(2).inner_text())
            page.wait_for_timeout(300)
            check("昼夜时间显示天数/相位，滑块位置来自真实比例",
                  "第 11 天 · 黄昏" in page.locator("#time-day-phase").inner_text()
                  and page.locator("#time-clock").inner_text() != "—"
                  and page.locator(".day-cycle").evaluate(
                      "el => el.style.getPropertyValue('--cycle-pos')") == "50.00%"
                  and "夜晚" in page.locator("#time-next").inner_text())
            page.evaluate("navigate('creatures')")
            check("切页返回仍立即读取同一份真实快照", page.locator("[data-dwarf]").count() == 6)

            for command, page_name, selector, array_key in [
                ("read_dwarves", "creatures", "[data-dwarf]", "dwarves"),
                ("read_items", "items", "[data-item]", "items")
            ]:
                page.evaluate("(p) => navigate(p)", page_name)
                page.wait_for_function("s => document.querySelectorAll(s).length > 0", arg=selector)
                defer(command)
                request(); wait_pending(command, 1)
                # 页面读数允许并行。刻意让最新请求先完成，再交付旧快照。
                request()
                wait_pending(command, 2)
                check(command + "：首个读数未返回时新刷新已发起",
                      page.evaluate("key => __pending[key].length === 2", command))
                newer = copy.deepcopy(fixture[command])
                if array_key == "dwarves":
                    newer[array_key][0]["name"] = "最新姓名"
                else:
                    newer[array_key][0]["name_cn"] = "最新物品"
                    newer[array_key][0]["qty"] = 987
                expected = "最新姓名" if array_key == "dwarves" else "最新物品"
                check(command + "：刷新中仍显示上一份有效读数",
                      page.locator(selector).count() == len(fixture[command][array_key])
                      and expected not in page.locator("#main").inner_text())
                page.evaluate("key => { __defer[key] = false; }", command)
                resolve(command, 1, newer)
                finish_request()
                page.wait_for_function("t => document.querySelector('#main').textContent.includes(t)", arg=expected)
                check(command + "：新请求不等待旧请求即可显示最新读数",
                      expected in page.locator(selector).first.inner_text()
                      and (array_key == "dwarves" or "987" in page.locator(selector).first.inner_text()))
                resolve(command, 0, fixture[command])
                page.evaluate("() => window.__previousRefresh")
                check(command + "：迟到的旧读数不覆盖最新列表",
                      expected in page.locator(selector).first.inner_text()
                      and (array_key == "dwarves" or "987" in page.locator(selector).first.inner_text()))

            update("read_items", {"ok": False, "error": "<b>库存定位失败</b>"})
            refresh()
            check("读取失败清空旧列表、详情与计数，并转义错误文本",
                  page.locator("[data-item]").count() == 0
                  and "<b>库存定位失败</b>" in page.locator("#items-body").inner_text()
                  and page.locator("#items-body b").count() == 0
                  and page.locator("#item-inspector h2").count() == 0)
            update("read_items", fixture["read_items"])
            page.locator('[data-action="refresh"]').click()
            page.wait_for_function("document.querySelectorAll('[data-item]').length === 13")
            check("刷新按钮实际重新调用读取，可从失败状态恢复", True)
            for broken in [dict(fixture["read_items"],stocked=12),dict(fixture["read_items"],slots=0),
                           dict(fixture["read_items"],items=[fixture["read_items"]["items"][0]]*13)]:
                update("read_items",broken)
                refresh()
                check("库存缺项、无目录或重复槽位时不显示为零库存",
                      "库存读数不完整" in page.locator("#items-body").inner_text()
                      and page.locator('#navigation [data-page="items"] em').inner_text()=="—")
            update("read_items", {"ok": True, "items": [], "stocked": 0, "slots": 2314})
            refresh()
            check("成功空库存显示零项与空态，详情不越界",
                  page.locator("[data-item]").count() == 0
                  and "没有" in page.locator("#items-body").inner_text()
                  and page.locator('#navigation [data-page="items"] em').inner_text() == "0")
            update("read_items", fixture["read_items"])
            defer("read_items"); request(); wait_pending("read_items", 1)
            update("connection_status", {"connected": False, "reason": "游戏已退出"})
            request()
            page.evaluate("__defer.read_items = false")
            resolve("read_items", 0, fixture["read_items"])
            finish_request()
            check("在途库存读取结束后断线刷新清空旧会话数据",
                  page.locator("[data-item]").count() == 0
                  and page.locator(".top-mode").inner_text() == "未连接")
            update("read_basics", dict(fixture["read_basics"],pid=456))
            update("read_gold", dict(fixture["read_gold"],pid=456))
            update("read_items", dict(fixture["read_items"], **stock_source(456)))
            fixture["get_creature_list"].update(pid=456, world_session="b"*64)
            update("get_creature_list", fixture["get_creature_list"])
            update("get_locked_items", dict(ok=True, pid=456, locked=[]))
            update("connection_status", {"connected": True, "pid": 456, "reason": "新会话"})
            refresh()
            check("重连后重新读取，旧会话勾选被清理",
                  page.locator("[data-item]").count() == 13
                  and page.locator("[data-check]:checked").count() == 0)
            update("read_items", fixture["read_items"])
            refresh()
            check("新会话拒绝旧进程的库存回包",
                  not page.locator("[data-item]").count()
                  and "游戏进程已变化" in page.locator("#items-body").inner_text())
            update("read_items", dict(fixture["read_items"], **stock_source(456)))
            refresh()
            check("会话校验失败后恢复当前进程库存", page.locator("[data-item]").count() == 13)

            # 超过模板八行，以及未知数值、合法零值和 HTML 转义。
            more = copy.deepcopy(fixture["read_dwarves"])
            for i in range(6, 11):
                more["dwarves"].append({**more["dwarves"][0], "name": f"额外矮人{i}",
                                        "index":i, "address": hex(0x30000 + i)})
            more["count"]=len(more["dwarves"])
            more["dwarves"][0].update(name="<script>危险文本</script>", hp=0, satiety=None)
            update("read_dwarves", more)
            page.evaluate("navigate('creatures')")
            refresh()
            check("生物完整渲染超过八行，零值与未知值分别显示",
                  page.locator("[data-dwarf]").count() == 11
                  and page.locator('[data-dwarf="0"] .bar-stat').first.inner_text() == "0.0 / 10.0"
                  and page.locator('[data-dwarf="0"] .bar-stat').nth(1).inner_text() == "— / 10"
                  and page.locator("#dwarf-body script").count() == 0)
            update("read_dwarves",dict(more,skipped=3,warning="坐标 2，属性 1"))
            refresh()
            check("部分名单可见且明确提示未确认记录数",page.locator("[data-dwarf]").count()==11
                  and "3 条记录未确认" in page.locator("#main").inner_text()
                  and "坐标 2" in page.locator(".top-mode").get_attribute("title"))
            update("read_dwarves",dict(more,count=len(more["dwarves"])+1))
            refresh()
            check("矮人总数与名单长度不符时清空旧名单",not page.locator("[data-dwarf]").count())
            duplicate=copy.deepcopy(more)
            duplicate["dwarves"][1]["index"]=0
            update("read_dwarves",duplicate)
            refresh()
            check("重复索引不能混入名单",not page.locator("[data-dwarf]").count()
                  and "返回格式错误" in page.locator("#dwarf-body").inner_text())
            update("read_dwarves", {"ok": False, "error": "无法定位居民列表"})
            refresh()
            check("生物读取失败后可再次刷新恢复", page.locator("[data-dwarf]").count() == 0)
            skill_owner = dict(pid=456,world_session="a"*64,roster_key="c"*64)
            update("read_dwarves", dict(fixture["read_dwarves"],**skill_owner,skipped=0))
            update("save_dwarf_skills", dict(fixture["save_dwarf_skills"],**skill_owner,
                   address="0x10000",readback_ok=True))
            refresh()
            assert page.locator("[data-dwarf]").count() == 6
            page.locator('[data-creature-tab]').nth(2).click()
            # 怪物页签现在走 get_creature_list 的真实扫描。
            # 关键约束没变：绝不能把矮人列表冒充成别的生物类型。
            check("生物类型页签不会冒充矮人列表",
                  page.locator("[data-dwarf]").count() == 0
                  and page.locator("[data-creature-entry]").count() > 0)
            check("怪物详情与表头对应生物记录", "僵尸" in page.locator("#creature-inspector").inner_text()
                  and "饱食度" not in page.locator(".creature-table thead").inner_text())
            page.locator('[data-creature-checkall]').check()
            page.locator("#dwarf-search").fill("0x30004")
            check("怪物页全选后缩小筛选，移除筛选外勾选",
                  page.locator("[data-creature-entry-check]:checked").count() == 1
                  and page.locator("#dwarf-selected").inner_text() == "1")
            page.locator('[data-v2="creature-operations"]').click()
            check("生物批量操作先确认实际选择", "0x30004" in page.locator("#overlay-root").inner_text()
                  and not page.evaluate("__calls.includes('set_creature_health_batch')"))
            changed = copy.deepcopy(fixture["get_creature_list"])
            changed["creatures"][1]["object"] = "0x99999"
            update("get_creature_list", changed)
            page.locator("[data-confirm-creatures]").click()
            page.wait_for_function("document.querySelector('#dwarf-selected').innerText === '0'")
            check("条目复用为其他对象后不提交", not page.evaluate("__calls.includes('set_creature_health_batch')"))
            update("get_creature_list", fixture["get_creature_list"])
            page.locator('[data-creature-checkall]').check()
            page.locator('[data-creature-tab]').nth(3).click()
            check("切换类别不会沿用上一页的勾选和筛选",
                  page.locator("[data-creature-entry]").count() == 3
                  and page.locator("#dwarf-selected").inner_text() == "0")
            page.locator('[data-creature-entry-check]').first.check()
            update("set_creature_health_batch", {"ok": True, "pid": 456, "world_session": "b"*64,
                                                   "verified": True, "zeros": 1, "failures": []})
            page.locator('[data-v2="creature-operations"]').click()
            page.locator("[data-confirm-creatures]").click()
            page.wait_for_function("document.querySelector('#dwarf-selected').innerText === '0'")
            check("仅向模拟接口提交当前类别已勾选的条目",
                  page.evaluate("__callArgs.filter(x=>x.name==='set_creature_health_batch').map(x=>x.args)")
                  == [{"pid": 456, "world_session": "b"*64, "creatures": [{
                      "entry": "0x31000", "object": "0x41000", "vtable": "0xbbdac0",
                      "id": "medved", "category": "other",
                      "creature_token": "00031000:00041000:00bbdac0:medved"}]}])
            page.locator('[data-creature-tab="矮人"]').click()
            # 原生生成先读取本局选项，留空时由游戏分配技能。
            spawn_world = dict(pid=skill_owner["pid"], world_session=skill_owner["world_session"])
            update("get_dwarf_spawn_options", dict(fixture["get_dwarf_spawn_options"], **spawn_world))
            page.locator('[data-action="spawn-dwarf"]').click()
            page.wait_for_function("document.querySelector('[data-live-dwarf-spawn-confirm]') !== null")
            check("随机生成由游戏分配姓名和技能",
                  "生成矮人" in page.locator(".dialog").inner_text()
                  and page.locator("#dwarf-spawn-name").is_disabled()
                  and page.locator("[data-dwarf-spawn-skill] [data-skill-slot]").count() == 3
                  and page.locator("[data-skill-slot]").evaluate_all("rows=>rows.every(s=>s.value==='')"))
            page.select_option("#dwarf-spawn-gender","male")
            check("指定性别后读取对应姓名", page.locator("#dwarf-spawn-name option").count()==2)
            page.select_option("#dwarf-spawn-name","0")
            page.select_option("#dwarf-spawn-gender","female")
            check("性别变更清除旧姓名",page.locator("#dwarf-spawn-name").input_value()=="-1")
            page.select_option("#dwarf-spawn-name","0")
            defer("spawn_native_dwarf")
            page.locator('[data-live-dwarf-spawn-confirm]').click()
            wait_pending("spawn_native_dwarf", 1)
            spawn_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'spawn_native_dwarf')")
            check("只提交普通居民和指定姓名",
                  len(spawn_calls) == 1
                  and spawn_calls[0]["args"]["gender"] == "female"
                  and spawn_calls[0]["args"]["name"] == {"gender":"female","index":0}
                  and spawn_calls[0]["args"]["skills"] == []
                  and spawn_calls[0]["args"]["expected_world_session"] == spawn_world["world_session"]
                  and not page.locator("[data-slot-storage],[data-slot-install]").count())
            arrived = dict(fixture["read_dwarves"]["dwarves"][1], index=6, address="0x1abc0", name="贝拉")
            update("read_dwarves", dict(fixture["read_dwarves"], **spawn_world, skipped=0,
                   roster_key="f"*64, count=7, dwarves=[*fixture["read_dwarves"]["dwarves"], arrived]))
            page.evaluate("() => { __defer.spawn_native_dwarf = false; }")
            resolve("spawn_native_dwarf", 0, dict(fixture["spawn_native_dwarf"], **spawn_world,
                    address="0x1ABC0", name="贝拉", confirmed=True, skills_applied=False))
            page.wait_for_function("""() => !document.querySelector('.dwarf-spawn-dialog') &&
                document.querySelector('#creature-inspector h2')?.textContent === '贝拉' &&
                document.querySelector('#creature-inspector [data-skill-id="miner"]')""")
            check("刷新后按地址选中新居民并显示游戏分配的技能",
                  page.locator("#dwarf-body [data-dwarf]").count() == 7
                  and page.locator('#creature-inspector [data-skill-id="miner"]').count() == 1)
            update("read_dwarves", dict(fixture["read_dwarves"], **skill_owner, skipped=0))
            refresh()
            page.locator('#dwarf-body tr[data-dwarf="0"]').click()
            # 个人技能槽：点一行弹出真实当前值，应用后按「地址 + 技能ID + 期望值」提交。
            # 整组编辑另见 test_personal_skill_flow.py。
            page.evaluate("() => { __callArgs.length = 0; }")
            page.locator("[data-edit-skill]").first.click()
            page.wait_for_timeout(600)
            check("技能行显示当前值和整组编辑入口提示",
                  "改技能数值" in page.locator(".dialog").inner_text()
                  and page.locator("#skill-target").input_value() == "15.0"
                  and "增加或删除技能槽" in page.locator(".dialog").inner_text())
            page.fill("#skill-target", "42.5")
            page.locator('[data-action="confirm-skill-value"]').click()
            page.wait_for_timeout(400)
            skill_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'save_dwarf_skills')")
            check("技能写入带地址、技能ID与期望值提交",
                  len(skill_calls) == 1
                  and skill_calls[0]["args"]["address"] == hex(0x10000)
                  and skill_calls[0]["args"]["owner"] == skill_owner
                  and skill_calls[0]["args"]["skills"]
                  == [{"id": "miner", "value": 42.5, "expected": 15.0}])
            check("技能写入成功后关闭弹窗并回读真实数值",
                  page.locator(".dialog").count() == 0
                  and "42.50" in page.locator("#toast-root").inner_text())
            check("个人技能编辑不触发全局升级",not page.evaluate("__callArgs.some(c=>c.name==='native_skill_upgrade')"))
            # 同一地址跨版本复用时，新一局的技能与装备不能被旧响应覆盖。
            for command in ["read_dwarf_skills", "read_dwarf_equipment"]:
                defer(command)
            update("read_basics", dict(fixture["read_basics"],pid=789))
            update("read_gold", dict(fixture["read_gold"],pid=789))
            update("read_items", dict(fixture["read_items"], **stock_source(789)))
            update("get_locked_items", dict(ok=True, pid=789, locked=[]))
            pack_owner = dict(pid=789,world_session="b"*64,roster_key="d"*64)
            update("read_dwarves",dict(fixture["read_dwarves"],**pack_owner,skipped=0))
            update("set_dwarf_backpack_capacity",dict(fixture["set_dwarf_backpack_capacity"],
                   **pack_owner,idx=0,address="0x10000"))
            update("set_all_dwarf_backpack_capacity",dict(fixture["set_all_dwarf_backpack_capacity"],
                   **pack_owner,readback_ok=True))
            update("connection_status", {"connected": True, "pid": 789, "read_only_build": 27313933})
            request()
            wait_pending("read_dwarf_skills", 1)
            check("技能读取期间装备请求保持排队", page.evaluate("__pending.read_dwarf_equipment.length===0"))
            page.evaluate("__defer.read_dwarf_skills = false")
            resolve("read_dwarf_skills", 0, fixture["read_dwarf_skills"])
            wait_pending("read_dwarf_equipment", 1)
            inspector = page.locator("#creature-inspector")
            inspector.locator(".equip .help").wait_for(state="visible")
            check("切换构建时显示装备读取状态，不使用上一局的装备或示意图",
                  inspector.locator(".equip").inner_text().strip()=="装备读取中…"
                  and not inspector.locator(".equip-slot,.equip img,[data-retry-detail=slots]").count()
                  and page.evaluate("__pending.read_dwarf_equipment.length===1"))
            new_skills = {"ok": True, "pid": 789, "skills": [
                {"id": "miner", "title": "采矿", "value": 77.0, "record": "0x200"}]}
            update("read_dwarf_skills", new_skills)
            update("connection_status", connected)
            request()
            page.evaluate("__defer.read_dwarf_equipment = false")
            page.evaluate("() => __pending.read_dwarf_equipment[0].reject(new Error('旧构建装备不可读'))")
            finish_request()
            page.wait_for_function("""() => document.querySelector('[data-edit-skill]')?.innerText.includes('77.0')
                && document.querySelector('.equip-slot')?.innerText.includes('铁头盔')""")
            check("旧构建装备 IPC 拒绝后队列继续，同址技能与装备重新读取",
                  not inspector.locator("[data-retry-detail]").count()
                  and "15.0" not in inspector.locator("[data-edit-skill]").first.inner_text())
            # 串行队列不会倒序交付。用同址但带旧 PID 的实际回包验证身份隔离。
            for command in ("read_dwarf_skills", "read_dwarf_equipment"):
                update(command, dict(fixture[command], pid=456, address="0x10000"))
            refresh()
            page.wait_for_function("document.querySelectorAll('[data-retry-detail]').length===2")
            check("技能和装备均拒绝同一地址的上一局回包",
                  not inspector.locator("[data-edit-skill],.equip-slot").count()
                  and inspector.locator('[role="status"][title*="身份已变化"]').count()==2)
            update("read_dwarf_skills", new_skills)
            update("read_dwarf_equipment", dict(fixture["read_dwarf_equipment"], pid=789))
            for kind in ("skills", "slots"):
                inspector.locator(f'[data-retry-detail="{kind}"]').click()
            page.wait_for_function("document.querySelector('.equip-slot')?.innerText.includes('铁头盔')")
            check("同址身份校验失败后重试恢复本局技能和装备",
                  "77.0" in inspector.locator("[data-edit-skill]").first.inner_text()
                  and "铁头盔" in inspector.locator(".equip-slot").first.inner_text())
            # 培养与配装页的「背包基础容量」：设计稿写死 12，必须换成真实上限，
            # 「应用到选中」「全体」都要真的调后端，而不是演示提示。
            page.evaluate("() => { __callArgs.length = 0; }")
            page.evaluate("navigate('creatures','training')")
            refresh()
            page.wait_for_timeout(600)
            page.wait_for_selector('[data-live-training-equip="helmet"]')
            page.locator('[data-v2="training-select-all"]').click()
            page.locator('[data-live-training-equip="helmet"]').select_option("42")
            page.locator('[data-v2="preview-training"]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'preview_equipment_loadout')")
            training_preview_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'preview_equipment_loadout')")
            check("配装只提交勾选的居民编号和物品 ID",
                  len(training_preview_calls) == 1 and training_preview_calls[0]["args"] ==
                  {"indices":list(range(6)),"equipment":{"helmet":"iron_helmet"}})
            page.wait_for_selector('[data-v2="apply-training"]:not([disabled])')
            check("培养预览展示装备变更",
                  "头盔" in page.locator(".preview-pane").inner_text()
                  and "未装备 → 铁头盔" in page.locator(".preview-pane").inner_text())
            page.locator('[data-live-training-equip="helmet"]').select_option("-1")
            check("调整后不沿用旧预览，保留一键核对并换装入口",
                  not page.locator(".preview-summary").count() and page.locator('[data-v2="apply-training"]').is_enabled())
            page.locator('[data-live-training-equip="helmet"]').select_option("42")
            page.locator('[data-v2="preview-training"]').click()
            page.wait_for_function(
                "() => __callArgs.filter(c => c.name === 'preview_equipment_loadout').length === 2")
            page.wait_for_selector('[data-v2="apply-training"]:not([disabled])')
            page.locator('[data-v2="apply-training"]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'apply_equipment_loadout')")
            training_apply_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'apply_equipment_loadout')")
            check("培养应用携带预览版本并回读对象",
                  len(training_apply_calls) == 1
                  and training_apply_calls[0]["args"]["expected_revision"] == "a"*64
                  and training_apply_calls[0]["args"]["equipment"] == {"helmet":"iron_helmet"})
            check("背包面板显示真实上限，不是设计稿的占位 12",
                  page.locator("#backpack-cap").input_value() == "8")
            # 选择可以先于 IPC 改变。新请求仍在队列中时，旧对象的回包也不能短暂回填。
            owner = page.locator("#pack-owner")
            defer("get_dwarf_backpack")
            owner.select_option(index=1)
            wait_pending("get_dwarf_backpack", 1)
            owner.select_option(index=2)
            resolve("get_dwarf_backpack", 0, dict(fixture["get_dwarf_backpack"], pid=789,
                    idx=1, address=fixture["read_dwarves"]["dwarves"][1]["address"], capacity=9))
            wait_pending("get_dwarf_backpack", 2)
            check("背包切换后旧容量不回填，未核对新对象前禁用提交",
                  page.locator("#backpack-cap").input_value() == ""
                  and page.locator('[data-v2="backpack-selected"]').is_disabled())
            page.evaluate("__defer.get_dwarf_backpack = false")
            resolve("get_dwarf_backpack", 1, dict(fixture["get_dwarf_backpack"], pid=789,
                    idx=2, address=fixture["read_dwarves"]["dwarves"][2]["address"], capacity=12))
            page.wait_for_function("document.querySelector('#backpack-cap').value==='12'", timeout=5000)
            check("新背包回包只对应当前居民", owner.input_value()==fixture["read_dwarves"]["dwarves"][2]["address"]
                  and page.locator('[data-v2="backpack-selected"]').is_enabled())
            owner.select_option(index=0)
            page.wait_for_function("document.querySelector('#backpack-cap').value==='8'", timeout=5000)
            page.fill("#backpack-cap", "77")
            refresh()
            page.wait_for_timeout(600)
            check("刷新不能把用户正在输入的背包上限改回去",
                  page.locator("#backpack-cap").input_value() == "77")
            page.fill("#backpack-cap", "30")
            page.locator('[data-v2="backpack-selected"]').click()
            page.wait_for_timeout(400)
            selected_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'set_dwarf_backpack_capacity')")
            check("应用到选中按真实矮人索引提交背包上限",
                  len(selected_calls) == 1
                  and selected_calls[0]["args"]["idx"] == 0
                  and selected_calls[0]["args"]["target"] == 30
                  and selected_calls[0]["args"]["owner"] == pack_owner
                  and selected_calls[0]["args"]["address"] == "0x10000"
                  and selected_calls[0]["args"]["expected"] == 8)
            page.locator('[data-v2="backpack-all"]').click()
            page.wait_for_timeout(300)
            check("全体入口先弹确认并写明作用范围",
                  "全体背包容量" in page.locator(".dialog").inner_text()
                  and "所有矮人" in page.locator(".dialog").inner_text())
            page.locator('[data-action="confirm-backpack-all"]').click()
            page.wait_for_timeout(400)
            all_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'set_all_dwarf_backpack_capacity')")
            check("确认后按目标值提交全体背包上限",
                  len(all_calls) == 1
                  and all_calls[0]["args"]["target"] == 30
                  and all_calls[0]["args"]["owner"] == pack_owner
                  and page.locator(".dialog").count() == 0)
            # 空闲时不能整页重建：每两三秒重画一次会冲掉焦点和正在输入的值。
            page.evaluate("""() => {
                window.__churn = 0;
                const main = document.getElementById('main');
                new MutationObserver(() => { window.__churn += 1; })
                    .observe(main, { childList: true });
            }""")
            page.wait_for_timeout(4000)
            check("空闲 4 秒不整页重建",
                  page.evaluate("window.__churn") == 0)
            # 法力上限「应用」与「立即补满」：设计稿原来只弹演示提示。
            page.evaluate("() => { __callArgs.length = 0; }")
            page.evaluate("navigate('basics')")
            refresh()
            page.wait_for_timeout(600)
            check("基础卡片按本局值填写默认目标，真实零金币也有效",
                  page.locator("#gold-target").input_value()=="0" and page.locator("#level-target").input_value()=="7")
            # 快捷按钮直接加，手工输入仍需点击应用。两次响应分别模拟实际余额。
            gold_world={"pid":789,"world_session":"b"*64}
            defer("gold_apply_operation")
            page.locator('[data-add-gold="1000"]').click()
            wait_pending("gold_apply_operation",1)
            check("金币快捷键只加一次并校验原余额",
                  page.evaluate("__callArgs.filter(c=>c.name==='gold_apply_operation').map(c=>c.args)")
                  == [{**gold_world,"operation":"add","value":1000,"expected":0}])
            page.evaluate("() => { __F.read_basics.gold=1000; __F.read_gold.value=1000; }")
            resolve("gold_apply_operation",0,dict(gold_world,ok=True,before=0,after=1000))
            page.wait_for_function("document.querySelector('#gold-target').value==='1000' && !document.querySelector('#gold-target').disabled")
            page.fill("#gold-target","0")
            refresh()
            check("刷新保留手工目标且不提前扣款",page.locator('#gold-target').input_value()=="0"
                  and page.evaluate("__callArgs.filter(c=>c.name==='gold_apply_operation').length") == 1)
            page.locator('[data-action="apply-gold"]').click()
            wait_pending("gold_apply_operation",2)
            check("基础页金币只在点击应用后提交手工目标",page.evaluate("__callArgs.filter(c=>c.name==='gold_apply_operation').at(-1)?.args")
                  == {**gold_world,"operation":"set","value":0,"expected":1000})
            page.evaluate("() => { __F.read_basics.gold=0; __F.read_gold.value=0; __defer.gold_apply_operation=false; }")
            resolve("gold_apply_operation",1,dict(gold_world,ok=True,before=1000,after=0))
            page.wait_for_function("document.querySelector('#gold-target').value==='0' && !document.querySelector('#gold-target').disabled")
            check("法力上限输入框回显真实读数",
                  page.locator("#mana-max").input_value() == "41")
            page.fill("#mana-max", "500")
            page.locator('[data-action="apply-mana"]').click()
            page.wait_for_timeout(400)
            max_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'mana_apply_max_operation')")
            check("法力上限按 set 提交真实目标值",
                  len(max_calls) == 1
                  and max_calls[0]["args"]["operation"] == "set"
                  and max_calls[0]["args"]["value"] == 500
                  and max_calls[0]["args"]["sync_current"] is False)
            context={"pid":789,"world_session":"b"*64}
            mana_args={**context,"expected_current":20,"expected_max":41}
            update("mana_apply_max_operation",dict(fixture["mana_apply_max_operation"],current=201,maximum=201))
            page.locator("#mana-sync").check()
            page.fill("#mana-max", "201")
            page.locator('[data-action="apply-mana"]').click()
            check("同步当前法力须明确勾选并使用后端参数名",
                  page.evaluate("__callArgs.filter(c=>c.name==='mana_apply_max_operation').at(-1).args")
                  == {**mana_args,"operation":"set","value":201,"sync_current":True})
            page.evaluate("() => { __callArgs.length = 0; }")
            page.locator('[data-action="fill-mana"]').first.click()
            page.wait_for_timeout(400)
            fill_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'mana_apply_operation')")
            check("立即补满走当前法力操作，不再提示尚未接入",
                  len(fill_calls) == 1
                  and fill_calls[0]["args"]["operation"] == "fill")
            page.evaluate("navigate('basics','rules')")
            page.wait_for_function("document.querySelector('#live-xp-balance')?.textContent.includes('150')")
            check("经验规则显示真实等级区间和本级进度",
                  "Lv.2" in page.locator("#live-xp-balance").inner_text()
                  and "100" in page.locator("#live-xp-status").inner_text()
                  and "50.0%" in page.locator("#live-xp-status").inner_text())
            refresh()
            max_lock=page.locator('[aria-label="锁定法力上限"]')
            locked=copy.deepcopy(fixture["get_timer_locks"])
            locked["locks"]["mana_max"]={"enabled":True,"target":41}
            update("get_timer_locks",locked)
            update("set_mana_max_lock",{**context,"kind":"mana_max","ok":True,"enabled":True,"target":41})
            max_lock.click()
            page.wait_for_function("document.querySelector('[aria-label=锁定法力上限]').classList.contains('on')")
            check("法力上限锁定用实读值，刷新后按状态回显",
                  page.evaluate("__callArgs.filter(c=>c.name==='set_mana_max_lock').at(-1).args")=={**context,"enabled":True,"target":41})
            update("get_timer_locks",fixture["get_timer_locks"])
            update("set_mana_max_lock",{**context,"kind":"mana_max","ok":True,"enabled":False})
            max_lock.click()
            page.wait_for_function("!document.querySelector('[aria-label=锁定法力上限]').classList.contains('on')")
            check("解除法力上限锁定单独发送",page.evaluate("__callArgs.filter(c=>c.name==='set_mana_max_lock').at(-1).args")
                  == {**context,"enabled":False,"target":None})
            removed_rules=("#rule-mana-current,#rule-mana-max,#rule-mana-preview,#v2-mana-low,#v2-mana-restore,"
                           "[data-mana-percent],[data-v2=apply-reserve],[data-v2=stop-reserve],"
                           "#v2-gold-mode,#v2-gold-floor,#v2-gold-ceiling,[data-gold-preset],"
                           "[data-v2=apply-gold-rule],[data-v2=stop-gold-rule],[data-v2=save-rule-profile]")
            retired_commands=["set_mana_reserve_rule","set_gold_economy_rule","set_ctw_resource_floor",
                              "save_gold_economy_preset","copy_gold_economy_preset","rename_gold_economy_preset",
                              "delete_gold_economy_preset"]
            def no_old_rules():
                return not page.locator(removed_rules).count() and not page.evaluate(
                    "keys=>__calls.some(name=>keys.includes(name))",retired_commands)
            check("规则页不再提供法力保留、金币高级规则和预设",no_old_rules())
            direct=page.locator("#v2-gold-direct-target")
            submit=page.locator("[data-v2=apply-gold-direct]")
            quick_gold=page.locator("[data-v2-gold-quick]")
            def gold_reads(n):
                page.evaluate("""n=>{
                    __F.read_basics.gold=n; __F.read_gold.value=n; __F.get_gold_economy_state.current=n;
                }""",n)
            gold_reads(250)
            refresh()
            check("规则页显示本局金币和四个即时快捷按钮",
                  page.locator("#gold-rule-current").inner_text()=="250" and direct.is_enabled()
                  and quick_gold.evaluate_all("rows=>rows.map(e=>e.dataset.v2GoldQuick)")==["100","1000","10000","double"])
            gold_count=page.evaluate("__calls.filter(c=>c==='gold_apply_operation').length")
            for invalid in ("","-1","3.5","2000000001"):
                direct.fill(invalid)
                submit.click()
                check("规则页拒绝非法金币目标 "+repr(invalid),
                      page.evaluate("__calls.filter(c=>c==='gold_apply_operation').length")==gold_count
                      and page.locator("#gold-rule-current").inner_text()=="250")
            defer("gold_apply_operation")
            for index,(chip,op,value,before,after) in enumerate([
                    ("100","add",100,250,350),("double","multiply",2,350,700),
                    (None,"set",0,700,0)],1):
                if chip:
                    page.locator(f'[data-v2-gold-quick="{chip}"]').click()
                else:
                    direct.fill(str(value))
                    check("手填金币目标不提前提交",
                          page.evaluate("__calls.filter(c=>c==='gold_apply_operation').length")==gold_count+index-1)
                    submit.click()
                wait_pending("gold_apply_operation",index)
                check("规则页即时金币操作只提交一次并核对原余额 "+op,
                      page.evaluate("__callArgs.filter(c=>c.name==='gold_apply_operation').at(-1).args")
                      ==dict(context,operation=op,value=value,expected=before)
                      and page.evaluate("__calls.filter(c=>c==='gold_apply_operation').length")==gold_count+index
                      and submit.is_disabled() and page.locator("[data-v2-gold-quick]:disabled").count()==4)
                gold_reads(after)
                resolve("gold_apply_operation",index-1,dict(context,ok=True,before=before,after=after))
                page.wait_for_function("""n=>document.querySelector('#gold-rule-current').innerText===String(n)
                    && !document.querySelector('[data-v2=apply-gold-direct]').disabled""",arg=after)
                check("规则页金币操作回读更新并恢复控件 "+op,direct.is_enabled() and no_old_rules())
            page.evaluate("__defer.gold_apply_operation=false")
            page.locator("#v2-level-target").fill("5")
            page.locator('[data-v2="apply-v2-level"]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'xp_apply_progress')")
            xp_calls = page.evaluate("() => __callArgs.filter(c => c.name === 'xp_apply_progress')")
            check("目标等级提交原生经验操作",
                  xp_calls[-1]["args"] == {**context,"action":"level","value":5,"expected":fixture["xp_apply_progress"]["before"]})
            page.wait_for_function("() => !document.querySelector('[data-v2=\"next-level\"]').disabled")
            update("xp_apply_progress", {"ok": False, "submitted": True, "retry_safe": False,
                   "error": "请求尚未确认"})
            page.locator('[data-v2="next-level"]').click()
            page.wait_for_function("document.querySelector('#live-xp-status')?.textContent.includes('未确认')")
            check("经验结算未确认时阻止重复提交",
                  page.locator('[data-v2="next-level"]').is_disabled())
            update("get_xp_control_state", {**context, "ok": True, "xp": 150, "level": 2, "next_xp": 200,
                   "level_start_xp": 100, "progress_percent": 50, "remaining": 50,
                   "target_supported": True, "max_level": 40, "native_pending": True})
            page.locator('[data-v2="refresh-xp"]').click()
            page.wait_for_function("() => __calls.filter(c => c === 'get_xp_control_state').length >= 2")
            check("请求仍在执行时刷新不会解除经验保护",
                  page.locator('[data-v2="next-level"]').is_disabled())
            update("get_xp_control_state", {**context, "ok": True, "xp": 200, "level": 3, "next_xp": 400,
                   "level_start_xp": 200, "progress_percent": 0, "remaining": 200,
                   "target_supported": True, "max_level": 40, "native_pending": False})
            page.locator('[data-v2="refresh-xp"]').click()
            page.wait_for_function("() => !document.querySelector('[data-v2=\"next-level\"]').disabled")
            check("核对并刷新经验后恢复操作", True)
            # 总览页四张统计卡：法力、矮人数、健康分布都要来自真实读数。
            update("read_gold", {"ok": True, "value": 1234, "pid": 789, "base": 0x540000})
            update("read_basics", {"ok": True, "pid": 789, "gold": 1234,
                                   "world_session": fixture["map_scan"]["world_session"],
                                   "mana_current": 20, "mana_max": 41, "level": 6,
                                   "xp": 5502, "xp_next": 10000, "timer_seconds": None,
                                   "errors": []})
            page.evaluate("navigate('overview')")
            refresh()
            page.wait_for_timeout(500)
            gold_text = page.locator("#ov-gold").inner_text().replace(",", "")
            check("总览统计卡显示真实数据",
                  gold_text == "1234"
                  and page.locator("#ov-mana").inner_text() == "20"
                  and page.locator("#ov-mana-max").inner_text() == "41"
                  and page.locator("#ov-dwarves").inner_text() == "6"
                  and page.locator("#ov-healthy").inner_text() == "2"
                  and page.locator("#ov-needy").inner_text() == "4"
                  and "天" in page.locator("#ov-day").inner_text()
                  and page.locator("#ov-gold-status").inner_text() == "本局库存"
                  and page.locator("#footer-recent").inner_text() == "3 条记录"
                  and page.locator("#save-slot").inner_text() == "02"
                  and page.locator("#save-name").inner_text() == "槽位 2"
                  and page.locator("footer [data-action=\u0027undo\u0027]").is_enabled())
            require("总览数据就绪后当前世界不应停在加载中",page.locator("#ov-read").inner_text()=="实时读取")
            check("总览首次进入就读取本局科技",
                  page.locator("#ov-completed").inner_text()=="1" and page.locator("#ov-total").inner_text()=="3"
                  and "33%" in page.locator("#ov-tech-state").inner_text())
        if not non_map:
            check("总览首次进入就读取本局科技和地图",
                  page.locator("#ov-completed").inner_text()=="1"
                  and page.locator("#ov-total").inner_text()=="3"
                  and "33%" in page.locator("#ov-tech-state").inner_text()
                  and "40 × 20" in page.locator("#ov-map-size").inner_text()
                  and page.locator("#ov-exploration").inner_text()=="已探索 100%"
                  and page.locator("#world-preview").evaluate("c=>c.getContext('2d').getImageData(80,80,1,1).data[3]===255"))
        with section("总览异常读数"):
            check("常规模式总览保留快捷操作",page.locator("#ov-actions").is_visible() and page.locator("#ov-links").is_hidden())
            check("总览无红门读数时保留空值","暂不可读" in page.locator("#ov-wave-note").inner_text()
                  and page.locator("#ov-wave").inner_text()=="—")
            ov_basics=page.evaluate("structuredClone(__F.read_basics)")
            ov_workers=page.evaluate("structuredClone(__F.read_dwarves)")
            unknown=copy.deepcopy(ov_workers)
            unknown["dwarves"][-1]["hp"]=None
            update("read_dwarves",unknown)
            update("read_basics",dict(ov_basics,timer_seconds=0.0))
            update("get_tech_tree",dict(fixture["get_tech_tree"],pid=456))
        if not non_map:
            update("map_scan",{"ok":False,"error":"地图暂不可用"})
            refresh()
            check("地图读取失败清空总览预览、尺寸和探索率",
                  page.locator("#ov-read").inner_text()=="部分数据不可读"
                  and page.locator("#ov-map-size").inner_text()=="— × —"
                  and page.locator("#ov-exploration").inner_text()=="已探索 —"
                  and "地图暂不可用" in page.locator("#ov-map-info").inner_text()
                  and page.locator("#world-preview").evaluate("c=>c.getContext('2d').getImageData(80,80,1,1).data[3]===0"))
        else:
            refresh()
        with section("总览和存档"):
            check("总览拒绝上一进程的科技，生命未知的矮人单列，倒计时保留零值",
                  page.locator("#ov-completed").inner_text()=="—"
                  and "上一局" in page.locator("#ov-tech-state").inner_text()
                  and page.locator("#ov-healthy").inner_text()=="1" and "1 位未知" in page.locator("#ov-unknown").inner_text()
                  and page.locator("#ov-wave").inner_text()=="00:00")
            update("read_dwarves",dict(unknown,skipped=2,warning="2 条未确认"))
            refresh()
            check("总览分开显示未知生命值与未确认居民记录","1 位未知" in page.locator("#ov-unknown").inner_text()
                  and "2 条未确认" in page.locator("#ov-unknown").inner_text())
            update("read_dwarves",ov_workers)
            update("read_basics",dict(ov_basics,timer_seconds=366.0))
            update("get_tech_tree",dict(fixture["get_tech_tree"],pid=789))
        if not non_map:
            update("map_scan",dict(fixture["map_scan"],explored=[1]*300+[0]*500))
            refresh()
            check("地图恢复按已探索格数重新计算，红门计时来自基础值",
                  page.locator("#ov-exploration").inner_text()=="已探索 38%"
                  and page.locator("#ov-wave").inner_text()=="06:06")
            page.screenshot(path=str(output / "总览回读.png"))
            update("map_scan",fixture["map_scan"])
        else:
            refresh()
            check("恢复科技进度，红门计时来自基础值",page.locator("#ov-wave").inner_text()=="06:06"
                  and page.locator("#ov-completed").inner_text()=="1" and page.locator("#ov-total").inner_text()=="3")
            page.screenshot(path=str(output / "总览回读.png"))
        with section("历史、快照和世界操作"):
            update("read_basics",ov_basics)
            refresh()
            check("历史面板显示待复核入口",
                  page.locator("[data-reentry-entry=\u00272\u0027]").count() == 1
                  and page.locator("[data-reentry-entry=\u00273\u0027]").count() == 1)
            page.locator("[data-reentry-entry=\u00273\u0027]").click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'confirm_runtime_operation_reentry')")
            reentry_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'confirm_runtime_operation_reentry')")
            check("重进复核入口提交操作编号并回读结果",
                  len(reentry_calls) == 1
                  and reentry_calls[0]["args"]["operation_id"] == 3)
            # 设计稿在总览页写死了三块假数据，必须全部换掉。
            overview_text = page.locator("#main").inner_text()
            check("总览页不残留设计稿的假数据",
                  "59%" not in overview_text
                  and "高级冶炼" not in overview_text
                  and "512 × 256" not in overview_text
                  and "已探索 38%" not in overview_text
                  and "哥布林突袭" not in overview_text
                  and "甜蜜潮" not in overview_text
                  and "预计 6 个敌人" not in overview_text
                  and "森林 · 标准世界" not in overview_text)
            update("list_save_snapshots", {"ok": True, "snapshots": [
                {"snapshot_id": "test-backup", "created_at": "2026-12-13 09:15"}]})
            page.locator('[data-action="save-info"]').first.click()
            page.wait_for_timeout(800)
            dialog_text = page.locator("#overlay-root").inner_text()
            check("存档信息弹窗不再编造版本与备份时间",
                  "3.4 MB" not in dialog_text
                  and "今天 08:41" not in dialog_text
                  and "Steam 1.11.009" not in dialog_text
                  and "2026-12-13 09:15" in dialog_text
                  and "山麓营地" not in page.locator(".world-select").inner_text())
            page.evaluate("document.getElementById('overlay-root').innerHTML = ''")
            update("list_save_snapshots", {"ok": True, "snapshots": []})
            page.evaluate("navigate('saves')")
            page.wait_for_timeout(900)
            saves_text = page.locator("#main").inner_text()
            check("离线存档页不谎称游戏已退出，也不编造备份记录",
                  "游戏正在运行" in saves_text
                  and "今天 08:41" not in saves_text
                  and "昨天 21:06" not in saves_text
                  and "3.4 MB" not in saves_text
                  and "game1.sav" not in saves_text)
            def last_args(name):
                return page.evaluate("name => __callArgs.filter(c => c.name === name).at(-1)?.args", name)

            def wait_snapshot():
                page.wait_for_function("document.querySelectorAll('[data-snapshot-id]').length === 2")

            snapshots = {"ok": True, "snapshots": [
                {"snapshot_id": "new", "kind": "manual", "created_at_ms": 1700000010000,
                 "file_count": 2, "total_bytes": 850000, "names": ["game1.sav", "info"]},
                {"snapshot_id": "old", "kind": "pre_edit", "created_at_ms": 1700000000000,
                 "file_count": 1, "total_bytes": 400000, "names": ["game1.sav"]}]}
            update("list_save_snapshots", snapshots)
            page.locator('[data-v2="refresh-saves"]').click()
            wait_snapshot()
            page.locator('[data-snapshot-id="old"]').click()
            check("游戏运行时只允许备份和校验", page.locator('[data-v2="restore-snapshot"]').is_disabled()
                  and page.locator('[data-v2="backup-slot"]').is_enabled())
            catalog = copy.deepcopy(fixture["get_save_manager_catalog"])
            other = r"D:\Steam\userdata\42\saves"
            catalog["slots"] += [dict(catalog["slots"][0], slot="slot10", folder="x/slot10"),
                                 dict(catalog["slots"][0], profile=other, folder=other + r"\slot2")]
            catalog["game_running"] = False
            update("get_save_manager_catalog", catalog)
            update("connection_status", {"connected": False, "reason": "游戏未启动"})
            refresh()
            wait_snapshot()
            check("游戏退出后仍可读取槽位、快照和同名来源",
                  page.locator("[data-live-slot]").count() == 3 and "Steam 42" in page.locator("#save-list").inner_text()
                  and page.locator("#save-runtime").inner_text() == "游戏已退出")
            defer("list_save_snapshots")
            page.locator('[data-live-slot="1"]').click()
            wait_pending("list_save_snapshots", 1)
            page.locator('[data-live-slot="2"]').click()
            resolve("list_save_snapshots", 0, {"ok": True, "snapshots": [
                dict(snapshots["snapshots"][0],snapshot_id="stale-slot10")]})
            wait_pending("list_save_snapshots", 2)
            check("切换槽位后不能短暂展示或恢复上一槽的快照",
                  not page.locator("[data-snapshot-id]").count()
                  and page.locator('[data-v2="restore-snapshot"]').is_disabled())
            resolve("list_save_snapshots", 1, snapshots)
            wait_snapshot()
            page.evaluate("__defer.list_save_snapshots = false")
            selection = {"slot": "slot2", "profile": other}
            check("切换后迟到的快照列表不会覆盖选中目录",
                  page.locator('[data-snapshot-id]').count() == 2 and last_args("list_save_snapshots") == selection)
            update("open_save_slot_folder", {"ok": True})
            page.locator('[data-v2="open-save-folder"]').click()
            check("打开文件夹使用明确选中的来源", last_args("open_save_slot_folder") == selection)
            update("backup_save_slot", {"ok": True, "file_count": 2, "snapshot_id": "new"})
            page.locator('[data-v2="backup-slot"]').click()
            wait_snapshot()
            check("新建备份不使用默认槽位", last_args("backup_save_slot") == selection)
            page.locator('[data-snapshot-id="old"]').click()
            update("verify_save_snapshot", {"ok": True, "verified": False, "files": [{"name": "game1.sav", "ok": False}]})
            page.locator('[data-v2="verify-snapshot"]').click()
            check("按所选旧快照校验，失败时列出文件并禁止恢复",
                  last_args("verify_save_snapshot") == dict(selection, snapshot_id="old")
                  and "game1.sav" in page.locator("#snapshot-state").inner_text()
                  and page.locator('[data-v2="restore-snapshot"]').is_disabled())
            update("verify_save_snapshot", {"ok": True, "verified": True, "files": [{"name": "game1.sav", "ok": True}]})
            page.locator('[data-v2="verify-snapshot"]').click()
            update("prepare_save_restore", {"ok": True, "token": "restore-once", "folder": other + r"\slot2",
                   "changes": [{"name": "game1.sav", "action": "replace", "before_size": 50, "after_size": 80},
                               {"name": "info.bak", "action": "remove", "before_size": 5, "after_size": None}]})
            page.locator('[data-v2="restore-snapshot"]').click()
            page.locator("#restore-phrase").fill("wrong")
            check("预览列出真实替换和移除范围，输入确认前不写入",
                  last_args("prepare_save_restore") == dict(selection, snapshot_id="old")
                  and "移除" in page.locator(".dialog").inner_text() and "替换" in page.locator(".dialog").inner_text()
                  and page.locator("[data-save-confirm]").is_disabled()
                  and page.evaluate("!__calls.includes('restore_save_snapshot')"))
            update("restore_save_snapshot", {"ok": True, "restored_count": 2})
            page.locator("#restore-phrase").fill("RESTORE")
            page.locator("[data-save-confirm]").click()
            wait_snapshot()
            check("确认恢复只提交选中快照与预览凭据",
                  last_args("restore_save_snapshot") == {"snapshot_id": "old", "token": "restore-once", "phrase": "RESTORE"})
            update("get_offline_save_data", {"ok": True, "sha256": "read-hash", "file": "game1.sav", "slot":"slot2",
                   "entries": [{"id": "dirt", "title":"泥土", "quantity": 10}, {"id": "sand", "title":"沙子", "quantity": 0}],
                   "technology": [{"id": "smelt", "title":"冶炼", "state": 1, "state_text": "可研究", "progress": 0.6386}]})
            page.locator('.snapshots [data-view="inventory"]').click()
            page.wait_for_function("document.querySelectorAll('[data-offline-item]').length === 2")
            check("离线表请求具体来源，保留零数量条目",
                  last_args("get_offline_save_data") == dict(selection, file="game1.sav", include_zero=True)
                  and "game1.sav" in page.locator("#offline-source").inner_text()
                  and page.locator("#confirm-offline-btn").is_disabled())
            page.locator("#offline-search").fill("沙子")
            check("按中文在离线库存定位零库存条目",page.locator("[data-offline-item]").count()==1 and "sand" in page.locator("#offline-table").inner_text())
            page.locator("#offline-search").fill("sand")
            page.locator("[data-offline-item]").first.click()
            page.locator("#offline-qty").fill("23")
            refresh()
            check("筛选后选中正确条目且刷新不改写手动输入",
                  page.locator("#offline-item-name").inner_text() == "沙子 · sand" and page.locator("#offline-qty").input_value() == "23")
            update("prepare_offline_inventory_edit", {"ok": True, "token": "item", "slot": "slot2",
                  "target_id": "sand", "original": 0, "candidate": 23})
            page.locator('[data-v2="prepare-offline"]').click()
            check("候选绑定来源、原文件摘要和目标条目", last_args("prepare_offline_inventory_edit")
                  == dict(selection, expected_sha256="read-hash", item_id="sand", quantity=23)
                  and page.locator("#confirm-offline-btn").is_enabled())
            page.locator("#offline-search").fill("泥土")
            check("筛选排除当前物品后清除候选",page.locator("#confirm-offline-btn").is_disabled()
                  and page.locator("#offline-item-name").inner_text()=="请先选择条目")
            page.locator("#offline-search").fill("沙子")
            page.locator("[data-offline-item]").first.click()
            page.locator("#offline-qty").fill("24")
            check("再次输入使旧候选失效", page.locator("#confirm-offline-btn").is_disabled())
            page.locator("#offline-mode").select_option(index=1)
            update("prepare_offline_inventory_grant", {"ok": True, "token": "add", "slot": "slot2",
                  "target_id": "sand", "original": 0, "candidate": 24})
            page.locator('[data-v2="prepare-offline"]').click()
            check("库存增量通过独立接口提交，保留目标槽位和来源",
                  last_args("prepare_offline_inventory_grant") == dict(selection, expected_sha256="read-hash",
                  item_id="sand", add_quantity=24) and page.locator("#confirm-offline-btn").is_enabled())
            page.locator('[data-offline-tab="tech"]').click()
            check("切换科技清空旧条目及预览", page.locator("#confirm-offline-btn").is_disabled()
                  and page.locator("#offline-item-name").inner_text() == "请先选择条目")
            page.locator("#offline-search").fill("冶炼")
            check("按中文查离线科技并显示 ID","smelt" in page.locator("#offline-table").inner_text())
            page.locator("[data-offline-item]").first.click()
            page.locator("#offline-qty").fill("2")
            tech_candidate = {"ok": True, "token": "tech", "slot": "slot2", "target_id": "smelt",
                              "original": 1, "candidate": 2, "source": "game1.sav",
                              "original_progress": 0.6386, "candidate_progress": 1.0}
            update("prepare_offline_technology_edit", dict(tech_candidate, candidate_progress=0.6386))
            page.locator('[data-v2="prepare-offline"]').click()
            check("科技完成但进度不满时禁止提交", page.locator("#confirm-offline-btn").is_disabled())
            update("prepare_offline_technology_edit", tech_candidate)
            page.locator('[data-v2="prepare-offline"]').click()
            page.locator("#confirm-offline-btn").click()
            check("科技候选先显示差异再等待写入确认",
                  last_args("prepare_offline_technology_edit") == dict(selection, expected_sha256="read-hash", tech_id="smelt", state=2)
                  and "1 → 2" in page.locator(".dialog").inner_text()
                  and "进度 63.86% → 100%" in page.locator(".dialog").inner_text()
                  and "进度 63.86% → 100%" in page.locator("#offline-staging").inner_text()
                  and page.evaluate("!__calls.includes('confirm_offline_save_edit')"))
            update("confirm_offline_save_edit", {"ok": True, "pre_edit_snapshot": "auto-backup"})
            page.locator("[data-save-apply]").click()
            check("科技确认只使用当前预览", last_args("confirm_offline_save_edit") ==
                  {"slot":"slot2", "token":"tech", "phrase":"APPLY"})
            update("get_save_manager_catalog", dict(catalog, game_running=None))
            refresh()
            page.locator("[data-offline-item]").first.click()
            check("游戏状态无法确认时仍可查看，但禁用写入",
                  page.locator('[data-v2="prepare-offline"]').is_disabled()
                  and page.locator("#confirm-offline-btn").is_disabled())
            update("connection_status", connected)
            update("get_save_manager_catalog", fixture["get_save_manager_catalog"])
            refresh()
            page.evaluate("navigate('magic')")
            page.wait_for_timeout(900)
            magic_text = page.locator("#main").inner_text()
            check("魔法工坊不显示编造的法术与参数",
                  "火球术" not in magic_text
                  and "magic_fireball" not in magic_text
                  and "12 个可用法术" not in magic_text
                  and "收集魔法" in magic_text)
            page.locator('[data-live-magic-collect-open]').click()
            page.fill("#magic-collect-col", "")
            page.locator('[data-live-magic-collect-run]').click()
            check("空坐标不会误施法", not page.evaluate("__calls.includes('cast_magic_collect')"))
            page.fill("#magic-collect-col", "12")
            page.fill("#magic-collect-row", "8")
            page.locator('[data-live-magic-collect-run]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'cast_magic_collect')")
            collect_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'cast_magic_collect')")
            check("坐标收集入口提交列行并关闭预览框",
                  len(collect_calls) == 1
                  and collect_calls[0]["args"] == dict(expected_session,col=12,row=8)
                  and page.locator(".dialog").count() == 0)
            page.locator('[data-live-magic-collect-full]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'cast_magic_collect_full_map')")
            check("全图收集使用本局身份且只发一次",
                  page.evaluate("__callArgs.filter(c=>c.name==='cast_magic_collect_full_map').map(c=>c.args)")
                  ==[expected_session])
            page.evaluate("navigate('magic','portals')")
            page.wait_for_function(
                "document.querySelectorAll('#portal-rows [data-portal-row]').length === 2")
            portal_text = page.locator("#portal-rows").inner_text()
            check("魔法门页用编号区分对象，不显示内部地址",
                  "魔法门 1" in portal_text and "魔法门 2" in portal_text and "0x100000" not in portal_text
                  and "0x100400" not in portal_text)
            check("魔法门页回显 Rust 返回的倒计时",
                  page.locator('[data-portal-seconds="1048576"]').input_value() == "92")
            check("魔法门页回显第一个对象的未锁定状态",
                  page.locator('[data-live-portal-lock="1048576"]').get_attribute("aria-checked") == "false")
            check("魔法门页回显第二个对象的锁定状态",
                  page.locator('[data-live-portal-lock="1049600"]').get_attribute("aria-checked") == "true")
            page.locator('[data-portal-seconds="1048576"]').fill("180")
            changed=copy.deepcopy(fixture["get_portals"])
            changed["portals"][0]["timer"]=87
            changed["portals"][1]["timer"]=140
            update("get_portals",changed)
            refresh()
            check("倒计时刷新保留手动输入，未编辑的另一行继续更新",
                  page.locator('[data-portal-seconds="1048576"]').input_value()=="180"
                  and page.locator('[data-portal-seconds="1049600"]').input_value()=="140")
            page.locator('[data-live-portal-set="1048576"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'set_portal_timer')")
            set_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'set_portal_timer')")
            check("精确计时只提交选中对象地址和秒数",
                  set_calls[-1]["args"] == {**expected_session,"object_addr": 1048576, "seconds": 180})
            page.locator('[data-live-portal-add="1048576"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'add_portal_time')")
            add_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'add_portal_time')")
            check("加时命令针对活动对象增加 60 秒",
                  add_calls[-1]["args"] == {**expected_session,"object_addr": 1048576, "seconds": 60})
            page.locator('[data-live-portal-lock="1048576"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'toggle_portal_lock')")
            lock_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'toggle_portal_lock')")
            check("锁定开关提交当前活动对象地址",
                  lock_calls[-1]["args"] == {**expected_session,"object_addr": 1048576})
            page.locator('[data-live-portal-close="1048576"]').click()
            check("关闭传送门先显示确认对话框",
                  "不会结束红门事件" in page.locator(".dialog").inner_text())
            page.locator('[data-live-portal-close-confirm]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'close_portal')")
            close_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'close_portal')")
            check("确认后关闭命令只针对选中的魔法门",
                  close_calls[-1]["args"] == {**expected_session,"object_addr": 1048576})
            # Slot movement must preserve a draft. Address reuse must cancel
            # the old single-close confirmation. New portals stay out of a
            # pending close-all operation even when a list refresh completes.
            pair=copy.deepcopy(fixture["get_portals"])
            pair.update(pid=789,world_session="b"*64)
            for i,row in enumerate(pair["portals"]):
                row.update(serial=100+i,col=21+i,row=37)
            update("get_portals",pair)
            refresh()
            check("活动门回显对应格子", "地图格 (21, 37)" in page.locator("#portal-rows").inner_text())
            seconds=page.locator('[data-portal-seconds="1048576"]')
            seconds.fill("456")
            pair["portals"][0]["slots"]=[999]
            update("get_portals",pair)
            refresh()
            check("槽位移动保留草稿",seconds.input_value()=="456")
            page.locator('[data-live-portal-close="1048576"]').click()
            pair["portals"][0]["serial"]=108
            update("get_portals",pair)
            refresh()
            page.locator('[data-live-portal-close-confirm]').click()
            check("地址复用取消旧确认",page.evaluate("__calls.filter(n=>n==='close_portal').length")==len(close_calls))
            page.locator('[data-live-portal-close-all]').click()
            pair["portals"].append(dict(pair["portals"][1],object=1054700,serial=110,col=38))
            update("get_portals",pair)
            refresh()
            page.locator('[data-live-portal-close-all-confirm]').click()
            page.wait_for_function("()=>!document.querySelector('[data-live-portal-close-all]').disabled")
            batch=page.evaluate("__callArgs.filter(c=>c.name==='close_portal').map(c=>c.args)")
            check("关闭全部保持本局身份且不会误关新增的门",
                  batch[len(close_calls):]==[dict(expected_session,object_addr=n) for n in (1048576,1049600)])
            update("get_portals", {"ok": True, "state": "verified", "portals": []})
            page.locator('[data-live-portals-refresh]').click()
            page.wait_for_function(
                "document.querySelector('#portal-rows .empty-state')?.textContent.includes('没有活动')")
            check("无活动门时显示明确空状态", True)
            page.evaluate("navigate('world','pandora')")
            page.wait_for_function("document.querySelectorAll('[data-live-pandora-event]').length === 3")
            page.wait_for_function("document.querySelector('#pandora-status')?.textContent.includes('123.5')")
            check("潘多拉页面显示真实目录与读数，默认未选择",
                  page.locator("#pandora-selected").inner_text() == "未选择事件"
                  and "距下一个盒子约 123.5 秒" in page.locator("#pandora-status").inner_text()
                  and "无需重启" in page.locator("#pandora-timer-hint").inner_text()
                  and not page.locator("#pandora-plan").evaluate("el => el.open")
                  and page.locator('[data-pq="add"]').is_disabled())
            page.locator("#pandora-filter").fill("miner_luck")
            check("潘多拉搜索保留同 ID 的两条独立事件",
                  page.locator("[data-live-pandora-event]").count() == 2)
            page.locator('[data-live-pandora-event="miner_luck#2"]').click()
            check("潘多拉详情对应选中的重复事件",
                  "miner_luck#2" in page.locator("#pandora-details").inner_text()
                  and "仅 winter" in page.locator("#pandora-details").inner_text())
            for bad, reason in [
                 (dict(countdown_seconds=None),"数量不完整"),
                 (dict(countdown_seconds="0"),"数量不完整"),
                 (dict(chest_count=1,chest_exists=False),"数量不完整"),
                 (dict(pid=7654321),"会话变化"),(dict(build=27501645),"本局身份"),
                 (dict(world_session=""),"本局身份"),(dict(generator_serial=0),"本局身份"),
                 (dict(countdown_seconds=0),"本局身份")]:
                update("get_pandora_status", dict(fixture["get_pandora_status"],**bad))
                page.locator("[data-live-pandora-refresh]").click()
                page.wait_for_function("msg=>document.querySelector('#pandora-status').innerText.includes(msg)",arg=reason)
                check(f"潘多拉读数异常不沿用旧读数 {bad}", "0.0 秒" not in page.locator("#pandora-status").inner_text() and
                      page.locator("[data-live-pandora-force]").is_disabled() and page.locator("[data-live-pandora-apply]").is_disabled())
            for seconds,phase,message in [(-1,"inactive","当前没有活动倒计时"),(0,"spawning","正在寻找出生点")]:
                update("get_pandora_status",dict(fixture["get_pandora_status"],phase=phase,countdown_seconds=seconds))
                page.locator("[data-live-pandora-refresh]").click()
                page.wait_for_function("msg=>document.querySelector('#pandora-status').innerText.includes(msg)",arg=message)
                check("非倒计时阶段关闭定时与事件设置 "+phase,
                      page.locator("[data-live-pandora-apply]").is_disabled()
                      and page.locator("[data-live-pandora-force]").is_disabled()
                      and "秒" not in page.locator("#pandora-status").inner_text())
            update("get_pandora_status", dict(fixture["get_pandora_status"],phase="chest",countdown_seconds=120,
                   chest_exists=True,chest_count=1,chests=[dict(serial=42,col=6,row=8)]))
            page.locator("[data-live-pandora-refresh]").click()
            page.wait_for_function("document.querySelector('#pandora-status')?.textContent.includes('1 个盒子')")
            check("已有潘多拉盒子时禁止设置预设", page.locator("[data-live-pandora-force]").is_disabled())
            update("get_pandora_status", fixture["get_pandora_status"])
            page.locator("[data-live-pandora-refresh]").click()
            page.wait_for_function("() => !document.querySelector('[data-live-pandora-force]').disabled")
            page.locator("[data-live-pandora-force]").click()
            check("潘多拉预设说明备份和下个盒子生效，无需重启且确认前不提交",
                  "备份游戏目录中的事件文件" in page.locator(".dialog").inner_text()
                  and "下一个盒子" in page.locator(".dialog").inner_text()
                  and "无需重启" in page.locator(".dialog").inner_text()
                  and page.evaluate("() => __calls.filter(c => c === 'force_pandora_event').length") == 0)
            update("get_pandora_override_status", {"ok": True, "state": "active"})
            selected_round = dict(generator=321,seconds=123.5)
            event_receipt = dict(ok=True,pid=world["pid"],world_session=world["world_session"],
                                 target_key="miner_luck#2",generator_serial=321,restart_required=False)
            update("force_pandora_event",event_receipt)
            page.locator("[data-live-pandora-confirm]").click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'force_pandora_event')")
            page.wait_for_function("() => !document.querySelector('[data-live-pandora-restore]').disabled")
            check("确认后按选中的重复事件键提交并显示恢复入口",
                  page.evaluate("() => __callArgs.filter(c => c.name === 'force_pandora_event').at(-1).args")
                  == dict(expected_session,event_key="miner_luck#2",expected_round=selected_round)
                  and page.locator("[data-live-pandora-force]").is_disabled())
            page.locator("[data-live-pandora-restore]").click()
            check("恢复随机先说明外部修改保护", "拒绝覆盖" in page.locator(".dialog").inner_text())
            update("get_pandora_override_status", {"ok": True, "state": "ready"})
            page.locator("[data-live-pandora-confirm]").click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'restore_pandora_events')")
            page.wait_for_function("() => !document.querySelector('[data-live-pandora-force]').disabled")
            check("确认恢复后调用实际恢复接口", True)
            def plan_button(op):
                return page.locator(f'[data-pq="{op}"]')

            def plan_save(op, before, after, index=0):
                update("save_pandora_queue", {"ok": True, "keys": after, "limit": 100})
                plan_button(op).nth(index).click()
                page.wait_for_function("() => !document.querySelector('[data-pq=reload]').disabled")
                assert page.evaluate("() => __callArgs.filter(c => c.name === 'save_pandora_queue').at(-1).args") == {
                    "expected": before, "keys": after}

            first, second = "miner_luck", "miner_luck#2"
            plan_save("add", [], [second])
            page.locator('[data-live-pandora-event="miner_luck"]').click()
            plan_save("add", [second], [second, first])
            plan_save("up", [second, first], [first, second], 1)
            plan_save("down", [first, second], [second, first])
            plan_save("add", [second, first], [second, first, first])
            page.evaluate("window.__lastPlanRow=document.querySelectorAll('[data-pq=remove]')[2]")
            refresh()
            check("刷新不替换相同的队列行，保留滚动与点击目标",
                  page.evaluate("__lastPlanRow===document.querySelectorAll('[data-pq=remove]')[2]"))
            plan_save("remove", [second, first, first], [second, first], 2)
            page.set_viewport_size({"width": 1280, "height": 760})
            check("小窗口展开队列后主要操作无需整页滚动",
                  page.evaluate("""() => {
                    const main = document.querySelector('.main');
                    const frame = main.getBoundingClientRect();
                    return main.scrollHeight <= main.clientHeight + 1 &&
                      ['[data-pq=dispatch]', '[data-live-pandora-apply]', '[data-live-pandora-force]']
                      .every(sel => {
                        const b = document.querySelector(sel).getBoundingClientRect();
                        return b.width > 0 && b.top >= frame.top && b.bottom <= frame.bottom;
                      });
                  }"""))
            page.set_viewport_size({"width": 1600, "height": 1000})
            check("本地队列支持重复、排序和移除，未触发游戏预设",
                  page.locator(".pandora-plan-row small").all_text_contents() == [second, first]
                  and page.evaluate("() => !__calls.includes('apply_pandora_queue_head')"))
            update("save_pandora_queue", {"ok": False, "error": "队列已有变化"})
            plan_button("add").click()
            page.wait_for_function("document.querySelector('#pandora-plan-error')?.textContent.includes('已有变化')")
            check("队列冲突保留当前顺序并禁止继续写入",
                  plan_button("dispatch").is_disabled() and plan_button("add").is_disabled()
                  and page.locator(".pandora-plan-row small").all_text_contents() == [second, first])
            update("get_pandora_queue", {"ok": True, "keys": [second, first]})
            plan_button("reload").click()
            plan_button("dispatch").click()
            check("确认框显示真实队首而非当前目录选择",
                  second in page.locator(".dialog").inner_text()
                  and "重启" in page.locator(".dialog").inner_text()
                  and page.evaluate("() => !__calls.includes('apply_pandora_queue_head')"))
            defer("apply_pandora_queue_head")
            page.locator("[data-live-pandora-confirm]").click()
            wait_pending("apply_pandora_queue_head", 1)
            check("队首提交时阻止重复点击、排序及普通预设",
                  page.locator("[data-live-pandora-confirm]").is_disabled()
                  and plan_button("down").first.is_disabled()
                  and page.locator("[data-live-pandora-force]").is_disabled())
            resolve("apply_pandora_queue_head", 0, {"ok": False, "error": "已有盒子"})
            page.wait_for_function("document.querySelector('#pandora-plan-error')?.textContent.includes('未确认')")
            check("队首设置失败不跳过事件", page.locator(".pandora-plan-row small").all_text_contents() == [second, first])
            plan_button("reload").click()
            plan_button("dispatch").click()
            page.locator("[data-live-pandora-confirm]").click()
            wait_pending("apply_pandora_queue_head", 2)
            update("get_pandora_override_status", {"ok": True, "state": "active", "target_key": second})
            resolve("apply_pandora_queue_head", 1, dict(event_receipt,queue=[first]))
            page.wait_for_function("document.querySelector('#pandora-override-status')?.textContent.includes('miner_luck#2')")
            check("仅移出已写入的队首，文件预设未恢复前禁止继续派发",
                  page.locator(".pandora-plan-row small").all_text_contents() == [first]
                  and plan_button("dispatch").is_disabled()
                  and page.evaluate("() => __callArgs.filter(c => c.name === 'apply_pandora_queue_head').at(-1).args")
                  == dict(expected_session,expected=[second,first],event_key=second,expected_round=selected_round))
            before_restore = page.evaluate("() => __calls.filter(c => c === 'restore_pandora_events').length")
            plan_button("clear").click()
            check("清空队列先确认且不会自动恢复预设", "保持不变" in page.locator(".dialog").inner_text())
            plan_save("confirm-clear", [first], [])
            check("清空仅操作本地队列",
                  page.locator(".pandora-plan-row").count() == 0
                  and page.evaluate("() => __calls.filter(c => c === 'restore_pandora_events').length") == before_restore)
            update("get_pandora_override_status", {"ok": True, "state": "conflict"})
            page.locator("[data-live-pandora-override-refresh]").click()
            page.wait_for_function("document.querySelector('#pandora-override-status')?.textContent.includes('冲突')")
            check("文件冲突时禁止设置或自动恢复",
                  page.locator("[data-live-pandora-force]").is_disabled()
                  and page.locator("[data-live-pandora-restore]").is_disabled())
            page.locator("#pandora-filter").fill("")
            page.locator("#pandora-category").select_option("敌对与挑战")
            check("潘多拉分类筛选使用目录中的分类",
                  page.locator("[data-live-pandora-event]").count() == 1
                  and "邪恶巢穴" in page.locator("#pandora-list").inner_text())
            page.locator("#pandora-seconds").fill("60")
            page.locator("[data-live-pandora-apply]").click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'set_pandora_spawn_timer')")
            check("潘多拉倒计时提交用户输入的秒数",
                  page.evaluate("() => __callArgs.filter(c => c.name === 'set_pandora_spawn_timer').at(-1).args")
                  == dict(expected_session,seconds=60))
            page.wait_for_function("() => !document.querySelector('[data-live-pandora-apply]').disabled")
            update("set_pandora_spawn_timer", {"ok": False, "unconfirmed": True, "retry_safe": False,
                                              "error": "写入结果未确认"})
            page.locator("[data-live-pandora-apply]").click()
            page.wait_for_function("document.querySelector('#pandora-status')?.textContent.includes('手动刷新')")
            check("潘多拉写入未确认时阻止重复提交",
                  page.locator("[data-live-pandora-apply]").is_disabled())
            page.wait_for_function("() => !document.querySelector('[data-live-pandora-refresh]').disabled")
            page.locator("[data-live-pandora-refresh]").click()
            page.wait_for_function("() => !document.querySelector('[data-live-pandora-apply]').disabled")
            check("用户核对后手动刷新成功才解除潘多拉写入保护", True)
            update("get_pandora_status", {"ok": False, "reason": "候选不唯一"})
            page.wait_for_function("() => !document.querySelector('[data-live-pandora-refresh]').disabled")
            page.locator("[data-live-pandora-refresh]").click()
            page.wait_for_function("document.querySelector('#pandora-status')?.textContent.includes('候选不唯一')")
            check("潘多拉生成器无法唯一确认时禁止写入",
                  page.locator("[data-live-pandora-apply]").is_disabled())
            page.screenshot(path=str(output / "潘多拉事件.png"))
            page.evaluate("navigate('world','director')")
            page.wait_for_function(
                "document.querySelector('#director-event-state')?.textContent.trim() === '进行中'"
                " && document.querySelector('#director-countdown')?.textContent.trim() === '04:13'")
            check("红门导演读取真实事件状态和原生倒计时",
                  "哥布林突袭" not in page.locator("#main").inner_text()
                  and "进行中" in page.locator("#director-event-state").inner_text()
                  and "波次实体 4" in page.locator("#director-event-detail").inner_text()
                  and page.locator("#director-countdown").inner_text() == "04:13")
            page.locator('[data-v2="wave-lock"]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'set_timer_lock')")
            lock_calls = page.evaluate("() => __callArgs.filter(c => c.name === 'set_timer_lock')")
            check("红门导演的锁定按钮调用倒计时锁接口",
                  lock_calls[-1]["args"] == {"pid":789,"world_session":"b"*64,"kind": "countdown", "enabled": True, "target": 252.5})
            page.locator('[data-v2="end-wave"]').click()
            check("结束整场事件先显示明确确认说明",
                  "已结束的波次无法恢复" in page.locator(".dialog").inner_text()
                  and page.evaluate("() => __calls.filter(c => c === 'end_current_monster_portal_event').length") == 0)
            page.locator('[data-action="close-dialog"]').click()
            grid_command="get_portal_director_grid_map"
            grid={"ok":True,"pid":789,"signature":"world-a","world_session":"b"*64,"width":24,"height":16,
                  "grid_width":24,"grid_height":16,"rows":["0"*24]*12+["1"*24]*4,
                  "surface_rows":[11]*24,"surface_water":[0]*24,"phase":"白天"}
            update(grid_command,grid)
            show_terrain=page.locator('[data-v2="preview-director"]')
            run_scene=page.locator('[data-v2="generate-director"]')
            check("不点击不读取红门地形，未确认前不启用生成",page.locator("#director-canvas").is_hidden()
                  and not page.evaluate("__calls.includes('get_portal_director_grid_map')") and run_scene.is_disabled())
            page.fill("#director-radius","2")
            show_terrain.click()
            page.wait_for_selector("#director-canvas")
            check("真实网格按列贴合地表，白天不开放生成",
                  page.locator("#director-points .point-chip").all_inner_texts()==["1 · (10, 11)","2 · (14, 11)"]
                  and "白天" in page.locator("#director-surface").inner_text() and run_scene.is_disabled()
                  and page.locator("#director-x").input_value()=="12"
                  and not page.evaluate("__calls.includes('get_portal_director_surface_profile')"))
            base_wave=fixture["get_monster_portal_event_state"]
            update("get_monster_portal_event_state",dict(base_wave,detail=dict(base_wave["detail"],signature="world-b")))
            refresh()
            check("同进程换图清除旧地形和落点",page.locator("#director-canvas").is_hidden()
                  and "地图已变化" in page.locator("#director-empty").inner_text()
                  and not page.locator("#director-points .point-chip").count())
            update("get_monster_portal_event_state",base_wave)
            refresh()
            show_terrain.click()
            page.select_option("#director-height-strategy","按指定高度")
            check("改高度策略使候选坐标立即失效",page.locator("#director-canvas").is_hidden() and run_scene.is_disabled())
            show_terrain.click()
            check("指定高度使用表单行号",page.locator("#director-points .point-chip").all_inner_texts()==["1 · (10, 8)","2 · (14, 8)"])
            page.fill("#director-x","1")
            show_terrain.click()
            check("越界点不能被静默删掉",page.locator("#director-canvas").is_hidden()
                  and "越界" in page.locator("#director-empty").inner_text())
            page.fill("#director-x","12")
            page.select_option("#director-height-strategy","贴合地表")
            for strategy in ["边界随机","区域随机"]:
                page.select_option("#director-strategy",strategy)
                show_terrain.click()
                points=page.evaluate("state.portalPreview")
                check("随机落点不重复且符合范围 "+strategy,len(points)==3
                      and len({x for x,y in points})==3 and all(y==11 and (x in (0,1,22,23)
                          if strategy=="边界随机" else 10<=x<=14) for x,y in points))
            page.select_option("#director-strategy","双门夹击")
            update(grid_command,dict(grid,pid=456))
            show_terrain.click()
            check("丢弃跨进程地形","会话已变化" in page.locator("#director-empty").inner_text())
            update(grid_command,dict(grid,rows=grid["rows"][:-1]))
            show_terrain.click()
            check("网格缺行时保留表单并拒绝预览","不完整" in page.locator("#director-empty").inner_text()
                  and page.locator("#director-radius").input_value()=="2")
            defer(grid_command)
            show_terrain.click()
            wait_pending(grid_command,1)
            page.fill("#director-x","13")
            resolve(grid_command,0,dict(grid,phase="夜晚"))
            page.evaluate("__defer.get_portal_director_grid_map=false")
            check("延迟到达的地形不能覆盖新坐标",page.locator("#director-canvas").is_hidden()
                  and page.locator("#director-x").input_value()=="13" and run_scene.is_disabled())
            page.fill("#director-radius","48")
            page.fill("#director-x","256")
            page.fill("#director-y","84")
            page.locator('[data-v2="director-presets"]').click()
            page.wait_for_function(
                "document.querySelector('[data-live-director-presets]')?.textContent.includes('营地双门夹击')")
            check("红门方案入口读取真实本地目录",
                  "暂无已保存方案" not in page.locator("[data-live-director-presets]").inner_text()
                  and "双门夹击 · 2 个落点 · 60 秒" in page.locator("[data-live-director-presets]").inner_text())
            page.fill("#director-preset-name", "新红门方案")
            page.locator('[data-live-director-preset-action="save"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'save_portal_director_preset')")
            save_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'save_portal_director_preset')")
            check("保存方案提交当前编辑器的规范化计划",
                  save_calls[-1]["args"]["name"] == "新红门方案"
                  and save_calls[-1]["args"]["plan"]["points"] == [[208, 84], [304, 84]]
                  and save_calls[-1]["args"]["plan"]["duration"] == 60)
            page.locator("#director-preset-selected").select_option("营地双门夹击")
            page.fill("#director-preset-name", "营地双门副本")
            page.locator('.portal-more summary').click()
            page.locator('[data-live-director-preset-action="copy"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'copy_portal_director_preset')")
            copy_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'copy_portal_director_preset')")
            check("复制方案提交源名称和新名称",
                  copy_calls[-1]["args"] == {"source_name": "营地双门夹击", "new_name": "营地双门副本"})
            page.fill("#director-preset-name", "营地双门改名")
            page.locator('.portal-more summary').click()
            page.locator('[data-live-director-preset-action="rename"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'rename_portal_director_preset')")
            rename_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'rename_portal_director_preset')")
            check("重命名方案提交当前名称和新名称",
                  rename_calls[-1]["args"] == {"old_name": "营地双门副本", "new_name": "营地双门改名"})
            if not page.locator('.portal-more').evaluate('d=>d.open'):
                page.locator('.portal-more summary').click()
            page.locator('[data-live-director-preset-action="export"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'export_portal_director_presets')")
            page.locator('[data-live-director-preset-action="import"]').click()
            check('覆盖同名方案前需二次确认',not page.evaluate("__calls.includes('import_portal_director_presets')"))
            page.locator('[data-live-director-preset-action="import"]').click()
            page.wait_for_function(
                "() => __callArgs.some(c => c.name === 'import_portal_director_presets')")
            check("方案导入导出入口调用 Rust 配置文件接口",
                  page.evaluate("() => __calls.includes('export_portal_director_presets')")
                  and page.evaluate("() => __calls.includes('import_portal_director_presets')"))
            page.locator('[data-action="close-dialog"]').click()
            page.evaluate("window.__waveStart=__calls.length")
            event=fixture["get_monster_portal_event_state"]
            update("get_monster_portal_event_state",dict(event,detail=dict(event["detail"],
                   wave_count=None,portal_count=0,countdown=0)))
            page.locator('[data-v2="director-refresh"]').click()
            page.wait_for_function("document.querySelector('#director-countdown').innerText==='00:00'")
            check("红门刷新只取一次状态，保留零值，缺失的实体数不冒充零",
                  page.evaluate("__calls.slice(__waveStart).includes('get_monster_portal_event_state')"
                                " && !__calls.slice(__waveStart).includes('get_wave_countdown_state')")
                  and "红门 0 个" in page.locator("#director-event-detail").inner_text()
                  and "波次实体" not in page.locator("#director-event-detail").inner_text())
            update("get_monster_portal_event_state",dict(event,pid=9876))
            page.locator('[data-v2="director-refresh"]').click()
            page.wait_for_function("document.querySelector('#director-event-detail').innerText.includes('游戏进程已变化')")
            check("切换会话丢弃红门读数",page.locator("#director-countdown").inner_text()=="—"
                  and page.locator('[data-v2="wave-time"]').is_disabled())
            update("get_monster_portal_event_state",dict(event,detail=dict(event["detail"],countdown=None)))
            refresh()
            check("红门状态可读但倒计时缺失时不显示零秒",page.locator("#director-countdown").inner_text()=="—"
                  and page.locator("#director-event-state").inner_text()=="进行中")
            update("get_monster_portal_event_state",event)
            refresh()
            check("红门状态可再次刷新",page.locator("#director-countdown").inner_text()=="04:13")
            update("get_monster_portal_event_state",{"ok":False,"error":"波次未加载"})
            refresh()
            check("红门读取失败后清除旧计时与数量","波次未加载" in page.locator("#director-event-detail").inner_text()
                  and page.locator("#director-countdown").inner_text()=="—"
                  and page.locator("#director-event-state").inner_text()=="未读取")
            update("get_monster_portal_event_state",event)
            page.evaluate("navigate('world','rates')")
            page.wait_for_function(
                """document.querySelector('[data-rate-value=\"建造时间\"]')?.value === '0.5'""")
            check("倍率页回显 Rust 返回的建造时间和制作速度状态",
                  page.locator('[data-rate-value="建造时间"]').input_value() == "0.5"
                  and page.locator('[data-rate-value="制作速度"]').input_value() == "10"
                  and page.locator('[data-rate-value="制作速度"]')
                      .locator("xpath=ancestor::div[contains(@class,'rate-row')]")
                      .locator('.switch').get_attribute('aria-checked') == 'false')
            page.locator('[data-rate-value="建造时间"]').fill("0.25")
            page.locator('[data-rate-apply="建造时间"]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'set_ctw_enhancement')")
            rate_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'set_ctw_enhancement')")
            check("倍率应用按中文标签映射正确的 Rust key 和参数",
                  rate_calls[-1]["args"] == {
                      **expected_session, "key": "build_time_multiplier", "value": 0.25, "enabled": True,
                  })
            update("set_ctw_enhancement",dict(world,ok=True,verified=True,key="craft_speed_multiplier",value=10,enabled=True))
            page.locator('[data-rate-value="制作速度"]').locator(
                "xpath=ancestor::div[contains(@class,'rate-row')]"
            ).locator('.switch').click()
            page.wait_for_function(
                "() => __callArgs.filter(c => c.name === 'set_ctw_enhancement').length >= 2")
            rate_calls = page.evaluate(
                "() => __callArgs.filter(c => c.name === 'set_ctw_enhancement')")
            check("制作速度开关提交对应倍率和启用状态",
                  rate_calls[-1]["args"] == {
                      **expected_session, "key": "craft_speed_multiplier", "value": 10, "enabled": True,
                  })
            craft_switch=page.locator('[aria-label="启用制作速度倍率"]')
            check("倍率提交须核对回包且不重复请求",len(rate_calls)==2 and craft_switch.is_enabled()
                  and craft_switch.get_attribute("aria-checked")=="true"
                  and page.locator('[data-rate-value="建造时间"]').input_value()=="0.25")
            invalid_sessions=[dict(pid=456),dict(build=27501645),dict(writable=False),
                              dict(read_only=True),dict(world_session=""),dict(world_session="z"*64)]
            rates=fixture["get_ctw_enhancement_state"]
            for change in invalid_sessions:
                update("get_ctw_enhancement_state",dict(rates,**change))
                refresh()
                check("倍率拒绝不匹配的会话 "+str(change),
                      not page.locator(".rate-row .switch:enabled,.rates-bottom .switch:enabled,[data-rate-apply]:enabled").count()
                      and page.locator('[data-rate-value="建造时间"]').input_value()==""
                      and page.evaluate("__calls.filter(n=>n==='set_ctw_enhancement').length===2"))
            update("get_ctw_enhancement_state",rates)
            refresh()
            check("恢复有效会话后倍率重新可用",craft_switch.is_enabled()
                  and page.locator('[data-rate-value="建造时间"]').input_value()=="0.5")

            page.evaluate("navigate('world')")
            refresh()
            effects=fixture["get_other_features"]
            item_switch=page.locator('.live-world [aria-label="无限物品"]')
            check("世界首页读取同一会话的九项常驻效果",
                  page.locator(".live-world [data-patch-key]:enabled").count()==9
                  and item_switch.get_attribute("aria-checked")=="true"
                  and "27594712" in page.locator("#world-build").inner_text()
                  and not page.evaluate("__calls.includes('toggle_other_feature')"))
            for change in invalid_sessions:
                update("get_other_features",dict(effects,**change))
                refresh()
                check("常驻效果拒绝不匹配的会话 "+str(change),
                      page.locator(".live-world .switch:disabled").count()==11
                      and not page.locator(".live-world [data-patch-key],.live-world .switch.on").count()
                      and not page.evaluate("__calls.includes('toggle_other_feature')"))
            update("get_other_features",effects)
            refresh()
            defer("toggle_other_feature")
            item_switch.click()
            wait_pending("toggle_other_feature",1)
            check("切换效果时提交完整会话并锁定重复操作",
                  last_args("toggle_other_feature")==dict(expected_session,key="infinite_items",enabled=False)
                  and item_switch.is_disabled() and item_switch.get_attribute("aria-busy")=="true")
            switched=copy.deepcopy(effects)
            switched["features"][0]["status"]="off"
            update("get_other_features",switched)
            before_read=page.evaluate("__calls.filter(n=>n==='get_other_features').length")
            page.evaluate("__defer.toggle_other_feature=false")
            resolve("toggle_other_feature",0,dict(world,ok=True,verified=True,key="infinite_items",enabled=False))
            page.wait_for_selector('.live-world [data-patch-key="infinite_items"]:enabled')
            check("常驻效果经本局重新读取才确认关闭",
                  item_switch.get_attribute("aria-checked")=="false"
                  and page.evaluate("__calls.filter(n=>n==='toggle_other_feature').length===1")
                  and page.evaluate("__calls.filter(n=>n==='get_other_features').length")==before_read+1)
            world_text = page.locator("#main").inner_text()
            check("世界页不残留示例波次和倒计时","哥布林突袭" not in world_text and "04:12" not in world_text)
        if not non_map:
            page.evaluate("navigate('map')")
            page.wait_for_timeout(900)
            map_text = page.locator("#main").inner_text()
            check("世界与地图页不残留编造的波次与选区",
                  "哥布林突袭" not in world_text
                  and "04:12" not in world_text
                  and "512 × 256" not in map_text
                  and "已探索 38%" not in map_text
                  and "96, 64" not in map_text
                  and "127, 79" not in map_text)
            check("地图默认平移，只显示一个编辑开关，不自动找矿",
                  page.locator('[data-map-tool="hand"]').evaluate("e=>e.classList.contains('active')")
                  and page.locator("[data-map-write-toggle]").count() == 1
                  and not page.evaluate("__calls.includes('map_find_resource')"))
            canvas = page.locator("#map-canvas")
            bounds = canvas.bounding_box()

            def grid_position(x, y):
                # The square world grid is centered inside the drawable viewport.
                size = min(bounds["width"]/40, bounds["height"]/20)
                return {"x":bounds["width"]/2+(x-.5)*size*40,
                        "y":bounds["height"]/2+(y-.5)*size*20}

            def map_drag(start, end):
                def move(p):
                    pos=grid_position(*p)
                    page.mouse.move(bounds["x"]+pos["x"], bounds["y"]+pos["y"], steps=4)
                move(start)
                page.mouse.down()
                move(end)
                page.mouse.up()

            map_drag((.22, .3), (.42, .4))
            check("平移拖动不产生选区", page.evaluate("state.panX > .18 && !state.mapCell"))
            page.locator('[data-action="fit-map"]').click()
            page.locator('[data-map-tool="select"]').click()
            map_drag((.53, .58), (.28, .34))
            check("反向框选含首尾两格，水位仅取低五位",
                  "11, 6 → 21, 11 · 66 格" in page.locator("#map-selection-details").inner_text()
                  and "水位 4" in page.locator("#map-selection-details").inner_text())
            page.screenshot(path=str(output / "地图框选.png"))
            update("map_dwarf_markers", {"ok": True, "signature": "map-a",
                                        "dwarves": fixture["map_scan"]["dwarves"]})
            page.evaluate("state.creatureTab='矮人';navigate('creatures')")
            page.locator('[data-action="map-filter"]').click()
            page.wait_for_function("document.querySelectorAll('[data-dwarf]').length === 2")
            check("选区内只保留坐标匹配的矮人", page.locator('[data-dwarf="2"]').count() == 1
                  and page.locator('[data-dwarf="3"]').count() == 1)
            page.locator('[data-dwarf="3"]').click()
            page.locator('[data-action="locate-dwarf"]').click()
            page.wait_for_function("document.querySelector('#coordinate-text')?.innerText.includes('18, 11')")
            check("同名矮人按唯一身份定位并居中放大", page.evaluate("state.mapZoom === 200 && state.panX>0"))
            page.locator('#map-resource-id').fill("17")
            update("map_find_resource",dict(fixture["map_find_resource"],pid=456))
            page.locator('[data-map-find]').click()
            check("地图签名相同也拒绝其他进程的查找结果",not page.locator('[data-map-hit]').count())
            update("map_find_resource",dict(fixture["map_find_resource"],pid=789))
            page.locator('[data-map-find]').click()
            page.locator('[data-map-hit="0"]').click()
            check("按需查找能切到命中的内层并定位", page.locator("#map-layer").input_value() == "w2"
                  and "35, 7" in page.locator("#coordinate-text").inner_text()
                  and page.evaluate("__callArgs.filter(x=>x.name==='map_find_resource').at(-1).args")
                  == {"resource_id": 17, "limit": 30})
            update("get_map_favorite_blocks", fixture["save_map_favorite_blocks"])
            page.locator('[data-map-favorite]').click()
            page.wait_for_selector('#map-favs [data-map-fav="17"]')
            check("方块收藏写入后回读，保留零号方块",
                  page.evaluate("__callArgs.filter(x=>x.name==='save_map_favorite_blocks').at(-1).args")
                  == {"values": [0, 5, 17]})
            defer("map_find_resource")
            page.locator('[data-map-find]').click()
            wait_pending("map_find_resource", 1)
            page.locator('#map-favs [data-map-fav="0"]').click()
            resolve("map_find_resource", 0, fixture["map_find_resource"])
            check("切换方块时丢弃过时查找结果", page.locator("#map-resource-id").input_value() == "0"
                  and page.locator("[data-map-hit]").count() == 0)
            page.locator('[data-action="fit-map"]').click()
            page.locator("#map-layer").select_option("front")
            canvas.click(position=grid_position(.5125, .525))
            check("缩放复位后点格坐标正确", "20, 10" in page.locator("#coordinate-text").inner_text())
            pin_tool = page.locator("[data-map-pins]")
            pin_select = page.locator("#pin-group")
            pin_close = page.locator('.dialog-head [data-action="close-dialog"]')
            pins_catalog = copy.deepcopy(fixture["get_save_manager_catalog"])
            pins_catalog["slots"][0]["pin_key"] = "world-local"
            pins_catalog["slots"].append(dict(pins_catalog["slots"][0], profile=other,
                                               folder=other + r"\slot2", pin_key="world-steam"))
            update("get_save_manager_catalog", pins_catalog)
            refresh()
            pin_tool.click()
            check("地图标记不擅自关联最近槽位", pin_select.input_value() == ""
                  and not page.evaluate("__calls.includes('get_map_pins')"))
            defer("get_map_pins")
            pin_select.select_option("world-local")
            wait_pending("get_map_pins", 1)
            pin_select.select_option("world-steam")
            wait_pending("get_map_pins", 2)
            pin_reply = {"ok": True, "map_key": "world-steam", "pins": []}
            resolve("get_map_pins", 1, pin_reply)
            resolve("get_map_pins", 0, {"ok": True, "map_key": "world-local",
                                        "pins": [{"name": "本地矿点", "col": 4, "row": 0}]})
            page.evaluate("__defer.get_map_pins=false")
            check("同名槽位切换时迟到的标记不串组", pin_select.input_value() == "world-steam"
                  and "本地矿点" not in page.locator("#pin-panel").inner_text())
            pin = {"name": "矿井<一>", "col": 20, "row": 10}
            update("save_map_pins", dict(pin_reply, pins=[pin]))
            page.locator("#pin-name").fill(pin["name"])
            page.locator("[data-pin-submit]").click()
            check("添加标记仅提交所选来源、旧列表和当前选格",
                  last_args("save_map_pins") == {"map_key": "world-steam", "pins": [pin], "expected": []}
                  and "矿井<一>" in page.locator("[data-pin-goto]").inner_text())
            page.locator("[data-pin-edit]").click()
            renamed = dict(pin, name="新矿井")
            update("save_map_pins", dict(pin_reply, pins=[renamed]))
            page.locator("#pin-name").fill("新矿井")
            page.locator("#pin-name").press("Enter")
            check("标记改名保留坐标并校验原列表", last_args("save_map_pins")["expected"] == [pin]
                  and last_args("save_map_pins")["pins"] == [renamed])
            page.locator("[data-pin-goto]").click()
            check("标记定位居中且不打开编辑", page.evaluate("state.mapCell.col===20 && state.mapCell.row===10 && state.panX<0")
                  and page.locator("[data-map-write-toggle]").get_attribute("aria-checked") == "false")
            update("get_map_pins", dict(pin_reply, pins=[renamed]))
            pin_tool.click()
            page.locator("[data-pin-delete]").click()
            check("标记移除需二次确认", last_args("save_map_pins")["pins"] == [renamed])
            update("save_map_pins", pin_reply)
            page.locator("[data-pin-delete]").click()
            check("移除仅影响当前分组", last_args("save_map_pins") == {
                "map_key": "world-steam", "pins": [], "expected": [renamed]})
            pin_close.click()
            page.locator('[data-action="fit-map"]').click()
            page.locator("[data-map-write-toggle]").click()
            page.locator('[data-mw-tab="area"]').click()
            page.locator(".mr-old summary").click()
            page.locator("[data-map-fill]").click()
            page.locator('#overlay-root [data-action="close-dialog"].btn').click()
            check("取消填充不提交", not page.evaluate("__calls.includes('map_apply_cells')"))
            page.evaluate("() => {__defer.map_apply_cells=true}")
            fill_receipt = dict(ok=True,verified=True,cells=24,pid=789,
                                signature="map-a",world_session="b"*64)
            page.locator("[data-map-fill]").click()
            page.locator("[data-confirm-map-fill]").click()
            page.wait_for_function("__calls.includes('map_apply_cells')")
            cells = page.evaluate("__callArgs.filter(x=>x.name==='map_apply_cells').at(-1).args.cells")
            check("仅模拟填充发生改变的前景格，不清空内层、背景和水位",
                  len(cells) == 24 and all(row["bg"] == 12 and row["inner"] == 65535
                  and row["preserve_water"] and row["front"] == 8 for row in cells))
            envelope = last_args("map_apply_cells")
            check("填充提交绑定原方块和完整地图身份",
                  envelope.get("expected_pid")==789 and envelope.get("expected_signature")=="map-a"
                  and envelope.get("expected_world_session")=="b"*64 and all(
                    row["expected_front"]==fixture["map_scan"]["front"][row["row"]*40+row["col"]] for row in cells))
            page.evaluate("""([cells,reply])=>{
                for (const c of cells) __F.map_scan.front[c.row*40+c.col]=c.front;
                __defer.map_apply_cells=false;
                __pending.map_apply_cells.shift().resolve(reply);
            }""", [cells,fill_receipt])
            page.wait_for_function("() => !document.querySelector('[data-map-fill]').disabled")
            before_canvas = canvas.evaluate("c=>c.toDataURL()")
            changed_map = copy.deepcopy(fixture["map_scan"])
            changed_map["front"][420] = 2
            update("map_scan", changed_map)
            refresh()
            check("刷新同尺寸地图重绘变化内容并保留游标",
                  canvas.evaluate("c=>c.toDataURL()") != before_canvas
                  and "前景 #2" in page.locator("#coordinate-text").inner_text())
            update("map_scan", dict(changed_map, signature="map-b"))
            update("set_map_write_enabled", {"ok": True, "write_enabled": False})
            refresh()
            check("同尺寸换图后清除选区并关闭编辑", page.evaluate("!state.mapCell")
                  and page.locator("[data-map-write-toggle]").get_attribute("aria-checked") == "false"
                  and page.evaluate("__callArgs.filter(x=>x.name==='set_map_write_enabled').at(-1).args.enabled === false"))
            update("map_scan", {"ok": False, "error": "世界未加载"})
            refresh()
            check("地图扫描失败时清空画布、显示错误并禁用编辑",
                  "世界未加载" in page.locator("#map-mode-label").inner_text()
                  and canvas.evaluate("c=>!c.getContext('2d').getImageData(0,0,c.width,c.height).data.some(Boolean)")
                  and page.locator("[data-map-write-toggle]").is_disabled())
            pin_tool.click()
            check("换图后清空标记分组", pin_select.input_value() == "")
            pin_select.select_option("world-steam")
            check("地图不可用时可看本地标记，禁用定位和新增", page.locator("[data-pin-goto]").is_disabled()
                  and not page.locator("[data-pin-submit]").count())
            pin_close.click()
            update("get_save_manager_catalog", fixture["get_save_manager_catalog"])
            entity_map = copy.deepcopy(fixture["map_scan"])
            entity_map.update(pid=789, world_session="b"*64)
            update("map_scan", entity_map)
            # These legacy coordinates and responses have no Mod handshake or
            # serial numbers. Cover 27594712 separately in test_live_object_mod.
            update("connection_status", dict(connected, build=27501645))
            refresh()
            page.evaluate("navigate('map','entities')")
            refresh()
            page.wait_for_function(
                "document.querySelectorAll('#entity-grid .entity-card').length === 3")
            check("特殊实体目录显示 Rust 数据和当前对象数",
                  "3 种" in page.locator("#entity-catalog-status").inner_text()
                  and "龙蛋" in page.locator("#entity-grid").inner_text()
                  and "2 个" in page.locator("#entity-grid").inner_text())
            page.locator("#entity-filter").fill("DRAGON_EGG")
            entity_status=page.locator("#entity-catalog-status")
            check("实体搜索只统计命中项",page.locator("#entity-grid .entity-card").count()==1
                  and "匹配对象 2 个" in entity_status.inner_text())
            page.locator('[data-entity-category="建筑"]').click()
            check("实体分类与关键词同时生效",not page.locator("#entity-grid .entity-card").count()
                  and "没有符合条件" in page.locator("#entity-grid").inner_text())
            page.locator('[data-entity-category=""]').click()
            entity_data=fixture["get_special_entity_catalog"]
            update("get_special_entity_catalog",dict(entity_data,pid=456))
            refresh()
            check("其他进程返回的实体数量不可用，保留静态目录和筛选",
                  "数量未确认" in entity_status.inner_text() and "— 个" in page.locator("#entity-grid").inner_text()
                  and page.locator("#entity-grid .entity-card").count()==1)
            update("get_special_entity_catalog",dict(entity_data,pid=789,live_scan_ok=False,live_scan_error="对象数据不完整"))
            refresh()
            check("不完整的对象表不当作零个", "对象数据不完整" in entity_status.inner_text()
                  and "— 个" in page.locator("#entity-grid").inner_text())
            update("get_special_entity_catalog",{"ok":False,"error":"实体目录暂不可读"})
            refresh()
            check("实体读取失败不显示旧卡片",not page.locator("#entity-grid .entity-card").count())
            update("get_special_entity_catalog",dict(entity_data,pid=789))
            refresh()
            check("目录恢复后保留搜索关键词并重新生成卡片",page.locator("#entity-grid .entity-card").count()==1
                  and "2 个" in page.locator("#entity-grid").inner_text())
            page.locator("#entity-filter").fill("")
            check("未验收实体只显示状态，不开放生成按钮",
                  page.locator('#entity-grid [data-entity-create="test_unverified"]').count() == 0
                  and page.locator('#entity-grid [data-entity-batch="portal"]').count() == 0
                  and "未开放生成" in page.locator("#entity-grid").inner_text())
            page.locator('[data-entity-category="建筑"]').click()
            check("实体分类筛选使用目录返回的分类",
                  page.locator("#entity-grid .entity-card").count() == 2
                  and "主传送门" in page.locator("#entity-grid").inner_text()
                  and "龙蛋" not in page.locator("#entity-grid").inner_text())
            page.locator('[data-entity-category=""]').click()
            page.locator('[data-entity-create="dragon_egg"]').click()
            page.fill("#entity-col", "10")
            page.fill("#entity-row", "20")
            page.locator('[data-live-entity-run]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'spawn_special_entity')")
            entity_calls = page.evaluate("() => __callArgs.filter(c => c.name === 'spawn_special_entity')")
            check("实体单次生成提交真实 ID 和坐标",
                  len(entity_calls) == 1
                  and entity_calls[0]["args"] == {"entity_id": "dragon_egg", "col": 10, "row": 20,
                                                   "expected_pid": 789, "expected_world_session": "b"*64})
            page.locator('[data-entity-batch="dragon_egg"]').click()
            page.fill("#entity-count", "17")
            page.locator('[data-live-entity-run]').click()
            check("批量数量越界时不提交",
                  page.evaluate("() => __calls.filter(c => c === 'spawn_special_entity_batch').length") == 0)
            page.fill("#entity-col", "10")
            page.fill("#entity-row", "20")
            page.fill("#entity-count", "3")
            page.fill("#entity-spacing", "2")
            page.locator('[data-live-entity-run]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'spawn_special_entity_batch')")
            entity_batch_calls = page.evaluate("() => __callArgs.filter(c => c.name === 'spawn_special_entity_batch')")
            check("实体批量生成提交真实 ID、坐标、数量和间距",
                  len(entity_batch_calls) == 1 and entity_batch_calls[0]["args"] == {
                      "entity_id": "dragon_egg", "col": 10, "row": 20, "count": 3, "spacing": 2,
                      "expected_pid": 789, "expected_world_session": "b"*64})
            update("spawn_special_entity_batch", {
                "ok": False, "created_count": 1, "retry_safe": False, "error": "游戏未确认",
            })
            page.locator('[data-entity-batch="dragon_egg"]').click()
            page.locator('[data-live-entity-run]').click()
            page.wait_for_function(
                "document.querySelector('[data-live-entity-run]')?.disabled && "
                "document.querySelector('#toast-root')?.textContent.includes('已确认创建 1 个')")
            check("部分成功且结果未确认时说明已创建数量并阻止重复提交",
                  page.locator('[data-live-entity-run]').is_disabled()
                  and "勿直接重试" in page.locator("#toast-root").inner_text())
            page.evaluate("document.getElementById('overlay-root').innerHTML = ''")
            update("connection_status", connected)
            page.evaluate("navigate('map')")
            refresh()
            page.evaluate("navigate('map','structures')")
            page.wait_for_function("document.querySelectorAll('[data-live-structure]').length === 1367")
            check("结构目录默认不选择，也不展示虚构预览",
                  page.locator("#structure-title").inner_text() == "未选择结构"
                  and page.locator('[data-v2="place-structure"]').is_disabled()
                  and page.locator("#structure-canvas").count() == 0)
            page.locator("#structure-filter").fill("原始世界")
            check("新构建的 102 个原始世界结构均可按中文搜索", page.locator("[data-live-structure]").count() == 102)
            page.locator('[data-live-structure="primal_portal.map"]').click()
            check("传送门模板网格与文件边界分别显示",
                  "56 × 21" in page.locator("#structure-details").inner_text()
                  and "3, 5 → 52, 17" in page.locator("#structure-details").inner_text())
            preview = {"ok": True, "file": "primal_portal.map", "width": 56, "height": 21,
                       "cells": [[0, 0, None], [1, None, 7], [55, 0, 7]],
                       "resources": {"0": {"id": "zero", "title": "零号"}, "7": {"id": "wall", "title": "墙"}}}
            open_preview = page.locator("[data-template-preview]")
            close_preview = page.locator('.dialog-head [data-action="close-dialog"]')
            check("选择模板不主动读取或绘制预览", not page.evaluate("__calls.includes('get_structure_preview')")
                  and not page.locator("#structure-canvas").count())
            update("get_structure_preview", preview)
            open_preview.click()
            check("空坐标可看模板，不核对地图也不默认为原点",
                  page.locator("[data-template-compare]").is_disabled()
                  and "1173 格留白" in page.locator("#template-summary").inner_text()
                  and "组合 3" in page.locator("[data-template-layer=all]").inner_text())
            close_preview.click()
            page.locator("#structure-x").fill("2")
            page.locator("#structure-y").fill("3")
            # Keyboard-only navigation starts without a mouse hover on the canvas.
            page.mouse.move(1,1)
            open_preview.press("Enter")
            tile = page.locator("#template-tile")
            grid = page.locator("#structure-canvas")
            grid.press("ArrowRight")
            tile_text = tile.inner_text()
            check("前景保留零号资源并显示锚点 " + tile_text, "零号 (zero)" in tile_text and "地图 2, 3" in tile_text)
            grid.press("ArrowRight")
            check("逐格移动可查看仅内层格", "内层 墙 (wall)" in tile.inner_text() and "地图 3, 3" in tile.inner_text())
            combined = grid.evaluate("c=>c.toDataURL()")
            page.locator("[data-template-layer=inner]").click()
            check("切层只更新预览，不发地图请求", grid.evaluate("c=>c.toDataURL()") != combined
                  and not page.evaluate("__calls.includes('map_read_regions')"))
            clipped = {"ok": True, "signature": "map-a", "width": 4, "height": 4,
                       "regions": [{"c0": 2, "r0": 3, "rows": 1, "cols": 2,
                                    "front": [0, 123], "w2": [65535, 65535]}]}
            update("map_read_regions", clipped)
            compare = page.locator("[data-template-compare]")
            pos = page.locator("#template-position")
            compare.click()
            check("仅内层视图不报告前景层冲突", "同层重叠 0 格" in pos.inner_text())
            page.locator("[data-template-layer=all]").click()
            check("只计算同层重叠与非空越界，忽略留白和异层方块",
                  "同层重叠 1 格" in pos.inner_text() and "越界 1 格" in pos.inner_text()
                  and page.evaluate("__callArgs.filter(x=>x.name==='map_read_regions').at(-1).args")
                  == {"regions": [{"c0": 2, "r0": 3, "c1": 57, "r1": 23}]})
            update("map_read_regions", dict(clipped, regions=[]))
            compare.click()
            check("地图区域异常不会保留重叠结论", "位置数据不完整" in pos.inner_text() and "重叠" not in pos.inner_text())
            update("map_read_regions", {"ok": False, "error": "地图不可用"})
            compare.click()
            check("地图不可用仍能查看模板且预览不触发放置", "地图不可用" in pos.inner_text() and grid.is_visible()
                  and not page.evaluate("__calls.includes('place_structure')"))
            close_preview.click()
            variant={"width":3,"height":2,"cells":[[0,0,7],[5,None,7]],
                     "markers":[{"id":"primal_portal","col":0,"row":0}]}
            update("get_structure_preview",dict(preview,segment_previews=[variant]))
            open_preview.click()
            page.locator("#template-variant").select_option("0")
            grid.press("ArrowRight")
            check("切换分段组合显示局部坐标和独立对象锚点","3 × 2" in page.locator("#template-summary").inner_text()
                  and "原始传送门" in tile.inner_text() and "地图 2, 3" in tile.inner_text()
                  and not page.evaluate("__calls.includes('place_structure')"))
            page.locator("#template-variant").select_option("")
            check("可回到未组合模板","56 × 21" in page.locator("#template-summary").inner_text())
            close_preview.click()
            markers=[{"id":"prison_door_mine","name":"矿井监狱门","col":0,"row":0},
                     {"id":"tree","name":"<附近的树>","col":5,"row":0},
                     {"id":"outside","col":56,"row":0}]
            update("get_structure_preview",dict(preview,markers=markers,marker_skipped=2))
            open_preview.click()
            page.locator("[data-template-layer=objects]").click()
            check("对象视图只计有效坐标并提示跳过数量","对象 2" in page.locator("[data-template-layer=objects]").inner_text()
                  and "跳过 3 个" in page.locator("[data-marker-warning]").inner_text()
                  and page.locator("#template-marker option").count()==3)
            grid.press("ArrowRight")
            check("对象视图方向键从第一个模板对象开始","矿井监狱门" in tile.inner_text())
            page.locator("#template-marker").select_option("1")
            check("选择对象显示地图投影，名称按纯文本显示","地图 7, 3" in tile.inner_text()
                  and "<附近的树>" in tile.inner_text() and not page.locator("#template-tile *").count())
            update("map_read_regions",clipped)
            compare.click()
            check("对象越界单列，不混入方块重叠数","越界对象 1 个" in pos.inner_text() and "同层重叠" not in pos.inner_text())
            page.locator("[data-template-layer=all]").click()
            check("从对象层返回组合图恢复方块冲突提示","同层重叠 1 格" in pos.inner_text())
            close_preview.click()
            update("get_structure_preview",dict(preview,marker_error="对象表截断"))
            open_preview.click()
            check("对象表损坏仍可看网格","对象表截断" in page.locator("[data-marker-warning]").inner_text()
                  and grid.is_visible() and not page.locator("#template-marker").count())
            close_preview.click()
            defer("get_structure_preview")
            open_preview.click()
            wait_pending("get_structure_preview", 1)
            close_preview.click()
            page.evaluate("__defer.get_structure_preview=false")
            update("get_structure_preview", dict(preview, file="another.map"))
            open_preview.click()
            resolve("get_structure_preview", 0, preview)
            check("关闭后的迟到预览不覆盖新窗口且拒绝文件名错配",
                  "模板与选择不一致" in page.locator("#template-preview").inner_text() and not grid.count())
            close_preview.click()
            page.locator("#structure-filter").fill("远古房间")
            check("筛选排除已选项后不允许误操作", open_preview.is_disabled()
                  and page.locator('[data-v2="place-structure"]').is_disabled())
            check("结构目录可按中文名称搜索",
                  page.locator('[data-live-structure]').count() > 1
                  and "远古房间" in page.locator('[data-live-structure]').first.inner_text())
            page.locator("#structure-filter").fill("ancient_room_002")
            check("结构目录按真实文件名搜索",
                  page.locator('[data-live-structure]').count() == 1)
            page.locator('[data-live-structure="ancient_room_002.map"]').click()
            check("选中结构后展示目录尺寸",
                  "15 × 14" in page.locator("#structure-details").inner_text()
                  and not page.locator('[data-v2="place-structure"]').is_disabled())
            page.screenshot(path=str(output / "结构目录.png"))
            page.locator('[data-v2="verify-structure"]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'get_structure_resource_status')")
            check("结构资源核验使用当前选择的文件",
                  page.evaluate("() => __callArgs.filter(c => c.name === 'get_structure_resource_status').at(-1).args.filename")
                  == "ancient_room_002.map")
            check("结构列表初始没有虚构的登记",
                  "点击扫描读取" in page.locator("#live-structure-list").inner_text())
            page.locator('[data-v2="scan-structures"]').click()
            page.wait_for_function(
                "document.querySelector('#live-structure-list')?.textContent.includes('163')")
            check("结构扫描显示合并登记的估计轮廓和附近对象",
                  "估计 163 格" in page.locator("#live-structure-list").inner_text()
                  and "119, 74" in page.locator("#live-structure-list").inner_text()
                  and "1 个附近对象" in page.locator(".dialog").inner_text()
                  and "1 条空登记" in page.locator(".dialog").inner_text())
            page.evaluate("document.getElementById('overlay-root').innerHTML = ''")
            update("scan_map_structures", {
                "ok": True, "pid":789, "signature":"map-a", "count": 1, "empty_records": [],
                "structures": [{"name": "主传送门房间", "col": 107, "row": 66,
                    "focus_col": 119, "focus_row": 74, "occupancy_state": "exact",
                    "occupied_cells": 172, "linked_objects": [], "can_delete": False}],
            })
            page.locator('[data-v2="scan-structures"]').click()
            page.wait_for_function(
                "document.querySelector('#live-structure-list')?.textContent.includes('观测 172 格')")
            check("已复核的精确观察与保守估计分开显示",
                  "观测 172 格" in page.locator(".dialog").inner_text())
            page.evaluate("document.getElementById('overlay-root').innerHTML = ''")
            paired=[{"id":"portal","col":11,"row":8},{"id":"prison_door","col":10,"row":8}]
            room={"name":"主传送门房间","mask_origin_col":10,"mask_origin_row":8,"mask_width":3,"mask_height":2,
                  "focus_col":11,"focus_row":8,"occupancy_state":"template","occupied_cells":4,
                  "linked_objects":paired+[{"id":"other","name":"<附近对象>","col":12,"row":9}],
                  "template_match":{"objects":paired,"layers":["130","022"],"front_only":1,"inner_only":2,"both":1,
                  "variant":4,"expected":[[0,2,None],[1,2,16],[4,None,17],[5,None,17]],
                  "other_layers":2,"record_index":8}}
            scan=page.locator('[data-v2="scan-structures"]')
            source={"state":"grid","materials":42,"matching":1,"different_cells":0}
            scan_data={"ok":True,"pid":789,"signature":"map-a","structures":[room],"count":2,"material_source":source}
            scanned_map=copy.deepcopy(fixture["map_scan"])
            scanned_map.update(pid=789, world_session="b"*64)
            scanned_map["w2"][331]=16
            scanned_map["w2"][371:373]=[17,17]
            update("map_scan",scanned_map)
            update("scan_map_structures",scan_data)
            scan.click()
            check("分段匹配与观测分开显示，展开前不画轮廓","分段匹配 4 格" in page.locator(".structure-report").inner_text()
                  and not page.locator(".scan-grid").count() and not page.locator('[data-v2="delete-structure"],[data-site-confirm]').count())
            page.locator(".structure-report summary").click()
            page.locator(".scan-grid").wait_for(state="visible")
            check("展开轮廓显示分层及匹配对象，其他对象单列",page.locator(".scan-grid").is_visible()
                  and "另有 2 个图层位置未计入" in page.locator(".structure-report").inner_text()
                  and "双层 1" in page.locator(".scan-breakdown").inner_text()
                  and "5 个匹配图层" in page.locator(".structure-report").inner_text()
                  and "42 种方块" in page.locator(".scan-source").inner_text()
                  and "<附近对象>" in page.locator(".structure-report").inner_text()
                  and page.locator(".scan-object").count()==3)
            canvas=page.locator(".scan-grid")
            canvas.press("ArrowRight")
            canvas.press("ArrowRight")
            check("逐格读取锚点及图层","11, 8 · 双层 · 主传送门" in page.locator(".scan-cell").inner_text())
            close_preview.click()
            page.locator("[data-open-room]").click()
            page.locator("[data-focus-room]").click()
            page.wait_for_function("document.querySelector('#coordinate-text')?.innerText.includes('11, 8')")
            check("结构定位居中到对象锚点，未选择整片矩形","200%" in page.locator("#zoom-label").inner_text()
                  and not page.evaluate("__calls.includes('delete_structure_complete')"))
            check("地图叠加匹配轮廓，仍只选择一格","4 格" in page.locator("[data-room-overlay]").inner_text()
                  and "· 1 格" in page.locator("#map-selection-details b").inner_text())
            page.locator("[data-map-reset]").click()
            check("清除选区同步移除轮廓",not page.locator("[data-room-overlay]").count())
            page.locator('.secondary-nav [data-go="map"][data-view="structures"]').click()
            check("地图工具直接返回完整工作台，不再弹出截断目录",page.locator("#structure-filter").is_visible())
            page.locator("[data-open-room]").click()
            changed_layer=copy.deepcopy(scanned_map)
            changed_layer["w2"][371]=18
            update("map_scan",changed_layer)
            page.locator("[data-focus-room]").click()
            page.wait_for_function("!document.querySelector('[data-open-room]')")
            check("同一地图内层材质改变也拒绝定位",page.locator("#structure-filter").is_visible()
                  and not page.locator(".structure-report").count())
            scan.click()
            page.locator(".structure-report summary").click()
            update("map_scan",dict(scanned_map,signature="map-b"))
            page.locator("[data-focus-room]").click()
            page.wait_for_function("!document.querySelector('[data-open-room]')")
            check("不同地图拒绝定位并清理陈旧结果",page.locator("#structure-filter").is_visible()
                  and not page.locator(".structure-report").count())
            fixed=copy.deepcopy(room)
            fixed["name"]="远古房间"
            fixed["session_anchors"]=True
            fixed["linked_objects"]=[dict(o,instance_key=f"{i+1:016x}") for i,o in enumerate(fixed["linked_objects"])]
            fixed["template_match"].pop("variant")
            fixed["template_match"].update(kind="fixed",file="ancient_room_010.map")
            data_fixed=dict(scan_data,structures=[fixed])
            update("map_scan",scanned_map)
            update("scan_map_structures",data_fixed)
            scan.click()
            page.locator(".structure-report summary").click()
            page.locator("[data-focus-room]").wait_for()
            panel=page.locator(".structure-report")
            check("固定房间显示逐层匹配、文件名和独立对象","逐层匹配 4 格" in panel.inner_text()
                  and "ancient_room_010.map" in panel.inner_text() and "undefined" not in panel.inner_text()
                  and "组合" not in panel.inner_text())
            for i,change in enumerate(["moved","duplicate","missing","session","tie","stale","conflict","replaced","unknown","alias"]):
                if i:
                    update("scan_map_structures",data_fixed)
                    scan.click()
                    page.locator(".structure-report summary").click()
                changed=copy.deepcopy(data_fixed)
                updated=changed["structures"][0]
                if change=="conflict":
                    changed["material_source"]["state"]="conflict"
                if change=="replaced":
                    updated["linked_objects"][0]["instance_key"]="123456789abcdef0"
                if change=="unknown":
                    updated["linked_objects"][0].pop("instance_key")
                if change=="alias":
                    updated["linked_objects"][0]["instance_key"]=updated["linked_objects"][1]["instance_key"]
                if change=="moved":
                    updated["linked_objects"][0]["col"]=12
                    updated["template_match"]["objects"][0]["col"]=12
                if change=="duplicate":
                    updated["linked_objects"].append(dict(paired[0]))
                if change=="missing":
                    updated.pop("template_match")
                if change=="session":
                    changed["pid"]=456
                if change=="tie":
                    changed["structures"].append(fixed)
                if change=="stale":
                    changed["ok"]=False
                update("scan_map_structures",changed)
                page.locator("[data-focus-room]").click()
                page.wait_for_function("!document.querySelector('[data-open-room]')")
                check("地图不变时仍需重新确认唯一结构和对象 "+change,not panel.count()
                      and page.locator("#structure-filter").is_visible() and not page.locator("[data-room-overlay]").count())
            candidate=copy.deepcopy(fixed)
            candidate["object_candidate"]=candidate.pop("template_match")
            candidate.update(occupancy_state="estimated",mask=["110","011"])
            update("scan_map_structures",dict(scan_data,structures=[candidate]))
            scan.click()
            page.locator(".structure-report summary").click()
            page.locator("[data-focus-room]").wait_for()
            check("仅对象吻合的候选保留估计状态","图层未确认" in panel.inner_text()
                  and "估计占位" in panel.inner_text() and "逐层匹配" not in panel.inner_text())
            page.locator("[data-focus-room]").click()
            page.wait_for_selector("#coordinate-text")
            check("候选定位只选择一格，不叠加模板图层",not page.locator("[data-room-overlay]").count()
                  and "· 1 格" in page.locator("#map-selection-details b").inner_text())
            page.locator('.secondary-nav [data-go="map"][data-view="structures"]').click()
            update("scan_map_structures",data_fixed)
            scan.click()
            page.locator(".structure-report summary").click()
            defer("scan_map_structures")
            page.locator("[data-focus-room]").click()
            wait_pending("scan_map_structures",1)
            close_preview.click()
            page.evaluate("__defer.scan_map_structures=false")
            update("scan_map_structures",scan_data)
            scan.click()
            resolve("scan_map_structures",0,data_fixed)
            check("关闭后迟到的定位复核不覆盖新扫描","分段匹配" in panel.inner_text()
                  and not page.locator("[data-room-overlay]").count())
            close_preview.click()
            update("map_scan",fixture["map_scan"])
            for reason,label in [("conflict","方块表或差异位置冲突"),("different","相差 27 格"),("unavailable","缺少可核对的存档地图")]:
                unverified={"name":"仅估算","col":5,"row":3,"occupancy_state":"estimated","occupied_cells":4,"linked_objects":[]}
                update("scan_map_structures",dict(scan_data,structures=[unverified],
                      material_source={"state":reason,"materials":0,"different_cells":27}))
                scan.click()
                page.wait_for_selector(".scan-source")
                check("方块来源异常保留估算 "+reason,label in page.locator(".scan-source").inner_text()
                      and "估计 4 格" in panel.inner_text() and not page.locator(".scan-grid").count())
                close_preview.click()
            update("scan_map_structures",dict(scan_data,material_source=dict(source,state="conflict")))
            scan.click()
            page.wait_for_function("document.querySelector('#live-structure-list')?.textContent.includes('方块字典无法核实')")
            check("冲突字典不能携带已匹配图层",not panel.count() and not page.locator("[data-open-room]").count())
            review={"file":"ancient_room_070.map","variant":3,"matched":92,"total":93,
                   "differences":[{"col":10,"row":8,"layer":"inner","expected":"<wall>","actual":"dirt"}]}
            review_row=copy.deepcopy(room)
            review_row.pop("template_match")
            review["bounds"]=dict(col=10,row=8,width=3,height=2)
            review["object_review"]=dict(expected=2,matched=0,missing=1,duplicates=1,elsewhere=1,other=0,locations=3,details=[
               dict(id="door",name="<远古门>",col=10,row=8,state="missing",count=0),
               dict(id="portal",name="传送门",col=11,row=8,state="duplicate",count=2),
               dict(id="door",name="远古门",col=12,row=9,state="elsewhere",count=1)])
            alternate=dict(review,variant=4,differences=[dict(review["differences"][0],layer="front",actual=None)],
               object_review=dict(expected=0,matched=0,missing=0,duplicates=0,elsewhere=0,other=3,locations=2,details=[
                   dict(id="portal",name="传送门",col=11,row=8,state="other",count=2),
                   dict(id="door",name="远古门",col=12,row=9,state="other",count=1)]))
            review_row.update(record_index=2,occupancy_state="estimated",mask=["110","011"],linked_objects=[
                        paired[0],paired[0],dict(id="door",col=12,row=9)],layer_candidates=[review,alternate])
            reviews=dict(scan_data,structures=[review_row,room],material_source=dict(source,state="regional",different_cells=1))
            update("scan_map_structures",reviews)
            scan.click()
            page.locator('[data-room-index="0"]').click()
            page.wait_for_selector(".scan-review select")
            check("区域一致的候选仅显示差异和估计轮廓","相差 1 格" in page.locator(".scan-source").inner_text()
                  and "2 个候选" in panel.inner_text() and "估计占位" in panel.inner_text()
                  and "内层" in page.locator(".scan-changes").inner_text()
                  and "<wall>" in page.locator(".scan-changes").inner_text()
                  and not page.locator(".scan-changes wall").count())
            summary=page.locator(".scan-object-summary")
            check("候选对象默认折叠且分别统计未找到、重复和异位",
                  all(label in summary.inner_text() for label in ("未找到 1","重复位置 1","同类异位 1"))
                  and not page.locator(".scan-object-list").is_visible())
            summary.press("Enter")
            details=page.locator(".scan-object-list")
            check("冲突明细按文本转义并保留重数","<远古门>" in details.inner_text()
                  and "同格重复 × 2" in details.inner_text() and not details.locator("远古门").count())
            page.mouse.move(1,1)
            page.locator('[data-review-state="missing"]').press("Enter")
            check("键盘跳到候选缺失对象只检查对应格","10, 8" in page.locator(".scan-cell").inner_text()
                  and "<远古门> 未找到" in page.locator(".scan-cell").inner_text()
                  and "内层差异" in page.locator(".scan-cell").inner_text()
                  and page.evaluate("document.activeElement.matches('.scan-grid')") and not page.locator("[data-room-overlay]").count())
            page.keyboard.press("ArrowRight")
            check("按方向键查看重复对象","11, 8" in page.locator(".scan-cell").inner_text()
                  and "同格重复" in page.locator(".scan-cell").inner_text())
            page.select_option(".scan-review select","1")
            check("切换候选不沿用上一组对象状态","模板无对象锚点" in summary.inner_text()
                  and "其他对象 3" in summary.inner_text() and not details.is_visible()
                  and "未找到" not in details.text_content() and "同格重复" not in page.locator(".scan-cell").inner_text())
            check("切换候选单独显示前景缺失","前景" in page.locator(".scan-changes").inner_text()
                  and "当前 空" in page.locator(".scan-changes").inner_text())
            page.locator('[data-room-index="1"]').click()
            page.wait_for_selector(".scan-breakdown",state="visible")
            page.wait_for_function("document.querySelector('.scan-detail')?.dataset.current==='1'")
            check("切换结构只保留一份详情",page.locator("details[open] .scan-grid").count()==0
                  and page.locator(".structure-report details[open]").count()==1
                  and page.locator(".scan-grid").count()==1 and not page.locator(".scan-review").count())
            page.locator('[data-room-index="0"]').click()
            page.wait_for_selector(".scan-review select")
            update("scan_map_structures",scan_data)
            page.locator("[data-focus-room]").click()
            page.wait_for_function("!document.querySelector('[data-open-room]')")
            check("候选复查变更时禁止用旧差异定位",not panel.count()
                  and not page.locator("[data-room-overlay]").count())
            # Two colliding templates. The first targets the inner layer at
            # the origin and the second the front. Keep extras separate.
            bounds=dict(col=10,row=8,width=10,height=6)
            def drawn(r,first):
                return dict(r,bounds=bounds,matched=114,total=115,
                            drawing=[first+"+~~~.."+12*"+"]+[20*"+"]*5,shared_extras=1,gap_extras=2)
            projected=dict(review_row,layer_candidates=[drawn(review,"+!"),drawn(alternate,"!+")])
            update("scan_map_structures",dict(reviews,structures=[projected]))
            scan.click()
            page.locator('[data-room-index="0"]').click()
            page.wait_for_selector(".candidate-grid")
            chart=page.locator(".candidate-grid")
            key=page.locator(".candidate-key")
            pos=page.locator(".candidate-point")
            check("候选前景内层分别核对，区分同格其他和留白",
                  all(n in key.inner_text() for n in ["前景吻合 58","内层吻合 56","有差异 1","同格另有 1","留白另有 2"])
                  and "内层差异 dirt（模板 <wall>）" in pos.inner_text() and not pos.locator("wall").count()
                  and not page.locator("[data-room-export], [data-room-generation], [data-room-overlay]").count())
            chart.press("ArrowRight")
            check("候选同格另一层可查看但不作为模板匹配层",
                  "11, 8" in pos.inner_text() and "前景吻合" in pos.inner_text() and "内层未计入" in pos.inner_text())
            chart.press("ArrowRight")
            check("候选留白内的方块分层保留","12, 8" in pos.inner_text()
                  and "前景未计入" in pos.inner_text() and "内层未计入" in pos.inner_text())
            page.select_option(".scan-review select","1")
            check("切换候选重新定位第一条图层差异","10, 8" in pos.inner_text()
                  and "前景差异 空" in pos.inner_text() and "内层吻合" in pos.inner_text() and chart.count()==1)
            page.screenshot(path=str(output/"candidate-live.png"))
            update("scan_map_structures",scan_data)
            page.locator("[data-focus-room]").click()
            page.wait_for_function("!document.querySelector('[data-open-room]')")
            identity_row=dict(review_row,session_anchors=True,linked_objects=[
                dict(id="door",col=12,row=9,instance_key="1234567890abcdef")],
                layer_candidates=[dict(review,object_review=dict(expected=1,matched=0,missing=1,duplicates=0,
                    elsewhere=1,other=0,locations=2,details=review["object_review"]["details"][::2]))])
            identity_scan=dict(reviews,structures=[identity_row])
            update("scan_map_structures",identity_scan)
            scan.click()
            page.locator('[data-room-index="0"]').click()
            page.wait_for_selector(".scan-review select")
            changed=copy.deepcopy(identity_scan)
            changed["structures"][0]["linked_objects"][0]["instance_key"]="abcdef1234567890"
            update("scan_map_structures",changed)
            page.locator("[data-focus-room]").click()
            page.wait_for_function("!document.querySelector('[data-open-room]')")
            check("候选坐标和图层相同但对象被替换时停止定位",not panel.count() and not page.locator("[data-room-overlay]").count())
            # Historic comparisons work even when a later scan has no rooms.
            baseline_info=dict(label="portal.map · 组合 4",area=dict(left=10,top=8,right=12,bottom=9),cells=4,layers=5,
                               objects=2,width=40,height=25,sha256="1"*64,captured_ms=1797035111000)
            key="a"*64
            report_data=dict(ok=True,read_only=True,pid=789,signature="map-a",token="first",info=baseline_info)
            save_response=dict(report_data,review_key=key,path="room-baseline-isolated.json")
            obj1=dict(id="portal",col=11,row=8)
            obj2=dict(id="prison_door",col=12,row=9)
            info_changes=dict(unchanged=2,cleared=2,replaced=1,grid=["1e0","048"],
                           other=[[10,8,1,"<stone>",""]],other_count=1,distant_count=5,distant_populated=1018,
                           matched_objects=[obj1],absent_objects=[obj2],duplicate_objects=[],
                           neighbours=dict(matched=0,missing=[],unexpected=[dict(obj2,col=13)]),
                           distant_objects=dict(matched=3,missing=[],unexpected=[]))
            imported=dict(report_data,token="file",changes=info_changes,comparable=False,distant_limit=1,can_delete=False,
                          same_world_confirmed=False,templates=[dict(label=baseline_info["label"],area=dict(left=11,top=8,right=13,bottom=9))])
            update("scan_map_structures",dict(scan_data,structures=[dict(room,review_key=key)]))
            scan.click()
            check("基准需手动选择且未导入时不复核",not page.locator("[data-room-export]").count()
                  and page.locator("[data-room-last]").is_hidden() and not page.evaluate("__calls.includes('compare_room_baseline')"))
            page.locator("[data-room-index]").click()
            update("export_room_baseline",dict(save_response,review_key="other"))
            page.locator("[data-room-export]").click()
            check("保存响应与登记不符时忽略",page.locator("[data-room-last]").is_hidden()
                  and "重新扫描" in page.locator("[data-room-message]").inner_text())
            update("export_room_baseline",save_response)
            page.locator("[data-room-export]").click()
            check("保存基准只传本次模板标识",page.locator("[data-room-last]").is_visible()
                  and page.evaluate("__callArgs.filter(c=>c.name==='export_room_baseline').at(-1).args")=={"review_key":key})
            update("compare_room_baseline",dict(imported,token="first",pid=790))
            page.locator("[data-room-last]").click()
            check("拒绝不同进程的对照结果",not page.locator(".room-history").count()
                  and "重新扫描" in page.locator("[data-room-message]").inner_text())
            close_preview.click()
            update("scan_map_structures",dict(scan_data,structures=[],count=0))
            scan.click()
            update("compare_room_baseline",imported)
            page.locator("[data-room-file]").set_input_files(dict(name="room.json",mimeType="application/json",buffer=b'{"fixture":true}'))
            page.locator(".room-history").wait_for()
            history=page.locator(".room-history")
            check("原房间已消失仍可手选文件复核",page.evaluate("__callArgs.filter(c=>c.name==='compare_room_baseline').at(-1).args")
                  ==dict(token=None,document='{"fixture":true}') and "不同位置或尺寸" in history.inner_text())
            check("不同位置模板和变化较多的世界不当作原结构", "远处变化较多" in history.inner_text()
                  and "已清空 2" in history.inner_text() and "已替换 1" in history.inner_text()
                  and "缺失 1" in history.inner_text() and not history.locator('[data-v2="delete-structure"]').count())
            history.locator("canvas").press("ArrowRight")
            history.locator("canvas").press("ArrowRight")
            check("同格不同层分别核对","11, 8 · 前景 已清空 · 内层 已替换" in history.inner_text())
            history.locator("summary").filter(has_text="图层明细").click()
            check("额外图层与锚点变化单列且内容按文字显示","10, 8 · 内层 · <stone> → 空" in history.inner_text()
                  and not history.locator("stone").count() and "附近增加 · 1" in history.inner_text())
            page.screenshot(path=str(output/"room-history.png"))
            page.locator("[data-room-return]").click()
            defer("compare_room_baseline")
            page.locator("[data-room-last]").click()
            wait_pending("compare_room_baseline",1)
            check("复核上次只传已校验的基准标识",page.evaluate("__callArgs.filter(c=>c.name==='compare_room_baseline').at(-1).args")==dict(token="file",document=None)
                  and page.locator("[data-room-import]").is_disabled())
            close_preview.click()
            resolve("compare_room_baseline",0,imported)
            page.evaluate("__defer.compare_room_baseline=false")
            check("关闭后迟到的结构对照不再打开",not page.locator(".room-history").count())
            update("scan_map_structures",dict(scan_data,pid=456))
            scan.click()
            check("其他会话扫描结果不能显示","游戏进程已变化" in page.locator("#live-structure-list").inner_text()
                  and not page.locator("[data-open-room]").count())
            update("scan_map_structures",{"ok":False,"error":"世界根对象地址无效"})
            scan.click()
            check("登记扫描失败显示实际原因，独立的地图选门仍可打开","世界根对象地址无效" in page.locator("#live-structure-list").inner_text()
                  and page.locator('[data-v2="activate-structure-portal"]').is_enabled()
                  and page.evaluate("!__calls.includes('activate_structure_portal')"))
            update("scan_map_structures",scan_data)
            # Current builds enter the map picker. Opening it never places a
            # room. The submitted/unconfirmed reply below is the old IPC format.
            page.locator('[data-v2="place-structure"]').click()
            page.locator("#structure-placer [data-place-map]").wait_for()
            check("当前版放置先进入地图选点并保留模板，不直接提交",
                  page.locator('[data-place-file="ancient_room_002.map"][aria-pressed="true"]').count()==1
                  and page.evaluate("!__calls.includes('place_structure') && !__calls.includes('apply_structure_generation')"))
            page.locator(".dialog [data-action='close-dialog']").click()
            update("connection_status", dict(connected, build=27501645))
            # Loading a different game build invalidates the old map owner.
            # Reacquire it from the map canvas before exercising the old route.
            page.evaluate("navigate('map')")
            refresh()
            page.evaluate("navigate('map','structures')")
            refresh()
            page.locator('[data-live-structure="ancient_room_002.map"]').click()
            update("place_structure", {"ok": False, "state": "unconfirmed",
                   "submitted": True, "retry_safe": False, "error": "未能确认目标区域变化，勿重复提交"})
            page.locator("#structure-x").fill("20")
            page.locator("#structure-y").fill("20")
            defer("scan_map_structures")
            page.locator('[data-v2="scan-structures"]').click()
            wait_pending("scan_map_structures", 1)
            page.locator('[data-v2="place-structure"]').click()
            page.wait_for_function("document.querySelector('#shell-error[data-command=place_structure]')?.innerText.includes('勿重复提交')")
            check("未确认的放置结果持续展示警告",page.locator('#shell-error[role=alert]').is_visible())
            check("结构放置提交目录中选中的文件",
                  page.evaluate("() => __callArgs.filter(c => c.name === 'place_structure').at(-1).args.filename")
                  == "ancient_room_002.map")
            resolve("scan_map_structures", 0, {
                "ok": True, "pid":789, "signature":"map-a", "count": 0, "structures": [], "empty_records": [],
            })
            page.evaluate("__defer.scan_map_structures = false")
            check("放置前发起的旧扫描不再弹窗或显示旧轮廓",not page.locator(".structure-report").count()
                  and not page.locator("[data-open-room]").count())
            page.locator('[data-v2="place-structure"]').click()
            check("放置前发出的扫描迟到也不能解除未确认保护",
                  page.evaluate("() => __calls.filter(c => c === 'place_structure').length") == 1
                  and "先扫描" in page.locator("#toast-root").inner_text())
            page.locator('[data-v2="scan-structures"]').click()
            page.wait_for_function("document.querySelector('.dialog')?.textContent.includes('当前地图结构')")
            page.evaluate("document.getElementById('overlay-root').innerHTML = ''")
            update("place_structure", {"ok": True, "delete_ready": False, "readback_ok": True,
                   "delete_error": "完整删除尚未验证"})
            page.locator('[data-v2="place-structure"]').click()
            page.wait_for_function("document.querySelector('#toast-root')?.textContent.includes('已放置')")
            check("确认成功后清除原告警",not page.locator('#shell-error[data-command=place_structure]').count())
            check("重新扫描后可再次提交已确认的结构放置",
                  page.evaluate("() => __calls.filter(c => c === 'place_structure').length") == 2)
            update("connection_status", connected)
            refresh()
        with section("功能总览、本地资料与只读诊断"):
            page.evaluate("navigate('features')")
            check("总览不再读取或展示跨版本的内部验收表",
                  page.locator('[data-feature-id="F001"]').count()==1
                  and not page.locator("[data-port-status],[data-v2=export-features]").count()
                  and "跨版本" not in page.locator("#main").inner_text())
            page.fill("#feature-search","批量分解")
            check("按用途检索新增功能",page.locator('[data-feature-id="dismantle"]').count()==1)
            page.fill("#feature-search","F065")
            page.locator('[data-feature-id="F065"]').click()
            check("从总览跳转到离线库存与科技",page.locator("#offline-table").count()==1)
            page.evaluate("navigate('features')")
            page.fill("#feature-search","F053")
            page.locator('[data-feature-id="F053"]').click()
            check("世界任务入口直达本地数据页",page.locator("#main [data-world-diag]").count()==1)
            page.evaluate("navigate('tools','data')")
            page.wait_for_function("document.querySelector('#local-data-status')?.textContent.includes('资源 4')")
            page.wait_for_function("document.querySelector('#embedded-data-status')?.textContent.includes('结构 1367')")
            check("本地与内嵌数据页显示 Rust 返回的真实来源和统计",
                  "D:\\Steam\\steamapps\\common\\CraftTheWorld" in page.locator("#local-data-source").input_value()
                  and "配方 6" in page.locator("#local-data-status").inner_text()
                  and "功能 71" in page.locator("#embedded-data-status").inner_text()
                  and "示意" not in page.locator("#main").inner_text())
            page.locator('[data-v2="choose-game-folder"]').click()
            page.wait_for_function("document.querySelector('#local-data-source')?.value.endsWith('CraftTheWorld') && document.querySelector('#local-data-source')?.value.startsWith('E:')")
            check("手动选择目录后页面回显新目录和文件统计",
                  "手动选择" in page.locator("#local-data-status").inner_text()
                  and "资源 5" in page.locator("#local-data-status").inner_text())
            check("区分文件来源并提示本局安装位置不同",
                  "Mod 资源 2 · 配方 1" in page.locator("#local-data-counts").inner_text()
                  and "结构模板 1367" in page.locator("#local-data-counts").inner_text()
                  and "当前游戏不同" in page.locator("#local-data-warning").inner_text())
            chooser = page.locator('[data-v2="choose-game-folder"]')
            update("choose_local_game_dir",{"ok":False,"cancelled":True})
            chooser.click()
            check("取消目录选择保留有效来源且提示可见",
                  "已取消" in page.locator("#local-data-warning").inner_text()
                  and page.locator("#local-data-source").input_value().startswith("E:"))
            update("choose_local_game_dir",{"ok":False,"error":"目录缺少 data"})
            chooser.click()
            check("无效目录拒绝覆盖当前目录","目录缺少 data" in page.locator("#local-data-status").inner_text()
                  and page.locator("#local-data-source").input_value().startswith("E:"))
            update("choose_local_game_dir",fixture["choose_local_game_dir"])
            update("sync_local_data",dict(fixture["sync_local_data"],saved_missing=True))
            page.locator('[data-v2="sync-local"]').click()
            page.wait_for_function("document.querySelector('#local-data-source')?.value.includes('D:') && document.querySelector('#local-data-source')?.value.endsWith('CraftTheWorld')")
            check("同步按钮重新读取并回显自动定位来源", "已保存的游戏目录" in page.locator("#local-data-status").inner_text()
                  and "原目录不可用" in page.locator("#local-data-warning").inner_text())
            task_button=page.locator("#main [data-world-diag]")
            quests={"ok":True,"tasks":{"game_root":fixture["sync_local_data"]["game_root"],
                "definitions":[{"id":"cut_tree","title":"砍一棵树","source":"本体","description":"标记树木",
                    "tech":"basic_tools_making","requirements":[{"type":"dig_property","attributes":{"prop":"tree","count":"1"}}],"rewards":[]},
                    {"id":"cut_tree","title":"<雨季>","source":"Mod · 雨季","description":"<input id=bad>",
                     "rewards":[{"exp":"7"}]}],"errors":["broken/quests.xml 解析失败"]}}
            update("get_world_diagnostics",quests)
            task_button.click()
            page.wait_for_selector("#quest-list details")
            check("任务列表保留同名定义，默认折叠，错误文件单独报告",
                  page.locator("#quest-list details").count()==2 and not page.locator("#quest-list [open]").count()
                  and "1 项读取提示" in page.locator(".quest-errors").inner_text()
                  and "未读取本局进度" in page.locator("#quest-browser").inner_text())
            page.locator("#quest-filter").fill("砍一 tree")
            page.locator("#quest-list summary").click()
            check("任务按中文和条件组合筛选，奖励不推断", "数量 1" in page.locator("#quest-list").inner_text()
                  and "奖励 · 文件未列出" in page.locator("#quest-list").inner_text())
            page.screenshot(path=str(output / "本地任务.png"))
            page.locator("#quest-source").select_option(label="Mod · 雨季")
            check("任务来源与搜索同时生效","没有匹配的任务" in page.locator("#quest-list").inner_text())
            page.locator("#quest-filter").fill("经验 7")
            page.locator("#quest-list summary").click()
            check("任务说明按纯文本显示","<input id=bad>" in page.locator("#quest-list").inner_text()
                  and page.locator("#bad").count()==0)
            close_quest=page.locator('.dialog-head [data-action="close-dialog"]')
            close_quest.click()
            update("get_world_diagnostics",{"ok":False,"error":"任务文件不可读"})
            task_button.click()
            check("任务读取失败后可重试","任务文件不可读" in page.locator("#quest-browser").inner_text())
            close_quest.click()
            defer("get_world_diagnostics")
            task_button.click()
            wait_pending("get_world_diagnostics",1)
            close_quest.click()
            resolve("get_world_diagnostics",0,quests)
            page.evaluate("__defer.get_world_diagnostics=false")
            check("任务窗口关闭后延迟回包不重开", not page.locator("#quest-browser").count() and task_button.is_enabled())
            page.locator('[data-v2="read-embedded"]').click()
            page.wait_for_function("() => __calls.filter(c => c === 'read_embedded_data').length >= 2")
            check("内嵌目录按钮调用 Rust 读取接口", True)
            update("sync_local_data", {"ok": False, "needs_path": True, "error": "没有找到有效目录"})
            page.locator('[data-v2="sync-local"]').click()
            page.wait_for_function("document.querySelector('#local-data-status')?.textContent.includes('没有找到有效目录')")
            check("本地目录定位失败时显示明确错误而非保留假数据", "没有找到有效目录" in page.locator("#local-data-status").inner_text()
                  and task_button.is_disabled() and not page.locator("#local-data-counts").inner_text()
                  and not page.locator("#local-data-source").input_value().startswith("D:"))
            update("sync_local_data", fixture["sync_local_data"])
            diag = {
                "ok": False, "connection": {"connected": True, "pid": 789},
                "fingerprint": {"recognized": False, "build_id": "27313933", "exe_sha256": "sample"},
                "runtime_capabilities_state": "0 / 4 项可读", "save_state": "3 个来源 · 16 个槽位",
                "runtime_capabilities": {"guidance": "若已进入存档世界，请按版本兼容问题排查。"},
                "doctor": {"summary": "只读检查 2 / 6 项通过", "checked_pid":789,
                           "basics":{"pid":789,"gold":0,"xp":None,"timer_seconds":None},
                           "checks": [
                    {"label": "地图尺寸", "state": "error", "detail": "世界根对象地址无效"},
                    {"label": "资源表", "state": "error", "detail": "<b>读取失败</b>"}]}
            }
            update("get_connection_preflight_report", diag)
            page.evaluate("window.__beforeDiag=__calls.length;navigate('tools','diagnostics')")
            page.wait_for_function("document.querySelector('#diagnostic-summary')?.innerText.includes('27313933')")
            summary = page.locator("#diagnostic-summary").inner_text()
            check("未收录版本也准确报告连接和各项读取失败",
                  "已连接" in summary and "未收录版本" in summary and "世界根对象地址无效" in summary
                  and "<b>读取失败</b>" in summary and "2 / 6" in summary)
            check("进程已连接与本局可读独立显示",page.locator(".top-mode").inner_text()=="读取受限"
                  and "0 / 4 项可读" in page.locator(".footer").inner_text())
            check("诊断区分离线目录和实时读取，不以可见槽位推断当前世界",
                  "0 / 4 项可读" in summary and "16 个槽位" in summary and "版本兼容问题" in summary)
            check("默认诊断只读，不运行主动测试或写配置",
                  not page.evaluate("__calls.slice(__beforeDiag).some(x=>/^(probe_|stage_|install_|write_|set_|sync_local_data)/.test(x))"))
            check("预检显示真实零值，缺失计时不补零",
                  page.locator("#diagnostic-world b").first.inner_text()=="0"
                  and "0 秒" not in page.locator("#diagnostic-world").inner_text()
                  and "5502" not in page.locator("#diagnostic-world").inner_text())
            check("诊断页直接使用本次预检的基础值，不单独读第二次",
                  not page.evaluate("__calls.slice(__beforeDiag).includes('read_basics')"))
            check("诊断页只提供玩家需要的读取与报告操作",
                  not page.locator('.diag-tools,#diagnostic-extra,[data-diag-source],[data-baseline-check],#ipc-panel').count())
            update("connection_status",{"connected":True,"pid":789,"read_only_build":27313933})
            update("get_connection_preflight_report", dict(diag, ok=True, runtime_capabilities_state="4 / 4 项可读",
                   runtime_capabilities={"guidance":"已匹配只读版本"}, doctor={
                       "summary":"只读检查 6 / 6 项通过","checked_pid":789,
                       "sample":dict(map_key="1234567890abcdef",width=230,height=100,
                           roster=dict(entries=14,confirmed=14,skipped=0,on_map=13),inventory=dict(stocked=69,slots=2541)),
                       "basics":{"ok":True,"pid":789,"gold":998,"xp":1131081,"level":14,
                                 "mana_current":201,"mana_max":201,"timer_seconds":0},
                       "checks":[{"key":key,"label":label,"state":"ok","detail":detail}
                                 for key,label,detail in [
                                   ("process","游戏进程","已连接到 CraftWorld.exe（PID 789）"),
                                   ("module","游戏模块","CraftWorld.exe 模块头已确认"),
                                   ("resource_vector","库存","2541 个资源槽，69 项有库存"),
                                   ("dwarf_vector","矮人名单","已确认 14 位矮人"),
                                   ("map","地图图层","230 × 100，五组数据各 23000 格"),
                                   ("basics","基础数值","金币、法力、经验和波次倒计时可读")]]},
                   fingerprint={"recognized":True,"build_id":"27313933","edition":"Steam 27313933 · 只读","runtime_read_only":True}))
            refresh()
            page.locator("[data-diag-refresh]").click()
            page.wait_for_function("document.querySelector('#diagnostic-summary')?.innerText.includes('仅支持读取 · 写入未验证')")
            check("只读版本通过诊断但不显示为可写",page.locator(".top-mode").inner_text()=="仅可读取"
                  and "Steam 27313933" in page.locator("#diagnostic-summary").inner_text())
            check("只读版本不会加载手动写入或基线工具",not page.locator("[data-tech-all],[data-pet-check],[data-reserve-check]").count()
                  and not page.evaluate("__calls.includes('get_stable_baseline_status')"))
            current_report=page.evaluate("structuredClone(__F.get_connection_preflight_report)")
            check("诊断的四项结果与报告中的零秒计时一致",
                  "4 / 4 项可读" in page.locator("#diagnostic-summary").inner_text()
                  and "五组数据各 23000 格" in page.locator("#diagnostic-summary").inner_text()
                  and "0 秒" in page.locator("#diagnostic-world").inner_text()
                  and "1131081" in page.locator("#diagnostic-world").inner_text())
            page.set_viewport_size({"width":1280,"height":760})
            check("最小窗口预检页面没有横向溢出且可以重试",
                  page.locator("[data-diag-refresh]").is_visible() and page.evaluate("""()=>{
                    const main=document.querySelector('#main'); return main.scrollWidth<=main.clientWidth;
                  }"""))
            if page.locator("#shell-error button").count():
                page.locator("#shell-error button").click()
            page.screenshot(path=str(output / "兼容检查.png"))
            page.set_viewport_size({"width":1600,"height":1000})
            check("后台没有发起调试请求",not page.evaluate("__calls.includes('run_stable_baseline_regression')"))
            changed = dict(current_report["doctor"], basics=None, ok=False,
                           summary="只读检查 2 / 6 项通过", checks=[{"key":"map","state":"error",
                              "label":"地图图层","detail":"检查期间地图已变化，请重新检查"}])
            update("get_connection_preflight_report",dict(current_report,ok=False,doctor=changed,
                   runtime_capabilities_state="0 / 4 项可读",runtime_capabilities={"guidance":"地图已变化"}))
            page.locator("[data-diag-refresh]").click()
            page.wait_for_function("document.querySelector('#diagnostic-summary')?.innerText.includes('检查期间地图已变化')")
            check("地图变化后诊断丢弃旧值和通过状态",page.locator("#diagnostic-world b").first.inner_text()=="未读取"
                  and "0 / 4 项可读" in page.locator(".footer").inner_text()
                  and page.locator(".top-mode").inner_text()=="读取受限")
            update("get_connection_preflight_report",dict(current_report,connection={"connected":True,"pid":123}))
            page.locator("[data-diag-refresh]").click()
            page.wait_for_function("document.querySelector('#diagnostic-summary')?.innerText.includes('游戏会话或版本已变化')")
            check("跨进程诊断不展示本局读数或通过状态","4 / 4" not in page.locator(".footer").inner_text()
                  and "1131081" not in page.locator("#diagnostic-world").inner_text()
                  and page.locator("#diag-status").inner_text()=="待核对")
            update("get_connection_preflight_report",current_report)
            page.locator("[data-diag-refresh]").click()
            page.wait_for_function("document.querySelector('#diag-status')?.innerText==='通过'")
            page.evaluate("navigate('basics')")
            refresh()
            xp_card=page.locator(".resource-card").filter(has_text="经验与等级")
            check("缺少本级起点时不显示累计比例", "本级经验区间未确认" in xp_card.inner_text()
                  and xp_card.locator(".progress i").evaluate("el=>el.style.width")=="0%")
            old_basics = page.evaluate("structuredClone(__F.read_basics)")
            update("read_basics",dict(old_basics,level_start_xp=5000,xp=6250))
            refresh()
            check("本级进度扣除累计起点，保留累计读数", "25%" in xp_card.inner_text()
                  and "本级 1,250 / 5,000 EXP" in xp_card.inner_text()
                  and "6,250" in xp_card.locator(".resource-number").inner_text()
                  and xp_card.locator(".progress i").evaluate("el=>el.style.width")=="25%")
            update("read_basics",old_basics)
            refresh()
            check("只读状态显示真实基础值且禁用操作",page.locator('[data-action="apply-mana"]').is_disabled()
                  and "20.0" in page.locator(".resource-number").nth(1).inner_text())
            check("只读时禁用金币、等级和快捷操作",page.locator("#gold-target").is_disabled()
                  and page.locator('[data-action="apply-gold"]').is_disabled()
                  and page.locator('[data-action="apply-level"]').is_disabled()
                  and page.locator('[data-add-gold]:disabled').count()==4)
            check("只读时法力同步关闭",page.locator('#mana-sync').is_disabled() and not page.locator('#mana-sync').is_checked())
            page.evaluate("window.__beforeRules=__calls.length;navigate('basics','rules')")
            refresh()
            check("只读状态八项锁定不提交操作",page.locator('.lock-strip .switch:disabled').count()==8)
            check("只读数值与时间页禁用即时金币和经验操作，旧规则入口不再显示",
                  no_old_rules() and direct.is_disabled() and submit.is_disabled()
                  and page.locator("[data-v2-gold-quick]:disabled").count()==4
                  and page.locator("[data-v2=apply-v2-level]").is_disabled())
            page.evaluate("""document.querySelectorAll('[data-v2-gold-quick],[data-v2=apply-gold-direct],'
                +'[data-v2=apply-v2-level],.lock-strip .switch').forEach(
                b=>b.dispatchEvent(new MouseEvent('click',{bubbles:true})))""")
            check("只读规则页即使收到点击事件也不提交",
                  not page.evaluate("""__calls.slice(__beforeRules).some(c=>
                    ['gold_apply_operation','mana_apply_operation','xp_apply_progress'].includes(c)||
                    /^(set_|toggle_).*lock$/.test(c))""") and no_old_rules())
            old_xp=page.evaluate("structuredClone(__F.get_xp_control_state)")
            old_rule=page.evaluate("structuredClone(__F.get_gold_economy_state)")
            update("get_xp_control_state",dict(old_xp,pid=12))
            update("get_gold_economy_state",dict(old_rule,pid=12))
            update("read_basics",dict(old_basics,mana_current=None,mana_max=None))
            refresh()
            check("旧规则来自上一进程时仅显示本局基础读数，不能用旧规则覆盖金币",
                  page.locator('#gold-rule-current').inner_text()==f"{old_basics['gold']:,}"
                  and submit.is_disabled() and no_old_rules())
            update("read_basics",dict(old_basics,pid=12,mana_current=None,mana_max=None))
            refresh()
            check("进程不符时清空金币和经验，缺失法力时不可锁定",
                  "进程已变化" in page.locator('#live-xp-balance').inner_text()
                  and page.locator('#gold-rule-current').inner_text()=="—" and submit.is_disabled()
                  and page.locator('[aria-label="锁定当前法力"]').is_disabled() and no_old_rules())
            update("get_xp_control_state",old_xp)
            update("get_gold_economy_state",old_rule)
            update("read_basics",old_basics)
            page.evaluate("navigate('overview')")
            refresh()
            check("只读构建的总览改为四项查看入口，保留本局摘要",page.locator("#ov-actions").is_hidden()
                  and page.locator("#ov-links button:visible").count()==4 and "27313933" in page.locator("#ov-quick-note").inner_text())
            page.set_viewport_size({"width":1280,"height":760})
            check("最小窗口完整显示总览且只读版本禁用本局撤销",
                  page.evaluate("()=>{const m=document.getElementById('main');return m.scrollHeight<=m.clientHeight && m.scrollWidth<=m.clientWidth}")
                  and page.locator('[data-undo-entry="3"]').is_disabled()
                  and page.locator('[data-undo-entry="2"]').is_disabled()
                  and page.locator('#ov-links button').count()==4)
            page.set_viewport_size({"width":1600,"height":1000})
        if not non_map:
            page.locator('#ov-links [data-go="map"]').click()
            page.wait_for_selector("#structure-filter")
            check("只读总览直达结构页且默认无预览",not page.locator("#structure-canvas").count())
        with section("只读时钟和跨进程读数"):
            page.evaluate("navigate('basics')")
            refresh()
            page.evaluate("window.__beforeTime=__calls.length")
            page.locator(".day-cycle").click()
            check("只读版本显示时间，拖动区和自定义跳转不提交",
                  "只读" in page.locator(".day-cycle").get_attribute("title")
                  and page.locator('[data-action="custom-time"]').is_disabled()
                  and page.locator(".day-cycle").evaluate("el=>el.style.getPropertyValue('--cycle-pos')")=="50.00%"
                  and not page.evaluate("__calls.slice(__beforeTime).includes('write_time')"))
            current_basics=page.evaluate("structuredClone(__F.read_basics)")
            update("read_basics",dict(current_basics,pid=456,mana_max=991))
            refresh()
            check("拒绝另一进程的基础值且移除上次法力上限","20.0" not in page.locator(".resource-number").nth(1).inner_text()
                  and page.locator("#mana-max").input_value()==""
                  and page.locator(".top-mode").inner_text()=="读取受限")
            update("read_basics",current_basics)
            refresh()
            check("重新读取相同进程恢复基础值", page.locator("#mana-max").input_value()=="41"
                  and page.locator(".top-mode").inner_text()=="仅可读取")
            for command,nav,selector in [("read_items","'items'","[data-item]"),
                                         ("read_dwarves","'creatures'","[data-dwarf]"),
                                         ("map_scan","'map'","#map-mode-label")]:
                if non_map and command=="map_scan":
                    continue
                original=page.evaluate("k=>structuredClone(__F[k])",command)
                page.evaluate("navigate("+nav+")")
                update(command,dict(original,pid=456))
                refresh()
                check("跨进程读数不入页面 "+command,page.locator(".top-mode").inner_text()=="读取受限"
                      and ("上一局" in page.locator(selector).inner_text() if command=="map_scan" else not page.locator(selector).count()))
                update(command,dict(original,pid=789))
                refresh()
                check("本进程数据可以恢复 "+command,page.locator(".top-mode").inner_text()=="仅可读取"
                      and ("只读" in page.locator(selector).inner_text() if command=="map_scan" else page.locator(selector).count()>0))
        if not non_map:
            page.evaluate("navigate('map','entities')")
            refresh()
            page.evaluate("CTWLive.openEntitySpawn('dragon_egg',false)")
            check("只读版本保留实体目录，关闭生成操作","龙蛋" in page.locator("#entity-grid").inner_text()
                  and not page.locator("[data-entity-create],[data-entity-batch],[data-live-entity-run]").count())
            page.evaluate("navigate('map','structures')")
            refresh()
            update("scan_map_structures",scan_data)
            page.locator('[data-v2="scan-structures"]').click()
            page.wait_for_selector(".structure-report")
            check("只读构建扫描成功后仍禁用传送门操作",page.locator('[data-v2="activate-structure-portal"]').is_disabled())
            close_preview.click()
        with section("只读档案、诊断、常用物资、科技与配方"):
            page.evaluate("navigate('items','tech')")
            refresh()
            page.locator('[data-v2="edit-skills"]').click()
            check("新版全局技能只读，保留四项真实等级", page.locator("[data-read-skills] b").all_inner_texts() == ["1"] * 4
                  and not page.locator("[data-native-skill-upgrade]").count())
            page.locator('.dialog-head [data-action="close-dialog"]').click()
            page.evaluate("navigate('creatures')")
            refresh()
            page.locator("[data-backpack-cap]").click()
            check("新版背包容量显示实际占用量", "0 / 8" in page.locator("[data-read-pack]").inner_text()
                  and not page.locator("#backpack-cap-input").count())
            page.locator('.dialog-head [data-action="close-dialog"]').click()
            page.evaluate("navigate('magic')")
            refresh()
            check("法术页只读展示本局参数并禁用收集", page.locator("[data-live-magic-collect-full]").is_disabled()
                  and not page.locator("[data-magic-apply]").count() and page.locator("[data-magic-reading] b").first.inner_text()=="5")
            changed_spell = copy.deepcopy(fixture["get_magic_items"])
            changed_spell["items"][0]["fields"][0]["value"] = 19
            update("get_magic_items", changed_spell)
            refresh()
            check("法术数量不变时仍刷新参数与卡片", page.locator("[data-magic-reading] b").first.inner_text()=="19"
                  and "19" in page.locator("[data-spell-index]").first.inner_text())
            changed_spell["items"].append({"id":"magic_fireball","title":"火球术","located":True,
                "fields":[{"label":"伤害","name":"healt","type":"float","value":-1.7999999523162842,"located":True}]})
            changed_spell.update(count=2,located_count=2)
            update("get_magic_items", changed_spell)
            refresh()
            page.locator('[data-spell-category="攻击"]').click()
            check("分类按法术 ID 关联图标与详情，精简浮点尾数",
                  page.locator('[data-spell-index]').count()==1
                  and page.locator('[data-spell-index="1"] img').count()==1
                  and page.locator('[data-magic-reading="healt"] b').inner_text()=="-1.8")
            check("去除重复收集入口和未实现的方案按钮",
                  not page.locator('.magic-quick,[data-action="save-profile"]').count())
            page.locator('[data-spell-category="全部"]').click()
            page.set_viewport_size({"width":1280,"height":760})
            page.evaluate("""() => {
                const items = MAGIC_SCHEMA.map(s => ({id:s.id, title:s.title, located:true,
                  fields:s.fields.map(([name,label,type,value])=>({name,label,type,value,located:true}))}));
                __F.get_magic_items = {ok:true, items, count:items.length, located_count:items.length};
            }""")
            refresh()
            page.locator('[data-spell-index="11"]').click()
            check("最小窗口完整显示 12 张法术卡片和图标，主区域无需纵向滚动",
                  page.locator("[data-spell-index] .real-art img").count() == 12
                  and page.evaluate("() => {const m=document.querySelector('#main'); return m.scrollHeight<=m.clientHeight}"))
            page.set_viewport_size({"width":1600,"height":1000})
            update("get_magic_items", fixture["get_magic_items"])
            page.evaluate("navigate('basics')")
            update("connection_status",connected)
            without_world = current_basics.copy()
            without_world.pop("world_session", None)
            update("read_basics", without_world)
            refresh()
            check("切回可编辑构建且没有世界标识时仍禁止操作",page.locator('[data-action="apply-mana"]').is_disabled())
            update("read_basics",dict(current_basics,world_session="b"*64))
            refresh()
            check("离开只读构建后恢复基础操作",page.locator('[data-action="apply-mana"]').is_enabled())
            check("同一进程号切换构建后清除旧诊断", "4 / 4 项可读" not in page.locator(".footer").inner_text()
                  and page.locator(".top-mode").inner_text() == "编辑模式")
            page.evaluate("navigate('tools','diagnostics')")
            update("get_connection_preflight_report", dict(diag, ok=True, runtime_capabilities_state="4 / 4 项可读",
                   runtime_capabilities={"guidance": "只读检查通过"}, doctor={"summary":"只读检查 6 / 6 项通过"},
                   fingerprint={"recognized": True, "build_id": "999", "edition": "测试版本"}))
            page.locator("[data-diag-refresh]").click()
            page.wait_for_function("document.querySelector('#diag-status')?.innerText === '通过'")
            check("页脚同步最新的同进程预检", "4 / 4 项可读" in page.locator(".footer").inner_text())
            check("重新检查会更新构建号和版本状态", "测试版本" in page.locator("#diagnostic-summary").inner_text()
                  and "版本兼容问题" not in page.locator("#diagnostic-summary").inner_text())
            update("export_connection_preflight_report", {"ok": True, "json_path": "report.json", "text_path": "other.txt"})
            page.locator("[data-preflight-export]").click()
            check("预检报告文件未配对不显示导出成功","未确认配对" in page.locator("[data-report-result]").inner_text())
            update("export_connection_preflight_report", {"ok": True, "json_path": "report.json", "text_path": "report.txt",
                   "report":{"connection":{"pid":15}}})
            page.locator("[data-preflight-export]").click()
            check("跨会话导出文件不标为当前进程","游戏会话变化" in page.locator("[data-report-result]").inner_text())
            update("export_connection_preflight_report", {"ok": True, "json_path": "report.json", "text_path": "report.txt"})
            page.locator("[data-preflight-export]").click()
            page.wait_for_function("document.querySelector('[data-report-result]')?.innerText.includes('report.json')")
            check("导出预检报告使用后端返回的 JSON 和文本路径", "report.txt" in page.locator("[data-report-result]").inner_text())
            page.evaluate("navigate('tools','updates')")
            page.wait_for_function("document.querySelector('#update-status')?.textContent.includes('尚未联网检查')")
            page.wait_for_function("document.querySelector('#update-trust')?.textContent.includes('未配置签名')")
            check("打开更新页只读本地签名配置，不自动联网",
                  page.evaluate("__calls.filter(n=>['get_update_info','check_for_update'].includes(n))")==["get_update_info"]
                  and not page.locator('[data-update-trial]').count()
                  and "尚未配置可信公钥" in page.locator("#update-package-status").inner_text()
                  and page.locator('[data-v2="stage-update"]').is_disabled()
                  and page.locator('[data-v2="apply-staged-update"]').is_disabled())
            page.locator('[data-v2="check-update"]').click()
            page.wait_for_function("document.querySelector('#update-status')?.textContent.includes('v9.0.0')")
            check("手动检查先读当前版本，再查参考发布，未配置签名仍不允许应用",
                  page.evaluate("__calls.filter(n=>['get_update_info','check_for_update'].includes(n))")
                  ==["get_update_info","check_for_update"]
                  and "当前版本 v2.1.0" in page.locator("#main").inner_text()
                  and page.locator('[data-v2="stage-update"]').is_disabled()
                  and page.locator('[data-v2="apply-staged-update"]').is_disabled())
            quick_locks = dict(ok=True, pid=789, locked=[])
            update("get_locked_items", quick_locks)
            update("read_items", dict(fixture["read_items"], **stock_source(789)))
            page.evaluate("navigate('items','quick')")
            page.wait_for_selector('[data-common-item="bread"]')
            floor_fields='#quick-floor,[data-resource-floor],#resource-min,#coin-min,[data-v2=apply-floor]'
            check("常用物资显示已保存清单且没有已移除的保底入口",
                  page.locator("[data-common-item]").count()==2 and not page.locator(floor_fields).count() and no_old_rules())
            update("get_category_catalog", {"ok":True, "counts_available":False,"translation_count":2,
                    "automatic":[{"name":"材料","count":0}], "custom":["自定义类"]})
            manage=page.locator('[data-v2="classification"]')
            close_dialog=page.locator('.dialog-head [data-action="close-dialog"]')
            manage.click()
            check("分类与翻译显示配置条数，库存未读不显示零库存",
                  "2 项" in page.locator("#translation-tools").inner_text()
                  and "暂未读取库存" in page.locator(".category-counts").inner_text())
            plan={"ok":True,"preview":True,"revision":"translated-v1","path":"fixture.txt","count":2,
                  "exists":True,"added":1,"replaced":1,"unchanged":0,"merged":2,
                  "changes":[{"id":"wood","before":None,"after":"木头"},
                             {"id":"iron_ore","before":"铁矿石","after":"<铁矿>"}]}
            update("import_translations", plan)
            page.locator('[data-translation="import"]').click()
            check("译本预览展示合并冲突，文本不作为标记渲染", "覆盖 1 项" in page.locator("#translation-preview").inner_text()
                  and "<铁矿>" in page.locator(".translation-diff").inner_text() and last_args("import_translations")=={})
            close_dialog.click()
            check("取消译本预览不执行写入",page.evaluate("__calls.filter(c=>c==='import_translations').length")==1)
            manage.click()
            page.locator('[data-translation="import"]').click()
            update("import_translations",dict(plan,preview=False,total=3))
            custom_quick=copy.deepcopy(fixture["get_item_quick_settings"])
            custom_quick["items"][0]["title"]="<铁矿>"
            update("get_item_quick_settings",custom_quick)
            page.locator("[data-confirm-translation]").click()
            page.wait_for_function("document.querySelector('.catalog-layout .v2-table')?.innerText.includes('<铁矿>')")
            check("导入时提交预览版本并立即刷新物品显示名", last_args("import_translations")=={"expected_revision":"translated-v1"}
                  and "共 3 个" in page.locator("#translation-preview").inner_text())
            page.locator("#translation-preview [data-category-manage]").click()
            update("export_translations",dict(plan,unchanged=False,revision="export-v1"))
            page.locator('[data-translation="export"]').click()
            check("已有译本覆盖前说明备份并等待确认", "备份" in page.locator("#translation-preview").inner_text()
                  and last_args("export_translations")=={})
            update("export_translations", dict(plan,preview=False,backup="copy.bak"))
            page.locator("[data-confirm-translation]").click()
            check("导出显示真实备份路径", "copy.bak" in page.locator("#translation-preview").inner_text()
                  and last_args("export_translations")=={"expected_revision":"export-v1"})
            close_dialog.click()
            manage.click()
            update("export_translations",dict(plan,count=0))
            page.locator('[data-translation="export"]').click()
            check("空译名配置无法覆盖旧文件",not page.locator("[data-confirm-translation]").count())
            close_dialog.click()
            update("get_item_quick_settings",fixture["get_item_quick_settings"])
            refresh()
            apply_common=page.locator('[data-v2="apply-common"]')
            apply_all=page.locator('[data-quick-apply-all]')
            confirm_common=page.locator('[data-confirm-common]')
            check("常用清单默认未勾选，整份操作独立",apply_common.is_disabled() and apply_all.is_enabled())
            page.locator('[data-common-item="bread"]').check()
            apply_common.click()
            check("应用预览仅含勾选项及其锁定目标","30 → 50 · 锁定" in page.locator(".dialog-overlay").inner_text()
                  and "iron_ore" not in page.locator(".dialog-overlay").inner_text())
            close_dialog.click()
            check("取消常用物资预览不提交",not page.evaluate("__calls.includes('apply_item_quick_settings')"))
            apply_common.click()
            changed=copy.deepcopy(fixture["get_item_quick_settings"])
            changed["items"][1]["current_qty"]=29
            update("get_item_quick_settings",changed)
            refresh()
            confirm_common.click()
            check("确认前库存变化拒绝旧清单",not page.evaluate("__calls.includes('apply_item_quick_settings')"))
            update("get_item_quick_settings",fixture["get_item_quick_settings"])
            refresh()
            update("apply_item_quick_settings",stock_result(789,[("bread","0x19",30,50)],locked=1))
            apply_common.click()
            confirm_common.click()
            check("所选项提交进程、库存位置、原数及锁定目标",last_args("apply_item_quick_settings")==
                  {**stock_source(789),"all":False,"settings":{"bread":{"slot":"0x19","before":30,"qty":50,"lock":True}}})
            page.wait_for_function("document.querySelector('[data-quick-apply-all]')?.disabled===false")
            check("成功后清空勾选",apply_common.is_disabled() and not page.locator("#common-all").is_checked())
            page.locator("#common-all").check()
            check("全选可覆盖整份清单",page.locator("[data-common-item]:checked").count()==2)
            update("apply_item_quick_settings",stock_result(789,[("bread","0x19",30,50),
                                                                    ("iron_ore","0x18",120,200)],locked=1))
            apply_all.click()
            confirm_common.click()
            req=last_args("apply_item_quick_settings")
            check("整份清单显式传完整范围",req["all"] and set(req["settings"])=={"bread","iron_ore"})
            update("get_locked_items",{"ok":True,**stock_source(789),"locked":[{"name":"bread","qty":51}]})
            refresh()
            page.locator('[data-common-item="iron_ore"]').check()
            check("冲突锁定只阻止包含冲突的范围",apply_all.is_disabled() and apply_common.is_enabled())
            update("get_locked_items",quick_locks)
            update("save_item_quick_setting",{"ok":True})
            page.locator('[data-v2="add-common"]').click()
            page.locator("#common-search").fill("木头")
            check("添加时按中文查找并排除已保存项",page.locator("#common-choice").input_value()=="wood"
                  and page.locator("#common-choice option").count()==1)
            page.locator("#quick-target").fill("1.5")
            page.locator("[data-common-save]").click()
            check("常用目标拒绝小数",not page.evaluate("__calls.includes('save_item_quick_setting')"))
            page.locator("#quick-target").fill("0")
            page.locator("#common-lock").check()
            page.locator("[data-common-save]").click()
            check("零目标与锁定只保存到清单",last_args("save_item_quick_setting")==
                  {"name_en":"wood","title":"木头","qty":0,"lock":True})
            page.locator('[data-common-edit="bread"]').click()
            check("编辑回填已有目标和锁定",page.locator("#quick-target").input_value()=="50"
                  and page.locator("#common-lock").is_checked())
            close_dialog.click()
            update("remove_item_quick_setting",{"ok":True})
            page.locator('[data-common-remove="bread"]').click()
            check("移出清单须确认",not page.evaluate("__calls.includes('remove_item_quick_setting')"))
            page.locator('[data-remove-common]').click()
            check("确认移出仅提交该物品",last_args("remove_item_quick_setting")=={"name_en":"bread"})

            update("get_locked_items",{"ok":True,**stock_source(789),"locked":[{"name":"absent","qty":0}]})
            refresh()
            page.locator("#common-locked").click()
            check("零库存且不在常用清单的锁定可见","absent × 0" in page.locator("#item-unlock").inner_text())
            update("get_locked_items",quick_locks)
            update("toggle_item_lock", dict(stock_source(789), ok=True, enabled=False, name_en="absent", qty=0))
            page.locator("[data-unlock-index]").click()
            page.wait_for_selector("#common-locked",state="hidden")
            check("解除零库存锁定只提交对应条目",last_args("toggle_item_lock")==
                  {**stock_source(789),"name_en":"absent","qty":0,"enabled":False})
            page.locator("#common-all").click()
            check("解除锁定和切换清单后不恢复旧保底表单也不发送规则请求",
                  not page.locator(floor_fields).count() and no_old_rules())
            page.locator('[data-v2="whole-inventory"]').click()
            page.fill('#live-whole-qty', '777')
            page.locator('[data-live-whole-preview]').click()
            check("全库预览返回分类数量且暂未提交",
                  last_args("preview_all_item_quantities")==dict(stock_source(789), quantity=777)
                  and "将变更 12 项" in page.locator("#whole-review").inner_text()
                  and not page.evaluate("__calls.includes('set_all_item_quantities')"))
            page.locator('[data-live-whole-apply]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'set_all_item_quantities')")
            whole_calls = page.evaluate("() => __callArgs.filter(c => c.name === 'set_all_item_quantities')")
            check("全库数量入口提交统一目标数量",
                  whole_calls[-1]["args"] == dict(stock_source(789),quantity=777,snapshot="d"*64)
                  and "已处理全库物品" in page.locator('#toast-root').inner_text())
            shop_session=dict(pid=789,world_session="b"*64)
            shop_catalog=copy.deepcopy(fixture["get_procurement_catalog"])
            shop_catalog.update(shop_session)
            before_shop=dict(price=480,qty=40)
            after_shop=dict(price=520,qty=50)
            update("get_procurement_catalog",shop_catalog)
            update("modify_shop_entry",dict(shop_session,ok=True,verified=True,id="iron_ore",
                                            before=before_shop,after=after_shop))
            page.evaluate("navigate('items','shop')")
            page.locator('[data-shop-product="iron_ore"]').click()
            page.wait_for_selector("[data-live-shop-entry-save]:enabled")
            check("商店常驻编辑区初始值与选中商品一致",
                  page.locator("#shop-entry-id").inner_text()=="iron_ore"
                  and page.locator("#shop-entry-price").input_value()=="480"
                  and page.locator("#shop-entry-qty").input_value()=="40")
            page.fill('#shop-entry-price', '520')
            page.fill('#shop-entry-qty', '50')
            shop_catalog["rows"][0].update(price=520,pack=50)
            update("get_procurement_catalog",shop_catalog)
            page.locator('[data-live-shop-entry-save]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'modify_shop_entry')")
            shop_edit_calls=page.evaluate("__callArgs.filter(c=>c.name==='modify_shop_entry').map(c=>c.args)")
            check("商店编辑携带商品、目标价量及原目录的会话和价量",
                  shop_edit_calls==[dict(name_en="iron_ore",**after_shop,expected={**shop_session,**before_shop})])
            page.wait_for_function("() => document.getElementById('shop-entry-status')?.textContent.includes('已更新')")
            shop_notice=page.locator("#toast-root").inner_text()
            check("商店编辑成功提示使用已核实的 after 价格与每包数量",
                  "铁矿石" in shop_notice and "520 G" in shop_notice and "每包 50" in shop_notice
                  and "undefined" not in shop_notice)
            iron=page.locator('[data-shop-product="iron_ore"] td')
            check("编辑后重新读取铁矿石的包量和售价",iron.all_inner_texts()[2:4]==["50","520 G"])
            page.locator('[data-shop-restore]').click()
            check("恢复按钮先填入原值，不直接写入",
                  page.locator('#shop-entry-price').input_value()=="480" and page.locator('#shop-entry-qty').input_value()=="40" and
                  page.evaluate("__calls.filter(k=>k==='modify_shop_entry').length===1"))
            check("页面没有采购或预算入口", not page.locator('[data-live-cart-add],[data-v2="calculate-deficit"],#cart-total').count())
            fixture["get_tech_tree"].update(pid=world["pid"],world_session=world["world_session"],tree_key="a"*64)
            update("get_tech_tree",fixture["get_tech_tree"])
            page.evaluate("navigate('items','tech')")
            page.wait_for_function("document.querySelectorAll('.tech-tree-grid [data-tech-node]').length === 3")
            page.wait_for_function("document.querySelector('[data-tech-detail-status]')?.textContent.includes('本地科技定义')")
            check("科技树使用当前 Rust 节点和中文标题，不显示设计稿节点",
                  page.locator('.tech-tree-grid [data-tech-node]').count() == 3
                  and "基础锻造" in page.locator('.tech-tree-grid').inner_text()
                  and "基础建造" not in page.locator('.tech-tree-grid').inner_text()
                  and "1 / 3 已完成" in page.locator('.tech-canvas').inner_text())
            page.locator('[data-tech-node="1"]').click()
            page.wait_for_function("document.querySelector('.tech-side h2')?.textContent === '钢铁加工'")
            check("科技节点区分前置与后续科技",
                  "前置科技" in page.locator('.tech-side').inner_text()
                  and "后续科技" in page.locator('.tech-side').inner_text()
                  and "箭头" in page.locator('[data-tech-order-status]').inner_text()
                  and "基础锻造" in page.locator('.tech-side').inner_text()
                  and "魔法核心" in page.locator('.tech-side').inner_text()
                  and "steel_sword" in page.locator('.tech-side').inner_text())
            page.locator('[data-tech-state="2"]').click()
            page.locator('[data-v2="apply-tech-node"]').click()
            page.wait_for_function("() => __callArgs.some(c => c.name === 'set_tech_node_state')")
            check("单节点状态写入提交真实节点 ID 和目标状态",
                  page.evaluate("() => __callArgs.filter(c => c.name === 'set_tech_node_state').at(-1).args")
                  == dict(expected_session,node_id="steel_work",state=2,expected_tree_key=fixture["get_tech_tree"]["tree_key"]))
            update("unlock_all_technology", dict(fixture["unlock_all_technology"],
                  pid=world["pid"],world_session=world["world_session"],tree_key=fixture["get_tech_tree"]["tree_key"]))
            page.locator('[data-v2="complete-tech"]').click()
            check("全树操作先提示作用范围及中止条件", "全部科技" in page.locator('.dialog').inner_text()
                  and "节点状态变化时会停止" in page.locator('.dialog').inner_text())
            page.locator('[data-live-complete-tech-confirm]').click()
            page.wait_for_function("() => __calls.includes('unlock_all_technology')")
            check("确认后绑定进程、当前世界和完整科技树",
                  last_args("unlock_all_technology")==dict(expected_session,expected_tree_key=fixture["get_tech_tree"]["tree_key"]))
            tech_source=page.locator("#tech-source")
            tech_filter=page.locator("#tech-filter")
            tech_filter.fill("钢板")
            check("本局按配方中文筛选并保留原索引",page.locator("[data-tech-node]").count()==1
                  and page.locator("[data-tech-node='1']").is_visible())
            tech_filter.fill("")
            tech_source.select_option("local/data/default_techtree.csv")
            check("文件定义隐藏实际状态，不可提交当前游戏",page.locator("[data-tech-editor]").is_hidden()
                  and page.locator('[data-v2="complete-tech"]').is_disabled()
                  and "已完成" not in page.locator(".tech-canvas").inner_text()
                  and "梯子" in page.locator(".tech-side").inner_text())
            tech_filter.fill("steel_plate")
            check("文件按配方 ID 检索节点","钢铁加工" in page.locator(".tech-side h2").inner_text()
                  and page.locator("[data-tech-node]").count()==1)
            page.locator("[data-tech-neighbor]").click()
            check("同列跳转清除原筛选",tech_filter.input_value()=="" and "基础锻造" in page.locator(".tech-side h2").inner_text())
            tech_source.select_option("embedded/default_techtree.csv")
            check("同名文件按来源分开，名称按文本显示","<内嵌>" in page.locator(".tech-side h2").inner_text()
                  and not page.locator(".tech-side h2 > *").count())
            update("get_tech_definitions",{"ok":False,"error":"目录不可用"})
            refresh()
            check("参考文件失效不会自动切换到本局",tech_source.input_value()==""
                  and not page.locator("[data-tech-node]").count() and page.locator("[data-tech-editor]").is_hidden()
                  and page.locator('[data-v2="complete-tech"]').is_disabled())
            update("get_tech_definitions",fixture["get_tech_definitions"])
            refresh()
            check("文件恢复后仍选原来源",tech_source.input_value()=="embedded/default_techtree.csv")
            tech_filter.fill("no_such_recipe")
            check("没有搜索结果时清空详情",not page.locator("[data-tech-node]").count()
                  and "未选择节点" in page.locator(".tech-side h2").inner_text())
            tech_source.select_option("live")
            update("get_tech_tree",{"ok":False,"error":"没有读到科技树"})
            refresh()
            check("读取失败时退回文件，停止显示上次进度",tech_source.input_value()=="local/data/default_techtree.csv"
                  and "未读到科技进度" in page.locator("#tech-source-note").inner_text()
                  and page.locator('[data-v2="complete-tech"]').is_disabled()
                  and not page.locator("[data-tech-detail-status]").count())
            update("get_tech_tree",fixture["get_tech_tree"])
            refresh()
            page.wait_for_function("document.getElementById('tech-source').value==='live'")
            check("读取恢复后回到本局状态",page.locator("[data-tech-editor]").is_visible())
            defer("get_tech_node_detail")
            page.locator('[data-tech-node="0"]').click()
            wait_pending("get_tech_node_detail",1)
            tech_source.select_option("embedded/default_techtree.csv")
            resolve("get_tech_node_detail",0,{"ok":True,"node":{"id":"forge_basic","recipes":["old_recipe"]}})
            page.evaluate("__defer.get_tech_node_detail=false")
            check("文件定义不接收迟到的本局详情","old_recipe" not in page.locator(".tech-side").inner_text()
                  and "<内嵌>" in page.locator(".tech-side").inner_text())
            tech_source.select_option("live")
            page.locator('[data-v2="complete-tech"]').click()
            reordered=copy.deepcopy(fixture["get_tech_tree"])
            reordered["nodes"].reverse()
            update("get_tech_tree",reordered)
            refresh()
            check("同一进程节点顺序改变，旧确认失效",not page.locator("[data-live-complete-tech-confirm]").count()
                  and page.locator('[data-v2="apply-tech-node"]').is_disabled()
                  and page.evaluate("__calls.filter(c=>c==='unlock_all_technology').length===1"))
            # 本局配方与 XML 内容不同，保存按钮必须使用本局快照及实际选中的材料。
            live_grid = ["live_item_0", "", "", "", "", "", "", "", ""]
            saved_grid = ["", "", "", "live_item_1", "", "", "", "", ""]
            update("get_recipe_editor_catalog", {
                "ok": True, "count": 1, "recipes": [{"id": "sample_recipe", "name": "示例配方",
                    "key":"base:1", "file_revision":"r1", "index":1, "output_count":1,
                    "ingredients": [], "file": "recipes.xml"}],
            })
            update("get_recipe_editor_recipe", {"ok": True, "id": "sample_recipe",
                   "grid": ["xml_only"] + [""] * 8, "cells": [], "file": "recipes.xml",
                   "index":1, "file_revision":"r1", "key":"base:1"})
            update("get_live_recipe_grid", {**world, "ok": True, "id": "sample_recipe",
                   "grid": live_grid, "capacity": 1, "can_grow": False, "slot_storage": False,
                   "growth_error": "当前版本尚未适配更多材料格。", "revision": "live-1"})
            update("save_recipe_grid", {**world, "ok":True,"readback_ok":True,"recipe":"sample_recipe",
                   "grid":saved_grid,"revision":"live-2"})
            page.evaluate("()=>{__F.get_recipe_editor_catalog.different_installation=true;window.__beforeMixed=__calls.length}")
            page.evaluate("navigate('items','recipes')")
            page.wait_for_function("document.querySelector('#recipe-notice')?.innerText.includes('目录与当前游戏不同')")
            check("不同安装目录下只读取文件配方",page.locator('[data-v2="save-runtime-recipe"]').is_disabled()
                  and not page.evaluate("__calls.slice(__beforeMixed).includes('get_live_recipe_grid')"))
            page.evaluate("__F.get_recipe_editor_catalog.different_installation=false")
            page.evaluate("navigate('tools','data')")
            page.locator('[data-v2="sync-local"]').click()
            page.wait_for_function("document.querySelector('#local-data-source')?.value.startsWith('D:')")
            page.evaluate("navigate('items','recipes')")
            page.wait_for_function("""() => document.querySelector(
                '.recipe-main-head .tag')?.textContent === '本局配方'""")
            save_button = page.locator('[data-v2="save-runtime-recipe"]')
            check("配方页优先显示本局材料", '真实物品0' in page.locator("#craft-grid").inner_text())
            page.locator('[data-craft-cell="0"]').click()
            page.locator('[data-v2="clear-recipe-cell"]').click()
            page.locator('[data-craft-cell="3"]').click()
            page.locator('[data-material-id="live_item_1"]').click()
            save_button.click()
            page.wait_for_function("""() => __callArgs.some(entry =>
                entry.name === 'save_recipe_grid') && !document.querySelector(
                '[data-v2="save-runtime-recipe"]').disabled""")
            calls = page.evaluate("() => __callArgs.filter(row => row.name === 'save_recipe_grid')")
            check("保存本局使用逐格编辑后的材料及当前快照",
                  calls[-1]["args"] == {**expected_session, "recipe_name": "sample_recipe", "grid": saved_grid,
                                        "expected_revision": "live-1"})
            page.locator('[data-craft-cell="8"]').click()
            page.locator('[data-material-id="live_item_2"]').click()
            check("未适配时提示实际容量和原因，保留文件操作",
                  save_button.is_disabled() and "本局可用 1 格" in page.locator("#recipe-notice").inner_text()
                  and "尚未适配" in page.locator("#recipe-notice").inner_text()
                  and not page.locator("[data-slot-storage],[data-slot-install]").count()
                  and "安装" not in page.locator("#recipe-notice").inner_text()
                  and "真实物品2" in page.locator("#craft-grid").inner_text()
                  and page.locator('[data-v2="sync-recipe-file"]').is_enabled()
                  and len(page.evaluate("__callArgs.filter(c=>c.name==='save_recipe_grid')")) == 1)
            # 重新连接后按本局能力判断，不能沿用上一局的容量限制和未保存编辑。
            update("connection_status", {"connected": False, "reason": "切换版本"})
            refresh()
            update("connection_status", connected)
            update("get_live_recipe_grid", {**world, "ok": True,
                   "id": "sample_recipe", "grid": saved_grid, "capacity": 1,
                   "can_grow": True, "slot_storage": False, "growth_mode": "native", "revision": "live-2"})
            refresh()
            page.wait_for_function("""() => document.querySelector(
                '.recipe-main-head .tag')?.textContent === '本局配方'""")
            expanded_grid = saved_grid.copy()
            expanded_grid[8] = "live_item_2"
            update("save_recipe_grid", {**world,"ok":True,"readback_ok":True,"recipe":"sample_recipe",
                   "expanded": True, "capacity": 9,
                   "grid": expanded_grid, "revision": "live-3"})
            page.locator('[data-craft-cell="8"]').click()
            page.locator('[data-material-id="live_item_2"]').click()
            check("超过原容量仍直接应用本局", save_button.inner_text().strip()=="仅应用本局"
                  and "自动" in page.locator("#recipe-notice").inner_text()
                  and "个人技能" not in page.locator("#recipe-notice").inner_text()
                  and not page.evaluate("__calls.some(k=>['get_slot_storage_status','configure_slot_storage'].includes(k))"))
            save_button.click()
            page.wait_for_function("""() => document.querySelector(
                '[data-v2="save-runtime-recipe"]')?.title.includes('材料位：9')""")
            calls = page.evaluate("() => __callArgs.filter(row => row.name === 'save_recipe_grid')")
            check("增加一个材料后读回九格容量",
                  calls[-1]["args"] == {**expected_session, "recipe_name": "sample_recipe", "grid": expanded_grid,
                                        "expected_revision": "live-2"}
                  and "真实物品2" in page.locator("#craft-grid").inner_text())
            # 两条完全同名同文件的记录，第二条位于列表最末。
            many = [{"id": f"entry_{i}", "key": f"file:{i}", "index": i, "file_revision": "rev1",
                     "name": f"产物{i}", "output": f"out_{i}", "output_count": 2, "file": "data/recipes.xml",
                     "ingredients": [{"id": f"mat_{i}", "name": f"材料{i}", "slot": 1}]} for i in range(47)]
            for i in [45, 46]:
                many[i].update(id="dupe", file="mods/test/data/recipes.xml", duplicates=2)
            many[-1]["ingredients"][0]["name"] = "紫水晶"
            chosen = dict(many[-1], ok=True, grid=["mat_46"] + [""]*8)
            update("connection_status", {"connected": False, "reason": "游戏未启动"})
            update("get_recipe_editor_catalog", {"ok": True, "count": len(many), "recipes": many,
                   "tech_index":{"dupe":[{"id":"wood","name":"木工","files":["data/base.csv","mods/test/data/alt.csv"]}]}})
            update("get_recipe_editor_recipe", dict(many[0], ok=True, grid=["mat_0"] + [""]*8))
            page.evaluate("window.__beforeOfflineRecipes=__calls.length")
            refresh()
            page.wait_for_function("document.querySelector('#recipe-pager')?.textContent.includes('47 项')")
            check("离线配方目录完整，未尝试读取本局", save_button.is_disabled()
                  and not page.evaluate("__calls.slice(__beforeOfflineRecipes).includes('get_live_recipe_grid')"))
            page.locator('#recipe-pager [data-delta="1"]').click()
            check("分页可达第 47 条并区分同文件重名记录", page.locator("[data-recipe-name]").count() == 7
                  and "第 47 条" in page.locator('[data-recipe-key="file:46"]').inner_text())
            update("get_recipe_editor_recipe", chosen)
            page.locator('[data-recipe-key="file:46"]').click()
            page.wait_for_function("document.querySelector('#craft-grid')?.innerText.includes('紫水晶')")
            check("选择按文件和序号读取指定九宫格", last_args("get_recipe_editor_recipe") ==
                  {"recipe_name": "dupe", "recipe_key": "file:46"} and "× 2" in page.locator("#recipe-output").inner_text())
            page.set_viewport_size({"width":1280,"height":760})
            check("最小窗口下配方操作区完整可见",page.evaluate("""()=>{
                const main=document.querySelector('main');
                const rows=document.querySelector('#recipe-rows');
                const save=document.querySelector('[data-v2="sync-recipe-file"]');
                return main.scrollHeight===main.clientHeight && rows.scrollWidth===rows.clientWidth
                    && save.getBoundingClientRect().bottom < main.getBoundingClientRect().bottom;
            }"""))
            page.locator("#recipe-tech summary").click()
            check("配方关联展示节点定义来源，不推断解锁状态",
                  "木工" in page.locator("#recipe-tech").inner_text() and "mods/test/data/alt.csv" in page.locator("#recipe-tech").inner_text()
                  and "未判断本局" in page.locator("#recipe-tech").inner_text())
            page.locator("#recipe-file-filter").select_option("mods/test/data/recipes.xml")
            check("按具体模组文件筛选", page.locator("[data-recipe-name]").count() == 2)
            page.locator("#recipe-filter").fill("紫水晶")
            check("配方按材料中文名查找", page.locator("[data-recipe-name]").count() == 1)
            page.locator("#material-filter").fill("mat_42")
            page.locator('[data-craft-cell="7"]').click()
            page.locator('[data-material-id="mat_42"]').click()
            sync = page.locator('[data-v2="sync-recipe-file"]')
            sync.click()
            check("同步先展示目标来源、条目和差异", "第 47 条" in page.locator("#recipe-confirm").inner_text()
                  and "第 8 格" in page.locator("#recipe-confirm").inner_text()
                  and "mat_42" in page.locator("#recipe-confirm").inner_text())
            page.locator('.dialog-head [data-action="close-dialog"]').click()
            check("取消同步保留编辑，不发送写入", not page.evaluate("__calls.includes('sync_recipe_grid_to_local')")
                  and "材料42" in page.locator("#craft-grid").inner_text())
            sync.click()
            update("sync_recipe_grid_to_local", {"ok": False, "error": "源文件已变化"})
            page.locator('[data-sync-confirm]').click()
            expected = chosen["grid"].copy()
            expected[7] = "mat_42"
            check("同步只传所选文件条目、版本和九格，冲突保留草稿",
                  last_args("sync_recipe_grid_to_local") == {"recipe_name":"dupe","recipe_key":"file:46",
                      "expected_file_revision":"rev1","grid":expected} and sync.is_enabled())
            update("sync_recipe_grid_to_local", {"ok":True,"readback_ok":True,"backup":"temp.bak",
                   "key":"file:46","recipe":"dupe","grid":expected,"file_revision":"rev2"})
            update("get_recipe_editor_recipe", dict(chosen, grid=expected, file_revision="rev2"))
            many[-1]["file_revision"] = "rev2"
            update("get_recipe_editor_catalog", {"ok":True,"count":len(many),"recipes":many})
            sync.click()
            page.locator('[data-sync-confirm]').click()
            page.wait_for_function("document.querySelector('#recipe-notice')?.textContent.includes('与本地文件一致')")
            check("同步后重新读取相同来源并禁用无变化提交", sync.is_disabled()
                  and "材料42" in page.locator("#craft-grid").inner_text())
            update("get_recipe_edit_log", {"ok":True,"log":[{"recipe":"<b>dupe</b>","file":"temp.xml",
                   "backup":"temp.bak","at_ms":1700000000000,"ingredients":"mat_42-8"}]})
            page.locator('[data-v2="recipe-log"]').click()
            page.locator("#recipe-history summary").click()
            check("修改记录可查看备份与材料且按纯文本显示", "temp.bak" in page.locator("#recipe-history").inner_text()
                  and "<b>dupe</b>" in page.locator("#recipe-history").inner_text()
                  and "mat_42-8" in page.locator("#recipe-history").inner_text())
            page.locator('.dialog-head [data-action="close-dialog"]').click()
            page.locator("#recipe-filter").fill("找不到此项")
            check("无搜索结果时清空旧配方并阻止提交", sync.is_disabled() and save_button.is_disabled()
                  and not page.locator("[data-craft-cell]").count())
            update("get_recipe_editor_catalog", {"ok":False,"error":"目录异常"})
            page.locator('[data-v2="recipe-catalog"]').click()
            check("刷新目录失败显示真实错误", "目录异常" in page.locator(".recipe-main-head").inner_text()
                  and not page.locator("[data-material-id]").count())
            many_nodes=copy.deepcopy(fixture["get_tech_definitions"])
            many_nodes["trees"][0]["nodes"]*=30
            update("get_tech_definitions",many_nodes)
            page.evaluate("navigate('items','tech')")
            refresh()
            page.wait_for_function("document.querySelectorAll('[data-tech-node]').length===60")
            check("断线时仍可查完整科技文件，长列表只在面板内滚动","未连接游戏" in page.locator("#tech-source-note").inner_text()
                  and page.locator("[data-tech-editor]").is_hidden() and not page.locator('#tech-source option[value="live"]').count()
                  and page.evaluate("document.querySelector('main').scrollHeight<=document.querySelector('main').clientHeight"))
            update("get_item_quick_settings",dict(fixture["get_item_quick_settings"],pid=None))
            page.evaluate("navigate('items','quick')")
            page.wait_for_selector('[data-common-item="bread"]')
            page.locator("#common-all").check()
            check("离线仍可管理清单，禁止应用",apply_all.is_disabled() and apply_common.is_disabled()
                  and page.locator('[data-common-edit="bread"]').is_enabled())
            page.evaluate("navigate('basics','rules')")
            refresh()
            check("离线规则页清空余额且禁止即时金币、等级和锁定操作",
                  page.locator('#gold-rule-current').inner_text()=="—" and submit.is_disabled() and direct.is_disabled()
                  and page.locator("[data-v2-gold-quick]:disabled").count()==4
                  and page.locator("[data-v2=apply-v2-level]").is_disabled()
                  and page.locator(".lock-strip .switch:disabled").count()==8 and no_old_rules())
            long_list=copy.deepcopy(fixture["get_item_quick_settings"])
            long_list.update(pid=None)
            long_list["items"].extend(dict(long_list["items"][0],id="extra_"+str(i)) for i in range(18))
            update("get_item_quick_settings",long_list)
            page.evaluate("navigate('items','quick')")
            refresh()
            page.wait_for_selector('[data-item-links="bread"]')
            check("离线长清单操作区在窗口内，旧会话诊断已清空",page.locator("[data-common-item]").count()==20 and
                  "4 / 4 项可读" not in page.locator(".footer").inner_text()
                  and page.evaluate("document.querySelector('main').scrollHeight===document.querySelector('main').clientHeight"))
            update("get_recipe_editor_catalog",{"ok":True,"count":len(many),"recipes":many})
            detail={"ok":True,"id":"bread","name":"<面包>","available":False,
                "produced_by":[dict(many[-2],recipe_id="dupe")],
                "used_in":[dict(many[-1],recipe_id="dupe",file_revision="old")]}
            update("get_item_detail",detail)
            page.locator('[data-item-links="bread"]').click()
            check("离线按需加载物品来源和用途，材料及名称按纯文本显示",
                  last_args("get_item_detail")=={"item_id":"bread"}
                  and "<面包>" in page.locator("#item-links").inner_text()
                  and "紫水晶" in page.locator("#item-links").inner_text()
                  and page.locator("[data-linked-recipe]").count()==2)
            page.locator('[data-linked-recipe="1"]').click()
            page.wait_for_function("document.querySelector('#item-links')?.innerText.includes('配方已变化')")
            check("版本变化阻止打开错误配方",page.locator("#item-links").is_visible())
            close_dialog.click()
            detail["used_in"][0]["file_revision"]="rev2"
            update("get_item_detail",detail)
            page.locator('[data-item-links="bread"]').click()
            page.locator('[data-linked-recipe="1"]').click()
            page.wait_for_selector('#recipe-rows .active[data-recipe-key="file:46"]')
            check("从用途精确跳转次页同名配方，清除旧搜索",
                  page.locator("#recipe-filter").input_value()==""
                  and last_args("get_recipe_editor_recipe")=={"recipe_name":"dupe","recipe_key":"file:46"})
            defer("get_tech_definitions")
            page.evaluate("navigate('items','tech')")
            request()
            wait_pending("get_tech_definitions",1)
            page.evaluate("navigate('tools','data')")
            chooser.click()
            page.wait_for_function("document.querySelector('#local-data-source')?.value.startsWith('E:')")
            page.evaluate("__defer.get_tech_definitions=false")
            update("get_tech_definitions",fixture["get_tech_definitions"])
            page.evaluate("navigate('items','tech')")
            page.wait_for_function("document.querySelectorAll('[data-tech-node]').length===2")
            page.evaluate("v=>__pending.get_tech_definitions.forEach(p=>p.resolve(v))",many_nodes)
            check("更换目录后旧科技树回包不能覆盖新数据",page.locator("[data-tech-node]").count()==2)
            check_game_directory(browser, check, errors, output)
            check_market_reads(browser, check, errors, output)
            check_wave_catalog(browser, check, errors, output)
            if not non_map:
                check_object_positions(browser, check, errors, output)
            check_dwarf_detail_reads(browser, check, errors, output)
            check_training_read_only(browser, check, errors, output)
            check_pet_page(browser, check, errors, output)
            check("主页面无 JavaScript 异常", not errors and not page.evaluate("window.__CTW_ERRORS || []"))
            if non_map:
                check("非地图模式未发起地图扫描或编辑",
                      not page.evaluate("""__calls.some(c=>(c.startsWith('map_') && c!=='map_metadata') ||
                         ['scan_map_structures','place_structure','set_map_write_enabled'].includes(c))"""))
        with section("只读世界和功能清单"):
            check_reference_pages(browser, check, errors, output, non_map=non_map)
            check("全流程无 JavaScript 异常", not errors)
    print(json.dumps(result, ensure_ascii=False, indent=2))
    assert not failures, failures


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--non-map", action="store_true", help="仅运行非地图流程，保留全部非地图负面检查")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    run(args.output, non_map=args.non_map)
