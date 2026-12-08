#!/usr/bin/env python3
"""Build and verify positive/corrupt S-01 volumes with three cold QEMU boots each."""
from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import time
import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, python_command, verify_qemu_version


ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-s01"))
FIXTURES = Path(os.environ.get("S01_FIXTURE_DIR", Path.home() / ".cache/protoos-s01/fixtures"))
EVIDENCE = Path(os.environ.get("M01_EVIDENCE_DIR", CACHE / "evidence"))
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
MANIFEST = json.loads((FIXTURES / "manifest.json").read_text(encoding="utf-8"))


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def expected_code(error: str) -> str:
    overrides = {
        "Fat12Unsupported": "FAT12_UNSUPPORTED",
        "UnsupportedPartitionScheme": "UNSUPPORTED_PARTITION_SCHEME",
        "OverlappingPartitions": "OVERLAPPING_PARTITIONS",
        "InvalidPartition": "INVALID_PARTITION",
        "InvalidBootSector": "INVALID_BOOT_SECTOR",
        "InvalidGeometry": "INVALID_GEOMETRY",
        "InvalidFsInfo": "INVALID_FSINFO",
        "InvalidBackupBootSector": "INVALID_BACKUP_BOOT",
        "MirrorConflict": "MIRROR_CONFLICT",
        "FreeCluster": "FREE_CLUSTER",
        "ReservedCluster": "RESERVED_CLUSTER",
        "BadCluster": "BAD_CLUSTER",
        "InvalidCluster": "INVALID_CLUSTER",
        "ClusterCycle": "CLUSTER_CYCLE",
    }
    return overrides[error]


def qemu_command(image: Path, serial: Path) -> list[str]:
    return [
        "qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
        "-monitor", "none", "-serial", f"file:{serial}", "-nic", "none", "-no-reboot",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive",
        f"format=raw,file={image},if=ide",
    ]


