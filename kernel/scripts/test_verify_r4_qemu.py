#!/usr/bin/env python3
"""Mutation controls for the fail-closed R4 serial validator."""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from verify_r4_qemu import EXPECTED_RESULT, EXIT_THUNK_EIP, STACK_BASE, SUCCESS_EXIT, validate

SPECIMEN = {"imports": [
    {"name": "GetTickCount", "iat_va": 0x40003050},
    {"name": "ExitProcess", "iat_va": 0x40003054},
]}

def hx(label: str, value: int) -> str:
    return f"{label}{value:016x}"

def positive(import_order: tuple[str, str] = ("GetTickCount", "ExitProcess")) -> str:
    function_events = []
    slots = {"GetTickCount": 0x40003050, "ExitProcess": 0x40003054}
    for name in import_order:
        function_events += [f"R4|IMPORT|FUNCTION|{name}", hx(f"R4|IAT|{name}|", slots[name])]
    lines = [
        "R4|START", "R4|IMPORT|DLL|KERNEL32.DLL", *function_events,
        "R4|MAP|ENTRY-BYTES|MATCH", "R4|THUNK|RX|PASS", "R4|THUNK|BYTES|PASS",
        "R4|IAT|PATCHED|PASS", "R4|G2|LOAD-MAP|PASS",
        hx("R4|PE|IMAGE_PAGES|", 4), hx("R4|RESOURCE|OWNED_DURING|", 6),
        hx("R4|RESOURCE|MAPPED_DURING|", 6), "R4|KERNEL|CONTINUATION|PASS",
        "R4|SUPERVISOR|SENTINEL|INTACT|PASS", hx("R4|RESULT|", EXPECTED_RESULT),
        "R4|G3|PE32-IMPORT-CALLS|PASS", hx("R4|CPU|CS|", 0x3b),
        hx("R4|CPU|SS|", 0x1b), hx("R4|CPU|EIP|", EXIT_THUNK_EIP),
        hx("R4|CPU|ESP|", STACK_BASE+4096), hx("R4|CPU|VECTOR|", 132), "R4|CPU|CPL|3",
        hx("R4|CPU|TICK_RETURN|", 0x12345678), "R4|RESOURCE|OWNED_AFTER|0000000000000000",
        "R4|RESOURCE|MAPPED_AFTER|0000000000000000", "R4|CLEANUP|PASS", "R4|MODE|PASS",
    ]
    lines += ["R4|IAT|SLOT|0000000040003050", "R4|IAT|SLOT|0000000040003054",
              "R4|IAT|ORIGINAL|0000000000003060", "R4|IAT|ORIGINAL|0000000000003070",
              "R4|IAT|PATCHED|0000000040010000", "R4|IAT|PATCHED|0000000040010010"]
    # Put these early evidence markers before mapped-state markers as emitted by the kernel.
    tail = lines[-6:]
    lines = lines[:-6]
    insert_at = lines.index("R4|IAT|PATCHED|PASS")
    lines[insert_at:insert_at] = tail
    return "\n".join(lines)+"\n"

class R4ValidatorControls(unittest.TestCase):
    def test_positive_transcript_passes(self):
        self.assertTrue(validate("positive", positive(), SUCCESS_EXIT, False, SPECIMEN)["pass"])
    def test_reversed_import_order_passes(self):
        transcript = positive(("ExitProcess", "GetTickCount"))
        self.assertTrue(validate("order", transcript, SUCCESS_EXIT, False, SPECIMEN)["pass"])
    def test_duplicate_success_marker_fails(self):
        text = positive()+"R4|G3|PE32-IMPORT-CALLS|PASS\n"
        self.assertFalse(validate("positive", text, SUCCESS_EXIT, False, SPECIMEN)["pass"])
    def test_missing_iat_marker_fails(self):
        text = positive().replace("R4|IAT|GetTickCount|0000000040003050\n", "")
        self.assertFalse(validate("positive", text, SUCCESS_EXIT, False, SPECIMEN)["pass"])
    def test_duplicate_function_marker_fails(self):
        text = positive()+"R4|IMPORT|FUNCTION|GetTickCount\n"
        self.assertFalse(validate("positive", text, SUCCESS_EXIT, False, SPECIMEN)["pass"])
    def test_missing_function_identity_fails(self):
        text = positive().replace("R4|IMPORT|FUNCTION|ExitProcess\n", "")
        self.assertFalse(validate("positive", text, SUCCESS_EXIT, False, SPECIMEN)["pass"])
    def test_wrong_result_fails(self):
        text = positive().replace(f"R4|RESULT|{EXPECTED_RESULT:016x}", f"R4|RESULT|{EXPECTED_RESULT^1:016x}")
        self.assertFalse(validate("positive", text, SUCCESS_EXIT, False, SPECIMEN)["pass"])
    def test_wrong_exit_status_fails(self):
        self.assertFalse(validate("positive", positive(), 0, False, SPECIMEN)["pass"])
    def test_timeout_fails(self):
        self.assertFalse(validate("positive", positive(), SUCCESS_EXIT, True, SPECIMEN)["pass"])

if __name__ == "__main__": unittest.main()
