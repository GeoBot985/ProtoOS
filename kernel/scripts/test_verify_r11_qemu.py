#!/usr/bin/env python3
"""Host negative controls for R11 transcript acceptance rules."""
from __future__ import annotations

import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from verify_r11_qemu import markers_ok


def positive_log() -> str:
    markers = (
        "R11|START",
        "R11|LE|SUPPORTED-SUBSET|PASS",
        "R11|LE|LOADED|PASS",
        "R11|MAPPING|USER-RX-RW-NX|PASS",
        "R11|RELOCATIONS|PASS",
        "R11|USER|CS|0000003B",
        "R11|USER|DESCRIPTOR|COMPAT32|PASS",
        "R11|ADDRESS-SPACE|CR3|0000000001055000",
        "R11|USER|ENTER",
        "R11|TRAP|CPL|3",
        "R11|TRAP|CR3|0000000001055000",
        "R11|TRAP|COMPLETION|CPL3|PASS",
        "R11|RESULT|VALUE|000000000000002a",
        "R11|DATA|RESULT|PASS",
        "R11|ISOLATION|KERNEL-SENTINEL|INTACT|PASS",
        "R11|KERNEL|CONTINUATION|PASS",
        "R11|CLEANUP|NO-LEAK|PASS",
        "R11|RESULT|PASS",
    )
    return "\n".join(markers)


class R11TranscriptTests(unittest.TestCase):
    def result(self, text: str, exit_code: int = 33, timed_out: bool = False) -> dict:
        return {"serial_text": text, "exit_code": exit_code, "timed_out": timed_out}

    def test_positive_exact_order_passes(self) -> None:
        ok, reasons = markers_ok("positive", self.result(positive_log()), None)
        self.assertTrue(ok, reasons)

    def test_duplicate_required_marker_fails(self) -> None:
        text = positive_log() + "\nR11|TRAP|CPL|3"
        ok, _ = markers_ok("positive", self.result(text), None)
        self.assertFalse(ok)

    def test_mismatched_or_missing_trap_cr3_fails(self) -> None:
        text = positive_log().replace("R11|TRAP|CR3|0000000001055000", "R11|TRAP|CR3|0000000001056000")
        self.assertFalse(markers_ok("positive", self.result(text), None)[0])
        text = positive_log().replace("R11|TRAP|CR3|0000000001055000\n", "")
        self.assertFalse(markers_ok("positive", self.result(text), None)[0])

    def test_missing_kernel_continuation_fails(self) -> None:
        text = positive_log().replace("R11|KERNEL|CONTINUATION|PASS\n", "")
        self.assertFalse(markers_ok("positive", self.result(text), None)[0])

    def fault_log(self) -> str:
        return "\n".join((
            "R11|START", "R11|LE|SUPPORTED-SUBSET|PASS", "R11|LE|LOADED|PASS",
            "R11|MAPPING|USER-RX-RW-NX|PASS", "R11|RELOCATIONS|PASS",
            "R11|ADDRESS-SPACE|CR3|0000000001055000", "R11|USER|ENTER",
            "R11|TRAP|CPL|3", "R11|TRAP|CR3|0000000001055000",
            "R11|FAULT|CR2|0000000040001000", "R11|FAULT|ERROR|0000000000000007",
            "R11|NEGATIVE|CODE-WRITE|CPL3-DENIED|PASS",
            "R11|ISOLATION|KERNEL-SENTINEL|INTACT|PASS",
            "R11|KERNEL|CONTINUATION|PASS", "R11|CLEANUP|NO-LEAK|PASS",
            "R11|RESULT|PASS",
        ))

    def test_expected_fault_with_exact_context_passes(self) -> None:
        self.assertTrue(markers_ok("code-page-write", self.result(self.fault_log()), None)[0])

    def test_fault_marker_duplicate_or_wrong_address_fails(self) -> None:
        self.assertFalse(markers_ok("code-page-write", self.result(self.fault_log() + "\nR11|FAULT|CR2|0000000040001000"), None)[0])
        wrong = self.fault_log().replace("R11|FAULT|CR2|0000000040001000", "R11|FAULT|CR2|0000000040002000")
        self.assertFalse(markers_ok("code-page-write", self.result(wrong), None)[0])

    def test_out_of_order_markers_fail(self) -> None:
        text = positive_log().replace("R11|RELOCATIONS|PASS\n", "")
        text = text.replace("R11|USER|ENTER\n", "R11|USER|ENTER\nR11|RELOCATIONS|PASS\n")
        ok, _ = markers_ok("positive", self.result(text), None)
        self.assertFalse(ok)

    def test_failure_marker_cannot_be_hidden_by_pass(self) -> None:
        ok, _ = markers_ok("positive", self.result(positive_log() + "\nR11|FAIL|UNEXPECTED"), None)
        self.assertFalse(ok)

    def test_timeout_and_wrong_exit_fail(self) -> None:
        text = positive_log()
        self.assertFalse(markers_ok("positive", self.result(text, timed_out=True), None)[0])
        self.assertFalse(markers_ok("positive", self.result(text, exit_code=35), None)[0])

    def test_parser_rejection_requires_exact_markers_and_no_entry(self) -> None:
        text = "\n".join(("R11|IMAGE|REJECTED", "R11|ERROR|ENTRY", "R11|REJECT|NO-ALLOCATION|PASS", "R11|RESULT|PASS"))
        self.assertTrue(markers_ok("invalid-entry", self.result(text), "ENTRY")[0])
        self.assertFalse(markers_ok("invalid-entry", self.result(text + "\nR11|USER|ENTER"), "ENTRY")[0])


if __name__ == "__main__":
    unittest.main(verbosity=2)
