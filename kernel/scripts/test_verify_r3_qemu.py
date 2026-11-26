#!/usr/bin/env python3
"""Negative controls for the strict R3 guest evidence validator."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from verify_r3_qemu import MODES, validate_output  # noqa: E402


def sample(mode: str) -> str:
    expected = MODES[mode][2]
    if mode in {"unsupported-import", "malformed-pe", "fail-acquisition", "fail-copy", "fail-mapping"}:
        rejection = ("R3|REJECT|PE_UNSUPPORTED" if mode == "unsupported-import" else
                     "R3|REJECT|PE_MALFORMED" if mode == "malformed-pe" else None)
        lines = ["R3|START", "R3|REJECT|SAFE|PASS", "R3|REJECT|NO_USER_PTES|PASS"]
        if rejection:
            lines.append(rejection)
        lines.extend((expected, "R3|MODE|PASS", ""))
        return "\n".join(lines)
    lines = ["R3|START", "R3|PE|ENTRY|0000000040001000",
             "R3|PE|COMPLETION_EIP|0000000040001010", "R3|MAP|SUPERVISOR|PASS",
             "R3|MAP|PERMISSIONS|PASS", "R3|MAP|ENTRY-BYTES|MATCH",
             "R3|MAP|ENTRY-BYTES|COUNT|0000000000000008",
             "R3|MAP|TRAP-BYTES|CD84", "R3|G2|LOAD-MAP|PASS",
             "R3|KERNEL|CONTINUATION|PASS", "R3|SUPERVISOR|SENTINEL|INTACT|PASS"]
    if mode == "positive":
        lines.append("R3|RESULT|0000000007f9afd5")
    elif mode == "wrong-result":
        lines.append("R3|RESULT|REJECTED_VALUE|0000000007f9afd4")
    elif mode.startswith("fault-"):
        lines.extend(("R3|FAULT|CR2|0000000000002000",
                      f"R3|FAULT|ERROR|{(7 if mode == 'fault-write' else 5):016x}"))
    lines.append(expected)
    lines.extend(("R3|CPU|CS|000000000000003b", "R3|CPU|EIP|0000000040001010",
                  "R3|CPU|ESP|0000000040020ff0", "R3|CPU|SS|000000000000001b",
                  "R3|CPU|CPL|3", "R3|RESOURCE|OWNED_DURING|0000000000000005",
                  "R3|RESOURCE|MAPPED_DURING|0000000000000005",
                  "R3|RESOURCE|OWNED_AFTER|0000000000000000",
                  "R3|RESOURCE|MAPPED_AFTER|0000000000000000",
                  "R3|CLEANUP|PASS", "R3|MODE|PASS", ""))
    return "\n".join(lines)


def main() -> None:
    for mode in MODES:
        output = sample(mode)
        assert validate_output(mode, output, 33, False)["pass"], mode
        assert not validate_output(mode, output + MODES[mode][2] + "\n", 33, False)["pass"], f"duplicate {mode}"
        assert not validate_output(mode, output.replace(MODES[mode][2] + "\n", ""), 33, False)["pass"], f"missing {mode}"
        out_of_order = output.replace(MODES[mode][2] + "\n", "", 1).replace(
            "R3|START\n", "R3|START\n" + MODES[mode][2] + "\n", 1)
        assert not validate_output(mode, out_of_order, 33, False)["pass"], f"out of order {mode}"
        assert not validate_output(mode, output, 35, False)["pass"], f"exit {mode}"
        assert not validate_output(mode, output, 33, True)["pass"], f"timeout {mode}"
        assert not validate_output(mode, output + "R3|FAIL|injected\n", 33, False)["pass"], f"failure {mode}"
    print(f"R3 validator controls PASS: {len(MODES) * 7} negative/positive assertions")


if __name__ == "__main__":
    main()
