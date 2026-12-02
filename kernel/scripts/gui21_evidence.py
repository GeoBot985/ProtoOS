"""Small strict validator for source-pinned GUI-21 serial transcripts."""
from __future__ import annotations

import re

QEMU_EXIT = 33


def field(text: str, name: str) -> list[int]:
    return [int(value, 16) for value in re.findall(rf"^{re.escape(name)}([0-9a-fA-F]{{16}})$", text, re.MULTILINE)]


def call_events(text: str) -> list[str]:
    lines = text.splitlines()
    starts = [i for i, line in enumerate(lines) if line.startswith("GUI21|CALL|NUMBER|")]
    return ["\n".join(lines[start:(starts[index + 1] if index + 1 < len(starts) else len(lines))])
            for index, start in enumerate(starts)]


def validate_call_sequence(text: str, functions: list[int], ax: list[int], cf: list[int]) -> list[str]:
    reasons: list[str] = []
    events = call_events(text)
    if len(events) != len(functions):
        return [f"expected {len(functions)} service return events, observed {len(events)}"]
    for index, event in enumerate(events):
        expected = (index + 1, functions[index], ax[index], cf[index])
        actual = tuple(values[0] if len(values) == 1 else None for values in (
            field(event, "GUI21|CALL|NUMBER|"), field(event, "GUI21|CALL|AH|"),
            field(event, "GUI21|CALL|AX-OUT|"), field(event, "GUI21|CALL|CF-OUT|")))
        if actual != expected:
            reasons.append(f"service call {index + 1} differs: expected {expected}, observed {actual}")
    return reasons


