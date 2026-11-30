#!/usr/bin/env python3
"""Generate the synthetic, non-executable R10 LE specimen deterministically."""
from __future__ import annotations
import hashlib
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "specimens/retro-r10/synthetic.le"

def main() -> None:
    h = 64
    object_off, page_off, fixpage_off, fixrec_off = 0xC4, 0xC4 + 48, 0xC4 + 48 + 16, 0xC4 + 48 + 16 + 20
    records = bytearray()
    for source, target, target_off in ((4094, 2, 8), (0xFFFE, 2, 8), (20, 2, 40)):
        records += bytes((7, 0x10)) + struct.pack("<HBI", source, target, target_off)
    file_pages = h + fixrec_off + len(records)
    payload = bytearray(8192)
    payload[0:8] = b"R10-NOEX"
    payload[16:20] = b"CODE"
    payload[4096 + 20:4096 + 24] = b"DATA"
    image = bytearray(file_pages) + payload
    image[0:2] = b"MZ"
    image[2:4] = struct.pack("<H", len(image) % 512 or 512)
    image[4:6] = struct.pack("<H", (len(image) + 511) // 512)
    image[8:10] = struct.pack("<H", 4)
    image[0x3C:0x40] = struct.pack("<I", h)
    image[h:h+4] = b"LE\0\0"
    def w16(off: int, value: int) -> None: image[h+off:h+off+2] = struct.pack("<H", value)
    def w32(off: int, value: int) -> None: image[h+off:h+off+4] = struct.pack("<I", value)
    w32(4, 0); w16(8, 2); w16(10, 1); w32(0x14, 4); w32(0x18, 1); w32(0x1C, 0)
    w32(0x20, 2); w32(0x24, 0x1FFF); w32(0x28, 4096); w32(0x2C, 4096)
    w32(0x30, 20 + len(records)); w32(0x38, 0); w32(0x40, object_off); w32(0x44, 2)
    w32(0x48, page_off); w32(0x68, fixpage_off); w32(0x6C, fixrec_off); w32(0x80, file_pages)
    # Object records: size, preferred base, R/W/X flags, first logical page, page count, reserved.
    image[h+object_off:h+object_off+24] = struct.pack("<IIIIII", 8192, 0x10000, 5, 1, 2, 0)
    image[h+object_off+24:h+object_off+48] = struct.pack("<IIIIII", 8192, 0x20000, 3, 3, 2, 0)
    # 3-byte big-endian physical-page number + type (0=data, 3=zero).
    for i, (physical, typ) in enumerate(((1,0),(0,3),(2,0),(0,3))):
        image[h+page_off+i*4:h+page_off+i*4+4] = bytes((physical >> 16, physical >> 8 & 255, physical & 255, typ))
    offsets = (0, 9, 18, 27, 27)
    for i, value in enumerate(offsets): image[h+fixpage_off+i*4:h+fixpage_off+i*4+4] = struct.pack("<I", value)
    image[h+fixrec_off:h+fixrec_off+len(records)] = records
    image[file_pages:] = payload
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(image)
    print(f"fixture={OUT}")
    print(f"bytes={len(image)} sha256={hashlib.sha256(image).hexdigest()}")

if __name__ == "__main__": main()
