#!/usr/bin/env python3
"""Run bounded M-01 QEMU isolation trials and validate G1-G4 evidence."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import time
from protoos_native_toolchain import WINDOWS_NATIVE, qemu_version, verify_qemu_version
from datetime import datetime, timezone


ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
IMAGE = CACHE / "artifacts/m01-bios.img"
EVIDENCE = Path(os.environ.get("M01_EVIDENCE_DIR", CACHE / "evidence"))
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
MARKERS = [
    "M01|BOOT|START", "M01|BOOT|LONG_MODE", "M01|MMU|SUPERVISOR_MAP|PASS",
    "M01|MMU|CR3_SWITCHED", "M01|CPU|GDT_TSS_IDT|PASS",
    "M01|EXCEPTION|INT3|CPL0|PASS", "M01|EXCEPTION|PAGE_FAULT|VECTOR|000000000000000e",
    "M01|EXCEPTION|PAGE_FAULT|CPL|0000000000000000", "M01|EXCEPTION|PAGE_FAULT|RECOVERED|PASS",
    "M01|USER|CONTEXTS|PREPARED", "M01|USER|A|CR3|", "M01|USER|A|CODE_FRAME|",
    "M01|USER|A|DATA_FRAME|", "M01|USER|A|STACK_FRAME|", "M01|USER|B|CR3|",
    "M01|USER|B|CODE_FRAME|", "M01|USER|B|DATA_FRAME|", "M01|USER|B|STACK_FRAME|",
    "M01|USER|SUPERVISOR_FRAME|",
    "M01|TEST|05|A3|CROSS_READ|DENIED|PASS", "M01|TEST|02|B1|PRIVATE_READ|ALLOWED|PASS",
    "M01|TEST|07|B3|CROSS_READ|DENIED|PASS", "M01|TEST|01|A1|PRIVATE_READ|ALLOWED|PASS",
    "M01|TEST|03|A2|PRIVATE_WRITE|ALLOWED|PASS", "M01|TEST|04|B2|PRIVATE_WRITE|ALLOWED|PASS",
    "M01|TEST|06|A4|CROSS_WRITE|DENIED|PASS", "M01|TEST|08|B4|CROSS_WRITE|DENIED|PASS",
    "M01|TEST|09|A5|SUPERVISOR_READ|DENIED|PASS", "M01|TEST|10|A6|SUPERVISOR_WRITE|DENIED|PASS",
    "M01|TEST|11|B5|SUPERVISOR_READ|DENIED|PASS", "M01|TEST|12|B6|SUPERVISOR_WRITE|DENIED|PASS",
    "M01|TEST|SENTINELS|INTACT|PASS", "M01|BOOT|SERIAL_OK", "M01|BOOT|PASS",
]
SUCCESS_EXIT = 33
FAULT_ERRORS = {5: 4, 6: 6, 7: 4, 8: 6, 9: 5, 10: 7, 11: 5, 12: 7}
USER_BASE = 0x0000_0080_0000_0000
DATA_A = USER_BASE + 0x0100_0000 + 0x3000
DATA_B = USER_BASE + 0x0200_0000 + 0x3000


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def marker_value(serial_text: str, prefix: str) -> int | None:
    values = re.findall(rf"^{re.escape(prefix)}([0-9a-f]{{16}})\r?$", serial_text, re.MULTILINE)
    return int(values[0], 16) if len(values) == 1 else None


def qemu_command(image: Path, serial: Path) -> list[str]:
    return [
        "qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
        "-display", "none", "-monitor", "none", "-serial", f"file:{serial}",
        "-nic", "none", "-no-reboot", "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
        "-drive", f"format=raw,file={image},if=ide",
    ]


def parse_faults(serial_text: str) -> dict[int, dict[str, int]]:
    faults: dict[int, dict[str, int]] = {}
    current: int | None = None
    for line in serial_text.splitlines():
        match = re.fullmatch(r"M01\|FAULT\|TEST_ID\|([0-9a-f]{16})", line)
        if match:
            current = int(match.group(1), 16)
            if current in faults:
                raise ValueError(f"duplicate fault test id {current}")
            faults[current] = {}
            continue
        if current is None:
            continue
        match = re.fullmatch(r"M01\|FAULT\|(VECTOR|CPL|CR2|ERROR)\|([0-9a-f]{16})", line)
        if match:
            key = {"VECTOR": "vector", "CPL": "cpl", "CR2": "cr2", "ERROR": "error"}[match.group(1)]
            faults[current][key] = int(match.group(2), 16)
            if key == "error":
                current = None
    return faults


def validate_output(serial_text: str, exit_code: int | None, timed_out: bool) -> dict:
    """Pure acceptance check, also used by synthetic negative-control tests."""
    marker_counts = {marker: serial_text.count(marker) for marker in MARKERS}
    ordered = [serial_text.find(marker) for marker in MARKERS]
    roots = {identity: marker_value(serial_text, f"M01|USER|{identity}|CR3|") for identity in ("A", "B")}
    frames = {
        identity: {
            key: marker_value(serial_text, f"M01|USER|{identity}|{kind}_FRAME|")
            for key, kind in (("code", "CODE"), ("data", "DATA"), ("stack", "STACK"))
        }
        for identity in ("A", "B")
    }
    supervisor_frame = marker_value(serial_text, "M01|USER|SUPERVISOR_FRAME|")
    private_frames = [v for mapping in frames.values() for v in mapping.values()]
    mappings_valid = (
        all(v is not None for v in private_frames)
        and len(set(private_frames)) == 6
        and all(v is not None for v in roots.values())
        and roots["A"] != roots["B"]
        and all(root not in private_frames for root in roots.values())
        and supervisor_frame is not None
        and supervisor_frame not in private_frames
        and supervisor_frame not in roots.values()
    )
    try:
        faults = parse_faults(serial_text)
    except ValueError:
        faults = {}
    expected_fault_addresses = {
        5: DATA_B, 6: DATA_B, 7: DATA_A, 8: DATA_A,
        9: supervisor_frame, 10: supervisor_frame, 11: supervisor_frame, 12: supervisor_frame,
    }
    faults_valid = set(faults) == set(FAULT_ERRORS) and all(
        faults[test_id] == {
            "vector": 14, "cpl": 3,
            "cr2": expected_fault_addresses[test_id], "error": error,
        }
        for test_id, error in FAULT_ERRORS.items()
    )
    test_ids = re.findall(r"^M01\|TEST\|([0-9]{2})\|", serial_text, re.MULTILINE)
    tests_valid = test_ids == ["05", "02", "07", "01", "03", "04", "06", "08", "09", "10", "11", "12"]
    completion_ids = [int(value, 16) for value in re.findall(
        r"^M01\|USER\|COMPLETION\|TEST_ID\|([0-9a-f]{16})$", serial_text, re.MULTILINE
    )]
    completion_contexts = re.findall(
        r"^M01\|USER\|(A|B)\|CPL3\|COMPLETE$", serial_text, re.MULTILINE
    )
    continuation_valid = completion_ids == [2, 1, 3, 4] and completion_contexts == ["B", "A", "A", "B"]
    boot_exception_valid = (
        serial_text.count("M01|EXCEPTION|PAGE_FAULT|VECTOR|000000000000000e") == 1
        and serial_text.count("M01|EXCEPTION|PAGE_FAULT|CPL|0000000000000000") == 1
        and serial_text.count("M01|EXCEPTION|PAGE_FAULT|CR2|0000000010000000") == 1
        and serial_text.count("M01|EXCEPTION|PAGE_FAULT|ERROR|0000000000000000") == 1
    )
    passed = (
        not timed_out and exit_code == SUCCESS_EXIT
        and all(count == 1 for count in marker_counts.values())
        and all(a >= 0 and a < b for a, b in zip(ordered, ordered[1:]))
        and mappings_valid and faults_valid and tests_valid and continuation_valid
        and boot_exception_valid
        and "|FAIL|" not in serial_text and "|PANIC|" not in serial_text
        and "M01|BOOT|FAIL|panic" not in serial_text
    )
    return {
        "pass": passed, "marker_counts": marker_counts,
        "markers_in_order": all(a >= 0 and a < b for a, b in zip(ordered, ordered[1:])),
        "context_cr3": roots, "context_frames": frames, "supervisor_frame": supervisor_frame,
        "private_frames_distinct": mappings_valid, "faults_by_test": faults,
        "fault_provenance_valid": faults_valid, "test_ids": test_ids,
        "all_cases_once_in_order": tests_valid,
        "completion_test_ids": completion_ids, "post_fault_continuation_valid": continuation_valid,
        "boot_exception_provenance_valid": boot_exception_valid,
    }


def one_run(index: int, timeout_s: float) -> dict:
    serial = EVIDENCE / f"g4-run-{index}.serial.log"
    stdout_path = EVIDENCE / f"g4-run-{index}.qemu-stdout.log"
    stderr_path = EVIDENCE / f"g4-run-{index}.qemu-stderr.log"
    serial.unlink(missing_ok=True)
    stdout_path.unlink(missing_ok=True)
    stderr_path.unlink(missing_ok=True)
    cmd = qemu_command(IMAGE, serial)
    started = time.perf_counter_ns()
    timed_out = False
    try:
        proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout_s)
        exit_code, stdout, stderr = proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired as exc:
        timed_out, exit_code = True, None
        stdout = exc.stdout if isinstance(exc.stdout, bytes) else b""
        stderr = exc.stderr if isinstance(exc.stderr, bytes) else b""
    serial_text = serial.read_text(errors="replace") if serial.exists() else ""
    stdout_path.write_bytes(stdout)
    stderr_path.write_bytes(stderr)
    validation = validate_output(serial_text, exit_code, timed_out)
    result = {
        "run": index, "command": cmd, "timeout_seconds": timeout_s,
        "timed_out": timed_out, "exit_code": exit_code, "expected_exit_code": SUCCESS_EXIT,
        "stdout_file": stdout_path.name, "stderr_file": stderr_path.name, "serial_file": serial.name,
        "stdout_sha256": sha256(stdout_path), "stderr_sha256": sha256(stderr_path),
        "serial_sha256": sha256(serial) if serial.exists() else None,
        "serial_output": serial_text, **validation,
        "elapsed_ns": time.perf_counter_ns() - started,
    }
    if not result["pass"]:
        raise RuntimeError(f"G4 run {index} failed: {json.dumps(result, sort_keys=True)}")
    return result


def main() -> None:
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the 40-character Git commit SHA being verified")
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--timeout", type=float, default=20.0)
    ap.add_argument("--output", type=Path, default=EVIDENCE / "g4-runs.json")
    args = ap.parse_args()
    if args.runs != 3:
        raise SystemExit("M-01 verification performs exactly three independent boots")
    if args.timeout <= 0 or args.timeout > 60:
        raise SystemExit("per-boot timeout must be greater than zero and no more than 60 seconds")
    if not IMAGE.is_file():
        raise SystemExit(f"missing image; run scripts/build.py first: {IMAGE}")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    observed_qemu_version = verify_qemu_version()
    records = [one_run(i, args.timeout) for i in range(1, args.runs + 1)]
    payload = {
        "schema": "protoos-m01-g4-v1", "source_sha": SOURCE_SHA,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "environment": platform.platform(), "qemu_version": observed_qemu_version,
        "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "guest": {"machine": "pc-i440fx-8.2", "cpu": "qemu64", "acceleration": "tcg,thread=single", "cpus": 1, "ram": "256M"},
        "artifact": str(IMAGE), "artifact_bytes": IMAGE.stat().st_size,
        "artifact_sha256": sha256(IMAGE), "repetitions": args.runs,
        "result": "PASS", "runs": records,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(payload, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(f"G4 PASS: {args.runs} full runs, all 12 ring-3 probes verified with fault provenance and peer continuation; debug-exit {SUCCESS_EXIT}; image sha256 {payload['artifact_sha256']}")


if __name__ == "__main__":
    main()
