#!/usr/bin/env python3
"""Create a deterministic, external-tool FAT16 image for GUI-07."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

OUT = Path(os.environ.get("GUI07_FIXTURE_DIR", Path.home() / ".cache/protoos-gui07/fixtures"))
TOOLS = Path(os.environ.get("S01_FAT_TOOLS", Path.home() / ".cache/protoos-fat-tools/root"))
MKFS = TOOLS / "usr/bin/mkfs.fat.exe" if (TOOLS / "usr/bin/mkfs.fat.exe").is_file() else TOOLS / "sbin/mkfs.fat"
MTOOLS = TOOLS / "ucrt64/bin" if (TOOLS / "ucrt64/bin/mcopy.exe").is_file() else TOOLS / "bin"


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    payloads = OUT / "payloads"
    payloads.mkdir(exist_ok=True)
    image = OUT / "gui07-fat16.img"
    image.write_bytes(bytes(8 * 1024 * 1024))
    content = "".join(
        f"ProtoOS GUI-07 document line {index:02d}: read-only FAT data is visible in the desktop viewer.\r\n"
        for index in range(1, 41)
    ).encode("ascii")
    large_source = os.environ.get("GUI07_LARGE_DOCUMENT_SOURCE")
    large_content = (
        Path(large_source).read_bytes()
        if large_source
        else "".join(
            f"LARGE GUI-07 STREAMING LINE {index:04d}: bounded FAT reads remain demand driven and read only as the viewer scrolls.\r\n"
            for index in range(1, 121)
        ).encode("ascii")
    )
    if not large_content or b"\0" in large_content:
        raise ValueError("large-document input must be non-empty text without NUL bytes")
    (payloads / "PROTOOS.TXT").write_bytes(content)
    (payloads / "LARGE.TXT").write_bytes(large_content)
    (payloads / "ABOUT.TXT").write_bytes(b"Actual document bytes from the guest FAT16 volume.\r\nSecond line.\r\n")
    (payloads / "EMPTY.TXT").write_bytes(b"")
    (payloads / "BINARY.BIN").write_bytes(bytes(range(256)) * 4)
    (payloads / "SMALL.TXT").write_bytes(b"A short filesystem document.\r\n")

    mmd = MTOOLS / ("mmd.exe" if (MTOOLS / "mmd.exe").is_file() else "mmd")
    mcopy = MTOOLS / ("mcopy.exe" if (MTOOLS / "mcopy.exe").is_file() else "mcopy")
    env = os.environ.copy()
    env["MTOOLSRC"] = str(OUT / "mtools.conf")

    def run(command: list[str]) -> None:
        result = subprocess.run(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        if result.returncode:
            raise RuntimeError(f"command failed ({result.returncode}): {command}\n{result.stdout}")

    run([str(MKFS), "-F", "16", "-S", "512", "-s", "1", str(image)])
    disk = f"{image}"
    for directory in ("DOCUMENTS", "DOCUMENTS/PROJECTS", "EXAMPLES", "EMPTYDIR", "MANYFILES"):
        run([str(mmd), "-i", disk, f"::{directory}"])
    for source, destination in (
        ("PROTOOS.TXT", "::DOCUMENTS/PROJECTS/PROTOOS.TXT"),
        ("ABOUT.TXT", "::DOCUMENTS/ABOUT.TXT"),
        ("EMPTY.TXT", "::EXAMPLES/EMPTY.TXT"),
        ("BINARY.BIN", "::EXAMPLES/BINARY.BIN"),
        ("LARGE.TXT", "::EXAMPLES/LARGE.TXT"),
        ("SMALL.TXT", "::README.TXT"),
    ):
        run([str(mcopy), "-i", disk, str(payloads / source), destination])
    for index in range(20):
        item = payloads / f"F{index:02d}.TXT"
        item.write_text(f"Directory pagination item {index:02d}\r\n", encoding="ascii", newline="")
        run([str(mcopy), "-i", disk, str(item), f"::MANYFILES/F{index:02d}.TXT"])
    manifest = {
        "schema": "protoos-gui07-fat-fixture-v1",
        "filesystem": "FAT16",
        "image": image.name,
        "image_bytes": image.stat().st_size,
        "image_sha256": digest(image),
        "document": "DOCUMENTS/PROJECTS/PROTOOS.TXT",
        "document_bytes": len(content),
        "document_sha256": hashlib.sha256(content).hexdigest(),
        "large_document": "EXAMPLES/LARGE.TXT",
        "large_document_bytes": len(large_content),
        "large_document_sha256": hashlib.sha256(large_content).hexdigest(),
        "large_document_source": "GUI07_LARGE_DOCUMENT_SOURCE" if large_source else "generated-default",
        "pagination_directory": "MANYFILES",
        "pagination_entries": 20,
        "generator_tools": {"mkfs.fat": str(MKFS), "mmd": str(mmd), "mcopy": str(mcopy)},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(manifest, indent=2, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"GUI-07 fixture generation failed: {exc}", file=sys.stderr)
        raise SystemExit(1)
