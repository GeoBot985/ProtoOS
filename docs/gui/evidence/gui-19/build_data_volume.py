#!/usr/bin/env python3
"""Build a bounded, partitioned FAT16 game data image for an isolated DOS guest."""
import argparse
import hashlib
import json
import re
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path, PurePosixPath

DEFAULT_ARCHIVE_SHA256 = "fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c"
SECTOR_SIZE = 512
PARTITION_OFFSET = 1024 * 1024
PARTITION_SIZE = 31 * 1024 * 1024
UTILITY_FILES = (
    "HOOK.COM", "INTTEST.COM", "INTSTAT.COM", "ARMALL.COM",
    "POSONLY.BAT", "HOOKTEST.BAT", "G19RUN.BAT",
)
DOS83_SEGMENT = re.compile(r"[A-Za-z0-9_$~!#%&()@^`{}-]+(?:\.[A-Za-z0-9_$~!#%&()@^`{}-]+)?\Z")


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def validate_member(name: str) -> str:
    """Return a slash-normalized safe DOS 8.3 path or raise ValueError."""
    normalized = name.replace("\\", "/")
    path = PurePosixPath(normalized)
    if normalized.startswith("/") or ":" in normalized or any(p in ("", ".", "..") for p in normalized.split("/")):
        raise ValueError(f"unsafe archive path: {name!r}")
    if path.is_absolute():
        raise ValueError(f"absolute archive path: {name!r}")
    for segment in normalized.split("/"):
        parts = segment.split(".")
        if (len(parts) > 2 or not parts[0] or len(parts[0]) > 8
                or (len(parts) == 2 and (not parts[1] or len(parts[1]) > 3))
                or not DOS83_SEGMENT.fullmatch(segment)):
            raise ValueError(f"not DOS 8.3 compatible: {name!r}")
    return normalized


def enforce_size(name: str, size: int, max_file_size: int, aggregate_size: int, max_total_size: int) -> int:
    if size < 0 or size > max_file_size:
        raise ValueError(f"per-file size bound exceeded: {name}")
    total = aggregate_size + size
    if total > max_total_size:
        raise ValueError(f"aggregate size bound exceeded at: {name}")
    return total


def validate_output_path(output: Path, archive: Path = None, inventory: Path = None) -> None:
    raw = str(output)
    lowered = raw.lower()
    if raw.startswith("\\\\.\\") or lowered.startswith("\\\\?\\globalroot\\") or lowered.startswith("\\\\?\\physicaldrive"):
        raise ValueError("refusing device-namespace output; choose an ordinary image file path")
    if archive is not None and output.resolve() == archive.resolve():
        raise ValueError("output must not overwrite the source archive")
    if inventory is not None and output.resolve() == inventory.resolve():
        raise ValueError("output must not overwrite the input inventory")


def collect_archive(archive: Path, inventory_path: Path, max_file_size: int, max_total_size: int):
    inventory = json.loads(inventory_path.read_text(encoding="utf-8"))
    expected = {item["path"].replace("\\", "/").lower(): item for item in inventory}
    entries = {}
    aggregate = 0
    with zipfile.ZipFile(archive) as zf:
        for info in zf.infolist():
            if info.is_dir():
                continue
            name = validate_member(info.filename)
            if info.file_size > max_file_size:
                raise ValueError(f"per-file size bound exceeded: {name}")
            aggregate = enforce_size(name, info.file_size, max_file_size, aggregate, max_total_size)
            key = name.lower()
            if key not in expected:
                raise ValueError(f"entry missing from verified inventory: {name}")
            data = zf.read(info)
            item = expected[key]
            if len(data) != item["size"] or sha256(data) != item["sha256"]:
                raise ValueError(f"inventory size/hash mismatch: {name}")
            entries[name] = data
    if {name.lower() for name in entries} != set(expected):
        raise ValueError("archive and inventory path sets differ")
    return entries, aggregate


