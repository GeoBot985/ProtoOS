from pathlib import Path
import unittest

from gui21_evidence import call_events, validate_call_sequence, validate_case

ROOT = Path(__file__).resolve().parents[2]


def h(value: int) -> str:
    return f"{value:016x}"


def transcript() -> str:
    lines = []
    for number, function, ax, cf in ((1, 0x30, 0x1606, 0), (2, 0x3D, 5, 0), (3, 0x3F, 2, 0)):
        lines += [f"GUI21|CALL|NUMBER|{h(number)}", f"GUI21|CALL|AH|{h(function)}",
                  f"GUI21|CALL|EAX-IN|{h((function << 8) & 0xffffffff)}",
                  f"GUI21|CALL|EBX-IN|{h(0)}", f"GUI21|CALL|ECX-IN|{h(2)}",
                  f"GUI21|CALL|EDX-IN|{h(0x40010000)}", f"GUI21|CALL|RESUME-EIP|{h(number)}",
                  f"GUI21|CALL|EAX-OUT|{h(ax)}", f"GUI21|CALL|AX-OUT|{h(ax)}",
                  f"GUI21|CALL|BX-OUT|{h(0)}", f"GUI21|CALL|CF-OUT|{h(cf)}"]
    return "\n".join(lines) + "\n"


class Gui21CallEvidenceTests(unittest.TestCase):
    def test_exact_order_and_results_are_accepted(self) -> None:
        self.assertEqual(validate_call_sequence(transcript(), [0x30, 0x3D, 0x3F],
                                                 [0x1606, 5, 2], [0, 0, 0]), [])

    def test_rejects_reordered_or_duplicated_calls(self) -> None:
        text = transcript().replace(f"GUI21|CALL|AH|{h(0x3D)}", f"GUI21|CALL|AH|{h(0x3F)}", 1)
        self.assertTrue(validate_call_sequence(text, [0x30, 0x3D, 0x3F], [0x1606, 5, 2], [0, 0, 0]))
        self.assertTrue(validate_call_sequence(transcript() + transcript(),
                                               [0x30, 0x3D, 0x3F], [0x1606, 5, 2], [0, 0, 0]))

    def test_rejects_corrupted_ax_carry_and_open_preservation(self) -> None:
        valid = transcript()
        corrupted = valid.replace(f"GUI21|CALL|AX-OUT|{h(5)}", f"GUI21|CALL|AX-OUT|{h(6)}", 1)
        self.assertTrue(validate_call_sequence(corrupted, [0x30, 0x3D, 0x3F], [0x1606, 5, 2], [0, 0, 0]))
        corrupted = valid.replace(f"GUI21|CALL|CF-OUT|{h(0)}", f"GUI21|CALL|CF-OUT|{h(1)}", 1)
        self.assertTrue(validate_call_sequence(corrupted, [0x30, 0x3D, 0x3F], [0x1606, 5, 2], [0, 0, 0]))


class Gui21RuntimeTranscriptMutationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        path = ROOT / "docs/gui/evidence/gui-21/runtime/positive.serial.log"
        cls.positive = path.read_text(encoding="utf-8", errors="replace")
        ok, reasons = validate_case("positive", cls.positive, 33, False)
        if not ok:
            raise AssertionError(f"captured positive control does not validate: {reasons}")

    def assert_rejected(self, corrupted: str) -> None:
        ok, reasons = validate_case("positive", corrupted, 33, False)
        self.assertFalse(ok)
        self.assertTrue(reasons)

    def test_rejects_incorrect_fixture_data_digest(self) -> None:
        lines = self.positive.splitlines()
        index = next(i for i, line in enumerate(lines) if line.startswith("GUI21|READ|DATA-FNV1A64|"))
        lines[index] = f"GUI21|READ|DATA-FNV1A64|{h(0)}"
        self.assert_rejected("\n".join(lines) + "\n")

    def test_rejects_incorrect_open_handle(self) -> None:
        events = call_events(self.positive)
        self.assertGreaterEqual(len(events), 3)
        corrupted = self.positive.replace(events[2], events[2].replace(
            f"GUI21|CALL|EAX-OUT|{h(5)}", f"GUI21|CALL|EAX-OUT|{h(6)}", 1), 1)
        self.assert_rejected(corrupted)

    def test_rejects_incorrect_cleanup_count(self) -> None:
        self.assertIn(f"GUI21|HANDLE|AUTO-CLOSED|{h(1)}", self.positive)
        self.assert_rejected(self.positive.replace(
            f"GUI21|HANDLE|AUTO-CLOSED|{h(1)}", f"GUI21|HANDLE|AUTO-CLOSED|{h(0)}", 1))

    def test_rejects_duplicate_service_event(self) -> None:
        duplicate = call_events(self.positive)[0]
        self.assert_rejected(self.positive + "\n" + duplicate + "\n")

    def test_rejects_inconsistent_trap_provenance(self) -> None:
        self.assertIn(f"GUI21|TRAP|CPL|{h(3)}", self.positive)
        self.assert_rejected(self.positive.replace(
            f"GUI21|TRAP|CPL|{h(3)}", f"GUI21|TRAP|CPL|{h(0)}", 1))


if __name__ == "__main__":
    unittest.main()
