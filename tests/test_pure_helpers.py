"""Offline regression checks for helpers that must not touch game memory."""

import importlib.util
from pathlib import Path
import struct
import unittest
from unittest import mock


PROJECT_ROOT = Path(__file__).resolve().parents[1]
SOURCE_PATH = PROJECT_ROOT / "craft_web_v1.0.py"
SPEC = importlib.util.spec_from_file_location("craft_web_v1_0_test", SOURCE_PATH)
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class PureHelperTests(unittest.TestCase):
    def test_merge_config_keeps_defaults_and_merges_nested_values(self):
        defaults = {"nested": {"one": 1, "two": 2}, "stable": True}
        user = {"nested": {"two": 20}, "custom": "saved"}

        merged = MODULE._merge_config(defaults, user)

        self.assertEqual({"one": 1, "two": 20}, merged["nested"])
        self.assertTrue(merged["stable"])
        self.assertEqual("saved", merged["custom"])
        self.assertEqual({"one": 1, "two": 2}, defaults["nested"])

    def test_update_version_tuple_is_stable_for_short_and_prefixed_versions(self):
        self.assertEqual((1, 0, 0, 0), MODULE.Api._update_version_tuple("v1"))
        self.assertEqual((1, 11, 9, 0), MODULE.Api._update_version_tuple("1.11.009"))
        self.assertIsNone(MODULE.Api._update_version_tuple("release"))

    def test_32bit_pointer_guard_accepts_upper_user_space_addresses(self):
        # The game is a 32-bit process.  Heap pointers above 2 GB are valid
        # under WOW64 and must not be discarded as signed negative values.
        self.assertTrue(MODULE._is_plausible_32bit_pointer(0x80001000))
        self.assertTrue(MODULE._is_plausible_32bit_pointer(0xE0001000))
        self.assertFalse(MODULE._is_plausible_32bit_pointer(0))
        self.assertFalse(MODULE._is_plausible_32bit_pointer(0xFFF00000))

    def test_32bit_pointer_guard_normalizes_signed_input(self):
        self.assertTrue(MODULE._is_plausible_32bit_pointer(-2147479552))
        self.assertFalse(MODULE._is_plausible_32bit_pointer(None))

    def test_update_path_rejects_traversal_and_absolute_values(self):
        self.assertEqual("config/marks.json", MODULE.Api._update_safe_rel("config\\marks.json"))
        self.assertEqual("", MODULE.Api._update_safe_rel("../craft_web_v1.0.py"))
        self.assertEqual("", MODULE.Api._update_safe_rel("C:/temp/unsafe.py"))
        self.assertEqual("", MODULE.Api._update_safe_rel("/tmp/unsafe.py"))

    def test_startup_defers_installed_game_metadata_scan(self):
        self.assertEqual({}, MODULE.GAME_RESOURCE_TRANSLATIONS)
        self.assertEqual(set(), MODULE.GAME_RESOURCE_IDS)
        self.assertEqual({}, MODULE.CREATURE_DEFINITION_HEALTH)

    def test_api_instances_do_not_share_runtime_locks_or_caches(self):
        first = MODULE.Api()
        second = MODULE.Api()

        first.locks["gold"] = True
        first._timer_locks["countdown"]["enabled"] = True
        first._gold_economy_events.append({"source": "test"})

        self.assertFalse(second.locks["gold"])
        self.assertFalse(second._timer_locks["countdown"]["enabled"])
        self.assertEqual([], second._gold_economy_events)

    def test_recipe_unlock_dispatch_is_present_and_queue_does_not_overlap(self):
        api = MODULE.Api()
        module_base = 0x00220000
        cave = 0x30000000

        code, entries, data = api._build_wave_portal_code(module_base, cave)

        self.assertLess(len(code), api.WAVE_PORTAL_CONTROLLER_CODE_LIMIT)
        self.assertIn("personal_tick", entries)
        self.assertEqual(cave + api.WAVE_PORTAL_CONTROLLER_DATA_OFF, data)
        self.assertLessEqual(api.RECIPE_UNLOCK_QUEUE_BEFORE_OFF + 4,
                             api.XP_NATIVE_QUEUE_REQUEST_OFF)

        expected_target = module_base + api.RECIPE_ENABLE_RVA
        call_targets = []
        for offset in range(len(code) - 4):
            if code[offset] != 0xE8:
                continue
            displacement = struct.unpack_from("<i", code, offset + 1)[0]
            call_targets.append(cave + offset + 5 + displacement)
        self.assertIn(expected_target, call_targets)

    def test_item_name_reader_prefers_sso_layout_over_pointer_looking_bytes(self):
        class FakeMemory:
            def read_int(self, address):
                values = {
                    0x105C: int.from_bytes(b"iron", "little"),
                    0x106C: 4,
                    0x1070: 15,
                }
                return values.get(address, 0)

            def read_bytes(self, address, size):
                if address == 0x105C:
                    return b"iron"[:size]
                if address == int.from_bytes(b"iron", "little"):
                    return b"bar_a0tx\x00"[:size]
                return b"\x00" * size

        self.assertEqual("iron", MODULE._read_item_name(
            FakeMemory(), 0x1000, 0x5C, 16, 48,
        ))

    def test_tech_node_uses_shared_native_recipe_unlock_path(self):
        class FakeMemory:
            def __init__(self):
                self.ints = {}
                self.floats = {}

            def write_int(self, address, value):
                self.ints[address] = int(value)

            def read_int(self, address):
                return self.ints.get(address, 0)

            def write_float(self, address, value):
                self.floats[address] = float(value)

            def read_float(self, address):
                return self.floats.get(address, 0.0)

        api = MODULE.Api()
        memory = FakeMemory()
        node_address = 0x200000
        vector = {"base": 0x400000, "begin": 0x500000,
                  "end": 0x500000 + 2 * MODULE.RECIPE_SLOT_SIZE, "count": 2}
        api._detect_v2 = lambda: False
        api._live_recipe_vector = lambda: (vector, "")
        api._unlock_live_recipe_targets = mock.Mock(return_value={
            "ok": True, "recipes_updated": 2,
            "recipes_already_unlocked": 0,
        })

        with mock.patch.object(MODULE, "connected", True), \
                mock.patch.object(MODULE, "pm", memory), \
                mock.patch.object(MODULE, "_read_live_tech_nodes", return_value=[{
                    "id": "basic_iron_works", "address": node_address, "state": 0,
                }]), \
                mock.patch.object(MODULE, "_load_active_tech_recipes", return_value={
                    "basic_iron_works": ["pot", "nail"],
                }), \
                mock.patch.object(MODULE, "read_recipe_name",
                                  side_effect=lambda _pm, address: (
                                      "pot" if address == vector["begin"] else "nail"
                                  )):
            result = api.set_tech_node_state.__wrapped__(api, "basic_iron_works", 2)

        self.assertTrue(result["ok"])
        self.assertEqual(2, result["recipes_updated"])
        self.assertEqual(2, result["recipes_requested"])
        self.assertEqual(2, memory.ints[node_address + MODULE.TECH_NODE_STATE_OFF])
        self.assertEqual(1.0, memory.floats[node_address + MODULE.TECH_NODE_PROGRESS_OFF])
        dispatched = api._unlock_live_recipe_targets.call_args.args[0]
        self.assertEqual(["pot", "nail"], [row["recipe"] for row in dispatched])

    def test_tech_tree_level_prefix_after_flow_marker_is_not_a_fake_node(self):
        sample = "<level:3|basic_illuminating,torch,mlight;"
        with mock.patch.object(MODULE, "EMBEDDED_TECH_TREE_FILES",
                               {"sample.csv": sample}):
            parsed = MODULE._parse_tech_tree_file("sample.csv")

        self.assertNotIn("level", parsed)
        self.assertEqual(["torch", "mlight"], parsed["basic_illuminating"])


if __name__ == "__main__":
    unittest.main()
