#!/usr/bin/env python3
"""Host checks for the crafted PE32 page-boundary specimen."""
from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from build_r3_entry_boundary import (  # noqa: E402
    ENTRY_RVA,
    RUN_FILE_OFFSET,
    RUN_RVA,
    TEXT_FILE_OFFSET,
    build,
)


def u16(data: bytearray, offset: int) -> int:
    return struct.unpack_from("<H", data, offset)[0]


def u32(data: bytearray, offset: int) -> int:
    return struct.unpack_from("<I", data, offset)[0]


def main() -> None:
    image = build()
    pe_offset = u32(image, 0x3C)
    coff = pe_offset + 4
    optional = coff + 20
    section_table = optional + u16(image, coff + 16)
    assert image[0:2] == b"MZ" and image[pe_offset:pe_offset + 4] == b"PE\0\0"
    assert u16(image, coff) == 0x014C and u16(image, optional) == 0x010B
    assert u32(image, optional + 16) == ENTRY_RVA
    text_entry_file = TEXT_FILE_OFFSET + ENTRY_RVA - 0x1000
    assert image[text_entry_file:text_entry_file + 2] == b"\xEB\xF0"
    assert text_entry_file + 8 > TEXT_FILE_OFFSET + 0x1000
    assert text_entry_file + 8 <= len(image)  # contiguous source bytes reproduce the unsafe read
    assert ENTRY_RVA + 2 == 0x2000

    section_count = u16(image, coff + 2)
    sections = {}
    for index in range(section_count):
        at = section_table + index * 40
        name = bytes(image[at:at + 8].split(b"\0", 1)[0])
        sections[name] = {
            "va": u32(image, at + 12),
            "raw_size": u32(image, at + 16),
            "raw_offset": u32(image, at + 20),
        }
    assert sections[b".text"] == {"va": 0x1000, "raw_size": 0x1000, "raw_offset": 0x200}
    assert sections[b".entry"] == {"va": RUN_RVA, "raw_size": 0x200, "raw_offset": RUN_FILE_OFFSET}
    assert RUN_RVA > 0x2000  # the immediately following page has no section

    short_target = ENTRY_RVA + 2 + struct.unpack("b", image[text_entry_file + 1:text_entry_file + 2])[0]
    assert short_target == 0x1FF0
    near_offset = TEXT_FILE_OFFSET + short_target - 0x1000
    assert image[near_offset] == 0xE9
    near_displacement = struct.unpack_from("<i", image, near_offset + 1)[0]
    assert short_target + 5 + near_displacement == RUN_RVA
    assert image[RUN_FILE_OFFSET + 5:RUN_FILE_OFFSET + 7] == b"\xCD\x84"
    print("R3 boundary specimen host tests PASS: backward jump, unmapped gap, reachable completion")


if __name__ == "__main__":
    main()
