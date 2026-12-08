"""Strict validator for source-pinned GUI-21 DOS-service transcripts."""
from __future__ import annotations

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/retro"))
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from generate_gui21_fat import FILES  # noqa: E402

QEMU_EXIT = 33
DATA_BASE = 0x40010000
IDT_GP_ERROR_INT30 = 0x30 * 8 | 2
CASES = ("positive", "recoverable-errors", "invalid-memory", "bounds-handles",
         "cross-page", "unauthorized-int", "budget-exhaustion")


def field(text: str, name: str) -> list[int]:
    return [int(value, 16) for value in re.findall(
        rf"^{re.escape(name)}([0-9a-fA-F]{{16}})$", text, re.MULTILINE)]


def one(text: str, name: str) -> int | None:
    values = field(text, name)
    return values[0] if len(values) == 1 else None


def short_hex_field(text: str, name: str) -> list[int]:
    return [int(value, 16) for value in re.findall(
        rf"^{re.escape(name)}([0-9a-fA-F]{{1,16}})$", text, re.MULTILINE)]


def call_events(text: str) -> list[str]:
    lines = text.splitlines()
    starts = [i for i, line in enumerate(lines) if line.startswith("GUI21|CALL|NUMBER|")]
    return ["\n".join(lines[start:(starts[index + 1] if index + 1 < len(starts) else len(lines))])
            for index, start in enumerate(starts)]


def validate_call_sequence(
    text: str, functions: list[int], ax: list[int], cf: list[int], *,
    bx_in: list[int] | None = None, bx_out: list[int] | None = None,
    eax_in: list[int] | None = None, eax_out: list[int] | None = None,
) -> list[str]:
    reasons: list[str] = []
    events = call_events(text)
    if len(events) != len(functions):
        return [f"expected {len(functions)} service return events, observed {len(events)}"]
    expected_fields: list[tuple[str, list[int]]] = [
        ("GUI21|CALL|NUMBER|", list(range(1, len(functions) + 1))),
        ("GUI21|CALL|AH|", functions), ("GUI21|CALL|AX-OUT|", ax),
        ("GUI21|CALL|CF-OUT|", cf),
    ]
    if bx_in is not None:
        expected_fields.append(("GUI21|CALL|EBX-IN|", bx_in))
    if bx_out is not None:
        expected_fields.append(("GUI21|CALL|BX-OUT|", bx_out))
    if eax_in is not None:
        expected_fields.append(("GUI21|CALL|EAX-IN|", eax_in))
    if eax_out is not None:
        expected_fields.append(("GUI21|CALL|EAX-OUT|", eax_out))
    for index, event in enumerate(events):
        for name, expected in expected_fields:
            actual = field(event, name)
            if len(actual) != 1 or actual[0] != expected[index]:
                reasons.append(f"call {index + 1} {name} expected {expected[index]:#x}, observed {actual}")
        for name in ("GUI21|CALL|ECX-IN|", "GUI21|CALL|EDX-IN|", "GUI21|CALL|RESUME-EIP|"):
            if len(field(event, name)) != 1:
                reasons.append(f"call {index + 1} lacks unique {name} provenance")
        if one(event, "GUI21|CALL|EAX-OUT|") is None:
            reasons.append(f"call {index + 1} lacks EAX output witness")
        if one(event, "GUI21|CALL|BX-OUT|") is None:
            reasons.append(f"call {index + 1} lacks full BX output witness")
    return reasons


