#!/usr/bin/env python3
"""Run exactly three cold R2 QEMU boots and validate source-linked evidence."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, qemu_version, verify_qemu_version
import time
from datetime import datetime, timezone

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
IMAGE = CACHE / "artifacts/m01-bios.img"
ARTIFACTS = CACHE / "artifacts"
EVIDENCE = Path(os.environ.get("R2_EVIDENCE_DIR", CACHE / "r2-evidence"))
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
EXPECTED_EXIT = 33
MODES = ("r2-positive", "r2-fault-read", "r2-fault-write", "r2-invalid-selector", "r2-invalid-entry", "r2-wrong-result")
BASE_MARKERS = ["M01|BOOT|START", "M02|BOOT|PASS", "M01|BOOT|PASS"]
MODE_MARKERS = {
    "r2-positive": ["R2|MODE|positive|START", "R2|G0|DESCRIPTOR-MAP|PASS", "R2|G1|CS|000000000000003b", "R2|G1|CPL|3", "R2|G1|EIP|", "R2|G1|ESP|0000000040006000", "R2|G1|SS|000000000000001b", "R2|G1|RFLAGS|", "R2|G1|RESULT|0000000014599ee3", "R2|G1|COMPAT32-CPL3-RETURN|PASS"],
    "r2-fault-read": ["R2|MODE|fault-read|START", "R2|G0|DESCRIPTOR-MAP|PASS", "R2|G2|TARGET|SUPERVISOR-ALIAS|", "R2|G2|FAULT|VECTOR|000000000000000e", "R2|G2|FAULT|CS|000000000000003b", "R2|G2|FAULT|CR2|", "R2|G2|FAULT|ERROR|0000000000000005", "R2|G2|SUPERVISOR-READ|DENIED|PASS"],
    "r2-fault-write": ["R2|MODE|fault-write|START", "R2|G0|DESCRIPTOR-MAP|PASS", "R2|G2|TARGET|SUPERVISOR-ALIAS|", "R2|G2|FAULT|VECTOR|000000000000000e", "R2|G2|FAULT|CS|000000000000003b", "R2|G2|FAULT|CR2|", "R2|G2|FAULT|ERROR|0000000000000007", "R2|G2|SUPERVISOR-WRITE|DENIED|PASS"],
    "r2-invalid-selector": ["R2|MODE|invalid-selector|START", "R2|G0|DESCRIPTOR-MAP|PASS", "R2|G2|INVALID-SELECTOR|REJECTED|PASS"],
    "r2-invalid-entry": ["R2|MODE|invalid-entry|START", "R2|G0|DESCRIPTOR-MAP|PASS", "R2|G2|INVALID-ENTRY|REJECTED|PASS"],
    "r2-wrong-result": ["R2|MODE|wrong-result|START", "R2|G0|DESCRIPTOR-MAP|PASS", "R2|G2|WRONG-RESULT|OBSERVED|00000000deadbeef", "R2|G2|WRONG-RESULT|REJECTED|PASS"],
}
TAIL_MARKERS = ["R2|REGRESSION|64BIT-CPL3|PASS", "R2|INTEGRITY|KERNEL-SIBLING|PASS", "R2|MODE|PASS"]
REJECTION_STATE_MARKERS = [
    "R2|CPU|POST-CS|", "R2|CPU|POST-DS|", "R2|CPU|POST-ES|", "R2|CPU|POST-SS|",
    "R2|CPU|POST-RFLAGS|", "R2|CPU|POST-CR0|", "R2|CPU|POST-EFER|", "R2|CPU|POST-CR3|",
    "R2|CPU|REJECTED-STATE|PASS",
]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def expected_markers(mode: str) -> list[str]:
    if mode in ("r2-invalid-selector", "r2-invalid-entry"):
        mode_tail = REJECTION_STATE_MARKERS
    else:
        mode_tail = ["R2|CPU|RESTORED|PASS"]
    return BASE_MARKERS + MODE_MARKERS[mode] + mode_tail + TAIL_MARKERS


def rejected_kernel_state_valid(mode: str, serial: str) -> bool:
    if mode not in ("r2-invalid-selector", "r2-invalid-entry"):
        return True
    fields = {
        "cs": r"R2\|CPU\|POST-CS\|([0-9a-f]{16})",
        "ds": r"R2\|CPU\|POST-DS\|([0-9a-f]{16})",
        "es": r"R2\|CPU\|POST-ES\|([0-9a-f]{16})",
        "ss": r"R2\|CPU\|POST-SS\|([0-9a-f]{16})",
        "rflags": r"R2\|CPU\|POST-RFLAGS\|([0-9a-f]{16})",
        "cr0": r"R2\|CPU\|POST-CR0\|([0-9a-f]{16})",
        "efer": r"R2\|CPU\|POST-EFER\|([0-9a-f]{16})",
        "cr3": r"R2\|CPU\|POST-CR3\|([0-9a-f]{16})",
    }
    values = {}
    for field, pattern in fields.items():
        matches = re.findall(rf"^{pattern}$", serial, re.M)
        if len(matches) != 1:
            return False
        values[field] = int(matches[0], 16)
    return (
        values["cs"] == 0x08
        and values["cs"] & 3 == 0
        and values["rflags"] & 2 != 0
        and values["rflags"] & (3 << 12) == 0
        and values["cr0"] & (1 << 31) != 0
        and values["efer"] & (1 << 10) != 0
        and values["cr3"] != 0
    )


def transition_marker_valid(mode: str, serial: str) -> bool:
    rejected = mode in ("r2-invalid-selector", "r2-invalid-entry")
    expected = "R2|CPU|REJECTED-STATE|PASS" if rejected else "R2|CPU|RESTORED|PASS"
    forbidden = "R2|CPU|RESTORED|PASS" if rejected else "R2|CPU|REJECTED-STATE|PASS"
    return serial.count(expected) == 1 and serial.count(forbidden) == 0


def validate_output(mode: str, serial: str, exit_code: int | None, timed_out: bool) -> dict:
    markers = expected_markers(mode)
    counts = {m: serial.count(m) for m in markers}
    positions = [serial.find(m) for m in markers]
    target_match = re.search(r"^R2\|G2\|TARGET\|SUPERVISOR-ALIAS\|([0-9a-f]{16})$", serial, re.M)
    cr2_match = re.search(r"^R2\|G2\|FAULT\|CR2\|([0-9a-f]{16})$", serial, re.M)
    eip_match = re.search(r"^R2\|G1\|EIP\|([0-9a-f]{16})$", serial, re.M)
    flags_match = re.search(r"^R2\|G1\|RFLAGS\|([0-9a-f]{16})$", serial, re.M)
    fault_target_valid = mode not in ("r2-fault-read", "r2-fault-write") or (
        target_match is not None and cr2_match is not None and target_match.group(1) == cr2_match.group(1)
    )
    passed = (
        not timed_out and exit_code == EXPECTED_EXIT
        and all(value == 1 for value in counts.values())
        and all(a >= 0 and a < b for a, b in zip(positions, positions[1:]))
        and fault_target_valid
        and rejected_kernel_state_valid(mode, serial)
        and transition_marker_valid(mode, serial)
        and "R2|FAIL|" not in serial and "|PANIC|" not in serial
        and serial.count("M01|BOOT|PASS") == 1
        and serial.count("M02|BOOT|PASS") == 1
        and (mode != "r2-positive" or (
            eip_match is not None and 0x40001000 <= int(eip_match.group(1), 16) < 0x40001068
            and flags_match is not None and int(flags_match.group(1), 16) & 2 != 0
            and int(flags_match.group(1), 16) & (3 << 12) == 0
        ))
    )
    return {
        "pass": passed, "marker_counts": counts,
        "markers_in_order": all(a >= 0 and a < b for a, b in zip(positions, positions[1:])),
        "fault_target_matches_cr2": fault_target_valid,
        "compatibility_eip_and_rflags_valid": mode != "r2-positive" or (
            eip_match is not None and flags_match is not None
        ),
        "rejected_kernel_state_valid": rejected_kernel_state_valid(mode, serial),
        "transition_marker_valid": transition_marker_valid(mode, serial),
    }


def qemu_command(serial: Path) -> list[str]:
    return [
        "qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
        "-display", "none", "-monitor", "none", "-serial", f"file:{serial}",
        "-nic", "none", "-no-reboot", "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
        "-drive", f"format=raw,file={IMAGE},if=ide",
    ]


def one_run(mode: str, index: int) -> dict:
    serial_path = EVIDENCE / f"{mode}-run-{index}.serial.log"
    stdout_path = EVIDENCE / f"{mode}-run-{index}.qemu-stdout.log"
    stderr_path = EVIDENCE / f"{mode}-run-{index}.qemu-stderr.log"
    for path in (serial_path, stdout_path, stderr_path):
        path.unlink(missing_ok=True)
    command = qemu_command(serial_path)
    started = time.perf_counter_ns()
    timeout_s = 20
    try:
        proc = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout_s)
        exit_code, stdout, stderr, timed_out = proc.returncode, proc.stdout, proc.stderr, False
    except subprocess.TimeoutExpired as error:
        exit_code, timed_out = None, True
        stdout = error.stdout if isinstance(error.stdout, bytes) else b""
        stderr = error.stderr if isinstance(error.stderr, bytes) else b""
    stdout_path.write_bytes(stdout)
    stderr_path.write_bytes(stderr)
    serial = serial_path.read_text(errors="replace") if serial_path.exists() else ""
    result = {
        "run": index, "command": command, "timeout_seconds": timeout_s,
        "timed_out": timed_out, "exit_code": exit_code, "expected_exit_code": EXPECTED_EXIT,
        "serial_file": serial_path.name, "stdout_file": stdout_path.name, "stderr_file": stderr_path.name,
        "serial_sha256": sha256(serial_path) if serial_path.exists() else None,
        "stdout_sha256": sha256(stdout_path), "stderr_sha256": sha256(stderr_path),
        "elapsed_ns": time.perf_counter_ns() - started, "serial_output": serial,
        **validate_output(mode, serial, exit_code, timed_out),
    }
    if not result["pass"]:
        raise RuntimeError(f"R2 {mode} run {index} failed: {json.dumps(result, sort_keys=True)}")
    return result


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", required=True, choices=MODES)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.runs != 3:
        raise SystemExit("R2 evidence runs exactly three independent cold boots per mode")
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the exact 40-character commit SHA")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    build_path = ARTIFACTS / "build-result.json"
    if not IMAGE.is_file() or not build_path.is_file():
        raise SystemExit("missing R2 build artifact/metadata; run build.py for this mode first")
    build = json.loads(build_path.read_text())
    if build.get("mode") != args.mode or build.get("source_sha") != SOURCE_SHA:
        raise SystemExit("build metadata mode/source SHA does not match requested evidence run")
    observed_qemu_version = verify_qemu_version()
    fixture = ROOT / "fixtures/r2-compat32.bin"
    nasm = shutil.which("nasm")
    rustc = shutil.which("rustc")
    qemu = shutil.which("qemu-system-x86_64")
    if not nasm or not rustc or not qemu:
        raise SystemExit("nasm, rustc, or qemu-system-x86_64 missing from PATH")
    runs = [one_run(args.mode, i) for i in range(1, 4)]
    payload = {
        "schema": "protoos-r2-qemu-evidence-v1", "source_sha": SOURCE_SHA,
        "mode": args.mode, "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "environment": platform.platform(), "qemu_version": observed_qemu_version,
        "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "guest": {"machine": "pc-i440fx-8.2", "cpu": "qemu64", "acceleration": "tcg,thread=single", "cpus": 1, "ram": "256M"},
        "fixture": {"path": "kernel/fixtures/r2-compat32.bin", "bytes": fixture.stat().st_size, "sha256": sha256(fixture)},
        "tools": {
            "nasm_version": subprocess.check_output([nasm, "-v"], text=True).strip(),
            "qemu_binary_sha256": sha256(Path(qemu)),
            "rustc_binary_sha256": sha256(Path(rustc)),
            "nasm_binary_sha256": sha256(Path(nasm)),
        },
        "artifact": {"path": str(IMAGE), "bytes": IMAGE.stat().st_size, "sha256": sha256(IMAGE)},
        "build": build, "repetitions": 3, "result": "PASS", "runs": runs,
    }
    output = EVIDENCE / f"{args.mode}-runs.json"
    output.write_text(json.dumps(payload, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(f"R2 {args.mode} PASS: 3 cold boots; debug-exit {EXPECTED_EXIT}; fixture sha256 {payload['fixture']['sha256']}; evidence {output}")


if __name__ == "__main__":
    main()
