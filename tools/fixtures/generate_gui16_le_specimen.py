"""Independent encoder for inert GUI-16 two-object LE test data."""
from __future__ import annotations

import math
import struct
from pathlib import Path

H = 64
LE_SIZE = 0xC4
PAGE = 4096
DATA = 0x400
FIXPAGE_REL = 0x120


def record(source_flags: int, target_flags: int, source: int,
           target_payload: bytes, source_list: tuple[int, ...] | None = None) -> bytes:
    if source_list is None:
        source_field = struct.pack("<H", source & 0xFFFF)
        tail = b""
    else:
        source_field = bytes((len(source_list),))
        tail = b"".join(struct.pack("<H", n & 0xFFFF) for n in source_list)
    return bytes((source_flags, target_flags)) + source_field + target_payload + tail


def build_specimen(selector_first: bool = False) -> bytes:
    first_record = (record(2, 0x10, 0x100, bytes((2,))) if selector_first else
                    record(7, 0x10, 0x100, bytes((2,)) + struct.pack("<I", 0x1234)))
    page1 = b"".join((
        first_record,
        record(5, 0x04, 0x200, bytes((2,)) + struct.pack("<HH", 0x100, 3)),
        record(0x27, 0x10, 0, bytes((1,)) + struct.pack("<I", 0x40), (0x20, 0x30)),
        record(7, 0x10, PAGE - 2, bytes((2,)) + struct.pack("<I", 0x200)),
    ))
    page2 = b"".join((
        record(7, 0x10, -2, bytes((2,)) + struct.pack("<I", 0x200)),
    ))
    all_records = page1 + page2
    fixup_size = 5 * 4 + len(all_records)
    fixrec_rel = FIXPAGE_REL + 5 * 4
    file_size = DATA + 4 * PAGE
    out = bytearray(file_size)
    out[:2] = b"MZ"
    pages = math.ceil(file_size / 512)
    struct.pack_into("<HHHH", out, 2, file_size % 512, pages, 0, 4)
    struct.pack_into("<H", out, 0x18, 0x1C)
    struct.pack_into("<I", out, 0x3C, H)

    le = H
    out[le:le + 4] = b"LE\0\0"
    struct.pack_into("<IHH", out, le + 4, 0, 2, 1)
    for offset, value in ((0x14, 4), (0x18, 1), (0x1C, 0x100),
                          (0x20, 2), (0x24, 0x2000), (0x28, PAGE),
                          (0x2C, PAGE), (0x30, fixup_size),
                          (0x40, LE_SIZE), (0x44, 2),
                          (0x48, LE_SIZE + 48), (0x68, FIXPAGE_REL),
                          (0x6C, fixrec_rel), (0x80, DATA)):
        struct.pack_into("<I", out, le + offset, value)
    struct.pack_into("<IIIIII", out, le + LE_SIZE,
                     PAGE * 2, 0x10000, 0x2045, 1, 2, 0)
    struct.pack_into("<IIIIII", out, le + LE_SIZE + 24,
                     PAGE * 2, 0x20000, 0x2043, 3, 2, 0)
    map_at = le + LE_SIZE + 48
    for idx in range(4):
        out[map_at + idx * 4:map_at + idx * 4 + 4] = (idx + 1).to_bytes(3, "big") + b"\0"
    fixpage_at = le + FIXPAGE_REL
    offsets = [0, len(page1), len(all_records), len(all_records), len(all_records)]
    for idx, value in enumerate(offsets):
        struct.pack_into("<I", out, fixpage_at + idx * 4, value)
    fixrec_at = le + fixrec_rel
    out[fixrec_at:fixrec_at + len(all_records)] = all_records

    out[DATA:DATA + 2 * PAGE] = b"\xA5" * (2 * PAGE)
    out[DATA + 2 * PAGE:DATA + 4 * PAGE] = b"\x5A" * (2 * PAGE)
    for offset, width in ((0x100, 4), (0x200, 2), (0x20, 4), (0x30, 4), (PAGE - 2, 4)):
        out[DATA + offset:DATA + offset + width] = b"\xCC" * width
    return bytes(out)


if __name__ == "__main__":
    target = Path(__file__).with_name("gui16_le_two_object.bin")
    content = build_specimen()
    target.write_bytes(content)
    print(f"wrote {target.name}: {len(content)} inert bytes")
