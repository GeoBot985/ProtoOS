from __future__ import annotations

import unittest

from verify_gui20_qemu import QEMU_EXIT, validate_case


def h(value: int) -> str:
    return f"{value:016x}"


OPS = (
    ("CLI", (0xfa,), 1, 0, 0, 0x40010008, 0x40010008, 0),
    ("STI", (0xfb,), 1, 0, 0, 0x40010008, 0x40010008, 1),
    ("OUT-IMM-AL", (0xe6, 0xe0), 2, 0x12345641, 0x12345641, 0x40010008, 0x40010008, 1),
    ("OUT-DX-AL", (0xee,), 1, 0x12345642, 0x12345642, 0x40010008, 0x40010008, 1),
    ("IN-AL-IMM", (0xe4, 0xe1), 2, 0xabcdef00, 0xabcdef5a, 0x40010008, 0x40010008, 1),
    ("IN-AL-DX", (0xec,), 1, 0x76543200, 0x7654325a, 0x40010008, 0x40010008, 1),
    ("OUTSB", (0x6e,), 1, 0x7654325a, 0x7654325a, 0x40010008, 0x40010009, 1),
)


def valid_positive() -> str:
    lines = [
        "GUI20|SCENARIO|SELF-AUTHORED-32BIT|PASS",
        "GUI20|USER|CPL3|3",
        "GUI20|USER|CR3|" + h(0x1000),
        "GUI20|USER|INITIAL-VIRTUAL-IF|0",
        "GUI20|USER|FRAME-IF|0|IOPL|0",
        "GUI20|CPU|CPUID-FXSR-SSE|" + h((1 << 24) | (1 << 25)),
        "GUI20|CPU|CR4|" + h((1 << 9) | (1 << 10)),
        "GUI20|XSTATE|ALIGNMENT|16|PASS",
        "GUI20|XSTATE|FEATURE-STATE|PASS",
    ]
    fault_eips = [0x40000010 + index * 0x10 for index in range(7)]
    eip_afters = []
    for index, (name, opcodes, length, eax_before, eax_after, esi_before, esi_after, virtual_if) in enumerate(OPS):
        eip = fault_eips[index]
        lines += [
            "GUI20|FAULT|EIP|" + h(eip),
            "GUI20|FAULT|VECTOR|" + h(13),
            "GUI20|FAULT|ERROR|" + h(0),
            "GUI20|FAULT|CS|" + h(0x3b),
            "GUI20|FAULT|CPL|" + h(3),
            "GUI20|FAULT|CR3|" + h(0x1000),
            "GUI20|FAULT|RFLAGS|" + h(2),
            "GUI20|FAULT|BYTE-0|" + h(opcodes[0]),
        ]
        if len(opcodes) == 2:
            lines.append("GUI20|FAULT|BYTE-1|" + h(opcodes[1]))
        if index:
            lines += ["GUI20|RESUME|EIP|" + h(eip), "GUI20|RESUME|CPL3|PASS"]
        next_eip = eip + length
        eip_afters.append(next_eip)
        lines += [
            "GUI20|OP|LEN|" + h(length),
            "GUI20|OP|EIP-AFTER|" + h(next_eip),
            "GUI20|OP|EAX-BEFORE|" + h(eax_before),
            "GUI20|OP|EAX-AFTER|" + h(eax_after),
            "GUI20|OP|ESI-BEFORE|" + h(esi_before),
            "GUI20|OP|ESI-AFTER|" + h(esi_after),
            f"GUI20|OP|{name}|APPLIED",
            "GUI20|STATE|VIRTUAL-IF|" + h(virtual_if),
            "GUI20|BUDGET|SUCCESSFUL|" + h(index + 1),
        ]
    terminal_eip = 0x40000090
    lines += [
        "GUI20|RESUME|EIP|" + h(terminal_eip),
        "GUI20|RESUME|CPL3|PASS",
        "R11|TRAP|VECTOR|" + h(132),
        "GUI20|TRAP|EIP|" + h(terminal_eip),
        "GUI20|TRAP|EAX|" + h(42),
        "GUI20|TRAP|ESI|" + h(0x40010009),
        "GUI20|XSTATE|X87-XMM-MXCSR|PRESERVED|PASS",
        "GUI20|TRAP|COMPLETION|CPL3|PASS",
        "GUI20|RESULT|EAX|" + h(42),
        "GUI20|RESULT|VIRTUAL-IF|" + h(1),
        "GUI20|RESULT|OPS-SUCCESS|" + h(7),
        "GUI20|RESULT|OPS-REJECTED|" + h(0),
        "GUI20|RESULT|OUTPUT-LEN|" + h(3),
        "GUI20|RESULT|OUTPUT-0|" + h(0x41),
        "GUI20|RESULT|OUTPUT-1|" + h(0x42),
        "GUI20|RESULT|OUTPUT-2|" + h(0x11),
        "GUI20|RESULT|REG-EBX|" + h(0x11223345),
        "GUI20|RESULT|REG-ECX|" + h(0x55667788),
        "GUI20|RESULT|REG-EBP|" + h(0x13572468),
        "GUI20|RESULT|REG-EDI|" + h(0x24681357),
        "GUI20|RESULT|REG-EDX|" + h(0xe0),
        "GUI20|RESULT|REG-ESI|" + h(0x40010009),
        "GUI20|RESULT|REG-EAX-IN|" + h(0x7654325a),
        "GUI20|RESULT|STACK-WITNESS|" + h(0xcafebabe),
        "GUI20|RESULT|PASS",
        "GUI20|TRAP|CLEANUP|NO-LEAK|PASS",
        "R11|CLEANUP|NO-LEAK|PASS",
        "R11|KERNEL|CONTINUATION|PASS",
    ]
    return "\n".join(lines) + "\n"


