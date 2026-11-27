#!/usr/bin/env python3
"""Synthetic E14 tests: format decode and independent OFFSET16 hypotheses."""
from __future__ import annotations

import unittest

from e12_le_relocate import RelocationError
from e14_offset16 import decode_one_record, synthetic_hypotheses


class Offset16HypothesisTests(unittest.TestCase):
    def test_synthetic_internal_offset16_record_decodes(self):
        row = decode_one_record(bytes.fromhex("05000000020200"))
        self.assertEqual(row["source_type"], 5)
        self.assertEqual(row["source_object"], 1)
        self.assertEqual(row["target_object"], 2)
        self.assertEqual(row["target_offset"], 2)
        self.assertEqual(row["target_offset_width"], 2)

    def test_synthetic_record_truncation_rejected(self):
        with self.assertRaisesRegex(RelocationError, "truncated/out-of-range target object offset"):
            decode_one_record(bytes.fromhex("050000000202"))

    def test_independent_hypotheses_distinguished_by_nonzero_low_bases(self):
        rows = synthetic_hypotheses()
        self.assertEqual(len(rows), 4)
        self.assertEqual([r["record_stored_value_h1_object_relative"] for r in rows],
                         [2, 2, 2, 0x10])
        self.assertEqual([r["h2_low16_runtime_linear"] for r in rows],
                         [2, 0x1236, 0xE002, 0x0110])
        self.assertEqual(sum(r["h1_h2_distinguished"] for r in rows), 3)
        self.assertTrue(all(r["record_stored_value_h1_object_relative"] ==
                            r["independent_h1_expected"] for r in rows))
        self.assertTrue(all("NOT TESTED" in r["loader_execution"] for r in rows))


if __name__ == "__main__":
    unittest.main(verbosity=2)
