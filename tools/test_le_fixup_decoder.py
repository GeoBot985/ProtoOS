from __future__ import annotations

import copy
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import le_fixup_decoder as decoder
import le_image_layout
from fixtures.generate_gui16_le_specimen import build_specimen
from le_relocation_experiment import (RelocationError, apply_relocations,
    plan_relocations, run_synthetic, verify_independently)
import le_relocation_experiment as relocation

PLACEMENT_A = {1: 0x10000, 2: 0x20000}
PLACEMENT_B = {1: 0x30000, 2: 0x50000}


def setup_image(data: bytes | None = None):
    data = build_specimen() if data is None else data
    layout = le_image_layout.build_load_plan(data, "gui16-inert.le")
    analysis = decoder.decode(data, layout)
    return data, layout, analysis


def edit_record(data: bytes, analysis: dict, record_index: int, offset_from: int, value: bytes) -> bytes:
    result = bytearray(data)
    record = next(r for r in analysis["records"] if r["record_index"] == record_index)
    start = record["record_file_offset"] + offset_from
    result[start:start + len(value)] = value
    return bytes(result)


class LeFixupDecoderTests(unittest.TestCase):
    def test_decodes_all_synthetic_records_and_page_ranges(self):
        data, layout, result = setup_image()
        self.assertEqual(layout["status"], "VALID_WITH_UNSUPPORTED_FEATURES")
        self.assertEqual(result["status"], "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES")
        self.assertEqual(result["coverage"]["records_decoded"], 5)
        self.assertEqual(result["coverage"]["record_bytes_decoded"], result["coverage"]["record_bytes_total"])
        self.assertFalse(result["execution_performed"])
        self.assertEqual(len(data), 0x400 + 4 * 4096)

    def test_source_list_and_internal_additive_are_structured(self):
        _, _, result = setup_image()
        record = result["records"][2]
        self.assertEqual(record["source_offsets"], [0x20, 0x30])
        self.assertNotIn("additive_value", record)
        additive = result["records"][1]
        self.assertEqual(additive["additive_value"], 3)
        self.assertIn("internal additive relocation arithmetic is not independently verified for LE",
                      additive["unsupported_features"])

    def test_internal_target_counts_and_supported_subset_are_deterministic(self):
        _, _, result = setup_image()
        self.assertEqual(result["counts_by_target_type"], {"internal_object": 5})
        self.assertEqual(result["counts_by_source_type"], {"offset16": 1, "offset32": 4})
        self.assertEqual(result["coverage"]["potentially_relocatable_rows"], 3)

    def test_invalid_source_type_decodes_length_but_is_unsupported(self):
        data, layout, analysis = setup_image()
        changed = edit_record(data, analysis, 0, 0, b"\x01")
        result = decoder.decode(changed, layout)
        self.assertEqual(result["status"], "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES")
        self.assertEqual(result["records"][0]["record_length"], analysis["records"][0]["record_length"])
        self.assertFalse(result["records"][0]["supported_for_relocation"])

    def test_imported_target_decodes_bounded_payload_and_is_unsupported(self):
        data, layout, analysis = setup_image()
        # Target kind 1 shares the same module-ordinal and width fields here.
        changed = edit_record(data, analysis, 0, 1, b"\x11")
        result = decoder.decode(changed, layout)
        self.assertEqual(result["status"], "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES")
        self.assertEqual(result["records"][0]["target_type"], "import_ordinal")
        self.assertEqual(result["records"][0]["import_module_ordinal"], 2)
        self.assertFalse(result["records"][0]["supported_for_relocation"])

    def test_alias_and_internal_chain_are_classified_not_applied(self):
        data, layout, analysis = setup_image()
        alias = decoder.decode(edit_record(data, analysis, 0, 0, b"\x17"), layout)
        chain = decoder.decode(edit_record(data, analysis, 0, 1, b"\x18"), layout)
        self.assertIn("alias-dependent target semantics", alias["records"][0]["unsupported_features"])
        self.assertIn("internal chaining is not implemented", chain["records"][0]["unsupported_features"])

    def test_truncated_source_field_is_malformed_without_resynchronization(self):
        data, layout, _ = setup_image()
        changed_layout = copy.deepcopy(layout)
        start, end = changed_layout["fixups"]["page_ranges"][0]
        changed_layout["fixups"]["page_ranges"][0] = [start, start + 1]
        result = decoder.decode(data, changed_layout)
        self.assertEqual(result["status"], "MALFORMED_FIXUP_STREAM")
        self.assertEqual(result["errors"][0]["logical_page"], 1)
        self.assertEqual(result["errors"][0]["record_file_offset"], layout["fixups"]["record_table_file_offset"])

    def test_truncated_source_list_is_malformed(self):
        data, layout, analysis = setup_image()
        changed = edit_record(data, analysis, 2, 2, b"\x03")
        result = decoder.decode(changed, layout)
        self.assertEqual(result["status"], "MALFORMED_FIXUP_STREAM")
        self.assertIn("truncated source-list offset", result["errors"][0]["reason"])

    def test_source_list_limit_is_enforced(self):
        data, layout, analysis = setup_image()
        changed = edit_record(data, analysis, 2, 2, bytes((decoder.MAX_SOURCE_LIST + 1,)))
        result = decoder.decode(changed, layout)
        self.assertEqual(result["status"], "MALFORMED_FIXUP_STREAM")
        self.assertIn("source-list count", result["errors"][0]["reason"])

    def test_page_record_range_must_be_fully_consumed(self):
        data, layout, _ = setup_image()
        changed_layout = copy.deepcopy(layout)
        changed_layout["fixups"]["page_ranges"][0][1] += 1
        result = decoder.decode(data, changed_layout)
        self.assertEqual(result["status"], "MALFORMED_FIXUP_STREAM")

    def test_input_size_limit_is_enforced(self):
        data, layout, _ = setup_image()
        result = decoder.decode(data, layout, max_input_size=len(data) - 1)
        self.assertEqual(result["status"], "MALFORMED_FIXUP_STREAM")
        self.assertIn("size limit", result["errors"][0])

    def test_non_le_or_invalid_load_plan_is_not_decoded(self):
        result = decoder.decode(b"x", {"status": "MALFORMED_LAYOUT"})
        self.assertEqual(result["status"], "UNSUPPORTED_IMAGE_LAYOUT")

    def test_internal_target_object_must_exist_before_relocation(self):
        data, layout, analysis = setup_image()
        changed = edit_record(data, analysis, 0, 4, b"\x03")
        decoded = decoder.decode(changed, layout)
        decoded["records"][0]["supported_for_relocation"] = True
        self.assertEqual(decoded["status"], "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES")
        with self.assertRaisesRegex(RelocationError, "invalid target object"):
            plan_relocations(decoded, layout, PLACEMENT_A)

    def test_target_offset_must_fit_target_object(self):
        data, layout, analysis = setup_image()
        changed = edit_record(data, analysis, 0, 5, (8193).to_bytes(4, "little"))
        decoded = decoder.decode(changed, layout)
        decoded["records"][0]["supported_for_relocation"] = True
        with self.assertRaisesRegex(RelocationError, "target offset"):
            plan_relocations(decoded, layout, PLACEMENT_A)

    def test_target_address_overflow_rejected(self):
        _, layout, analysis = setup_image()
        changed = copy.deepcopy(analysis)
        changed["records"] = [changed["records"][2]]
        changed["records"][0]["source_offsets"] = [0x20]
        changed["records"][0]["additive_value"] = 0xFFFF_FFFF
        with self.assertRaisesRegex(RelocationError, "overflows 32 bits"):
            plan_relocations(changed, layout, {1: 0x10000, 2: 0xFFFF_E000})

    def test_output_width_overflow_rejected(self):
        _, layout, analysis = setup_image()
        altered = copy.deepcopy(layout)
        altered["objects"][1]["virtual_size"] = 0x10000
        rows = copy.deepcopy(analysis)
        row = rows["records"][1]
        row["target_offset"] = 0xFFFF
        row["additive_value"] = 2
        row["supported_for_relocation"] = True
        rows["status"] = "DECODE_COMPLETE"
        rows["records"] = [row]
        with self.assertRaisesRegex(RelocationError, "does not fit 16 bits"):
            plan_relocations(rows, altered, PLACEMENT_A)

    def test_page_crossing_pair_is_decoded_but_not_relocated(self):
        _, layout, analysis = setup_image()
        pair = analysis["records"][3]
        self.assertFalse(pair["supported_for_relocation"])
        self.assertIn("cross-page relocation is outside the experimental application subset",
                      pair["unsupported_features"])
        with self.assertRaisesRegex(RelocationError, "unsupported"):
            plan_relocations(analysis, layout, PLACEMENT_A, {3})

    def test_page_boundary_operation_cap_is_enforced(self):
        _, layout, analysis = setup_image()
        original = relocation.MAX_PAGE_BOUNDARY_OPERATIONS
        relocation.MAX_PAGE_BOUNDARY_OPERATIONS = 0
        try:
            with self.assertRaisesRegex(RelocationError, "page-boundary operation count"):
                plan_relocations(analysis, layout, PLACEMENT_A, {3})
        finally:
            relocation.MAX_PAGE_BOUNDARY_OPERATIONS = original

    def test_invalid_and_out_of_object_source_ranges_rejected(self):
        _, layout, analysis = setup_image()
        changed = copy.deepcopy(analysis)
        changed["records"] = [changed["records"][0]]
        changed["records"][0]["source_offsets"] = [-1]
        changed["records"][0]["supported_for_relocation"] = True
        with self.assertRaisesRegex(RelocationError, "exceeds object"):
            plan_relocations(changed, layout, PLACEMENT_A)
        changed = copy.deepcopy(analysis)
        changed["records"] = [changed["records"][0]]
        changed["records"][0]["source_object_page_offset"] = 0x1FFF
        changed["records"][0]["source_offsets"] = [0]
        changed["records"][0]["supported_for_relocation"] = True
        with self.assertRaisesRegex(RelocationError, "exceeds object"):
            plan_relocations(changed, layout, PLACEMENT_A)

    def test_selector_source_is_classified_as_unsupported(self):
        data = build_specimen(selector_first=True)
        layout = le_image_layout.build_load_plan(data, "gui16-selector.le")
        result = decoder.decode(data, layout)
        self.assertEqual(result["status"], "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES")
        self.assertEqual(result["records"][0]["source_type"], "selector16")
        self.assertEqual(result["records"][0]["record_length"], 5)
        self.assertIsNone(result["records"][0]["target_offset"])
        self.assertEqual(result["records"][1]["record_file_offset"],
                         result["records"][0]["record_file_offset"] + 5)
        self.assertFalse(result["records"][0]["supported_for_relocation"])

    def test_truncated_selector_target_object_stops_at_exact_boundary(self):
        data = build_specimen(selector_first=True)
        layout = le_image_layout.build_load_plan(data, "gui16-selector.le")
        changed_layout = copy.deepcopy(layout)
        start, _ = changed_layout["fixups"]["page_ranges"][0]
        changed_layout["fixups"]["page_ranges"][0] = [start, start + 4]
        result = decoder.decode(data, changed_layout)
        self.assertEqual(result["status"], "MALFORMED_FIXUP_STREAM")
        self.assertEqual(result["errors"][0]["record_file_offset"],
                         layout["fixups"]["record_table_file_offset"] + start)
        self.assertIn("truncated internal target object", result["errors"][0]["reason"])

    def test_overlapping_and_duplicate_relocations_are_rejected(self):
        _, layout, analysis = setup_image()
        changed = copy.deepcopy(analysis)
        changed["records"][1]["supported_for_relocation"] = True
        changed["records"] = [changed["records"][0], changed["records"][2]]
        changed["records"][1]["source_offsets"] = [0x101]  # partial overlap with record 0
        changed["records"][1]["source_object_page_offset"] = 0
        changed["records"][1]["source_object"] = 1
        with self.assertRaisesRegex(RelocationError, "overlapping/conflicting"):
            plan_relocations(changed, layout, PLACEMENT_A, {0, 2})
        changed["records"][1]["source_offsets"] = [0x100]  # duplicate span, not a page split
        with self.assertRaisesRegex(RelocationError, "overlapping/conflicting"):
            plan_relocations(changed, layout, PLACEMENT_A, {0, 2})

    def test_all_or_nothing_plan_rejects_unsupported_subset(self):
        _, layout, analysis = setup_image()
        altered = copy.deepcopy(analysis)
        altered["records"][0]["supported_for_relocation"] = False
        with self.assertRaisesRegex(RelocationError, "unsupported"):
            plan_relocations(altered, layout, PLACEMENT_A)

    def test_independent_values_match_literal_bytes_under_two_placements(self):
        data, layout, analysis = setup_image()
        first = run_synthetic(data, layout, analysis, PLACEMENT_A, {0, 2})
        second = run_synthetic(data, layout, analysis, PLACEMENT_B, {0, 2})
        by_site_a = {(w["object"], w["offset"]): w["expected_hex"] for w in first["writes"]}
        by_site_b = {(w["object"], w["offset"]): w["expected_hex"] for w in second["writes"]}
        self.assertEqual(by_site_a[(1, 0x100)], "34120200")
        self.assertEqual(by_site_a[(1, 0x20)], "40000100")
        self.assertNotIn((1, 0x200), by_site_a)
        self.assertNotIn((1, 4094), by_site_a)
        self.assertEqual(by_site_b[(1, 0x100)], "34120500")
        self.assertEqual(by_site_b[(1, 0x20)], "40000300")
        self.assertNotIn((1, 0x200), by_site_b)
        self.assertNotIn((1, 4094), by_site_b)
        self.assertTrue(first["all_rows_independently_verified"])
        self.assertTrue(first["untouched_bytes_unchanged"])
        self.assertEqual(first["input_sha256_before"], first["input_sha256_after"])

    def test_output_buffer_limit_is_enforced_before_allocation(self):
        data, layout, _ = setup_image()
        altered = copy.deepcopy(layout)
        altered["objects"][0]["virtual_size"] = 8 * 1024 * 1024
        altered["objects"][1]["virtual_size"] = 1
        with self.assertRaisesRegex(RelocationError, "output allocation"):
            apply_relocations(data, altered, [])

    def test_record_count_cap_stops_page_without_resynchronizing(self):
        data, layout, _ = setup_image()
        original = decoder.MAX_RECORDS
        decoder.MAX_RECORDS = 2
        try:
            result = decoder.decode(data, layout)
        finally:
            decoder.MAX_RECORDS = original
        self.assertEqual(result["status"], "MALFORMED_FIXUP_STREAM")
        self.assertIn("record count exceeds", result["errors"][-1]["reason"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