def valid_negative() -> str:
    return "\n".join(
        (
            "GUI20|SCENARIO|SELF-AUTHORED-32BIT|PASS",
            "GUI20|USER|CPL3|3",
            "GUI20|USER|CR3|" + h(0x1000),
            "GUI20|FAULT|EIP|" + h(0x40000020),
            "GUI20|FAULT|VECTOR|" + h(13),
            "GUI20|FAULT|ERROR|" + h(0),
            "GUI20|FAULT|CS|" + h(0x3b),
            "GUI20|FAULT|CPL|" + h(3),
            "GUI20|FAULT|CR3|" + h(0x1000),
            "GUI20|FAULT|RFLAGS|" + h(2),
            "GUI20|FAULT|EAX|" + h(0),
            "GUI20|FAULT|ESI|" + h(0x40010008),
            "GUI20|FAULT|BYTE-0|" + h(0xf4),
            "GUI20|REJECT|UNSUPPORTED-INSTRUCTION",
            "GUI20|TRAP|REJECTION|CPL3|PASS",
            "R11|TRAP|VECTOR|" + h(13),
            "GUI20|REJECT|OPS-SUCCESS|" + h(0),
            "GUI20|REJECT|OPS-REJECTED|" + h(1),
            "GUI20|REJECT|OUTPUT-LEN|" + h(0),
            "GUI20|REJECT|VIRTUAL-IF|" + h(0),
            "GUI20|TRAP|EIP|" + h(0x40000020),
            "GUI20|TRAP|EAX|" + h(0),
            "GUI20|TRAP|ESI|" + h(0x40010008),
            "GUI20|TRAP|CLEANUP|NO-LEAK|PASS",
            "R11|CLEANUP|NO-LEAK|PASS",
            "R11|KERNEL|CONTINUATION|PASS",
        )
    ) + "\n"


