#!/usr/bin/env python3
"""Build small REM-02 LE specimens with independently checked data bytes."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile
import sys

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
sys.path.insert(0, str(REPO / "tools/retro"))
from generate_r11_fixture import make_image  # noqa: E402

SOURCES = {
    "no-file": (REPO / "fixtures/rem02-no-file.asm", bytes(range(0xA0, 0xC4))),
    "dpmi": (REPO / "fixtures/rem02-dpmi.asm", bytes(0x40 + 3 * i for i in range(36))),
}


def generate(name: str, nasm: str, output: Path) -> dict[str, object]:
    source, data = SOURCES[name]
    with tempfile.TemporaryDirectory(prefix="protoos-rem02-") as temporary:
        code = Path(temporary) / f"{name}.bin"
        command = [nasm, "-f", "bin", "-Wall", "-Werror", str(source), "-o", str(code)]
        result = subprocess.run(command, check=True, capture_output=True, text=True)
        image = bytearray(make_image(code.read_bytes()))
    le = struct.unpack_from("<I", image, 0x3C)[0]
    payload = struct.unpack_from("<I", image, le + 0x80)[0]
    image[payload + 4096 + 160 : payload + 4096 + 196] = data
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(image)
    return {"name": name, "source": source.relative_to(REPO).as_posix(),
            "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
            "fixture_sha256": hashlib.sha256(image).hexdigest(), "fixture_bytes": len(image),
            "data_offset": 160, "data_hex": data.hex(), "command": command,
            "nasm_output": result.stdout + result.stderr}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--name", choices=(*SOURCES, "all"), default="all")
    parser.add_argument("--nasm", required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args()
    names = SOURCES if args.name == "all" else (args.name,)
    rows = [generate(name, args.nasm, args.output_dir / f"{name}.fixture.le") for name in names]
    for row in rows:
        print(f"{row['name']}|fixture_sha256|{row['fixture_sha256']}|bytes|{row['fixture_bytes']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
