#!/usr/bin/env python3
"""Build and cold-boot the isolated S-01 G0 mapping probe three times."""
from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, python_command, verify_qemu_version
import time


ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-s01"))
ARTIFACTS = CACHE / "artifacts"
EVIDENCE = Path(os.environ.get("M01_EVIDENCE_DIR", CACHE / "evidence"))
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
SPECIMEN_LEN = 8193
PASS_MARKERS = [
    "S01|G0|OLD_BOOTINFO_POINTER_NOT_USED|PASS",
    "S01|G0|POST_CR3_BOUNDARY_READS|PASS",
    "S01|G0|ALIAS|PROTOOS_VIEW|RO|SUPERVISOR|NX|PASS",
    "S01|G0|ALIAS|IDENTITY|RW|PASS",
    "S01|G0|ALIAS|PHYSICAL_OFFSET|RW|PASS",
    "S01|G0|BACKING_FRAMES|PHYSICALLY_IMMUTABLE|NO",
    "S01|G0|SUPERVISOR_WRITE|FAULT_ERROR_3|PASS",
    "S01|G0|SUPERVISOR_FETCH|NX_ERROR_11|PASS",
    "S01|G0|CPL3_READ|DENIED|PASS",
    "S01|G0|CPL3_WRITE|DENIED|PASS",
    "S01|G0|ALLOCATOR|NO_ALLOCATE_OR_RELEASE|PASS",
    "S01|G0|PASS",
    "M02|BOOT|PASS",
    "M01|BOOT|PASS",
]


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def qemu_command(image: Path, serial: Path) -> list[str]:
    return [
        "qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
        "-monitor", "none", "-serial", f"file:{serial}", "-nic", "none", "-no-reboot",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive",
        f"format=raw,file={image},if=ide",
    ]


def main() -> None:
    if len(SOURCE_SHA) != 40 or any(c not in "0123456789abcdef" for c in SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the 40-character source commit SHA")
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    specimen = CACHE / "s01-g0-specimen.bin"
    specimen.write_bytes(bytes((i * 37 + 11) & 0xff for i in range(SPECIMEN_LEN)))
    build_env = os.environ.copy()
    build_env["S01_RAMDISK_PATH"] = str(specimen)
    build_cmd = [python_command(), "tools/kernel/build.py", "--mode", "s01-g0"]
    (EVIDENCE / "g0-build-command.txt").write_text(
        "S01_RAMDISK_PATH=<cache>/s01-g0-specimen.bin\n" + " ".join(build_cmd) + "\n",
        encoding="utf-8",
    )
    subprocess.run(build_cmd, cwd=ROOT.parent, env=build_env, check=True)
    image = ARTIFACTS / "m01-bios.img"
    if not image.is_file() or not image.stat().st_size:
        raise SystemExit("G0 boot image missing or empty")

    qemu_version = verify_qemu_version()
    records = []
    for index in range(1, 4):
        serial = EVIDENCE / f"g0-run-{index}.serial.log"
        qemu_stdout = EVIDENCE / f"g0-run-{index}.qemu-stdout.log"
        qemu_stderr = EVIDENCE / f"g0-run-{index}.qemu-stderr.log"
        for path in (serial, qemu_stdout, qemu_stderr):
            path.unlink(missing_ok=True)
        command = qemu_command(image, serial)
        started = time.perf_counter_ns()
        try:
            result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=45)
            exit_code, stdout, stderr, timed_out = result.returncode, result.stdout, result.stderr, False
        except subprocess.TimeoutExpired as error:
            exit_code, timed_out = None, True
            stdout = error.stdout if isinstance(error.stdout, bytes) else b""
            stderr = error.stderr if isinstance(error.stderr, bytes) else b""
        qemu_stdout.write_bytes(stdout)
        qemu_stderr.write_bytes(stderr)
        text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
        missing = [marker for marker in PASS_MARKERS if text.count(marker) != 1]
        passed = not timed_out and exit_code == 33 and not missing and "S01|G0|FAIL" not in text
        record = {
            "run": index, "command": command, "exit_code": exit_code, "expected_exit_code": 33,
            "timed_out": timed_out, "pass": passed, "missing_or_duplicate_markers": missing,
            "serial_log": serial.name, "serial_sha256": sha256(serial) if serial.exists() else None,
            "qemu_stdout_log": qemu_stdout.name, "qemu_stdout_sha256": sha256(qemu_stdout),
            "qemu_stderr_log": qemu_stderr.name, "qemu_stderr_sha256": sha256(qemu_stderr),
            "elapsed_ns": time.perf_counter_ns() - started,
        }
        records.append(record)
        if not passed:
            raise SystemExit(f"G0 cold boot {index} failed: {json.dumps(record, sort_keys=True)}\n{text}")

    result = {
        "schema": "protoos-s01-g0-v1", "source_sha": SOURCE_SHA,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "host": platform.platform(), "qemu_version": qemu_version,
        "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "fixture": {"bytes": SPECIMEN_LEN, "sha256": sha256(specimen)},
        "build_command": "S01_RAMDISK_PATH=<cache>/s01-g0-specimen.bin python3 tools/kernel/build.py --mode s01-g0",
        "build_exit_code": 0, "boot_image_bytes": image.stat().st_size,
        "boot_image_sha256": sha256(image), "repetitions": len(records),
        "result": "PASS", "runs": records,
    }
    out = EVIDENCE / "g0-results.json"
    out.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"S-01 G0 PASS: three cold QEMU boots, strict source serial assertions, evidence {out}")


if __name__ == "__main__":
    main()