def valid_budget() -> str:
    lines = ["GUI20|SCENARIO|SELF-AUTHORED-32BIT|PASS", "GUI20|USER|CPL3|3", "GUI20|USER|CR3|" + h(0x1000)]
    last_eip = 0
    for index in range(65):
        eip = 0x40000020 + index * 3
        last_eip = eip
        lines += [
            "GUI20|FAULT|EIP|" + h(eip),
            "GUI20|FAULT|VECTOR|" + h(13),
            "GUI20|FAULT|ERROR|" + h(0),
            "GUI20|FAULT|CS|" + h(0x3b),
            "GUI20|FAULT|CPL|" + h(3),
            "GUI20|FAULT|CR3|" + h(0x1000),
            "GUI20|FAULT|RFLAGS|" + h(2),
            "GUI20|FAULT|EAX|" + h(0),
            "GUI20|FAULT|ESI|" + h(0x40010008),
            "GUI20|FAULT|BYTE-0|" + h(0xfa),
        ]
        if index:
            lines += ["GUI20|RESUME|EIP|" + h(eip), "GUI20|RESUME|CPL3|PASS"]
        if index < 64:
            lines += [
                "GUI20|OP|LEN|" + h(1),
                "GUI20|OP|EIP-AFTER|" + h(eip + 1),
                "GUI20|OP|EAX-BEFORE|" + h(0),
                "GUI20|OP|EAX-AFTER|" + h(0),
                "GUI20|OP|ESI-BEFORE|" + h(0x40010008),
                "GUI20|OP|ESI-AFTER|" + h(0x40010008),
                "GUI20|OP|CLI|APPLIED",
                "GUI20|STATE|VIRTUAL-IF|" + h(0),
                "GUI20|BUDGET|SUCCESSFUL|" + h(index + 1),
            ]
        else:
            lines.append("GUI20|REJECT|BUDGET-EXHAUSTED")
    lines += [
        "GUI20|TRAP|REJECTION|CPL3|PASS",
        "R11|TRAP|VECTOR|" + h(13),
        "GUI20|REJECT|OPS-SUCCESS|" + h(64),
        "GUI20|REJECT|OPS-REJECTED|" + h(1),
        "GUI20|REJECT|OUTPUT-LEN|" + h(0),
        "GUI20|REJECT|VIRTUAL-IF|" + h(0),
        "GUI20|TRAP|EIP|" + h(last_eip),
        "GUI20|TRAP|EAX|" + h(0),
        "GUI20|TRAP|ESI|" + h(0x40010008),
        "GUI20|TRAP|CLEANUP|NO-LEAK|PASS",
        "R11|CLEANUP|NO-LEAK|PASS",
        "R11|KERNEL|CONTINUATION|PASS",
    ]
    return "\n".join(lines) + "\n"