def validate(text: str, exit_code: int | None, expected: str | None) -> dict:
    common = ["S01|G0|POST_CR3_BOUNDARY_READS|PASS", "S01|G0|ALIAS|PROTOOS_VIEW|RO|SUPERVISOR|NX|PASS",
              "S01|G0|ALIAS|IDENTITY|RW|PASS", "S01|G0|ALIAS|PHYSICAL_OFFSET|RW|PASS",
              "S01|G0|BACKING_FRAMES|PHYSICALLY_IMMUTABLE|NO", "S01|G0|SUPERVISOR_WRITE|FAULT_ERROR_3|PASS",
              "S01|G0|SUPERVISOR_FETCH|NX_ERROR_11|PASS", "S01|G0|CPL3_READ|DENIED|PASS",
              "S01|G0|CPL3_WRITE|DENIED|PASS", "S01|G0|ALLOCATOR|NO_ALLOCATE_OR_RELEASE|PASS",
              "S01|G0|PASS", "M02|BOOT|PASS", "M01|BOOT|PASS"]
    if expected is None:
        specific = ["S01|FS|ROOT_ENUM|PASS", "S01|FS|NESTED_ENUM|PASS",
                    "S01|FS|MISSING_PATH|PASS", "S01|FS|NESTED_LFN|PASS",
                    "S01|FS|EMPTY_FILE|PASS", "S01|FS|FRAGMENTED_READ|PASS",
                    "S01|FS|READ_ONLY|PASS", "S01|FS|PASS"]
    else:
        specific = ["S01|FS|REJECT|IDENTIFIED|PASS", expected, "S01|FS|NEGATIVE|PASS"]
    lines = text.splitlines()
    pass_markers = common + specific
    counts = {marker: lines.count(marker) for marker in pass_markers}
    substring_counts = {marker: text.count(marker) for marker in pass_markers}
    geometry = [line for line in lines if line.startswith("S01|FS|GEOMETRY|")]
    valid_geometry = len(geometry) == 1 and geometry[0] in (
        "S01|FS|GEOMETRY|FAT16|PASS", "S01|FS|GEOMETRY|FAT32|PASS")
    known_errors = {
        "FAT12_UNSUPPORTED", "UNSUPPORTED_PARTITION_SCHEME", "OVERLAPPING_PARTITIONS",
        "INVALID_PARTITION", "INVALID_BOOT_SECTOR", "INVALID_GEOMETRY", "INVALID_FSINFO",
        "INVALID_BACKUP_BOOT", "MIRROR_CONFLICT", "FREE_CLUSTER", "RESERVED_CLUSTER",
        "BAD_CLUSTER", "INVALID_CLUSTER", "CLUSTER_CYCLE",
    }
    error_lines = [line for line in lines if line in known_errors]
    errors_match = (error_lines == []) if expected is None else (error_lines == [expected])
    error_substrings = {code: text.count(code) for code in known_errors}
    error_substrings_match = all(
        count == (1 if code == expected else 0)
        for code, count in error_substrings.items()
    )
    positive_only = ("S01|FS|PASS", "S01|FS|ROOT_ENUM|PASS", "S01|FS|NESTED_ENUM|PASS",
                     "S01|FS|MISSING_PATH|PASS", "S01|FS|NESTED_LFN|PASS",
                     "S01|FS|EMPTY_FILE|PASS", "S01|FS|FRAGMENTED_READ|PASS",
                     "S01|FS|READ_ONLY|PASS", "S01|FS|GEOMETRY|FAT16|PASS",
                     "S01|FS|GEOMETRY|FAT32|PASS")
    negative_only = ("S01|FS|REJECT|IDENTIFIED|PASS", "S01|FS|NEGATIVE|PASS")
    mode_markers_match = (not any(marker in lines for marker in negative_only)) if expected is None else (
        not any(marker in lines for marker in positive_only) and not geometry)
    unexpected_failure = any("|FAIL|" in line or "|PANIC|" in line for line in lines)
    passed = (exit_code == 33 and all(count == 1 for count in counts.values())
              and all(count == 1 for count in substring_counts.values())
              and valid_geometry == (expected is None) and errors_match
              and error_substrings_match and mode_markers_match and not unexpected_failure)
    return {"pass": passed, "exit_code": exit_code, "expected_debug_exit": 33,
            "marker_counts": counts, "marker_substring_counts": substring_counts,
            "geometry_markers": geometry, "error_markers": error_lines,
            "error_substring_counts": error_substrings,
            "expected_error_code": expected, "unexpected_failure_marker": unexpected_failure}


