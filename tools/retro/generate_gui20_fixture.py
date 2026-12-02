#!/usr/bin/env python3
"""Generate self-authored GUI-20 LE specimens for bounded mediation tests."""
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

SOURCE = ROOT / "fixtures/retro-gui20-app.asm"
MODES = {
    "positive": 0,
    "unauthorized-port": 1,
    "outsb-supervisor": 2,
    "outsb-unmapped": 3,
    "rep-outsb": 4,
    "unsupported": 5,
    "budget": 6,
}


def generate(mode: str, output: Path, nasm: str) -> tuple[str, str]:
    with tempfile.TemporaryDirectory(prefix="protoos-gui20-") as tmp:
        code_path = Path(tmp) / "gui20.bin"
        command = [nasm, "-f", "bin", "-Wall", "-Werror", f"-DGUI20_MODE={MODES[mode]}", str(SOURCE), "-o", str(code_path)]
        subprocess.run(command, check=True, capture_output=True, text=True)
        code = code_path.read_bytes()
    image = bytearray(make_image(code))
    le = int.from_bytes(image[0x3C:0x40], "little")
    page_data_offset = int.from_bytes(image[le + 0x80:le + 0x84], "little")
    image[page_data_offset + 4096 + 32:page_data_offset + 4096 + 36] = struct.pack("<I", MODES[mode])
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(image)
    return hashlib.sha256(image).hexdigest(), "COMMAND: " + " ".join(command) + f"\ncode_bytes={len(code)}\nfixture_sha256={hashlib.sha256(image).hexdigest()}\n"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", choices=MODES, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--nasm", default="nasm")
    args = parser.parse_args()
    digest, details = generate(args.mode, args.output, args.nasm)
    print(details, end="")
    print(f"mode={args.mode} bytes={args.output.stat().st_size} sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