class Gui20EvidenceValidatorTests(unittest.TestCase):
    def test_complete_positive_transcript_is_accepted(self) -> None:
        passed, reasons = validate_case("positive", valid_positive(), QEMU_EXIT, False)
        self.assertTrue(passed, reasons)

    def test_positive_rejects_wrong_operation_order(self) -> None:
        text = valid_positive().replace("GUI20|OP|CLI|APPLIED", "GUI20|OP|STI|APPLIED", 1)
        passed, reasons = validate_case("positive", text, QEMU_EXIT, False)
        self.assertFalse(passed)
        self.assertTrue(any("expected CLI" in reason for reason in reasons))

    def test_positive_rejects_opcode_operation_mismatch(self) -> None:
        text = valid_positive().replace("GUI20|FAULT|BYTE-0|" + h(0xe6), "GUI20|FAULT|BYTE-0|" + h(0xee), 1)
        passed, reasons = validate_case("positive", text, QEMU_EXIT, False)
        self.assertFalse(passed)
        self.assertTrue(any("opcode bytes" in reason for reason in reasons))

    def test_positive_rejects_wrong_fault_provenance_or_cr3(self) -> None:
        for corrupted in (
            valid_positive().replace("GUI20|FAULT|ERROR|" + h(0), "GUI20|FAULT|ERROR|" + h(4), 1),
            valid_positive().replace("GUI20|FAULT|CR3|" + h(0x1000), "GUI20|FAULT|CR3|" + h(0x2000), 1),
        ):
            passed, reasons = validate_case("positive", corrupted, QEMU_EXIT, False)
            self.assertFalse(passed)
            self.assertTrue(reasons)

    def test_positive_rejects_wrong_eip_length(self) -> None:
        text = valid_positive().replace("GUI20|OP|EIP-AFTER|" + h(0x40000032), "GUI20|OP|EIP-AFTER|" + h(0x40000033), 1)
        passed, reasons = validate_case("positive", text, QEMU_EXIT, False)
        self.assertFalse(passed)
        self.assertTrue(any("exact decoded length" in reason for reason in reasons))

    def test_positive_rejects_register_or_virtual_if_changes(self) -> None:
        for corrupted in (
            valid_positive().replace("GUI20|OP|EAX-AFTER|" + h(0xabcdef5a), "GUI20|OP|EAX-AFTER|" + h(0xabcdef00), 1),
            valid_positive().replace("GUI20|OP|ESI-AFTER|" + h(0x40010009), "GUI20|OP|ESI-AFTER|" + h(0x40010008), 1),
            valid_positive().replace("GUI20|STATE|VIRTUAL-IF|" + h(1), "GUI20|STATE|VIRTUAL-IF|" + h(0), 1),
        ):
            passed, reasons = validate_case("positive", corrupted, QEMU_EXIT, False)
            self.assertFalse(passed)
            self.assertTrue(reasons)

    def test_positive_requires_later_application_continuation_witnesses(self) -> None:
        text = valid_positive().replace("GUI20|RESUME|EIP|" + h(0x40000020), "GUI20|RESUME|EIP|" + h(0x4000001f), 1)
        passed, reasons = validate_case("positive", text, QEMU_EXIT, False)
        self.assertFalse(passed)
        self.assertTrue(any("subsequent application" in reason for reason in reasons))

    def test_positive_requires_xstate_and_terminal_completion(self) -> None:
        for corrupted in (
            valid_positive().replace("GUI20|XSTATE|X87-XMM-MXCSR|PRESERVED|PASS", "GUI20|XSTATE|X87-XMM-MXCSR|PRESERVED|FAIL"),
            valid_positive().replace("GUI20|TRAP|COMPLETION|CPL3|PASS", "GUI20|TRAP|REJECTION|CPL3|PASS"),
        ):
            passed, reasons = validate_case("positive", corrupted, QEMU_EXIT, False)
            self.assertFalse(passed)
            self.assertTrue(reasons)

    def test_negative_requires_atomic_rejection_and_cleanup(self) -> None:
        passed, reasons = validate_case("unsupported", valid_negative(), QEMU_EXIT, False)
        self.assertTrue(passed, reasons)

    def test_negative_rejects_partial_register_or_eip_effects(self) -> None:
        for corrupted in (
            valid_negative().replace("GUI20|TRAP|EIP|" + h(0x40000020), "GUI20|TRAP|EIP|" + h(0x40000021)),
            valid_negative().replace("GUI20|TRAP|EAX|" + h(0), "GUI20|TRAP|EAX|" + h(1)),
            valid_negative().replace("GUI20|TRAP|ESI|" + h(0x40010008), "GUI20|TRAP|ESI|" + h(0x40010009)),
        ):
            passed, reasons = validate_case("unsupported", corrupted, QEMU_EXIT, False)
            self.assertFalse(passed)
            self.assertTrue(reasons)

    def test_negative_rejects_wrong_opcode_and_timeout(self) -> None:
        wrong_opcode = valid_negative().replace("GUI20|FAULT|BYTE-0|" + h(0xf4), "GUI20|FAULT|BYTE-0|" + h(0xf3))
        passed, reasons = validate_case("unsupported", wrong_opcode, QEMU_EXIT, False)
        self.assertFalse(passed)
        self.assertTrue(any("rejected opcode" in reason for reason in reasons))
        passed, reasons = validate_case("unsupported", valid_negative(), None, True)
        self.assertFalse(passed)
        self.assertTrue(any("did not exit" in reason for reason in reasons))

    def test_budget_exhaustion_requires_exactly_64_successes_then_one_rejection(self) -> None:
        text = valid_budget()
        passed, reasons = validate_case("budget", text, QEMU_EXIT, False)
        self.assertTrue(passed, reasons)
        corrupted = text.replace("GUI20|REJECT|OPS-SUCCESS|" + h(64), "GUI20|REJECT|OPS-SUCCESS|" + h(63))
        passed, reasons = validate_case("budget", corrupted, QEMU_EXIT, False)
        self.assertFalse(passed)
        self.assertTrue(any("successful-operation count differs" in reason for reason in reasons))


if __name__ == "__main__":
    unittest.main()
