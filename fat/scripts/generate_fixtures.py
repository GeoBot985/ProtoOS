#!/usr/bin/env python3
"""Generate S-01 fixtures with dosfstools/mtools, then derive corrupt copies."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from datetime import datetime, timezone


OUT = Path(os.environ.get("S01_FIXTURE_DIR", Path.home() / ".cache/protoos-s01/fixtures"))
TOOLS = Path(os.environ.get("S01_FAT_TOOLS", Path.home() / ".cache/protoos-fat-tools/root"))
if (TOOLS / "usr/bin/mkfs.fat.exe").is_file():
    # Native Windows tools installed from the official MSYS2 package repository.
    MKFS = TOOLS / "usr/bin/mkfs.fat.exe"
    MTOOLS = TOOLS / "ucrt64/bin"
elif (TOOLS / "usr/sbin/mkfs.fat").is_file():
    # Package-extracted root, for unprivileged/local tool installs.
    MKFS = TOOLS / "usr/sbin/mkfs.fat"
    MTOOLS = TOOLS / "usr/bin"
else:
    # Installed system prefix, e.g. /usr on a disposable CI runner.
    MKFS = TOOLS / "sbin/mkfs.fat"
    MTOOLS = TOOLS / "bin"
MTOOLSRC = OUT / "mtools.conf"
COMMANDS: list[dict] = []


def mtool(name: str) -> Path:
    windows_exe = MTOOLS / f"{name}.exe"
    return windows_exe if windows_exe.is_file() else MTOOLS / name


def digest(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def run(argv: list[str]) -> None:
    env = os.environ.copy()
    env["MTOOLSRC"] = str(MTOOLSRC)
    result = subprocess.run(argv, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    COMMANDS.append({"command": [str(x) for x in argv], "exit_code": result.returncode, "output": result.stdout})
    if result.returncode:
        raise RuntimeError(f"command failed ({result.returncode}): {argv}\n{result.stdout}")


def create_image(path: Path, size: int, fat_bits: int, offset: int = 0, sectors: int | None = None) -> None:
    path.write_bytes(b"\0" * size)
    args = [str(MKFS), "-F", str(fat_bits), "-S", "512", "-s", "1"]
    if offset:
        args += ["--offset", str(offset)]
    args.append(str(path))
    if sectors is not None:
        args.append(str(sectors))
    run(args)


def populate(path: Path, offset_bytes: int, fat_bits: int, big_bytes: int, prefix: str) -> dict:
    payloads = OUT / "payloads"
    payloads.mkdir(exist_ok=True)
    (payloads / "nested.txt").write_bytes(b"ProtoOS S-01 nested LFN fixture\r\n")
    (payloads / "fallback.txt").write_bytes(b"Malformed LFN fallback fixture\r\n")
    (payloads / "empty.bin").write_bytes(b"")
    filler_size = 128 * 1024 if fat_bits == 16 else 1024 * 1024
    filler_count = 48 if fat_bits == 16 else 50
    filler_paths = []
    for i in range(filler_count):
        file = payloads / f"F{i:02}.DAT"
        file.write_bytes(bytes([i]) * filler_size)
        filler_paths.append(file)
    big = payloads / "big.bin"
    with big.open("wb") as stream:
        for start in range(0, big_bytes, 1024 * 1024):
            count = min(1024 * 1024, big_bytes - start)
            stream.write(bytes(((i + start) * 29 + 7) & 0xff for i in range(count)))
    image_arg = f"{path}@@{offset_bytes}" if offset_bytes else str(path)
    mcopy = str(mtool("mcopy"))
    mmd = str(mtool("mmd"))
    mdel = str(mtool("mdel"))
    run([mmd, "-i", image_arg, "::DIR"])
    run([mmd, "-i", image_arg, "::DIR/SUB"])
    run([mcopy, "-i", image_arg, str(payloads / "nested.txt"), "::DIR/SUB/Long Name.txt"])
    run([mcopy, "-i", image_arg, str(payloads / "fallback.txt"), "::Fallback Name.txt"])
    run([mcopy, "-i", image_arg, str(payloads / "empty.bin"), "::EMPTY.BIN"])
    run([mcopy, "-i", image_arg, *map(str, filler_paths), "::"])
    run([mdel, "-i", image_arg, *[f"::F{i:02}.DAT" for i in range(1, filler_count, 2)]])
    run([mcopy, "-i", image_arg, str(big), "::BIG.BIN"])
    return {
        "fat_bits": fat_bits, "image": path.name, "image_bytes": path.stat().st_size,
        "image_sha256": digest(path), "big_payload_bytes": big_bytes,
        "big_payload_sha256": digest(big), "nested_payload_sha256": digest(payloads / "nested.txt"),
        "empty_payload_sha256": digest(payloads / "empty.bin"),
        "fragmentation": inspect_big_chain(path, offset_bytes, fat_bits),
    }


def inspect_big_chain(path: Path, offset: int, fat_bits: int) -> dict:
    with path.open("rb") as stream:
        stream.seek(offset)
        boot = stream.read(512)
        bps = struct.unpack_from("<H", boot, 11)[0]
        spc = boot[13]
        reserved = struct.unpack_from("<H", boot, 14)[0]
        fats = boot[16]
        root_entries = struct.unpack_from("<H", boot, 17)[0]
        fat_sectors = struct.unpack_from("<H", boot, 22)[0] or struct.unpack_from("<I", boot, 36)[0]
        root_sectors = (root_entries * 32 + bps - 1) // bps
        first_data = reserved + fats * fat_sectors + root_sectors
        root_sector = reserved + fats * fat_sectors
        if fat_bits == 16:
            stream.seek(offset + root_sector * bps)
            raw_root = stream.read(root_sectors * bps)
            entry = next(raw_root[i:i+32] for i in range(0, len(raw_root), 32) if raw_root[i:i+11] == b"BIG     BIN")
            cluster = struct.unpack_from("<H", entry, 26)[0]
        else:
            cluster = struct.unpack_from("<I", boot, 44)[0]
            found = None
            for _ in range(131072):
                sector = first_data + (cluster - 2) * spc
                stream.seek(offset + sector * bps)
                entries = stream.read(bps * spc)
                for i in range(0, len(entries), 32):
                    raw = entries[i:i+32]
                    if len(raw) < 32 or raw[0] == 0: break
                    if raw[11] != 0x0f and raw[0] != 0xe5 and raw[:11] == b"BIG     BIN":
                        found = raw; break
                if found: break
                fat_offset = offset + reserved * bps + cluster * 4
                stream.seek(fat_offset)
                value = struct.unpack("<I", stream.read(4))[0] & 0x0fffffff
                if value >= 0x0ffffff8: break
                cluster = value
            if not found: raise RuntimeError("could not locate FAT32 BIG.BIN")
            cluster = struct.unpack_from("<H", found, 26)[0] | (struct.unpack_from("<H", found, 20)[0] << 16)
        first_cluster = cluster
        seen = set()
        jumps = 0
        while cluster >= 2 and cluster not in seen:
            seen.add(cluster)
            if fat_bits == 16:
                fat_pos = offset + reserved * bps + cluster * 2
                stream.seek(fat_pos); value = struct.unpack("<H", stream.read(2))[0]
                eoc = 0xfff8
            else:
                fat_pos = offset + reserved * bps + cluster * 4
                stream.seek(fat_pos); value = struct.unpack("<I", stream.read(4))[0] & 0x0fffffff
                eoc = 0x0ffffff8
            next_cluster = value
            if next_cluster >= eoc: break
            if next_cluster != cluster + 1: jumps += 1
            cluster = next_cluster
        return {"first_cluster": first_cluster, "visited_clusters": len(seen), "noncontiguous_transitions": jumps}


def copy_corrupt(source: Path, name: str, mutate) -> Path:
    target = OUT / name
    shutil.copyfile(source, target)
    mutate(target)
    return target


def mutate_byte(path: Path, offset: int, value: int) -> None:
    with path.open("r+b") as stream:
        stream.seek(offset); stream.write(bytes([value]))


def xor_byte(path: Path, offset: int, mask: int = 1) -> None:
    with path.open("r+b") as stream:
        stream.seek(offset)
        current = stream.read(1)
        if len(current) != 1:
            raise RuntimeError(f"cannot mutate missing byte at {offset}")
        stream.seek(offset)
        stream.write(bytes([current[0] ^ mask]))


def root_lfn_entry(path: Path, target_name: str) -> tuple[bytes, list[int]]:
    """Find an ASCII root LFN and its short alias in a FAT16 image."""
    with path.open("rb") as stream:
        boot = stream.read(512)
        bps = struct.unpack_from("<H", boot, 11)[0]
        reserved = struct.unpack_from("<H", boot, 14)[0]
        fats = boot[16]
        fat_sectors = struct.unpack_from("<H", boot, 22)[0]
        root_entries = struct.unpack_from("<H", boot, 17)[0]
        if bps != 512 or root_entries == 0 or fat_sectors == 0:
            raise RuntimeError("root_lfn_entry expects a FAT16 fixture")
        root_start = (reserved + fats * fat_sectors) * bps
        stream.seek(root_start)
        root = stream.read(root_entries * 32)
    entries = [root[i:i + 32] for i in range(0, len(root), 32)]
    positions = [root_start + i * 32 for i in range(len(entries))]
    for short_index, short in enumerate(entries):
        if not short or short[0] == 0:
            break
        if short[11] == 0x0f or short[0] == 0xe5:
            continue
        lfn_indices: list[int] = []
        index = short_index - 1
        while index >= 0 and entries[index][11] == 0x0f:
            lfn_indices.append(index)
            index -= 1
        if not lfn_indices:
            continue
        pieces: dict[int, list[int]] = {}
        for index in lfn_indices:
            raw = entries[index]
            sequence = raw[0] & 0x1f
            pieces[sequence] = [struct.unpack_from("<H", raw, field)[0]
                                for field in (1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30)]
        units = [unit for seq in sorted(pieces) for unit in pieces[seq]]
        units = units[:next((i for i, unit in enumerate(units) if unit in (0, 0xffff)), len(units))]
        try:
            decoded = "".join(chr(unit) for unit in units)
        except ValueError:
            continue
        if decoded == target_name:
            return short[:11], [positions[i] for i in lfn_indices]
    raise RuntimeError(f"could not find root LFN {target_name!r}")


def corrupt_lfn_checksum(path: Path, target_name: str) -> str:
    short_name, lfn_positions = root_lfn_entry(path, target_name)
    # The last LFN slot immediately before the SFN is enough to invalidate the
    # whole LFN sequence while leaving the valid short entry untouched.
    checksum_at = lfn_positions[0] + 13
    with path.open("r+b") as stream:
        stream.seek(checksum_at)
        current = stream.read(1)[0]
        stream.seek(checksum_at)
        stream.write(bytes([current ^ 0x01]))
    base = short_name[:8].decode("ascii").rstrip()
    ext = short_name[8:11].decode("ascii").rstrip()
    return base + ("." + ext if ext else "")


def get_big_cluster(path: Path) -> tuple[int, int, int, int]:
    with path.open("rb") as stream:
        boot = stream.read(512)
        reserved = struct.unpack_from("<H", boot, 14)[0]
        fats = boot[16]
        fat_sectors = struct.unpack_from("<H", boot, 22)[0]
        root_entries = struct.unpack_from("<H", boot, 17)[0]
        root_sector = reserved + fats * fat_sectors
        root_size = ((root_entries * 32 + 511) // 512) * 512
        stream.seek(root_sector * 512); root = stream.read(root_size)
        raw = next(root[i:i+32] for i in range(0, len(root), 32) if root[i:i+11] == b"BIG     BIN")
        first = struct.unpack_from("<H", raw, 26)[0]
        cluster_count = (struct.unpack_from("<H", boot, 19)[0] or struct.unpack_from("<I", boot, 32)[0])
        cluster_count -= reserved + fats * fat_sectors + root_size // 512
        return first, reserved, fat_sectors, cluster_count


def mutate_fat16_entry(path: Path, first: int, reserved: int, fat_sectors: int, value: int, only_copy: int | None = None) -> None:
    copies = range(2) if only_copy is None else [only_copy]
    with path.open("r+b") as stream:
        for copy in copies:
            stream.seek((reserved + copy * fat_sectors) * 512 + first * 2)
            stream.write(struct.pack("<H", value))


def write_mbr(path: Path, second: tuple[int,int,int] | None = None, kind: int = 0x06) -> None:
    with path.open("r+b") as stream:
        sector = bytearray(512)
        sector[446 + 4] = kind
        struct.pack_into("<II", sector, 446 + 8, 2048, 16384)
        if second:
            off = 446 + 16
            sector[off + 4] = second[0]
            struct.pack_into("<II", sector, off + 8, second[1], second[2])
        sector[510:512] = b"\x55\xaa"
        stream.seek(0); stream.write(sector)


def main() -> None:
    if not MKFS.is_file() or not mtool("mcopy").is_file():
        raise SystemExit("install compatible official dosfstools and mtools tools; set S01_FAT_TOOLS")
    if os.name == "nt" and MTOOLS.name == "bin":
        os.environ["PATH"] = str(MTOOLS) + os.pathsep + str(TOOLS / "usr/bin") + os.pathsep + os.environ.get("PATH", "")
    OUT.mkdir(parents=True, exist_ok=True)
    if os.name == "nt":
        MTOOLSRC.write_text("", encoding="utf-8")
    else:
        MTOOLSRC.write_text("drive x: file=\"/dev/null\"\n", encoding="utf-8")
    fat16 = OUT / "fat16-raw.img"
    create_image(fat16, 8 * 1024 * 1024, 16)
    pos16 = populate(fat16, 0, 16, 3_500_000, "f16")
    fallback_lfn = OUT / "fat16-lfn-fallback.img"
    shutil.copyfile(fat16, fallback_lfn)
    fallback_short_name = corrupt_lfn_checksum(fallback_lfn, "Fallback Name.txt")
    (OUT / "fat16-lfn-fallback.shortname").write_text(fallback_short_name + "\n", encoding="ascii")
    review_fixtures = {
        "malformed_lfn_fallback": {
            "image": fallback_lfn.name,
            "image_sha256": digest(fallback_lfn),
            "long_name": "Fallback Name.txt",
            "short_name": fallback_short_name,
            "payload_sha256": digest(OUT / "payloads/fallback.txt"),
        }
    }

    fat32 = OUT / "fat32-raw.img"
    create_image(fat32, 64 * 1024 * 1024, 32)
    pos32 = populate(fat32, 0, 32, 30 * 1024 * 1024, "f32")

    mbr = OUT / "mbr-fat16.img"
    create_image(mbr, 9 * 1024 * 1024, 16, offset=2048, sectors=8192)
    pos_mbr = populate(mbr, 2048 * 512, 16, 3_500_000, "mbr")
    write_mbr(mbr)
    pos_mbr["image_sha256"] = digest(mbr)

    negatives: dict[str, dict] = {}
    fat12 = OUT / "fat12-unsupported.img"
    create_image(fat12, 1_474_560, 12)
    negatives["fat12"] = {"image": fat12.name, "image_sha256": digest(fat12), "expected_error": "Fat12Unsupported"}

    bad_boot = copy_corrupt(fat16, "bad-boot-signature.img", lambda p: mutate_byte(p, 510, 0))
    negatives["bad_boot_signature"] = {"image": bad_boot.name, "image_sha256": digest(bad_boot), "expected_error": "InvalidBootSector"}
    bad_geometry = copy_corrupt(fat16, "bad-total-sectors.img", lambda p: mutate_byte(p, 19, 0))
    with bad_geometry.open("r+b") as stream: stream.seek(32); stream.write(struct.pack("<I", 0xffffffff))
    negatives["bad_geometry"] = {"image": bad_geometry.name, "image_sha256": digest(bad_geometry), "expected_error": "InvalidGeometry"}

    fsinfo = copy_corrupt(fat32, "bad-fsinfo.img", lambda p: mutate_byte(p, 512, 0))
    negatives["bad_fsinfo"] = {"image": fsinfo.name, "image_sha256": digest(fsinfo), "expected_error": "InvalidFsInfo"}
    backup = copy_corrupt(fat32, "bad-backup-boot.img", lambda p: mutate_byte(p, 6 * 512 + 510, 0))
    negatives["bad_backup_boot"] = {"image": backup.name, "image_sha256": digest(backup), "expected_error": "InvalidBackupBootSector"}
    backup_high_bytes = {
        "backup_bytes_per_sector_high": 12,
        "backup_reserved_sectors_high": 15,
        "backup_total_sectors_high": 35,
        "backup_fat_size_high": 39,
    }
    for name, field_offset in backup_high_bytes.items():
        target = copy_corrupt(
            fat32,
            f"{name.replace('_', '-')}.img",
            lambda p, o=field_offset: xor_byte(p, 6 * 512 + o),
        )
        negatives[name] = {
            "image": target.name,
            "image_sha256": digest(target),
            "expected_error": "InvalidBackupBootSector",
        }

    first, reserved, fat_sectors, clusters = get_big_cluster(fat16)
    corruption_values = {
        "fat16_free_chain": (0x0000, "FreeCluster"),
        "fat16_reserved_chain": (0xfff0, "ReservedCluster"),
        "fat16_bad_chain": (0xfff7, "BadCluster"),
        "fat16_out_of_range_chain": (clusters + 5, "InvalidCluster"),
        "fat16_cycle_chain": (first, "ClusterCycle"),
    }
    for name, (value, error) in corruption_values.items():
        target = copy_corrupt(fat16, f"{name.replace('_', '-')}.img", lambda p, v=value: mutate_fat16_entry(p, first, reserved, fat_sectors, v))
        negatives[name] = {"image": target.name, "image_sha256": digest(target), "expected_error": error, "first_cluster": first}
    mirror = copy_corrupt(fat16, "fat16-mirror-conflict.img", lambda p: mutate_fat16_entry(p, first, reserved, fat_sectors, first + 2, only_copy=1))
    negatives["fat16_mirror_conflict"] = {"image": mirror.name, "image_sha256": digest(mirror), "expected_error": "MirrorConflict", "first_cluster": first}

    mbr_overlap = copy_corrupt(mbr, "mbr-overlap.img", lambda p: write_mbr(p, (0x06, 3000, 4096)))
    negatives["mbr_overlap"] = {"image": mbr_overlap.name, "image_sha256": digest(mbr_overlap), "selection": "MbrPrimary(0)", "expected_error": "OverlappingPartitions"}
    mbr_extended = copy_corrupt(mbr, "mbr-extended.img", lambda p: write_mbr(p, (0x05, 20000, 2048)))
    negatives["mbr_extended"] = {"image": mbr_extended.name, "image_sha256": digest(mbr_extended), "selection": "MbrPrimary(0)", "expected_error": "UnsupportedPartitionScheme"}
    mbr_oob = copy_corrupt(mbr, "mbr-out-of-range.img", lambda p: write_mbr(p))
    with mbr_oob.open("r+b") as stream:
        entry = bytearray(16); entry[4] = 0x06; struct.pack_into("<II", entry, 8, 30000, 10000)
        stream.seek(446); stream.write(entry)
    negatives["mbr_out_of_range"] = {"image": mbr_oob.name, "image_sha256": digest(mbr_oob), "selection": "MbrPrimary(0)", "expected_error": "InvalidPartition"}

    manifest = {
        "schema": "protoos-s01-fixtures-v1", "generated_utc": datetime.now(timezone.utc).isoformat(),
        "tools": {
            "mkfs.fat": (
                next(line for line in subprocess.check_output([str(MKFS), "--help"], text=True,
                                                              stderr=subprocess.STDOUT).splitlines()
                     if line.lower().startswith("mkfs.fat "))
                if os.name == "nt" else "dosfstools 4.2 (Ubuntu package dosfstools 4.2-1.1build1)"
            ),
            "mcopy": subprocess.check_output([str(mtool("mcopy")), "-V"], text=True, stderr=subprocess.STDOUT).splitlines()[0],
        },
        "positive": {"fat16_raw": pos16, "fat32_raw": pos32, "fat16_mbr_primary_0": pos_mbr},
        "review_fixtures": review_fixtures,
        "negative": negatives, "commands": COMMANDS,
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({"positive": manifest["positive"], "negative_count": len(negatives), "manifest": str(OUT / "manifest.json")}, indent=2))


if __name__ == "__main__":
    main()
