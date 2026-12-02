#!/usr/bin/env python3
"""Assemble self-authored GUI-21 LE service specimens."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/retro"))
from generate_r11_fixture import make_image  # noqa: E402

SOURCE = ROOT / "fixtures/retro-gui21-app.asm"
MODES = {"positive": 0, "recoverable-errors": 1, "invalid-memory": 2,
         "bounds-handles": 3, "cross-page": 4, "unauthorized-int": 5,
         "budget-exhaustion": 6}
DATA_BASE = 4096


def generate(mode: str, output: Path, nasm: str) -> tuple[str, str]:
    with tempfile.TemporaryDirectory(prefix="protoos-gui21-") as tmp:
        code_path = Path(tmp) / "gui21.bin"
        command = [nasm, "-f", "bin", "-Wall", "-Werror", f"-DGUI21_MODE={MODES[mode]}",
                   str(SOURCE), "-o", str(code_path)]
        subprocess.run(command, check=True, capture_output=True, text=True)
        code = code_path.read_bytes()
    image = bytearray(make_image(code))
    le = int.from_bytes(image[0x3c:0x40], "little")
    page_data_offset = int.from_bytes(image[le + 0x80:le + 0x84], "little")
    data_at = page_data_offset + DATA_BASE
    data = memoryview(image)[data_at:data_at + 8192]
    struct.pack_into("<I", data, 32, MODES[mode])
    data[64:64 + len(b"GUI-21 DOS service output$")] = b"GUI-21 DOS service output$"
    data[640:640 + len(b"GUI21 XSTATE SENTINELS PASS$")] = b"GUI21 XSTATE SENTINELS PASS$"
    data[128:137] = b"TEST.TXT\0"
    data[144:153] = b"DATA.BIN\0"
    data[160:169] = b"NONE.TXT\0"
    data[176:186] = b"EMPTY.BIN\0"
    struct.pack_into("<I", data, 112, 0x3F80)  # valid non-default MXCSR sentinel
    data[2048:2304] = b"A" * 256
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(image)
    digest = hashlib.sha256(image).hexdigest()
    details = ("COMMAND: " + " ".join(command) + f"\ncode_bytes={len(code)}\n"
               f"fixture_bytes={len(image)}\nfixture_sha256={digest}\n")
    return digest, details


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", choices=tuple(MODES), required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--nasm", default="nasm")
    args = parser.parse_args()
    digest, details = generate(args.mode, args.output, args.nasm)
    print(details, end="")
    print(f"mode={args.mode} sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
