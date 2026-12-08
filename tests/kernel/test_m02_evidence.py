"""Positive and negative controls for the strict M-02 serial validator."""
import sys
import unittest
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parents[2] / "kernel/scripts"
sys.path.insert(0, str(SCRIPT_DIR))
import verify_m02  # noqa: E402


def fault(test_id: int, address: int, error: int) -> list[str]:
    return [
        f"M02|FAULT|TEST_ID|{test_id:016x}",
        f"M02|FAULT|VECTOR|{14:016x}",
        f"M02|FAULT|CPL|{3:016x}",
        f"M02|FAULT|CR2|{address:016x}",
        f"M02|FAULT|ERROR|{error:016x}",
    ]


def valid_transcript() -> str:
    lines = [
        "M02|START",
        "M02|MAP|START|0000000000100000", "M02|MAP|END|0000000000110000", "M02|MAP|KIND|USABLE",
        "M02|MAP|START|0000000000110000", "M02|MAP|END|0000000000120000", "M02|MAP|KIND|RESERVED",
        "M02|MAP|START|0000000000120000", "M02|MAP|END|0000000000130000", "M02|MAP|KIND|UNKNOWN",
        f"M02|ALLOC|INITIAL_FREE|{16:016x}", f"M02|ALLOC|INITIAL_OWNED|{0:016x}", f"M02|ALLOC|INITIAL_MAPPED|{0:016x}",
        f"M02|ALLOC|A|PFN|{0x100:016x}", f"M02|ALLOC|A|OWNER|{1:016x}", f"M02|ALLOC|A|GENERATION|{1:016x}",
        "M02|TEST|WRONG_OWNER|REJECTED|PASS", "M02|TEST|INVALID_MAPPING_ADDRESS|ATOMIC_REJECTION|PASS",
        "M02|TEST|INVALID_PROTECTION|ATOMIC_REJECTION|PASS", "M02|TEST|OCCUPIED_MAPPING|ATOMIC_REJECTION|PASS",
        "M02|TEST|PREMATURE_RELEASE|REJECTED|PASS", f"M02|USER|COMPLETION|TEST_ID|{21:016x}",
        "M02|USER|A|CPL3|COMPLETE", "M02|TEST|USER_WRITE_READBACK|PASS",
        "M02|FAULT|TEST_ID|0000000000000016", "M02|FAULT|VECTOR|000000000000000e",
        "M02|FAULT|CPL|0000000000000003", "M02|FAULT|CR2|0000008001007000", "M02|FAULT|ERROR|0000000000000004",
        "M02|TEST|OLD_ADDRESS_FAULT|PASS", "M02|TEST|RELEASE_A|PASS",
        f"M02|ALLOC|B|PFN|{0x100:016x}", f"M02|ALLOC|B|OWNER|{2:016x}", f"M02|ALLOC|B|GENERATION|{2:016x}",
        f"M02|REUSE|A_PFN|{0x100:016x}", f"M02|REUSE|B_PFN|{0x100:016x}",
        f"M02|REUSE|A_GENERATION|{1:016x}", f"M02|REUSE|B_GENERATION|{2:016x}",
        "M02|TEST|STALE_LEASE|REJECTED|PASS", f"M02|USER|COMPLETION|TEST_ID|{23:016x}",
        "M02|USER|B|CPL3|COMPLETE", "M02|TEST|ZERO_BEFORE_REUSE|PASS",
    ]
    lines += fault(24, 0x0000008002007000, 4)
    lines += ["M02|TEST|CROSS_CONTEXT|DENIED|PASS"]
    lines += fault(27, 0x0000008001007000, 4)
    lines += ["M02|TEST|POST_REUSE_OLD_ADDRESS|DENIED|PASS"]
    lines += fault(25, 0x0000008002007000, 7)
    lines += ["M02|TEST|READ_ONLY_WRITE|DENIED|PASS"]
    lines += fault(26, 0x0000008002007000, 0x15)
    lines += [
        "M02|TEST|NX_EXECUTION|DENIED|PASS", "M02|TEST|RELEASE_B|PASS", "M02|TEST|DOUBLE_RELEASE|REJECTED|PASS",
        f"M02|ALLOC|FINAL_FREE|{16:016x}", f"M02|ALLOC|FINAL_OWNED|{0:016x}", f"M02|ALLOC|FINAL_MAPPED|{0:016x}",
        f"M02|METADATA|BYTES|{344104:016x}",
    ]
    for sample in range(5):
        for operation in ("ALLOC", "ZERO", "MAP", "UNMAP_INVALIDATE", "RELEASE"):
            lines += [f"M02|PERF|{operation}|{sample:016x}", f"M02|PERF|CYCLES|{sample + 10:016x}"]
    lines += [f"M02|ALLOC|HIGH_WATER|{1:016x}", "M02|BOOT|PASS", "M01|BOOT|PASS"]
    return "\n".join(lines) + "\n"


class M02EvidenceTests(unittest.TestCase):
    def test_positive_control_transcript_passes(self) -> None:
        self.assertTrue(verify_m02.validate_output(valid_transcript(), 33)["pass"])

    def test_missing_acceptance_marker_fails(self) -> None:
        self.assertFalse(verify_m02.validate_output(valid_transcript().replace("M02|TEST|ZERO_BEFORE_REUSE|PASS\n", ""), 33)["pass"])

    def test_duplicate_success_marker_fails(self) -> None:
        self.assertFalse(verify_m02.validate_output(valid_transcript() + "M02|BOOT|PASS\n", 33)["pass"])

    def test_different_pfn_reuse_fails(self) -> None:
        transcript = valid_transcript().replace("M02|ALLOC|B|PFN|0000000000000100", "M02|ALLOC|B|PFN|0000000000000101")
        self.assertFalse(verify_m02.validate_output(transcript, 33)["pass"])

    def test_wrong_fault_provenance_fails(self) -> None:
        transcript = valid_transcript().replace("M02|FAULT|ERROR|0000000000000015", "M02|FAULT|ERROR|0000000000000014")
        self.assertFalse(verify_m02.validate_output(transcript, 33)["pass"])

    def test_missing_performance_sample_fails(self) -> None:
        transcript = valid_transcript().replace("M02|PERF|CYCLES|000000000000000a\n", "", 1)
        self.assertFalse(verify_m02.validate_output(transcript, 33)["pass"])

    def test_wrong_exit_or_timeout_fails(self) -> None:
        transcript = valid_transcript()
        self.assertFalse(verify_m02.validate_output(transcript, 0)["pass"])
        self.assertFalse(verify_m02.validate_output(transcript, 33, timed_out=True)["pass"])

    def test_fabricated_success_only_fails(self) -> None:
        self.assertFalse(verify_m02.validate_output("M02|BOOT|PASS\n", 33)["pass"])


if __name__ == "__main__":
    unittest.main()
