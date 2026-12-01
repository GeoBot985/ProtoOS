"""Independently encoded, non-executable specimen for GUI-15 LE parsing tests."""
from __future__ import annotations

import struct
from pathlib import Path

MZ_SIZE = 64
LE_HEADER_SIZE = 0xC4
PAGE_SIZE = 4096
DATA_OFFSET = 0x200


def build_specimen(single_object: bool = False) -> bytes:
    """Construct an LE wrapper directly from field offsets, without production parser calls."""
    object_count = 1 if single_object else 2
    page_count = 2 if single_object else 3
    le = bytearray(LE_HEADER_SIZE)
    le[0:4] = b"LE\0\0"
    struct.pack_into("<IHH", le, 4, 0, 2, 1)
    struct.pack_into("<I", le, 0x14, page_count)
    struct.pack_into("<I", le, 0x18, 1)
    struct.pack_into("<I", le, 0x1C, 0x100)
    struct.pack_into("<I", le, 0x20, 1 if single_object else 2)
    struct.pack_into("<I", le, 0x24, 0x1100 if single_object else 0x2000)
    struct.pack_into("<I", le, 0x28, PAGE_SIZE)
    struct.pack_into("<I", le, 0x2C, 256)
    struct.pack_into("<I", le, 0x30, (page_count + 1) * 4)
    object_rel = LE_HEADER_SIZE
    map_rel = object_rel + object_count * 24
    struct.pack_into("<I", le, 0x40, object_rel)
    struct.pack_into("<I", le, 0x44, object_count)
    struct.pack_into("<I", le, 0x48, map_rel)
    struct.pack_into("<I", le, 0x68, 0x100)
    struct.pack_into("<I", le, 0x6C, 0x100 + (page_count + 1) * 4)
    struct.pack_into("<I", le, 0x80, DATA_OFFSET)

    rows = [(0x1100, 0x10000, 0x2047 if single_object else 0x2045, 1, 2, 0)]
    if not single_object:
        rows.append((0x2000, 0x12000, 0x2003, 3, 1, 0))
    object_bytes = b"".join(struct.pack("<IIIIII", *row) for row in rows)
    entries = [(1, 0), (2, 0)]
    if not single_object:
        entries.append((0, 3))
    page_bytes = b"".join(number.to_bytes(3, "big") + bytes([kind]) for number, kind in entries)
    fixup_bytes = bytes((page_count + 1) * 4)

    total_size = DATA_OFFSET + PAGE_SIZE + 256
    out = bytearray(total_size)
    out[0:2] = b"MZ"
    struct.pack_into("<HHHH", out, 2, MZ_SIZE, 1, 0, 4)
    struct.pack_into("<H", out, 0x18, 0x1C)
    struct.pack_into("<I", out, 0x3C, MZ_SIZE)
    out[MZ_SIZE:MZ_SIZE + LE_HEADER_SIZE] = le
    object_start = MZ_SIZE + object_rel
    map_start = MZ_SIZE + map_rel
    fixpage_start = MZ_SIZE + 0x100
    fixrec_start = MZ_SIZE + 0x100 + (page_count + 1) * 4
    assert object_start + len(object_bytes) == map_start
    assert map_start + len(page_bytes) <= fixpage_start
    assert fixpage_start + len(fixup_bytes) == fixrec_start
    assert fixrec_start <= DATA_OFFSET
    assert MZ_SIZE + 0x100 + (page_count + 1) * 4 == fixrec_start
    out[object_start:object_start + len(object_bytes)] = object_bytes
    out[map_start:map_start + len(page_bytes)] = page_bytes
    out[fixpage_start:fixpage_start + len(fixup_bytes)] = fixup_bytes

    # Inert payload for two file-backed pages. The second physical page is
    # partial; the third logical page in the pair fixture is explicitly zero.
    out[DATA_OFFSET:DATA_OFFSET + PAGE_SIZE] = b"A" * PAGE_SIZE
    out[DATA_OFFSET + PAGE_SIZE:] = b"B" * 256

    assert MZ_SIZE + LE_HEADER_SIZE == MZ_SIZE + 0xC4
    assert out[MZ_SIZE:MZ_SIZE + 2] == b"LE"
    assert total_size == DATA_OFFSET + PAGE_SIZE + 256
    return bytes(out)


def main() -> None:
    out = Path(__file__).with_name("gui15_le_two_object.bin")
    specimen = build_specimen()
    out.write_bytes(specimen)
    print(f"wrote {out.name}: {len(specimen)} bytes")


if __name__ == "__main__":
    main()