def fnv1a64(data: bytes) -> int:
    value = 0xCBF29CE484222325
    for byte in data:
        value = ((value ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return value


def _validate_handles_and_reads(case: str, events: list[str]) -> list[str]:
    reasons: list[str] = []
    handles: dict[int, tuple[str, int, int]] = {}
    high_water = 0
    for index, event in enumerate(events, 1):
        function = one(event, "GUI21|CALL|AH|")
        ax_in = one(event, "GUI21|CALL|EAX-IN|")
        eax_out = one(event, "GUI21|CALL|EAX-OUT|")
        ax_out = one(event, "GUI21|CALL|AX-OUT|")
        bx_in = one(event, "GUI21|CALL|EBX-IN|")
        bx_out = one(event, "GUI21|CALL|BX-OUT|")
        carry = one(event, "GUI21|CALL|CF-OUT|")
        if None in (function, ax_in, eax_out, ax_out, bx_in, bx_out, carry):
            continue
        if (eax_out & 0xFFFF) != ax_out:
            reasons.append(f"call {index}: AX disagrees with EAX low word")
        if function != 0x4C and function != 0x3D and bx_out != bx_in:
            reasons.append(f"call {index}: BX changed across a service that must preserve it")
        if function != 0x4C and (eax_out & 0xFFFF0000) != (ax_in & 0xFFFF0000):
            reasons.append(f"call {index}: upper EAX word changed")
        if function == 0x09 and carry == 0 and eax_out != ax_in:
            reasons.append(f"call {index}: AH=09h changed AX despite having no defined result")

        if function == 0x3D:
            opened = field(event, "GUI21|HANDLE|OPEN|")
            names = re.findall(r"^GUI21\|FILE\|NAME\|([A-Z0-9_.]+)$", event, re.MULTILINE)
            if carry == 0:
                if len(opened) != 1 or ax_out != opened[0] or ax_out not in range(5, 9):
                    reasons.append(f"call {index}: successful open did not return its allocated handle in AX")
                if len(names) != 1 or names[0] not in FILES:
                    reasons.append(f"call {index}: successful open lacks a known fixture name")
                if len(field(event, "GUI21|FILE|LENGTH|")) != 1:
                    reasons.append(f"call {index}: successful open lacks file length")
                elif names and names[0] in FILES and field(event, "GUI21|FILE|LENGTH|")[0] != len(FILES[names[0]]):
                    reasons.append(f"call {index}: open file length disagrees with generated fixture")
                if ax_out in handles:
                    reasons.append(f"call {index}: handle {ax_out} was reallocated while still owned")
                elif len(opened) == 1 and len(names) == 1 and names[0] in FILES:
                    handles[ax_out] = (names[0], 0, one(event, "GUI21|HANDLE|OWNER-CR3|") or 0)
                    high_water = max(high_water, len(handles))
            else:
                if opened or names:
                    reasons.append(f"call {index}: failed open consumed or published a handle")
        elif function == 0x3F:
            handle = bx_in & 0xFFFF
            requested = one(event, "GUI21|CALL|ECX-IN|")
            if carry:
                if any(field(event, f"GUI21|READ|{label}|") for label in
                       ("ACTUAL", "FILE-POSITION-BEFORE", "FILE-POSITION-AFTER", "DATA-FNV1A64")):
                    reasons.append(f"call {index}: failed read published data/position evidence")
                continue
            if handle not in handles:
                reasons.append(f"call {index}: successful read used unowned handle {handle}")
                continue
            if requested is None or requested > 1024:
                reasons.append(f"call {index}: successful read has an invalid requested count")
                continue
            name, position, owner = handles[handle]
            if one(event, "GUI21|READ|HANDLE|") != handle:
                reasons.append(f"call {index}: read handle trace differs from BX input")
            if one(event, "GUI21|HANDLE|OWNER-CR3|") not in (None, owner):
                reasons.append(f"call {index}: unexpected read owner metadata")
            content = FILES[name]
            actual = min(requested, max(0, len(content) - position))
            before = one(event, "GUI21|READ|FILE-POSITION-BEFORE|")
            after = one(event, "GUI21|READ|FILE-POSITION-AFTER|")
            digest = one(event, "GUI21|READ|DATA-FNV1A64|")
            if (one(event, "GUI21|READ|REQUESTED|") != requested
                    or one(event, "GUI21|READ|ACTUAL|") != actual
                    or ax_out != actual or before != position or after != position + actual
                    or digest != fnv1a64(content[position:position + actual])):
                reasons.append(f"call {index}: read length, position, AX result, or fixture data digest mismatch")
            handles[handle] = (name, position + actual, owner)
        elif function == 0x3E:
            handle = bx_in & 0xFFFF
            closed = field(event, "GUI21|HANDLE|CLOSED|")
            if carry == 0:
                if handle not in handles or closed != [handle] or ax_out != 0:
                    reasons.append(f"call {index}: successful close did not close its owned BX handle")
                else:
                    del handles[handle]
            elif ax_out != 6 or closed:
                reasons.append(f"call {index}: invalid close returned the wrong error or changed ownership")

    expected_cleanup = {"positive": 1, "recoverable-errors": 0, "invalid-memory": 1,
                        "bounds-handles": 4, "cross-page": 1,
                        "unauthorized-int": 0, "budget-exhaustion": 0}[case]
    if len(handles) != expected_cleanup:
        reasons.append(f"expected {expected_cleanup} live handles at termination, found {len(handles)}")
    return reasons


def validate_case(case: str, text: str, exit_code: int | None, timed_out: bool) -> tuple[bool, list[str]]:
    reasons: list[str] = []
    if case not in CASES:
        return False, [f"unknown case {case}"]
    if timed_out or exit_code != QEMU_EXIT:
        reasons.append("QEMU did not exit through the expected bounded debug-exit path")
    if "|FAIL|" in text or "|PANIC|" in text or "GUI21|TERM|VALIDATION|FAIL" in text:
        reasons.append("failure, panic, or terminal validation marker present")
    storage_marker_count = text.count("GUI21|FS|SHARED-S01-PARSER|PASS")
    if case in ("positive", "recoverable-errors", "invalid-memory", "bounds-handles", "cross-page"):
        if storage_marker_count != 1:
            reasons.append("requested file services did not exercise the shared S-01 parser exactly once")
    elif storage_marker_count > 1:
        reasons.append("storage parser observation was duplicated")
    for marker in ("GUI21|CLEANUP|APPLICATION-HANDLES|PASS",
                   "GUI21|TERM|VALIDATION|PASS", "R11|KERNEL|CONTINUATION|PASS",
                   "R11|CLEANUP|NO-LEAK|PASS", "R11|RESULT|PASS"):
        if text.count(marker) != 1:
            reasons.append(f"expected exactly one marker {marker}")

    events = call_events(text)
    gui_traps = field(text, "GUI21|TRAP|VECTOR|")
    gui_errors = field(text, "GUI21|TRAP|ERROR|")
    gui_cpls = field(text, "GUI21|TRAP|CPL|")
    gui_cr3s = field(text, "GUI21|TRAP|CR3|")
    gui_eips = field(text, "GUI21|TRAP|RETURN-EIP|")
    resumes = [one(event, "GUI21|CALL|RESUME-EIP|") for event in events]
    expected_traps = 128 if case == "budget-exhaustion" else len(events)
    if case == "unauthorized-int":
        if (gui_traps != [13] or gui_errors != [IDT_GP_ERROR_INT30] or gui_cpls != [3]
                or len(events) != 0):
            reasons.append("unauthorized INT 30h lacks the exact IDT #GP selector error provenance")
    elif (len(gui_traps) != expected_traps or gui_traps != [33] * expected_traps
          or gui_errors != [0] * expected_traps or gui_cpls != [3] * expected_traps
          or len(gui_cr3s) != expected_traps or len(set(gui_cr3s)) != 1):
        reasons.append("INT 21h trap vector, error code, CPL, count, or private CR3 is inconsistent")
    if case not in ("unauthorized-int", "budget-exhaustion") and gui_eips != resumes:
        reasons.append("saved return EIP changed between trap entry and service continuation")
    if gui_cr3s:
        owners = field(text, "GUI21|HANDLE|OWNER-CR3|")
        if any(owner != gui_cr3s[0] for owner in owners):
            reasons.append("handle owner CR3 differs from the application's private CR3")
    if case == "budget-exhaustion":
        r11_eip = field(text, "R11|TRAP|EIP|")
        if len(gui_eips) != 128 or gui_eips[:127] != resumes or len(r11_eip) != 1 or gui_eips[-1:] != r11_eip:
            reasons.append("budget terminal attempt is missing or has inconsistent continuation provenance")
    if case == "unauthorized-int":
        r11_eip = field(text, "R11|TRAP|EIP|")
        if len(r11_eip) != 1 or gui_eips != r11_eip:
            reasons.append("unauthorized INT terminal EIP differs from the captured R11 trap frame")

    terminal_vector = field(text, "GUI21|TERM|VECTOR|")
    terminal_error = field(text, "GUI21|TERM|ERROR|")
    r11_vector = field(text, "R11|TRAP|VECTOR|")
    r11_error = field(text, "R11|TRAP|ERROR|")
    r11_cpl = short_hex_field(text, "R11|TRAP|CPL|")
    r11_cr3 = field(text, "R11|TRAP|CR3|")
    if (len(terminal_vector) != 1 or len(terminal_error) != 1 or len(r11_vector) != 1
            or r11_vector != terminal_vector or (r11_error and r11_error != terminal_error)
            or r11_cpl != [3] or (gui_cr3s and r11_cr3 != [gui_cr3s[0]])):
        reasons.append("terminal R11 trap provenance does not match the service terminal state")

    expected_status = {"positive": 42, "recoverable-errors": 43, "invalid-memory": 44,
                       "bounds-handles": 45, "cross-page": 46,
                       "unauthorized-int": 0xE3, "budget-exhaustion": 0xE5}[case]
    if field(text, "GUI21|TERM|EXIT-STATUS|") != [expected_status]:
        reasons.append("terminal status differs from the scenario's expected result")
    auto_closed = field(text, "GUI21|HANDLE|AUTO-CLOSED|")
    open_before = field(text, "GUI21|HANDLE|OPEN-BEFORE-TERMINAL|")
    expected_cleanup = {"positive": 1, "recoverable-errors": 0, "invalid-memory": 1,
                        "bounds-handles": 4, "cross-page": 1,
                        "unauthorized-int": 0, "budget-exhaustion": 0}[case]
    expected_highwater = {"positive": 2, "recoverable-errors": 1, "invalid-memory": 1,
                          "bounds-handles": 4, "cross-page": 1,
                          "unauthorized-int": 0, "budget-exhaustion": 0}[case]
    if auto_closed != [expected_cleanup] or open_before != [expected_cleanup]:
        reasons.append("automatic handle cleanup count does not match the live-handle set")
    if field(text, "GUI21|HANDLE|HIGH-WATER|") != [expected_highwater]:
        reasons.append("handle high-water accounting is incorrect")
    if field(text, "GUI21|BUDGET|CALLS|") != [128 if case == "budget-exhaustion" else len(events)]:
        reasons.append("service budget call count is inconsistent")
    if case == "budget-exhaustion":
        if field(text, "GUI21|BUDGET|SUCCEEDED|") != [127] or field(text, "GUI21|BUDGET|REJECTED|") != [1]:
            reasons.append("budget exhaustion must be exactly 127 accepted calls and one rejected request")
    elif case == "unauthorized-int":
        if field(text, "GUI21|BUDGET|SUCCEEDED|") != [0] or field(text, "GUI21|BUDGET|REJECTED|") != [0]:
            reasons.append("unauthorized interrupt incorrectly entered the DOS service budget")
    else:
        expected_rejected = sum(field(event, "GUI21|CALL|CF-OUT|") == [1] for event in events)
        if (field(text, "GUI21|BUDGET|SUCCEEDED|") != [len(events) - expected_rejected]
                or field(text, "GUI21|BUDGET|REJECTED|") != [expected_rejected]):
            reasons.append("service success/rejection budget totals disagree with call results")

    reasons.extend(_validate_handles_and_reads(case, events))

    specs: dict[str, tuple[list[int], list[int], list[int]]] = {
        "positive": ([0x30, 0x09, 0x3D, 0x3F, 0x3F, 0x3F, 0x3E, 0x3D, 0x3F, 0x3F,
                      0x3D, 0x3F, 0x3E, 0x4C],
                     [0x1606, 0x0900, 5, 10, 29, 0, 0, 5, 0, 8, 6, 0, 0, 0x4C2A],
                     [0] * 14),
        "recoverable-errors": ([0x3D, 0x3D, 0x3F, 0x77, 0x3D, 0x3E, 0x3F, 0x4C],
                               [2, 5, 6, 1, 5, 0, 6, 0x4C2B], [1, 1, 1, 1, 0, 0, 1, 0]),
        "invalid-memory": ([0x3D, 0x3D, 0x3D, 0x3F, 0x3F, 0x3F, 0x3F, 0x4C],
                           [5, 5, 5, 5, 5, 5, 4, 0x4C2C], [1, 1, 0, 1, 1, 1, 0, 0]),
        "bounds-handles": ([0x09, 0x3D, 0x3F, 0x3D, 0x3E, 0x3F, 0x3D, 0x3D, 0x3D, 0x3E, 0x3D, 0x4C],
                           [13, 5, 13, 6, 6, 1, 7, 8, 4, 0, 6, 0x4C2D],
                           [1, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0]),
        "cross-page": ([0x3D, 0x3F, 0x4C], [5, 8, 0x4C2E], [0, 0, 0]),
        "budget-exhaustion": ([0x30] * 127, [0x1606] * 127, [0] * 127),
    }
    if case in specs:
        functions, results, carries = specs[case]
        reasons.extend(validate_call_sequence(text, functions, results, carries))
    if case == "positive":
        # Open call 3 uses distinctive sentinels to prove AX-only return semantics.
        event = events[2] if len(events) > 2 else ""
        if (one(event, "GUI21|CALL|EAX-IN|") != 0xA55A3D00
                or one(event, "GUI21|CALL|EAX-OUT|") != 0xA55A0005
                or one(event, "GUI21|CALL|EBX-IN|") != 0x89ABCDEF
                or one(event, "GUI21|CALL|BX-OUT|") != 0x89ABCDEF):
            reasons.append("AH=3Dh did not preserve BX and upper EAX while returning handle 5 in AX")
        if "GUI21|XSTATE|X87-XMM-MXCSR-GPRS|KERNEL-WITNESSED|PASS" not in text:
            reasons.append("extended-state PASS was not emitted after app and kernel witness checks")
        if "GUI21|EMPTY|ZERO-READ-DESTINATION-UNCHANGED|KERNEL-WITNESSED|PASS" not in text:
            reasons.append("empty-file zero-read destination was not confirmed unchanged")
        if one(text, "GUI21|XSTATE|EXPECTED-MXCSR|") != 0x3F80:
            reasons.append("non-default valid MXCSR sentinel was not confirmed")
    if case == "bounds-handles" and "GUI21|SERVICE|3E|INVALID-OR-CLOSED-HANDLE" not in text:
        reasons.append("invalid close negative control was not exercised")
    if case == "bounds-handles" and field(text, "GUI21|READ|DATA-FNV1A64|") == []:
        reasons.append("valid handle was not used after invalid close")
    return not reasons, reasons
