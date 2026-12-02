from __future__ import annotations

import unittest

from verify_gui20_qemu import QEMU_EXIT, validate_case


def h(value: int) -> str:
    return f"{value:016x}"


def valid_negative() -> str:
    return "\n".join(
        (
            "GUI20|SCENARIO|SELF-AUTHORED-32BIT|PASS",
            "GUI20|USER|CPL3|3",
            "GUI20|FAULT|EIP|" + h(0x40000020),
            "GUI20|FAULT|VECTOR|" + h(13),
            "GUI20|FAULT|ERROR|" + h(0),
            "GUI20|FAULT|RFLAGS|" + h(2),
            "GUI20|FAULT|ESI|" + h(0x40010008),
            "GUI20|REJECT|UNSUPPORTED-INSTRUCTION",
            "GUI20|TRAP|REJECTION|CPL3|PASS",
            "GUI20|REJECT|OPS-SUCCESS|" + h(0),
            "GUI20|REJECT|OPS-REJECTED|" + h(1),
            "GUI20|REJECT|OUTPUT-LEN|" + h(0),
            "GUI20|TRAP|EIP|" + h(0x40000020),
            "GUI20|TRAP|ESI|" + h(0x40010008),
            "GUI20|TRAP|CLEANUP|NO-LEAK|PASS",
            "R11|CLEANUP|NO-LEAK|PASS",
            "R11|KERNEL|CONTINUATION|PASS",
        )
    ) + "\n"


class Gui20EvidenceValidatorTests(unittest.TestCase):
    def test_unsupported_instruction_requires_bounded_rejection_and_cleanup(self) -> None:
        passed, reasons = validate_case("unsupported", valid_negative(), QEMU_EXIT, False)
        self.assertTrue(passed, reasons)

    def test_rejection_with_eip_advance_is_not_accepted(self) -> None:
        text = valid_negative().replace(
            "GUI20|TRAP|EIP|" + h(0x40000020),
            "GUI20|TRAP|EIP|" + h(0x40000021),
        )
        passed, reasons = validate_case("unsupported", text, QEMU_EXIT, False)
        self.assertFalse(passed)
        self.assertTrue(any("instruction pointer advanced" in reason for reason in reasons))

    def test_timeout_is_never_a_successful_negative_control(self) -> None:
        passed, reasons = validate_case("unsupported", valid_negative(), None, True)
        self.assertFalse(passed)
        self.assertTrue(any("did not exit" in reason for reason in reasons))


if __name__ == "__main__":
    unittest.main()
