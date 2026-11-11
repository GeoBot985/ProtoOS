#!/usr/bin/env python3
"""Strict acceptance-validator controls; no QEMU process is started."""
from __future__ import annotations

import unittest

from verify_r2_qemu import expected_markers, validate_output


class R2ValidatorTests(unittest.TestCase):
    def setUp(self) -> None:
        self.mode = "r2-positive"
        markers = expected_markers(self.mode)
        markers[markers.index("R2|G1|EIP|")] = "R2|G1|EIP|0000000040001030"
        markers[markers.index("R2|G1|RFLAGS|")] = "R2|G1|RFLAGS|0000000000000002"
        self.output = "\n".join(markers) + "\n"

    def test_accepts_exact_ordered_evidence(self) -> None:
        self.assertTrue(validate_output(self.mode, self.output, 33, False)["pass"])

    def test_rejects_missing_marker(self) -> None:
        self.assertFalse(validate_output(self.mode, self.output.replace("R2|G1|CS|000000000000003b\n", ""), 33, False)["pass"])

    def test_rejects_duplicate_marker(self) -> None:
        self.assertFalse(validate_output(self.mode, self.output + "R2|MODE|PASS\n", 33, False)["pass"])

    def test_rejects_out_of_order_markers(self) -> None:
        lines = self.output.splitlines()
        cs_index = lines.index("R2|G1|CS|000000000000003b")
        result_index = lines.index("R2|G1|RESULT|0000000014599ee3")
        lines[cs_index], lines[result_index] = lines[result_index], lines[cs_index]
        self.assertFalse(validate_output(self.mode, "\n".join(lines), 33, False)["pass"])

    def test_rejects_forged_exit_status(self) -> None:
        self.assertFalse(validate_output(self.mode, self.output, 0, False)["pass"])

    def test_fault_requires_matching_cr2_and_supervisor_alias(self) -> None:
        mode = "r2-fault-read"
        # Reassemble required markers in canonical order; the target/CR2 fields
        # are intentionally compared independently of marker ordering.
        good_lines = expected_markers(mode)
        target_index = good_lines.index("R2|G2|TARGET|SUPERVISOR-ALIAS|")
        good_lines[target_index] = "R2|G2|TARGET|SUPERVISOR-ALIAS|0000000000100000"
        good_lines[good_lines.index("R2|G2|FAULT|CR2|")] = "R2|G2|FAULT|CR2|0000000000100000"
        self.assertTrue(validate_output(mode, "\n".join(good_lines), 33, False)["pass"])
        bad_lines = list(good_lines)
        cr2_index = next(i for i, line in enumerate(bad_lines) if line.startswith("R2|G2|FAULT|CR2|"))
        bad_lines[cr2_index] = "R2|G2|FAULT|CR2|0000000000100001"
        self.assertFalse(validate_output(mode, "\n".join(bad_lines), 33, False)["pass"])

    def rejection_output(self, mode: str) -> str:
        values = {
            "R2|CPU|POST-CS|": "0000000000000008",
            "R2|CPU|POST-DS|": "0000000000000010",
            "R2|CPU|POST-ES|": "0000000000000010",
            "R2|CPU|POST-SS|": "0000000000000010",
            "R2|CPU|POST-RFLAGS|": "0000000000000202",
            "R2|CPU|POST-CR0|": "0000000080010033",
            "R2|CPU|POST-EFER|": "0000000000000500",
            "R2|CPU|POST-CR3|": "0000000000001000",
        }
        lines = []
        for marker in expected_markers(mode):
            prefix = next((field for field in values if marker == field), None)
            lines.append(marker + values[prefix] if prefix else marker)
        return "\n".join(lines)

    def test_rejected_entry_requires_observed_kernel_state(self) -> None:
        for mode in ("r2-invalid-selector", "r2-invalid-entry"):
            with self.subTest(mode=mode):
                output = self.rejection_output(mode)
                self.assertTrue(validate_output(mode, output, 33, False)["pass"])
                self.assertNotIn("R2|CPU|RESTORED|PASS", expected_markers(mode))

    def test_rejected_entry_rejects_zero_initialized_flags(self) -> None:
        output = self.rejection_output("r2-invalid-entry")
        output = output.replace("R2|CPU|POST-RFLAGS|0000000000000202", "R2|CPU|POST-RFLAGS|0000000000000000")
        self.assertFalse(validate_output("r2-invalid-entry", output, 33, False)["pass"])

    def test_rejected_entry_cannot_claim_transition_restoration(self) -> None:
        output = self.rejection_output("r2-invalid-entry")
        output = output.replace("R2|CPU|REJECTED-STATE|PASS", "R2|CPU|REJECTED-STATE|PASS\nR2|CPU|RESTORED|PASS")
        self.assertFalse(validate_output("r2-invalid-entry", output, 33, False)["pass"])

    def test_rejected_entry_requires_each_cpu_state_field_once(self) -> None:
        output = self.rejection_output("r2-invalid-selector")
        output = output.replace("R2|CPU|POST-CR3|0000000000001000\n", "")
        self.assertFalse(validate_output("r2-invalid-selector", output, 33, False)["pass"])


if __name__ == "__main__":
    unittest.main()
