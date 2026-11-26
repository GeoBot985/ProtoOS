#!/usr/bin/env python3
"""Positive and negative controls for boundary-boot evidence validation."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from verify_r3_entry_boundary import validate  # noqa: E402


def transcript() -> str:
    lines = [
        "R3|START",
        "R3|PE|ENTRY|0000000040001ffe",
        "R3|PE|COMPLETION_EIP|0000000040003005",
        "R3|PE|IMAGE_PAGES|0000000000000003",
        "R3|MAP|PAGE_VA|0000000040000000",
        "R3|MAP|PAGE_VA|0000000040001000",
        "R3|MAP|PAGE_VA|0000000040003000",
        "R3|MAP|PAGE_VA|0000000040020000",
        "R3|MAP|SUPERVISOR|PASS",
        "R3|MAP|PERMISSIONS|PASS",
        "R3|MAP|ENTRY-BYTES|MATCH",
        "R3|MAP|ENTRY-BYTES|COUNT|0000000000000002",
        "R3|MAP|TRAP-BYTES|CD84",
        "R3|G2|LOAD-MAP|PASS",
        "R3|KERNEL|CONTINUATION|PASS",
        "R3|SUPERVISOR|SENTINEL|INTACT|PASS",
        "R3|RESULT|0000000007f9afd5",
        "R3|G3|PE32-CPL3-EXECUTION|PASS",
        "R3|CPU|EIP|0000000040003007",
        "R3|CPU|CPL|3",
        "R3|RESOURCE|OWNED_DURING|0000000000000004",
        "R3|RESOURCE|MAPPED_DURING|0000000000000004",
        "R3|RESOURCE|OWNED_AFTER|0000000000000000",
        "R3|RESOURCE|MAPPED_AFTER|0000000000000000",
        "R3|CLEANUP|PASS",
        "R3|MODE|PASS",
    ]
    return "\n".join(lines) + "\n"


def main() -> None:
    valid = transcript()
    assert validate(valid, 33, False)["pass"]
    assert not validate(valid, 35, False)["pass"]
    assert not validate(valid, 33, True)["pass"]
    assert not validate(valid.replace("COUNT|0000000000000002", "COUNT|0000000000000001"), 33, False)["pass"]
    assert not validate(valid.replace("R3|MAP|PAGE_VA|0000000040003000\n", ""), 33, False)["pass"]
    assert not validate(valid.replace("R3|G3|PE32-CPL3-EXECUTION|PASS\n", ""), 33, False)["pass"]
    assert not validate(valid + "R3|FAULT|SUPERVISOR|UNEXPECTED\n", 33, False)["pass"]
    assert not validate(valid + "PANIC: supervisor fault\n", 33, False)["pass"]
    print("R3 boundary validator controls PASS: one valid transcript and seven rejected mutations")


if __name__ == "__main__":
    main()
