#!/usr/bin/env python3
"""Focused synthetic safety tests for the host-only E12 planner."""
from __future__ import annotations

import unittest

from e12_le_relocate import RelocationError, apply_plan, decode_records, plan_patches


def obj(n=1, size=8192, base=0x10000):
    return {"number": n, "virtual_size": size, "preferred_base": base}


def rec(**kw):
    row = {"record": 0, "logical_page": 1, "source_type": 7,
           "source_object": 1, "source_page_object_offset": 0,
           "source_page_bytes": 4096, "source_offset_signed": 16,
           "target_object": 1, "target_offset": 32}
    row.update(kw)
    return row


class RelocationTests(unittest.TestCase):
    def test_invalid_source_object(self):
        with self.assertRaisesRegex(RelocationError, "invalid source object"):
            plan_patches([rec(source_object=9)], [obj()])

    def test_invalid_target_object(self):
        with self.assertRaisesRegex(RelocationError, "invalid target object"):
            plan_patches([rec(target_object=9)], [obj()])

    def test_negative_effective_source(self):
        with self.assertRaisesRegex(RelocationError, "negative effective"):
            plan_patches([rec(source_offset_signed=-1)], [obj()])

    def test_patch_past_object_end(self):
        with self.assertRaisesRegex(RelocationError, "exceeds source object"):
            plan_patches([rec(source_page_object_offset=8190, source_offset_signed=0)], [obj()])

    def test_truncated_fixup_record_rejected(self):
        # One page, record table says six bytes, but offset32 internal needs 7.
        data = bytearray(14)
        data[:8] = bytes((0, 0, 0, 0, 0, 0, 0, 0))
        data[4:8] = (6).to_bytes(4, "little")
        data[8:14] = bytes((7, 0, 0, 0, 1, 0))
        layout = {"mz": {"embedded_le_header_file_offset": 0},
                  "header": {"num_pages": 1, "fixpage_off": 0, "fixrec_off": 8,
                             "fixup_size": 14},
                  "page_map": [{"logical_page": 1, "object_number": 1,
                                "object_offset": 0, "logical_bytes": 4096}]}
        with self.assertRaisesRegex(RelocationError, "truncated/out-of-range target object offset"):
            decode_records(bytes(data), layout)

    def test_cross_page_signed_duplicate_pair(self):
        a = rec(record=0, logical_page=1, source_page_object_offset=0,
                source_offset_signed=4094, target_object=2, target_offset=10)
        b = rec(record=1, logical_page=2, source_page_object_offset=4096,
                source_offset_signed=-2, target_object=2, target_offset=10)
        plan = plan_patches([a, b], [obj(), obj(2, 100, 0x20000)])
        self.assertEqual([p["source_offset"] for p in plan], [4094, 4094])
        applied = apply_plan({1: bytearray(8192), 2: bytearray(100)}, plan)
        self.assertEqual(applied[1][4094:4098], (0x2000a).to_bytes(4, "little"))

    def test_unsupported_source_encoding_rejected(self):
        with self.assertRaisesRegex(RelocationError, "unsupported source type"):
            plan_patches([rec(source_type=6)], [obj()])

    def test_conflicting_overlap_rejected(self):
        a = rec(record=0, source_offset_signed=100)
        b = rec(record=1, source_offset_signed=102, target_offset=40)
        with self.assertRaisesRegex(RelocationError, "overlapping relocation"):
            plan_patches([a, b], [obj()])

    def test_offset16_overflow_rejected(self):
        row = rec(source_type=5, target_object=2, target_offset=0x10000)
        with self.assertRaisesRegex(RelocationError, "does not fit 16 bits"):
            plan_patches([row], [obj(), obj(2, 0x11000, 0x100000)])

    def test_final_legal_destination_range(self):
        row = rec(source_page_object_offset=0, source_offset_signed=4, target_offset=4)
        row["source_page_bytes"] = 8
        planned = plan_patches([row], [obj(size=8)])
        applied = apply_plan({1: bytearray(8)}, planned)
        self.assertEqual(applied[1][4:8], (0x10004).to_bytes(4, "little"))

    def test_one_past_target_offset_is_encoded_without_dereference(self):
        row = rec(target_object=2, target_offset=25)
        target = obj(2, 25, 0x60000)
        planned = plan_patches([row], [obj(), target])
        self.assertEqual(planned[0]["value"], 0x60019)

    def test_late_invalid_record_leaves_original_buffers_unchanged(self):
        original = {1: bytearray(b"\xaa" * 16)}
        snapshot = bytes(original[1])
        rows = [rec(record=0, source_offset_signed=2),
                rec(record=1, source_offset_signed=12, target_offset=0x10000)]
        with self.assertRaises(RelocationError):
            plan_patches(rows, [obj(size=16)])
        self.assertEqual(bytes(original[1]), snapshot)


if __name__ == "__main__":
    unittest.main(verbosity=2)