def run_case(name: str, mode: str, image_path: Path, expected_error: str | None, build_no: int, runs_per_case: int) -> dict:
    image = CACHE / "artifacts/m01-bios.img"
    build_log = EVIDENCE / f"s01-build-{build_no:02d}-{name}.log"
    build_result = EVIDENCE / f"s01-build-{build_no:02d}-{name}.json"
    build_env = os.environ.copy()
    build_env["S01_RAMDISK_PATH"] = str(image_path)
    build_cmd = [python_command(), "tools/kernel/build.py", "--mode", mode]
    started = time.perf_counter_ns()
    result = subprocess.run(build_cmd, cwd=ROOT.parent, env=build_env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    build_log.write_bytes(result.stdout)
    if result.returncode != 0:
        raise SystemExit(f"S-01 image build failed for {name}; inspect {build_log}")
    build_json_path = CACHE / "artifacts/build-result.json"
    build_json = json.loads(build_json_path.read_text(encoding="utf-8"))
    build_result.write_text(json.dumps(build_json, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if build_json.get("mode") != mode or build_json.get("source_sha") != SOURCE_SHA:
        raise SystemExit(f"source/mode attribution mismatch in S-01 build {name}")
    if not image.exists() or image.stat().st_size == 0:
        raise SystemExit(f"empty boot image for {name}")
    image_meta = {"bytes": image.stat().st_size, "sha256": sha256(image)}
    expected_code_value = expected_code(expected_error) if expected_error else None
    records = []
    for index in range(1, runs_per_case + 1):
        stem = f"s01-{name}-run-{index}"
        serial = EVIDENCE / f"{stem}.serial.log"
        stdout_path = EVIDENCE / f"{stem}.qemu-stdout.log"
        stderr_path = EVIDENCE / f"{stem}.qemu-stderr.log"
        for path in (serial, stdout_path, stderr_path): path.unlink(missing_ok=True)
        command = qemu_command(image, serial)
        elapsed = time.perf_counter_ns()
        try:
            qemu = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60)
            exit_code, stdout, stderr, timed_out = qemu.returncode, qemu.stdout, qemu.stderr, False
        except subprocess.TimeoutExpired as error:
            exit_code, timed_out = None, True
            stdout = error.stdout if isinstance(error.stdout, bytes) else b""
            stderr = error.stderr if isinstance(error.stderr, bytes) else b""
        stdout_path.write_bytes(stdout)
        stderr_path.write_bytes(stderr)
        text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
        validation = validate(text, exit_code, expected_code_value)
        record = {"run": index, "command": command, "timed_out": timed_out, **validation,
                  "serial_log": serial.name, "serial_sha256": sha256(serial) if serial.exists() else None,
                  "qemu_stdout_log": stdout_path.name, "qemu_stdout_sha256": sha256(stdout_path),
                  "qemu_stderr_log": stderr_path.name, "qemu_stderr_sha256": sha256(stderr_path),
                  "elapsed_ns": time.perf_counter_ns() - elapsed}
        records.append(record)
        if timed_out or not record["pass"]:
            raise SystemExit(f"S-01 guest case {name} run {index} failed: {json.dumps(record, sort_keys=True)}\n{text}")
    return {"name": name, "mode": mode, "fixture": image_path.name,
            "fixture_sha256": sha256(image_path), "boot_image": image_meta,
            "build_command": f"S01_RAMDISK_PATH={image_path} python3 tools/kernel/build.py --mode {mode}",
            "build_log": build_log.name, "build_result": build_result.name,
            "expected_error": expected_error, "runs": records,
            "elapsed_build_and_tests_ns": time.perf_counter_ns() - started}


def main() -> None:
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to a full 40-character source SHA")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    CACHE.joinpath("artifacts").mkdir(parents=True, exist_ok=True)
    qemu_version = verify_qemu_version()
    ap = argparse.ArgumentParser()
    ap.add_argument("--case", help="run only the named fixture case, still with all three cold boots")
    args = ap.parse_args()
    results = []
    positive = MANIFEST["positive"]
    cases = [
        ("fat16-raw", "s01", positive["fat16_raw"]["image"], None),
        ("fat32-raw", "s01", positive["fat32_raw"]["image"], None),
        ("fat16-mbr-primary-0", "s01-mbr", positive["fat16_mbr_primary_0"]["image"], None),
    ]
    for name, mode, filename, error in cases:
        if args.case is None or args.case == name:
            results.append(run_case(name, mode, FIXTURES / filename, error, len(results) + 1, 3))
    for case_name, item in MANIFEST["negative"].items():
        is_mbr = case_name.startswith("mbr_")
        mode = "s01-mbr-negative" if is_mbr else "s01-negative"
        name = case_name.replace("_", "-")
        if args.case is None or args.case == name:
            results.append(run_case(name, mode, FIXTURES / item["image"], item["expected_error"], len(results) + 1, 3))
    if not results:
        raise SystemExit(f"unknown S-01 case: {args.case}")
    payload = {
        "schema": "protoos-s01-qemu-v1", "source_sha": SOURCE_SHA,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(), "environment": platform.platform(),
        "rustc": subprocess.check_output(["rustc", "--version", "--verbose"], text=True).strip(),
        "cargo": subprocess.check_output(["cargo", "--version"], text=True).strip(),
        "qemu_version": qemu_version,
        "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "guest": {"machine": "pc-i440fx-8.2", "cpu": "qemu64", "acceleration": "tcg,thread=single", "cpus": 1, "ram": "256M"},
        "repetitions_per_case": 3, "cases": results, "result": "PASS",
    }
    out = EVIDENCE / "s01-qemu-results.json"
    out.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"S-01 QEMU PASS: {len(results)} cases x 3 independent cold boots; evidence {out}")


if __name__ == "__main__":
    main()
