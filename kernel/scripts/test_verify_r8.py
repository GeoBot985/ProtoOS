import unittest
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from verify_r8_qemu import EXPECTED_EXIT, validate


class VerifyR8Tests(unittest.TestCase):
    def test_positive_requires_exact_order_and_success_exit(self):
        text = "\n".join(("M01|TEST|SENTINELS|INTACT|PASS", "M02|BOOT|PASS", "R8|G0|PRIVATE-CPL3-MAP|PASS",
                           "R8|SERVICE|EXPERIMENTAL-CALL|PASS", "R8|APP|PRIVATE-MEMORY-READBACK|PASS",
                           "R8|APP|CONTROLLED-TERMINATION|PASS", "R8|KERNEL|CONTINUATION|PASS", "R8|MODE|PASS",
                           "R8|TRAP|CS|000000000000003b", "R8|TRAP|CPL|3", "R8|TRAP|VECTOR|0000000000000084",
                           "R8|TRAP|CS|000000000000003b", "R8|TRAP|CPL|3", "R8|TRAP|VECTOR|0000000000000084"))
        self.assertTrue(validate("r8-positive", text, EXPECTED_EXIT, False)["pass"])

    def test_positive_rejects_missing_or_duplicate_assertion(self):
        text = "M01|TEST|SENTINELS|INTACT|PASS\nM02|BOOT|PASS\nR8|G0|PRIVATE-CPL3-MAP|PASS\nR8|SERVICE|EXPERIMENTAL-CALL|PASS\nR8|APP|PRIVATE-MEMORY-READBACK|PASS\nR8|APP|CONTROLLED-TERMINATION|PASS\nR8|KERNEL|CONTINUATION|PASS\nR8|MODE|PASS\nR8|MODE|PASS\nR8|TRAP|CS|000000000000003b\nR8|TRAP|CPL|3\nR8|TRAP|VECTOR|0000000000000084\nR8|TRAP|CS|000000000000003b\nR8|TRAP|CPL|3\nR8|TRAP|VECTOR|0000000000000084"
        self.assertFalse(validate("r8-positive", text, EXPECTED_EXIT, False)["pass"])

    def test_positive_rejects_failure_exit_and_timeout(self):
        text = "M01|TEST|SENTINELS|INTACT|PASS\nM02|BOOT|PASS\nR8|G0|PRIVATE-CPL3-MAP|PASS\nR8|SERVICE|EXPERIMENTAL-CALL|PASS\nR8|APP|PRIVATE-MEMORY-READBACK|PASS\nR8|APP|CONTROLLED-TERMINATION|PASS\nR8|KERNEL|CONTINUATION|PASS\nR8|MODE|PASS\nR8|TRAP|CS|000000000000003b\nR8|TRAP|CPL|3\nR8|TRAP|VECTOR|0000000000000084\nR8|TRAP|CS|000000000000003b\nR8|TRAP|CPL|3\nR8|TRAP|VECTOR|0000000000000084"
        self.assertFalse(validate("r8-positive", text, 35, False)["pass"])
        self.assertFalse(validate("r8-positive", text, EXPECTED_EXIT, True)["pass"])

    def test_negative_requires_expected_code_page_fault(self):
        text = "M01|TEST|SENTINELS|INTACT|PASS\nM02|BOOT|PASS\nR8|G0|PRIVATE-CPL3-MAP|PASS\nR8|NEGATIVE|CR2|0000000040001000\nR8|NEGATIVE|ERROR|0000000000000007\nR8|NEGATIVE|USER-WRITE-CODE|DENIED|PASS\nR8|MODE|PASS\nR8|TRAP|CS|000000000000003b\nR8|TRAP|CPL|3\nR8|TRAP|VECTOR|000000000000000e"
        self.assertTrue(validate("r8-fault-code-write", text, EXPECTED_EXIT, False)["pass"])
        self.assertFalse(validate("r8-fault-code-write", text.replace("40001000", "40001001"), EXPECTED_EXIT, False)["pass"])


if __name__ == "__main__":
    unittest.main()
