"""Negative controls for the M-01 host-side evidence validator."""
from pathlib import Path
import sys
import unittest

SCRIPT_DIR = Path(__file__).resolve().parents[1] / "scripts"
sys.path.insert(0, str(SCRIPT_DIR))
import run_qemu  # noqa: E402


class EvidenceValidatorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.serial = (Path(__file__).resolve().parents[1] / "tests/fixtures/m01-g4-run.txt").read_text()

    def rejects(self, serial: str, exit_code: int = 33, timed_out: bool = False) -> None:
        self.assertFalse(run_qemu.validate_output(serial, exit_code, timed_out)["pass"])

    def test_real_qemu_capture_passes(self) -> None:
        self.assertTrue(run_qemu.validate_output(self.serial, 33, False)["pass"])

    def test_missing_boot_marker_fails(self) -> None:
        self.rejects(self.serial.replace("M01|BOOT|START", "", 1))

    def test_missing_isolation_probe_fails(self) -> None:
        self.rejects(self.serial.replace("M01|TEST|06|A4|CROSS_WRITE|DENIED|PASS", "", 1))

    def test_wrong_debug_exit_fails(self) -> None:
        self.rejects(self.serial, exit_code=0)

    def test_duplicate_success_marker_fails(self) -> None:
        self.rejects(self.serial + "\nM01|BOOT|PASS\n")

    def test_fabricated_pass_text_fails(self) -> None:
        self.rejects("M01|BOOT|PASS\n")

    def test_unexpected_exception_fails(self) -> None:
        bad = self.serial.replace("M01|BOOT|PASS", "M01|EXCEPTION|FAIL|UNEXPECTED\r\nM01|BOOT|PASS", 1)
        self.rejects(bad)

    def test_unexpected_panic_fails(self) -> None:
        self.rejects(self.serial + "M01|BOOT|FAIL|panic\n")

    def test_premature_completion_fails(self) -> None:
        self.rejects(self.serial.replace("M01|BOOT|PASS", "", 1))

    def test_timeout_fails(self) -> None:
        self.rejects(self.serial, timed_out=True)

    def test_wrong_fault_address_fails(self) -> None:
        bad = self.serial.replace("M01|FAULT|CR2|0000008002003000", "M01|FAULT|CR2|0000008002004000", 1)
        self.rejects(bad)

    def test_wrong_fault_error_code_fails(self) -> None:
        bad = self.serial.replace("M01|FAULT|ERROR|0000000000000004", "M01|FAULT|ERROR|0000000000000000", 1)
        self.rejects(bad)

    def test_wrong_faulting_cpl_fails(self) -> None:
        bad = self.serial.replace("M01|FAULT|CPL|0000000000000003", "M01|FAULT|CPL|0000000000000000", 1)
        self.rejects(bad)

    def test_duplicate_private_frame_fails(self) -> None:
        frame_a = "M01|USER|A|DATA_FRAME|0000000000100000"
        frame_b = "M01|USER|B|DATA_FRAME|0000000000200000"
        bad = self.serial.replace(frame_b, frame_b.replace("0000000000200000", "0000000000100000"), 1)
        # Values come from the actual capture; replace by matching its A/B frame lines if different.
        if frame_a not in self.serial:
            import re
            a = re.search(r"^M01\|USER\|A\|DATA_FRAME\|([0-9a-f]{16})$", self.serial, re.M).group(1)
            b = re.search(r"^M01\|USER\|B\|DATA_FRAME\|([0-9a-f]{16})$", self.serial, re.M).group(1)
            bad = self.serial.replace(f"M01|USER|B|DATA_FRAME|{b}", f"M01|USER|B|DATA_FRAME|{a}", 1)
        self.rejects(bad)

    def test_missing_peer_continuation_after_fault_fails(self) -> None:
        self.rejects(self.serial.replace("M01|USER|COMPLETION|TEST_ID|0000000000000002\n", "", 1))

    def test_missing_reverse_peer_continuation_fails(self) -> None:
        self.rejects(self.serial.replace("M01|USER|COMPLETION|TEST_ID|0000000000000001\n", "", 1))

    def test_reordered_isolation_results_fail(self) -> None:
        first = "M01|TEST|05|A3|CROSS_READ|DENIED|PASS"
        second = "M01|TEST|02|B1|PRIVATE_READ|ALLOWED|PASS"
        bad = self.serial.replace(first, "TEMP", 1).replace(second, first, 1).replace("TEMP", second, 1)
        self.rejects(bad)


if __name__ == "__main__":
    unittest.main()
