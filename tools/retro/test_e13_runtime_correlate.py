#!/usr/bin/env python3
"""Synthetic bounds and relocation tests for E13's read-only correlator."""
from __future__ import annotations

import unittest
import json
from pathlib import Path

from e13_runtime_correlate import CorrelationError, correlate


def fixture():
    layout = {
        "input_sha256": "0" * 64,
        "objects": [
            {"number": 1, "preferred_base": 0x1000, "virtual_size": 16},
            {"number": 2, "preferred_base": 0x2000, "virtual_size": 16},
        ],
    }
    records = [{"record": 7, "source_object": 1, "target_object": 2,
                "target_offset": 3, "logical_page": 1, "source_type": 7}]
    plan = [{"record": 7, "source_offset": 4, "width": 4,
             "expected_hex": "03200000"}]
    mapping = {
        "execution_state": {"cs": "0x10"},
        "capture_segment": {"selector": "0x10", "base": "0x0", "limit": "0xffffffff"},
        "objects": [
            {"object": 1, "linear_base": "0x10000", "virtual_size": "0x10", "evidence": "synthetic"},
            {"object": 2, "linear_base": "0x20000", "virtual_size": "0x10", "evidence": "synthetic"},
        ],
    }
    samples = {
        "_unrelocated": {1: bytearray(b"abcdefgh12345678"), 2: bytearray(b"0123456789abcdef")},
        "_preferred": {1: bytearray(b"abcdefgh12345678"), 2: bytearray(b"0123456789abcdef")},
        "samples": [
            {"sample_id": "bytes", "object": 1, "object_offset": 0,
             "runtime_address": "0x10000", "selector": "0x10", "selector_offset": "0x10000",
             "actual_bytes_hex": "61626364", "kind": "object_bytes", "expected_image": "unrelocated",
             "category": "synthetic", "evidence": "fixture"},
            {"sample_id": "rebased", "object": 1, "object_offset": 4,
             "runtime_address": "0x10004", "selector": "0x10", "selector_offset": "0x10004",
             "actual_bytes_hex": "03000200", "kind": "relocation", "record": 7,
             "category": "synthetic", "evidence": "fixture"},
        ],
    }
    return layout, records, plan, mapping, samples


class CorrelationTests(unittest.TestCase):
    def test_committed_evidence_json_and_sample_bounds(self):
        root = Path(__file__).resolve().parents[2]
        evidence = root / "docs/retro/evidence/e13-runtime-image"
        mapping = json.loads((evidence / "runtime-object-mapping.json").read_text(encoding="utf-8"))
        samples = json.loads((evidence / "runtime-memory-samples.json").read_text(encoding="utf-8"))
        result = json.loads((evidence / "correlation-results.json").read_text(encoding="utf-8"))
        env = json.loads((evidence / "environment.json").read_text(encoding="utf-8"))
        self.assertEqual(mapping["source_e12_commit"], "260eb57bc4bda9b4940765aa8046675e2ec17ce1")
        self.assertEqual(len(samples["samples"]), 13)
        for sample in samples["samples"]:
            raw = bytes.fromhex(sample["actual_bytes_hex"])
            self.assertGreater(len(raw), 0)
            self.assertLessEqual(len(raw), 64)
        self.assertEqual((result["result"], result["sample_count"], result["matches"], result["mismatches"]),
                         ("PARTIAL", 13, 10, 3))
        self.assertEqual(env["emulator"]["version"], "2026.10.01")

    def test_valid_mapping_and_runtime_base_relocation(self):
        result = correlate(*fixture())
        self.assertEqual(result["result"], "PASS")
        self.assertEqual(result["matches"], 2)
        self.assertEqual(result["comparisons"][1]["runtime_expected_bytes_hex"], "03000200")

    def test_invalid_selector_rejected(self):
        args = fixture()
        args[4]["samples"][0]["selector"] = "0x18"
        with self.assertRaisesRegex(CorrelationError, "selector does not match"):
            correlate(*args)

    def test_address_outside_object_mapping_rejected(self):
        args = fixture()
        args[4]["samples"][0]["runtime_address"] = "0x10010"
        args[4]["samples"][0]["selector_offset"] = "0x10010"
        with self.assertRaisesRegex(CorrelationError, "does not map to declared object"):
            correlate(*args)

    def test_sample_crossing_object_end_rejected(self):
        args = fixture()
        args[4]["samples"][0].update(object_offset=14, runtime_address="0x1000e",
                                     selector_offset="0x1000e", actual_bytes_hex="61626364")
        with self.assertRaisesRegex(CorrelationError, "outside object"):
            correlate(*args)

    def test_byte_mismatch_is_reported_as_partial(self):
        args = fixture()
        args[4]["samples"][0]["actual_bytes_hex"] = "ffffffff"
        result = correlate(*args)
        self.assertEqual(result["result"], "PARTIAL")
        self.assertEqual(result["comparisons"][0]["result"], "mismatch")

    def test_rejects_32_bit_address_wrap(self):
        args = fixture()
        args[4]["samples"][0].update(runtime_address="0xfffffffe", selector_offset="0xfffffffe")
        with self.assertRaisesRegex(CorrelationError, "outside 32-bit address space"):
            correlate(*args)

    def test_duplicate_sample_ids_rejected(self):
        args = fixture()
        args[4]["samples"][1]["sample_id"] = "bytes"
        with self.assertRaisesRegex(CorrelationError, "duplicate sample id"):
            correlate(*args)


if __name__ == "__main__":
    unittest.main(verbosity=2)
