#!/usr/bin/env python3
"""Reassemble and verify the small R2 32-bit flat-binary specimen."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
SOURCE = ROOT / "fixtures/r2-compat32.asm"
PINNED = ROOT / "fixtures/r2-compat32.bin"


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true", help="update the tracked flat-binary fixture")
    args = parser.parse_args()
    nasm = shutil.which("nasm")
    if nasm is None:
        raise SystemExit("nasm is required to reproduce the R2 fixture")
    with tempfile.TemporaryDirectory(prefix="protoos-r2-fixture-") as temp:
        output = Path(temp) / "r2-compat32.bin"
        command = [nasm, "-f", "bin", "-Wall", "-Werror", str(SOURCE), "-o", str(output)]
        print("COMMAND:", " ".join(command))
        subprocess.run(command, check=True)
        assembled = output.read_bytes()
    if not assembled or len(assembled) > 4096:
        raise SystemExit(f"fixture size must be 1..4096 bytes, got {len(assembled)}")
    if args.write:
        PINNED.write_bytes(assembled)
        print(f"WROTE {PINNED.relative_to(ROOT)} bytes={len(assembled)} sha256={sha256(assembled)}")
        return
    if not PINNED.is_file():
        raise SystemExit(f"missing tracked fixture: {PINNED}")
    pinned = PINNED.read_bytes()
    if pinned != assembled:
        raise SystemExit("tracked R2 fixture differs from NASM output")
    print(f"R2 fixture PASS bytes={len(pinned)} sha256={sha256(pinned)} nasm={subprocess.check_output([nasm, '-v'], text=True).strip()}")


if __name__ == "__main__":
    main()