def create_image(archive: Path, inventory: Path, output: Path, fixtures: Path, nasm: Path,
                 max_file_size: int, max_total_size: int, expected_archive_sha256: str):
    from pyfatfs.PyFat import PyFat
    from pyfatfs.PyFatFS import PyFatFS

    validate_output_path(output, archive, inventory)
    archive_before = sha256(archive.read_bytes())
    if archive_before != expected_archive_sha256.lower():
        raise ValueError(f"archive SHA mismatch: {archive_before}")
    entries, expanded_bytes = collect_archive(archive, inventory, max_file_size, max_total_size)
    source_map = {
        "HOOK.COM": "dos-int21-hook.asm",
        "INTTEST.COM": "dos-int21-control.asm",
        "INTSTAT.COM": "dos-int21-count-check.asm",
        "ARMALL.COM": "dos-int21-arm-all.asm",
    }
    utility_payloads = {}
    with tempfile.TemporaryDirectory(prefix="protoos-gui19-fixtures-") as temp_dir:
        temp = Path(temp_dir)
        for binary, source in source_map.items():
            subprocess.run([str(nasm), "-f", "bin", "-o", str(temp / binary), str(fixtures / source)], check=True)
            utility_payloads[binary] = (temp / binary).read_bytes()
        for name in ("POSONLY.BAT", "HOOKTEST.BAT", "G19RUN.BAT"):
            if not (fixtures / name).is_file():
                raise ValueError(f"missing self-authored fixture: {name}")
            utility_payloads[name] = (fixtures / name).read_bytes()

    start_lba = PARTITION_OFFSET // SECTOR_SIZE
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("wb") as fp:
        fp.truncate(PARTITION_OFFSET + PARTITION_SIZE)
    fat = PyFat(offset=PARTITION_OFFSET)
    fat.mkfs(str(output), PyFat.FAT_TYPE_FAT16, size=PARTITION_SIZE,
             sector_size=SECTOR_SIZE, label="PSYCHODATA", volume_id=0x1919A001)
    fat.close()

    # Write standard geometry/hidden-sector fields and a single active FAT16 MBR entry.
    with output.open("r+b") as fp:
        fp.seek(PARTITION_OFFSET + 24)
        fp.write(struct.pack("<HHI", 63, 255, start_lba))
        mbr = bytearray(SECTOR_SIZE)
        entry = bytearray(16)
        def chs(lba: int) -> bytes:
            cylinder, rem = divmod(lba, 255 * 63)
            head, sector_zero = divmod(rem, 63)
            return bytes((head, sector_zero + 1 | ((cylinder >> 2) & 0xC0), cylinder & 0xFF))
        entry[0] = 0x80
        entry[1:4] = chs(start_lba)
        entry[4] = 0x06
        entry[5:8] = chs(start_lba + PARTITION_SIZE // SECTOR_SIZE - 1)
        struct.pack_into("<II", entry, 8, start_lba, PARTITION_SIZE // SECTOR_SIZE)
        mbr[446:462] = entry
        mbr[510:512] = b"\x55\xaa"
        fp.seek(0)
        fp.write(mbr)

    fs = PyFatFS(str(output), offset=PARTITION_OFFSET, preserve_case=False, utc=True)
    try:
        made = set()
        for archive_path in entries:
            parts = archive_path.upper().split("/")[:-1]
            parent = ""
            for part in parts:
                parent += "/" + part
                if parent not in made:
                    fs.makedir(parent)
                    made.add(parent)
        for archive_path, data in entries.items():
            with fs.openbin("/" + archive_path.upper(), "w") as fp:
                fp.write(data)
        for name, data in utility_payloads.items():
            with fs.openbin("/" + name, "w") as fp:
                fp.write(data)
    finally:
        fs.close()

    verify = PyFatFS(str(output), offset=PARTITION_OFFSET, preserve_case=False, read_only=True, utc=True)
    try:
        expected_paths = {name.upper() for name in entries} | set(UTILITY_FILES)
        actual_paths = set()
        for step in verify.walk("/"):
            for item in step.files:
                actual_paths.add((step.path.rstrip("/") + "/" + item.name).lstrip("/").upper())
        if actual_paths != expected_paths:
            raise ValueError("reopened FAT directory inventory mismatch")
        for name, data in entries.items():
            with verify.openbin("/" + name.upper(), "r") as fp:
                if sha256(fp.read()) != sha256(data):
                    raise ValueError(f"FAT round-trip hash mismatch: {name}")
        for name in UTILITY_FILES:
            with verify.openbin("/" + name, "r") as fp:
                if fp.read() != utility_payloads[name]:
                    raise ValueError(f"fixture round-trip mismatch: {name}")
    finally:
        verify.close()

    with output.open("rb") as fp:
        mbr = fp.read(SECTOR_SIZE)
        fp.seek(PARTITION_OFFSET)
        bpb = fp.read(SECTOR_SIZE)
    if (mbr[510:512] != b"\x55\xaa" or mbr[450] != 0x06
            or struct.unpack_from("<I", mbr, 454)[0] != start_lba
            or struct.unpack_from("<I", bpb, 28)[0] != start_lba):
        raise ValueError("independent MBR/BPB verification failed")
    if archive_before != sha256(archive.read_bytes()):
        raise ValueError("original archive changed during build")

    bps = struct.unpack_from("<H", bpb, 11)[0]
    spc = bpb[13]
    reserved = struct.unpack_from("<H", bpb, 14)[0]
    num_fats = bpb[16]
    fat_sectors = struct.unpack_from("<H", bpb, 22)[0]
    root_entries = struct.unpack_from("<H", bpb, 17)[0]
    total_sectors = struct.unpack_from("<H", bpb, 19)[0] or struct.unpack_from("<I", bpb, 32)[0]
    root_sectors = (root_entries * 32 + bps - 1) // bps
    clusters = (total_sectors - reserved - num_fats * fat_sectors - root_sectors) // spc
    with output.open("rb") as fp:
        fp.seek(PARTITION_OFFSET + reserved * bps)
        fat_bytes = fp.read(fat_sectors * bps)
    free_clusters = sum(1 for cluster in range(2, clusters + 2)
                        if struct.unpack_from("<H", fat_bytes, cluster * 2)[0] == 0)
    return {
        "image": str(output), "image_sha256": sha256(output.read_bytes()),
        "image_bytes": output.stat().st_size,
        "archive_sha256": archive_before, "archive_unchanged": True,
        "inventory_entries": len(entries), "inventory_expanded_bytes": expanded_bytes,
        "filesystem": "FAT16", "partition_type": "0x06",
        "partition_start_lba": start_lba, "partition_sectors": PARTITION_SIZE // SECTOR_SIZE,
        "volume_label": "PSYCHODATA", "bytes_per_sector": bps,
        "sectors_per_cluster": spc, "total_clusters": clusters,
        "free_clusters": free_clusters, "free_bytes": free_clusters * spc * bps,
        "dos_83_all_paths": True, "fat_reopen_contents_hash_verified": True,
        "utility_files": list(UTILITY_FILES),
    }


def make_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--inventory", type=Path, required=True)
    parser.add_argument("--fixtures", type=Path, required=True)
    parser.add_argument("--nasm", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--expected-archive-sha256", default=DEFAULT_ARCHIVE_SHA256)
    parser.add_argument("--max-file-size", type=int, default=8 * 1024 * 1024)
    parser.add_argument("--max-total-size", type=int, default=32 * 1024 * 1024)
    return parser


def main(argv=None):
    args = make_parser().parse_args(argv)
    if args.max_file_size <= 0 or args.max_total_size <= 0:
        raise SystemExit("size bounds must be positive")
    print(json.dumps(create_image(args.archive, args.inventory, args.output, args.fixtures, args.nasm,
                                  args.max_file_size, args.max_total_size,
                                  args.expected_archive_sha256), indent=2))


if __name__ == "__main__":
    main()
