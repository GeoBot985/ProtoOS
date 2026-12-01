"""Build a small, self-authored LE image for complete-relocation tests."""
from __future__ import annotations

import math
import struct
from pathlib import Path

from generate_gui16_le_specimen import record

HEADER = 64
LE_SIZE = 0xC4
PAGE = 4096
DATA = 0x400
FIXPAGE_REL = 0x120


def build_specimen() -> bytes:
    page1_records = b"".join((
        record(7, 0x10, 0x100, bytes((2,)) + struct.pack("<I", 0x20)),
        record(2, 0x00, 0x20, bytes((2,))),
        record(7, 0x10, PAGE - 2, bytes((2,)) + struct.pack("<I", 0x80)),
    ))
    page2_records = record(7, 0x10, -2, bytes((2,)) + struct.pack("<I", 0x80))
    page3_records = record(7, 0x10, 0x80, bytes((1,)) + struct.pack("<I", 0x130))
    all_records = page1_records + page2_records + page3_records
    fixrec_rel = FIXPAGE_REL + 4 * 4
    fixup_size = 4 * 4 + len(all_records)
    file_size = DATA + 3 * PAGE
    out = bytearray(file_size)
    out[:2] = b"MZ"
    pages = math.ceil(file_size / 512)
    struct.pack_into("<HHHH", out, 2, file_size % 512, pages, 0, 4)
    struct.pack_into("<H", out, 0x18, 0x1C)
    struct.pack_into("<I", out, 0x3C, HEADER)
    le = HEADER
    out[le:le + 4] = b"LE\0\0"
    struct.pack_into("<IHH", out, le + 4, 0, 2, 1)
    for offset, value in ((0x14, 3), (0x18, 1), (0x1C, 0x40),
                          (0x20, 2), (0x24, 0x100), (0x28, PAGE),
                          (0x2C, PAGE), (0x30, fixup_size),
                          (0x40, LE_SIZE), (0x44, 2),
                          (0x48, LE_SIZE + 48), (0x68, FIXPAGE_REL),
                          (0x6C, fixrec_rel), (0x80, DATA)):
        struct.pack_into("<I", out, le + offset, value)
    # Object 2 deliberately has one file-backed page and one virtual zero page.
    struct.pack_into("<IIIIII", out, le + LE_SIZE,
                     2 * PAGE, 0x10000, 0x2045, 1, 2, 0)
    struct.pack_into("<IIIIII", out, le + LE_SIZE + 24,
                     2 * PAGE, 0x50000, 0x2043, 3, 1, 0)
    map_at = le + LE_SIZE + 48
    for idx in range(3):
        out[map_at + idx * 4:map_at + idx * 4 + 4] = (idx + 1).to_bytes(3, "big") + b"\0"
    fixpage_at = le + FIXPAGE_REL
    offsets = [0, len(page1_records), len(page1_records) + len(page2_records), len(all_records)]
    for idx, value in enumerate(offsets):
        struct.pack_into("<I", out, fixpage_at + idx * 4, value)
    fixrec_at = le + fixrec_rel
    out[fixrec_at:fixrec_at + len(all_records)] = all_records
    out[DATA:DATA + PAGE] = b"\xA5" * PAGE
    out[DATA + PAGE:DATA + 2 * PAGE] = b"\x5A" * PAGE
    out[DATA + 2 * PAGE:DATA + 3 * PAGE] = b"\xC3" * PAGE
    out[DATA + 0x100:DATA + 0x104] = b"\xCC" * 4
    out[DATA + 0x20:DATA + 0x22] = b"\xDD" * 2
    out[DATA + PAGE - 2:DATA + PAGE] = b"\xE1\xE2"
    out[DATA + PAGE:DATA + PAGE + 2] = b"\xE3\xE4"
    out[DATA + 2 * PAGE + 0x80:DATA + 2 * PAGE + 0x84] = b"\xCC" * 4
    return bytes(out)


if __name__ == "__main__":
    target = Path(__file__).with_name("gui17_le_complete.bin")
    data = build_specimen()
    target.write_bytes(data)
    print(f"wrote {target.name}: {len(data)} inert bytes")
