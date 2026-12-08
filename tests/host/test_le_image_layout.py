from __future__ import annotations

import struct
import unittest
from pathlib import Path

import le_image_layout as le
from fixtures.generate_le_specimen import build_specimen

FIXTURE = Path(__file__).resolve().parents[2] / "tools/fixtures" / "gui15_le_two_object.bin"
H = 64
LE = H
OBJ = LE + 0xC4
MAP = LE + 0xF4
FIXPAGE = LE + 0x100
FIXREC = LE + 0x110


def plan(data: bytes, max_size: int = 64 * 1024 * 1024) -> dict:
    return le.build_load_plan(data, "fixture.le", max_size)


def put32(buf: bytearray, offset: int, value: int) -> None:
    struct.pack_into("<I", buf, offset, value)


def set_page_entry(buf: bytearray, index: int, page_number: int, kind: int) -> None:
    buf[MAP + index * 4: MAP + index * 4 + 4] = page_number.to_bytes(3, "big") + bytes([kind])


class LeImageLayoutTests(unittest.TestCase):
    def test_valid_single_object(self):
        result = plan(build_specimen(single_object=True))
        self.assertEqual(result["status"], "VALID_SUPPORTED_LAYOUT")
        self.assertEqual(len(result["objects"]), 1)
        self.assertEqual(result["entry"]["declared_linear_address"], 0x10100)

    def test_valid_two_object_sparse_address_layout_partial_page_and_zero_fill(self):
        result = plan(FIXTURE.read_bytes())
        self.assertEqual(result["status"], "VALID_SUPPORTED_LAYOUT")
        self.assertEqual([o["declared_linear_range"] for o in result["objects"]],
                         [[0x10000, 0x11100], [0x12000, 0x14000]])
        self.assertEqual(result["stack"]["declared_linear_address"], 0x14000)
        self.assertTrue(result["stack"]["one_past_object_end"])
        self.assertEqual(result["totals"]["file_backed_bytes"], 4096 + 256)
        self.assertEqual(result["totals"]["uninitialized_zero_fill_bytes"], 8192)
        self.assertEqual(result["page_mappings"][1]["file_backed_range"], [0x1200, 0x1300])

    def test_page_map_can_mark_iterated_page_as_unsupported(self):
        buf = bytearray(build_specimen())
        set_page_entry(buf, 2, 0, 1)
        result = plan(bytes(buf))
        self.assertEqual(result["status"], "VALID_WITH_UNSUPPORTED_FEATURES")
        self.assertTrue(any("iterated-page" in x for x in result["unsupported_features"]))
        self.assertFalse(next(m for m in result["page_mappings"] if m.get("page_type") == 1)["loadable_by_supported_subset"])

    def test_non_le_input_is_unsupported_not_malformed(self):
        result = plan(b"not an executable")
        self.assertEqual(result["status"], "UNSUPPORTED_FORMAT")

    def test_truncated_header_and_tables_rejected(self):
        valid = build_specimen()
        for changed in (valid[:100], valid[:MAP + 8], valid[:OBJ + 47]):
            with self.subTest(length=len(changed)):
                self.assertEqual(plan(changed)["status"], "MALFORMED_LAYOUT")

    def test_invalid_object_page_range_rejected(self):
        buf = bytearray(build_specimen())
        put32(buf, OBJ + 12, 0xFFFFFFFF)
        self.assertEqual(plan(bytes(buf))["status"], "MALFORMED_LAYOUT")

    def test_out_of_range_file_page_reference_rejected(self):
        buf = bytearray(build_specimen())
        set_page_entry(buf, 0, 4, 0)
        self.assertEqual(plan(bytes(buf))["status"], "MALFORMED_LAYOUT")

    def test_sparse_physical_file_page_numbers_are_unsupported(self):
        buf = bytearray(build_specimen())
        buf[0x1200:0x1200] = b"U" * 4096  # unreferenced physical page 2
        set_page_entry(buf, 1, 3, 0)
        result = plan(bytes(buf))
        self.assertEqual(result["status"], "VALID_WITH_UNSUPPORTED_FEATURES")
        self.assertFalse(result["page_mappings"][1]["loadable_by_supported_subset"])

    def test_invalid_entry_object_and_offset_rejected(self):
        for off, value in ((LE + 0x18, 3), (LE + 0x1C, 0x1100)):
            with self.subTest(offset=off):
                buf = bytearray(build_specimen()); put32(buf, off, value)
                self.assertEqual(plan(bytes(buf))["status"], "MALFORMED_LAYOUT")

    def test_invalid_stack_object_and_offset_rejected(self):
        for off, value in ((LE + 0x20, 3), (LE + 0x24, 0x2001)):
            with self.subTest(offset=off):
                buf = bytearray(build_specimen()); put32(buf, off, value)
                self.assertEqual(plan(bytes(buf))["status"], "MALFORMED_LAYOUT")

    def test_fixup_page_offsets_must_start_at_zero(self):
        buf = bytearray(build_specimen()); put32(buf, FIXPAGE, 1)
        self.assertEqual(plan(bytes(buf))["status"], "MALFORMED_LAYOUT")

    def test_fixup_page_offsets_must_be_monotone(self):
        buf = bytearray(build_specimen()); put32(buf, FIXPAGE + 4, 2); put32(buf, FIXPAGE + 8, 1)
        self.assertEqual(plan(bytes(buf))["status"], "MALFORMED_LAYOUT")

    def test_fixup_section_must_contain_offset_table(self):
        buf = bytearray(build_specimen()); put32(buf, LE + 0x30, 8)
        self.assertEqual(plan(bytes(buf))["status"], "MALFORMED_LAYOUT")

    def test_over_limit_and_overflow_virtual_sizes_rejected_before_mapping(self):
        for base, size in ((0x10000, 64 * 1024 * 1024 + 1), (0xFFFFFFF0, 0x1100)):
            with self.subTest(base=base, size=size):
                buf = bytearray(build_specimen()); put32(buf, OBJ + 4, base); put32(buf, OBJ, size)
                result = plan(bytes(buf))
                self.assertEqual(result["status"], "MALFORMED_LAYOUT")
                self.assertEqual(result["page_mappings"], [])

    def test_overlapping_objects_are_explicitly_unsupported(self):
        buf = bytearray(build_specimen()); put32(buf, OBJ + 24 + 4, 0x10800)
        result = plan(bytes(buf))
        self.assertEqual(result["status"], "VALID_WITH_UNSUPPORTED_FEATURES")
        self.assertTrue(any("overlap" in x for x in result["unsupported_features"]))

    def test_input_limit_is_enforced(self):
        result = le.build_load_plan(build_specimen(), "fixture.le", max_input_size=128)
        self.assertEqual(result["status"], "MALFORMED_LAYOUT")
        self.assertIn("size limit", result["errors"][0])

    def test_nonempty_fixups_are_reported_without_application(self):
        buf = bytearray(build_specimen())
        # One opaque record byte in logical page one; offsets remain monotone and bounded.
        buf[FIXREC] = 0xFF
        put32(buf, LE + 0x30, 17)
        put32(buf, FIXPAGE + 4, 1); put32(buf, FIXPAGE + 8, 1); put32(buf, FIXPAGE + 12, 1)
        result = plan(bytes(buf))
        self.assertEqual(result["status"], "VALID_WITH_UNSUPPORTED_FEATURES")
        self.assertTrue(result["fixups"]["metadata_validated"])
        self.assertFalse(result["fixups"]["records_semantically_decoded"])
        self.assertFalse(result["fixups"]["relocations_applied"])


if __name__ == "__main__":
    unittest.main()
