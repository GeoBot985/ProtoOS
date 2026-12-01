#!/usr/bin/env python3
"""Generate bounded R11 LE images around source-controlled 32-bit NASM code."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "fixtures/retro-r11-app.asm"
GUI18_SOURCE = ROOT / "fixtures/retro-gui18-app.asm"
DEFAULT_OUT = ROOT / "specimens/retro-r11/synthetic.le"
GUI18_DEFAULT_OUT = ROOT / "specimens/retro-gui18/synthetic.le"
MODES = {
    "positive": 0,
    "wrong-result": 1,
    "code-page-write": 2,
    "kernel-read": 3,
    "kernel-write": 4,
    "data-exec": 5,
}
GUI18_MODES = {
    "gui18-positive": 0,
    "gui18-code-page-write": 1,
    "gui18-kernel-read": 2,
    "gui18-kernel-write": 3,
    "gui18-data-exec": 4,
    "gui18-selector-privilege": 5,
    "gui18-wrong-result": 6,
}


def make_image(code: bytes) -> bytes:
    if not 1 <= len(code) <= 4096:
        raise ValueError(f"application code must be 1..4096 bytes, got {len(code)}")
    h = 64
    object_off = 0xC4
    page_off = object_off + 48
    fixpage_off = page_off + 16
    fixrec_off = fixpage_off + 20
    fixup = bytes((7, 0x10)) + struct.pack("<HBI", 1, 2, 8)
    file_pages = h + fixrec_off + len(fixup)
    payload = bytearray(8192)
    payload[: len(code)] = code
    payload[4096 + 8 : 4096 + 12] = struct.pack("<I", 17)
    payload[4096 + 12 : 4096 + 16] = struct.pack("<I", 25)
    payload[4096 + 16 : 4096 + 20] = bytes(4)
    payload[4096 + 20 : 4096 + 24] = bytes(4)
    payload[4096 + 24 : 4096 + 28] = bytes(4)  # kernel-private test pointer, seeded before mapping

    image = bytearray(file_pages) + payload
    image[:2] = b"MZ"
    image[2:4] = struct.pack("<H", len(image) % 512 or 512)
    image[4:6] = struct.pack("<H", (len(image) + 511) // 512)
    image[8:10] = struct.pack("<H", 4)
    image[0x3C:0x40] = struct.pack("<I", h)
    image[h : h + 4] = b"LE\0\0"

    def w16(offset: int, value: int) -> None:
        image[h + offset : h + offset + 2] = struct.pack("<H", value)

    def w32(offset: int, value: int) -> None:
        image[h + offset : h + offset + 4] = struct.pack("<I", value)

    w32(4, 0)
    w16(8, 2)
    w16(10, 1)
    w32(0x14, 4)
    w32(0x18, 1)
    w32(0x1C, 0)
    w32(0x20, 2)
    w32(0x24, 0x1FFF)
    w32(0x28, 4096)
    w32(0x2C, 4096)
    w32(0x30, 20 + len(fixup))
    w32(0x38, 0)
    w32(0x40, object_off)
    w32(0x44, 2)
    w32(0x48, page_off)
    w32(0x68, fixpage_off)
    w32(0x6C, fixrec_off)
    w32(0x80, file_pages)

    image[h + object_off : h + object_off + 24] = struct.pack(
        "<IIIIII", 8192, 0x10000, 5, 1, 2, 0
    )
    image[h + object_off + 24 : h + object_off + 48] = struct.pack(
        "<IIIIII", 8192, 0x20000, 3, 3, 2, 0
    )
    for index, (physical, kind) in enumerate(((1, 0), (0, 3), (2, 0), (0, 3))):
        image[h + page_off + index * 4 : h + page_off + index * 4 + 4] = bytes(
            (physical >> 16, (physical >> 8) & 0xFF, physical & 0xFF, kind)
        )
    for index, value in enumerate((0, 9, 9, 9, 9)):
        image[h + fixpage_off + index * 4 : h + fixpage_off + index * 4 + 4] = struct.pack(
            "<I", value
        )
    image[h + fixrec_off : h + fixrec_off + len(fixup)] = fixup
    image[file_pages:] = payload
    return bytes(image)


def make_gui18_image(code: bytes) -> bytes:
    if not 1 <= len(code) <= 8192:
        raise ValueError(f"GUI-18 application code must be 1..8192 bytes, got {len(code)}")
    h = 64
    object_off = 0xC4
    page_off = object_off + 48
    fixpage_off = page_off + 16
    fixrec_off = fixpage_off + 20
    selector = bytes((0x02, 0x00)) + struct.pack("<HB", 1, 2)
    offset_upper = bytes((0x07, 0x10)) + struct.pack("<HBI", 4094, 2, 8)
    offset_continuation = bytes((0x07, 0x10)) + struct.pack("<HBI", 0xFFFE, 2, 8)
    records = (selector, offset_upper, offset_continuation)
    per_page = (selector + offset_upper, offset_continuation, b"", b"")
    record_data = b"".join(per_page)
    payload = bytearray(3 * 4096)
    payload[: len(code)] = code
    payload[2 * 4096 + 8 : 2 * 4096 + 12] = struct.pack("<I", 17)
    payload[2 * 4096 + 12 : 2 * 4096 + 16] = struct.pack("<I", 25)
    payload[2 * 4096 + 16 : 2 * 4096 + 20] = bytes(4)
    payload[2 * 4096 + 24 : 2 * 4096 + 28] = bytes(4)
    file_pages = h + fixrec_off + len(record_data)
    image = bytearray(file_pages) + payload
    image[:2] = b"MZ"
    image[2:4] = struct.pack("<H", len(image) % 512 or 512)
    image[4:6] = struct.pack("<H", (len(image) + 511) // 512)
    image[8:10] = struct.pack("<H", 4)
    image[0x3C:0x40] = struct.pack("<I", h)
    image[h : h + 4] = b"LE\0\0"

    def w16(offset: int, value: int) -> None:
        image[h + offset : h + offset + 2] = struct.pack("<H", value)

    def w32(offset: int, value: int) -> None:
        image[h + offset : h + offset + 4] = struct.pack("<I", value)

    w32(4, 0)
    w16(8, 2)
    w16(10, 1)
    w32(0x14, 4)
    w32(0x18, 1)
    w32(0x1C, 0)
    w32(0x20, 2)
    w32(0x24, 0x1FFF)
    w32(0x28, 4096)
    w32(0x2C, 4096)
    w32(0x30, 20 + len(record_data))
    w32(0x38, 0)
    w32(0x40, object_off)
    w32(0x44, 2)
    w32(0x48, page_off)
    w32(0x68, fixpage_off)
    w32(0x6C, fixrec_off)
    w32(0x80, file_pages)
    image[h + object_off : h + object_off + 24] = struct.pack(
        "<IIIIII", 8192, 0x10000, 5, 1, 2, 0
    )
    image[h + object_off + 24 : h + object_off + 48] = struct.pack(
        "<IIIIII", 8192, 0x20000, 3, 3, 2, 0
    )
    for index, (physical, kind) in enumerate(((1, 0), (2, 0), (3, 0), (0, 3))):
        image[h + page_off + index * 4 : h + page_off + index * 4 + 4] = bytes(
            (physical >> 16, (physical >> 8) & 0xFF, physical & 0xFF, kind)
        )
    offsets = [0]
    for page_records in per_page:
        offsets.append(offsets[-1] + len(page_records))
    for index, value in enumerate(offsets):
        image[h + fixpage_off + index * 4 : h + fixpage_off + index * 4 + 4] = struct.pack("<I", value)
    image[h + fixrec_off : h + fixrec_off + len(record_data)] = record_data
    image[file_pages:] = payload
    return bytes(image)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", choices=tuple(MODES) + tuple(GUI18_MODES), default="positive")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--nasm", default="nasm")
    args = parser.parse_args()
    if args.output is None:
        args.output = GUI18_DEFAULT_OUT if args.mode in GUI18_MODES else DEFAULT_OUT
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="protoos-r11-fixture-") as tmp:
        code_path = Path(tmp) / "app.bin"
        gui18 = args.mode in GUI18_MODES
        command = [
            args.nasm,
            "-f",
            "bin",
            "-Wall",
            "-Werror",
            f"-D {'GUI18_MODE' if gui18 else 'R11_MODE'}={GUI18_MODES[args.mode] if gui18 else MODES[args.mode]}",
            str(GUI18_SOURCE if gui18 else SOURCE),
            "-o",
            str(code_path),
        ]
        print("COMMAND:", " ".join(command))
        subprocess.run(command, check=True)
        code = code_path.read_bytes()
    image = make_gui18_image(code) if args.mode in GUI18_MODES else make_image(code)
    args.output.write_bytes(image)
    print(
        f"fixture={args.output} mode={args.mode} code_bytes={len(code)} "
        f"bytes={len(image)} sha256={hashlib.sha256(image).hexdigest()}"
    )


if __name__ == "__main__":
    main()
