#!/usr/bin/env python3
"""Build a deterministic, self-authored FAT16 volume for GUI-21."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import struct

SECTOR = 512
TOTAL_SECTORS = 8192
RESERVED = 1
FAT_COUNT = 2
FAT_SECTORS = 32
ROOT_ENTRIES = 512
ROOT_SECTORS = ROOT_ENTRIES * 32 // SECTOR
DATA_START = RESERVED + FAT_COUNT * FAT_SECTORS + ROOT_SECTORS

FILES = {
    "TEST.TXT": b"ProtoOS GUI21 FAT service says hello.\r\n",
    "DATA.BIN": bytes((0x00, 0x41, 0x80, 0xff, 0x0a, 0x7f, 0x22, 0x00)),
    "EMPTY.BIN": b"",
}


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def build() -> tuple[bytes, dict]:
    image = bytearray(TOTAL_SECTORS * SECTOR)
    boot = memoryview(image)[:SECTOR]
    boot[0:3] = b"\xeb\x3c\x90"
    boot[3:11] = b"PROTOOS "
    struct.pack_into("<HBHBHHBHHHII", boot, 11, SECTOR, 1, RESERVED, FAT_COUNT,
                     ROOT_ENTRIES, TOTAL_SECTORS, 0xf8, FAT_SECTORS, 32, 64, 0, 0)
    boot[36] = 0x80
    boot[38] = 0x29
    struct.pack_into("<I", boot, 39, 0x21_0001)
    boot[43:54] = b"PROTOOS    "
    boot[54:62] = b"FAT16   "
    boot[62:510] = bytes(448)
    boot[510:512] = b"\x55\xaa"

    fat = bytearray(FAT_SECTORS * SECTOR)
    struct.pack_into("<HH", fat, 0, 0xfff8, 0xffff)
    next_cluster = 2
    allocations: dict[str, int] = {}
    for name, content in FILES.items():
        if not content:
            allocations[name] = 0
            continue
        count = (len(content) + SECTOR - 1) // SECTOR
        first = next_cluster
        allocations[name] = first
        for index in range(count):
            cluster = next_cluster + index
            following = cluster + 1 if index + 1 < count else 0xffff
            struct.pack_into("<H", fat, cluster * 2, following)
        start = (DATA_START + (first - 2)) * SECTOR
        image[start:start + len(content)] = content
        next_cluster += count
    for index in range(FAT_COUNT):
        start = (RESERVED + index * FAT_SECTORS) * SECTOR
        image[start:start + len(fat)] = fat

    root_start = (RESERVED + FAT_COUNT * FAT_SECTORS) * SECTOR
    for index, (name, content) in enumerate(FILES.items()):
        base, dot, ext = name.partition(".")
        raw_name = base.encode("ascii").ljust(8, b" ") + ext.encode("ascii").ljust(3, b" ")
        entry = root_start + index * 32
        image[entry:entry + 11] = raw_name
        image[entry + 11] = 0x20
        struct.pack_into("<HHHHHHHI", image, entry + 14, 0, 0x21, 0x21, 0, 0,
                         0x21, allocations[name], len(content))
    image[root_start + len(FILES) * 32] = 0

    # Independently read the BPB, root directory and every file's cluster chain.
    if image[510:512] != b"\x55\xaa":
        raise ValueError("missing boot signature")
    bps, spc, reserved, fats, root_entries, sectors = struct.unpack_from("<HBHBHH", image, 11)
    if (bps, spc, reserved, fats, root_entries, sectors) != (SECTOR, 1, RESERVED, FAT_COUNT, ROOT_ENTRIES, TOTAL_SECTORS):
        raise ValueError("unexpected BPB")
    cluster_count = sectors - (reserved + fats * FAT_SECTORS + ROOT_SECTORS)
    if not 4085 <= cluster_count < 65525:
        raise ValueError(f"not a valid FAT16 cluster count: {cluster_count}")
    verified = {}
    for index, (name, expected) in enumerate(FILES.items()):
        entry = root_start + index * 32
        base, _, ext = name.partition(".")
        if image[entry:entry + 11] != base.encode().ljust(8, b" ") + ext.encode().ljust(3, b" "):
            raise ValueError(f"directory entry mismatch for {name}")
        size = struct.unpack_from("<I", image, entry + 28)[0]
        cluster = struct.unpack_from("<H", image, entry + 26)[0]
        if size != len(expected):
            raise ValueError(f"length mismatch for {name}")
        data = bytearray()
        seen = set()
        while cluster >= 2 and len(data) < size:
            if cluster in seen or cluster >= cluster_count + 2:
                raise ValueError(f"invalid FAT chain for {name}")
            seen.add(cluster)
            pos = (DATA_START + cluster - 2) * SECTOR
            data.extend(image[pos:pos + SECTOR])
            cluster = struct.unpack_from("<H", image, RESERVED * SECTOR + cluster * 2)[0]
        actual = bytes(data[:size])
        if actual != expected:
            raise ValueError(f"payload mismatch for {name}")
        verified[name] = {"length": len(actual), "sha256": sha256(actual), "first_cluster": allocations[name]}
    manifest = {
        "schema": "protoos-gui21-fat16-v1", "filesystem": "FAT16 raw superfloppy",
        "image_bytes": len(image), "image_sha256": sha256(image),
        "total_sectors": TOTAL_SECTORS, "data_first_sector": DATA_START,
        "cluster_count": cluster_count, "verified_by_independent_bpb_root_fat_readback": True,
        "files": verified,
    }
    return bytes(image), manifest


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    args = parser.parse_args()
    image, manifest = build()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.manifest.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(image)
    args.manifest.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(manifest, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