def validate_case(case: str, text: str, exit_code: int | None, timed_out: bool) -> tuple[bool, list[str]]:
    reasons: list[str] = []
    if timed_out or exit_code != QEMU_EXIT:
        reasons.append("QEMU did not exit through the expected bounded debug-exit path")
    if "|FAIL|" in text or "|PANIC|" in text or "GUI21|TERM|VALIDATION|FAIL" in text:
        reasons.append("failure, panic, or terminal validation marker present")
    for marker in ("GUI21|FS|SHARED-S01-PARSER|PASS", "GUI21|CLEANUP|APPLICATION-HANDLES|PASS",
                   "GUI21|TERM|VALIDATION|PASS", "R11|KERNEL|CONTINUATION|PASS",
                   "R11|CLEANUP|NO-LEAK|PASS", "R11|RESULT|PASS"):
        if text.count(marker) != 1:
            reasons.append(f"expected exactly one marker {marker}")
    if field(text, "GUI21|TRAP|CPL|") and any(value != 3 for value in field(text, "GUI21|TRAP|CPL|")):
        reasons.append("service trap did not originate at CPL3")
    cr3s = field(text, "GUI21|TRAP|CR3|")
    if cr3s and len(set(cr3s)) != 1:
        reasons.append("service traps used inconsistent application CR3 values")
    events = call_events(text)
    if case not in ("unauthorized-int", "budget-exhaustion"):
        resumes = [field(event, "GUI21|CALL|RESUME-EIP|") for event in events]
        expected_resumes = [values[0] if len(values) == 1 else None for values in resumes]
        if (len(events) != len(field(text, "GUI21|TRAP|VECTOR|"))
                or field(text, "GUI21|TRAP|VECTOR|") != [33] * len(events)
                or field(text, "GUI21|TRAP|ERROR|") != [0] * len(events)
                or field(text, "GUI21|TRAP|CPL|") != [3] * len(events)
                or field(text, "GUI21|TRAP|RETURN-EIP|") != expected_resumes
                or len(cr3s) != len(events)):
            reasons.append("INT 21h vector provenance, continuation EIP, CPL, or CR3 count is inconsistent")

    if case == "positive":
        reasons.extend(validate_call_sequence(text,
            [0x30, 0x09, 0x3d, 0x3f, 0x3f, 0x3f, 0x3e, 0x3d, 0x3f, 0x3f, 0x09, 0x4c],
            [0x1606, 0x0900, 0, 10, 29, 0, 0, 0, 0, 8, 0x0900, 0x4c2a],
            [0] * 12))
        for marker in ("GUI-21 DOS service output", "GUI21 XSTATE SENTINELS PASS",
                       "GUI21|SERVICE|3F|FAT-BACKED|PASS", "GUI21|SERVICE|09|OUTPUT|PASS",
                       "GUI21|TERM|EXIT-STATUS|000000000000002a",
                       "GUI21|HANDLE|AUTO-CLOSED|0000000000000001",
                       "GUI21|HANDLE|HIGH-WATER|0000000000000001"):
            if marker not in text:
                reasons.append(f"positive evidence missing {marker}")
        if field(text, "GUI21|TERM|VECTOR|") != [33] or field(text, "GUI21|TERM|ERROR|") != [0]:
            reasons.append("positive specimen did not terminate through INT 21h")
        positions = list(zip(field(text, "GUI21|READ|FILE-POSITION-BEFORE|"),
                             field(text, "GUI21|READ|FILE-POSITION-AFTER|")))
        if positions != [(0, 10), (10, 39), (39, 39), (0, 8)]:
            reasons.append(f"positive file positions differ: {positions}")
        if field(text, "GUI21|READ|ACTUAL|") != [10, 29, 0, 8]:
            reasons.append("positive read lengths differ from the self-authored fixtures")
    elif case == "recoverable-errors":
        reasons.extend(validate_call_sequence(text,
            [0x3d, 0x3d, 0x3f, 0x77, 0x3d, 0x3e, 0x3f, 0x4c],
            [2, 5, 6, 1, 0, 0, 6, 0x4c2b], [1, 1, 1, 1, 0, 0, 1, 0]))
        if field(text, "GUI21|TERM|EXIT-STATUS|") != [43]:
            reasons.append("recoverable-error specimen did not continue to exit status 43")
    elif case == "invalid-memory":
        reasons.extend(validate_call_sequence(text,
            [0x3d, 0x3d, 0x3d, 0x3f, 0x3f, 0x3f, 0x3f, 0x4c],
            [5, 5, 0, 5, 5, 5, 4, 0x4c2c], [1, 1, 0, 1, 1, 1, 0, 0]))
        if text.count("GUI21|SERVICE|3F|DESTINATION-SPAN|REJECTED-ATOMIC") != 3:
            reasons.append("invalid-memory case did not reject all three unsafe destinations")
        if field(text, "GUI21|READ|FILE-POSITION-BEFORE|") != [0] or field(text, "GUI21|READ|FILE-POSITION-AFTER|") != [4]:
            reasons.append("failed memory validation changed the file position")
        if field(text, "GUI21|TERM|EXIT-STATUS|") != [44]:
            reasons.append("invalid-memory specimen did not continue to exit status 44")
    elif case == "bounds-handles":
        reasons.extend(validate_call_sequence(text,
            [0x09, 0x3d, 0x3f, 0x3d, 0x3d, 0x3d, 0x3d, 0x3e, 0x3d, 0x4c],
            [13, 0, 13, 0, 0, 0, 4, 0, 0, 0x4c2d],
            [1, 0, 1, 0, 0, 0, 1, 0, 0, 0]))
        if "GUI21|SERVICE|09|MISSING-TERMINATOR|ATOMIC-REJECT" not in text:
            reasons.append("missing string terminator was not rejected")
        if "GUI21|SERVICE|3F|OVERSIZED-REQUEST|0000000000000401" not in text:
            reasons.append("oversized read was not rejected")
        if "GUI21|SERVICE|3D|HANDLE-TABLE-FULL" not in text or field(text, "GUI21|HANDLE|HIGH-WATER|") != [4]:
            reasons.append("four-handle capacity and exhaustion were not demonstrated")
        if field(text, "GUI21|TERM|EXIT-STATUS|") != [45]:
            reasons.append("bounds specimen did not recover and exit status 45")
    elif case == "cross-page":
        reasons.extend(validate_call_sequence(text, [0x3d, 0x3f, 0x4c], [0, 8, 0x4c2e], [0, 0, 0]))
        if field(text, "GUI21|READ|ACTUAL|") != [8] or field(text, "GUI21|READ|FILE-POSITION-AFTER|") != [8]:
            reasons.append("valid two-page read did not return eight bytes and advance the file position")
        if "GUI21|SERVICE|3F|FAT-BACKED|PASS" not in text or field(text, "GUI21|TERM|EXIT-STATUS|") != [46]:
            reasons.append("cross-page specimen failed its application checks")
    elif case == "unauthorized-int":
        if field(text, "R11|TRAP|VECTOR|") != [13] or "GUI21|REJECT|UNAUTHORIZED-INT|CONTAINED|PASS" not in text:
            reasons.append("unauthorized software interrupt did not take the controlled #GP path")
        if field(text, "GUI21|TRAP|VECTOR|") != [13] or len(field(text, "GUI21|TRAP|ERROR|")) != 1 or field(text, "GUI21|TRAP|ERROR|")[0] == 0:
            reasons.append("unauthorized INT #GP vector/error-code provenance is missing")
        if call_events(text):
            reasons.append("unrelated interrupt was incorrectly accepted as an INT 21h call")
    elif case == "budget-exhaustion":
        reasons.extend(validate_call_sequence(text, [0x30] * 127, [0x1606] * 127, [0] * 127))
        if field(text, "GUI21|BUDGET|CALLS|") != [128] or field(text, "GUI21|BUDGET|SUCCEEDED|") != [127] or field(text, "GUI21|BUDGET|REJECTED|") != [1]:
            reasons.append("budget exhaustion counts are not exactly 127 successes and one rejection")
        if field(text, "GUI21|TERM|VECTOR|") != [33]:
            reasons.append("budget exhaustion did not terminate through the service boundary")
    else:
        reasons.append(f"unknown case {case}")
    return not reasons, reasons
