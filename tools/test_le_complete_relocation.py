from __future__ import annotations

import copy
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent))
sys.path.insert(0, str(Path(__file__).parent / "fixtures"))

import le_fixup_decoder
import le_image_layout
from generate_gui17_le_specimen import build_specimen
from le_complete_relocation import (RelocationError, apply_complete,
                                    plan_complete_relocations)

PLACEMENTS_A = {1: 0x100000, 2: 0x140000}
PLACEMENTS_B = {1: 0x500000, 2: 0x540000}
SELECTORS_A = {1: 0x28, 2: 0x30}
SELECTORS_B = {1: 0x40, 2: 0x58}


def setup_image():
    data = build_specimen()
    layout = le_image_layout.build_load_plan(data, "gui17-synthetic.le")
    decoded = le_fixup_decoder.decode(data, layout)
    return data, layout, decoded


class LeCompleteRelocationTests(unittest.TestCase):
    def test_complete_synthetic_image_under_two_placements_and_selector_maps(self):
        data, layout, decoded = setup_image()
        result_a = apply_complete(data, layout, decoded, PLACEMENTS_A, SELECTORS_A)
        result_b = apply_complete(data, layout, decoded, PLACEMENTS_B, SELECTORS_B)
        self.assertEqual(result_a["status"], "RELOCATED_COMPLETE_SYNTHETIC_SELECTORS")
        self.assertEqual(result_a["records_accounted"], 5)
        self.assertEqual(result_a["logical_relocation_operations"], 4)
        self.assertEqual(result_a["merged_cross_page_representations"], 1)
        self.assertEqual(result_a["selector_writes"], 1)
        self.assertEqual(result_a["buffers"][1][0x100:0x104], bytes.fromhex("20001400"))
        self.assertEqual(result_a["buffers"][1][0x20:0x22], bytes.fromhex("3000"))
        self.assertEqual(data[0x400 + 4094:0x400 + 4098], bytes.fromhex("e1e2e3e4"))
        self.assertEqual(result_a["buffers"][1][4094:4098], bytes.fromhex("80001400"))
        self.assertEqual(result_a["buffers"][2][0x80:0x84], bytes.fromhex("30011000"))
        self.assertEqual(result_b["buffers"][1][0x100:0x104], bytes.fromhex("20005400"))
        self.assertEqual(result_b["buffers"][1][0x20:0x22], bytes.fromhex("5800"))
        self.assertEqual(result_b["buffers"][1][4094:4098], bytes.fromhex("80005400"))
        self.assertEqual(result_b["buffers"][2][0x80:0x84], bytes.fromhex("30015000"))
        for result in (result_a, result_b):
            self.assertTrue(result["independent_write_set_match"])
            self.assertTrue(result["untouched_bytes_unchanged"])
            self.assertTrue(result["source_unchanged"])

    def test_zero_fill_entry_and_stack_metadata_are_retained(self):
        data, layout, decoded = setup_image()
        result = apply_complete(data, layout, decoded, PLACEMENTS_A, SELECTORS_A)
        self.assertEqual(result["buffers"][2][4096:], bytes(4096))
        self.assertEqual(result["entry_metadata"], layout["entry"])
        self.assertEqual(result["stack_metadata"], layout["stack"])
        self.assertEqual(result["entry_metadata"]["object_index"], 1)
        self.assertEqual(result["stack_metadata"]["object_index"], 2)

    def test_cross_page_pair_is_one_logical_write(self):
        _, layout, decoded = setup_image()
        operations = plan_complete_relocations(decoded, layout, PLACEMENTS_A, SELECTORS_A)
        pair = [row for row in operations if row["cross_page_pair"]]
        self.assertEqual(len(pair), 1)
        self.assertEqual(pair[0]["record_indices"], [2, 3])
        self.assertEqual(pair[0]["source_offset"], 4094)
        self.assertEqual(pair[0]["expected_hex"], "80001400")

    def test_missing_selector_assignment_is_rejected(self):
        _, layout, decoded = setup_image()
        with self.assertRaisesRegex(RelocationError, "explicitly provide every"):
            plan_complete_relocations(decoded, layout, PLACEMENTS_A, {1: 0x28})

    def test_null_selector_descriptor_index_is_rejected(self):
        _, layout, decoded = setup_image()
        with self.assertRaisesRegex(RelocationError, "null descriptor index"):
            plan_complete_relocations(decoded, layout, PLACEMENTS_A, {1: 0x7, 2: 0x30})

    def test_selector_width_overflow_is_rejected(self):
        _, layout, decoded = setup_image()
        with self.assertRaisesRegex(RelocationError, "16-bit range"):
            plan_complete_relocations(decoded, layout, PLACEMENTS_A, {1: 0x28, 2: 0x10000})

    def test_overlapping_object_placements_are_rejected(self):
        _, layout, decoded = setup_image()
        with self.assertRaisesRegex(RelocationError, "overlap"):
            plan_complete_relocations(decoded, layout, {1: 0x100000, 2: 0x101000}, SELECTORS_A)

    def test_placement_range_overflow_is_rejected(self):
        _, layout, decoded = setup_image()
        with self.assertRaisesRegex(RelocationError, "overflows 32-bit"):
            plan_complete_relocations(decoded, layout,
                                      {1: 0x100000, 2: 0xFFFFF000}, SELECTORS_A)

    def test_target_address_overflow_is_rejected(self):
        _, layout, decoded = setup_image()
        changed = copy.deepcopy(decoded)
        changed["records"][0]["target_offset"] = 0x2000
        placements = {1: 0x1000, 2: 0xFFFFE000}
        with self.assertRaisesRegex(RelocationError, "target address overflows"):
            plan_complete_relocations(changed, layout, placements, SELECTORS_A)

    def test_out_of_object_source_and_target_ranges_are_rejected(self):
        _, layout, decoded = setup_image()
        changed = copy.deepcopy(decoded)
        changed["records"][0]["target_offset"] = 0x2001
        with self.assertRaisesRegex(RelocationError, "target offset is outside"):
            plan_complete_relocations(changed, layout, PLACEMENTS_A, SELECTORS_A)
        _, smaller, decoded = setup_image()
        smaller["objects"][0]["virtual_size"] = 0x102
        with self.assertRaisesRegex(RelocationError, "source bytes exceed object"):
            plan_complete_relocations(decoded, smaller, PLACEMENTS_A, SELECTORS_A)

    def test_missing_cross_page_continuation_is_rejected(self):
        _, layout, decoded = setup_image()
        changed = copy.deepcopy(decoded)
        changed["records"].pop(3)
        changed["coverage"]["records_decoded"] -= 1
        changed["coverage"]["source_rows_emitted"] -= 1
        with self.assertRaisesRegex(RelocationError, "no cross-page continuation"):
            plan_complete_relocations(changed, layout, PLACEMENTS_A, SELECTORS_A)

    def test_mismatched_cross_page_target_is_rejected(self):
        _, layout, decoded = setup_image()
        changed = copy.deepcopy(decoded)
        changed["records"][3]["target_offset"] = 0x84
        with self.assertRaisesRegex(RelocationError, "not a verified page pair"):
            plan_complete_relocations(changed, layout, PLACEMENTS_A, SELECTORS_A)

    def test_overlapping_conflicting_destination_is_rejected(self):
        _, layout, decoded = setup_image()
        changed = copy.deepcopy(decoded)
        duplicate = copy.deepcopy(changed["records"][0])
        duplicate["record_index"] = 99
        duplicate["source_object_page_offset"] = 0
        duplicate["source_offsets"] = [0x102]
        changed["records"].append(duplicate)
        changed["coverage"]["records_decoded"] += 1
        changed["coverage"]["source_rows_emitted"] += 1
        with self.assertRaisesRegex(RelocationError, "conflicting overlapping"):
            plan_complete_relocations(changed, layout, PLACEMENTS_A, SELECTORS_A)

    def test_unsupported_fixup_type_is_rejected(self):
        _, layout, decoded = setup_image()
        changed = copy.deepcopy(decoded)
        changed["records"][0]["source_type_value"] = 3
        changed["records"][0]["source_flags"] = 3
        with self.assertRaisesRegex(RelocationError, "unsupported source flags/type"):
            plan_complete_relocations(changed, layout, PLACEMENTS_A, SELECTORS_A)

    def test_truncated_or_partial_decode_is_rejected(self):
        _, layout, decoded = setup_image()
        decoded["status"] = "MALFORMED_FIXUP_STREAM"
        with self.assertRaisesRegex(RelocationError, "complete GUI-16R decode"):
            plan_complete_relocations(decoded, layout, PLACEMENTS_A, SELECTORS_A)
        data, layout, decoded = setup_image()
        changed_input = bytearray(data)
        changed_input[-1] ^= 1
        with self.assertRaisesRegex(RelocationError, "do not match the validated layout"):
            apply_complete(bytes(changed_input), layout, decoded, PLACEMENTS_A, SELECTORS_A)

    def test_materialization_cap_fails_before_allocation(self):
        data, layout, decoded = setup_image()
        with patch("le_complete_relocation.MAX_MATERIALIZED_OBJECT_BYTES", 1):
            with self.assertRaisesRegex(RelocationError, "before/after object buffers"):
                apply_complete(data, layout, decoded, PLACEMENTS_A, SELECTORS_A)

    def test_record_coverage_inconsistency_is_rejected(self):
        _, layout, decoded = setup_image()
        changed = copy.deepcopy(decoded)
        changed["coverage"]["records_decoded"] += 1
        with self.assertRaisesRegex(RelocationError, "disagrees with coverage"):
            plan_complete_relocations(changed, layout, PLACEMENTS_A, SELECTORS_A)

    def test_unsupported_page_source_is_rejected(self):
        _, layout, decoded = setup_image()
        changed_layout = copy.deepcopy(layout)
        changed_layout["page_mappings"][0]["loadable_by_supported_subset"] = False
        with self.assertRaisesRegex(RelocationError, "page representation is unsupported"):
            plan_complete_relocations(decoded, changed_layout, PLACEMENTS_A, SELECTORS_A)


if __name__ == "__main__":
    unittest.main(verbosity=2)
