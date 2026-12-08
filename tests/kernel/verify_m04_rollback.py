#!/usr/bin/env python3
"""Exercise real M-04 rollback injection points in isolated QEMU boots."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from datetime import datetime, timezone
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, qemu_version as get_qemu_version, verify_qemu_version, python_command

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M04_CACHE_DIR", Path.home() / ".cache/protoos-m04"))
BUILD_CACHE = Path(os.environ.get("M01_CACHE_DIR", CACHE / "rollback-build"))
ARTIFACTS = BUILD_CACHE / "artifacts"
APPS = CACHE / "artifacts/apps"
EVIDENCE = CACHE / "evidence/rollback"
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
STAGES = {
    "frame-acquisition": "m04-fail-acquisition",
    "image-copy": "m04-fail-copy",
    "page-mapping": "m04-fail-mapping",
    "permission-check": "m04-fail-permission",
    "entry-frame": "m04-fail-entry-frame",
    "task-registration": "m04-fail-registration",
}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the exact source revision")
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    if head != SOURCE_SHA:
        raise SystemExit(f"source revision mismatch: HEAD={head}, requested={SOURCE_SHA}")
    app = APPS / "a1.elf"
    if not app.is_file():
        raise SystemExit(f"missing external application {app}; run scripts/m04/build_apps.sh")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    verify_qemu_version()
    records = []
    for stage, mode in STAGES.items():
        build_log = EVIDENCE / f"{stage}.build.log"
        env = os.environ.copy()
        env["M01_CACHE_DIR"] = str(BUILD_CACHE)
        command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", mode]
        built = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        build_log.write_bytes(built.stdout)
        if built.returncode:
            raise RuntimeError(f"injected build failed for {stage}; see {build_log}\n{built.stdout[-4000:].decode(errors='replace')}")

        serial = EVIDENCE / f"{stage}.serial.log"
        stdout = EVIDENCE / f"{stage}.qemu-stdout.log"
        stderr = EVIDENCE / f"{stage}.qemu-stderr.log"
        command = [
            "qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
            "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
            "-monitor", "none", "-serial", f"file:{serial}", "-nic", "none", "-no-reboot",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive",
            f"format=raw,file={ARTIFACTS / 'm01-bios.img'},if=ide", "-fw_cfg",
            f"name=opt/org.protoos/application,file={app}",
        ]
        try:
            run = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=20)
            code, timed_out = run.returncode, False
            stdout.write_bytes(run.stdout)
            stderr.write_bytes(run.stderr)
        except subprocess.TimeoutExpired as error:
            code, timed_out = None, True
            captured_out = error.stdout if isinstance(error.stdout, bytes) else str(error.stdout or "").encode()
            captured_err = error.stderr if isinstance(error.stderr, bytes) else str(error.stderr or "").encode()
            stdout.write_bytes(captured_out)
            stderr.write_bytes(captured_err)
        text = serial.read_text(errors="replace") if serial.exists() else ""
        expected = [
            "M04|ROLLBACK|PASS", f"M04|INJECT|STAGE|{stage}",
            "M04|REJECT|NO_TASK_A_ENTRY|PASS", "M04|ROLLBACK|ACCOUNTING|PASS",
            "M04|SCENARIO|ROLLBACK|PASS", "M04|BOOT|PASS",
        ]
        valid = (
            not timed_out and code == 33
            and all(text.count(marker) == 1 for marker in expected)
            and "M04|TASK|A|START|CPL3" not in text
            and "M04|FAIL|" not in text and "|PANIC|" not in text
        )
        record = {
            "stage": stage, "build_mode": mode, "qemu_command": command,
            "build_command": [python_command(), "tools/kernel/build.py", "--mode", mode],
            "source_sha": SOURCE_SHA, "application_sha256": sha256(app),
            "kernel_sha256": sha256(ARTIFACTS / "kernel.elf"),
            "boot_image_sha256": sha256(ARTIFACTS / "m01-bios.img"),
            "serial_file": serial.name, "serial_sha256": sha256(serial) if serial.exists() else None,
            "stdout_file": stdout.name, "stdout_sha256": sha256(stdout),
            "stderr_file": stderr.name, "stderr_sha256": sha256(stderr),
            "exit_code": code, "timed_out": timed_out, "required_markers": expected,
            "rollback_state_verified": valid, "serial_output": text,
        }
        records.append(record)
        if not valid:
            raise RuntimeError(json.dumps(record, sort_keys=True))
        print(f"PASS rollback {stage}: QEMU exit={code}; kernel={record['kernel_sha256']}", flush=True)

    evidence = {
        "schema": "protoos-m04-rollback-evidence-v1", "source_sha": SOURCE_SHA,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(), "host": platform.platform(),
        "qemu_version": get_qemu_version(),
        "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "result": "PASS", "stages": records,
    }
    output = EVIDENCE / "rollback-results.json"
    output.write_text(json.dumps(evidence, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(f"M04 rollback injection PASS: {len(records)}/{len(STAGES)} real QEMU failure-stage boots; evidence {output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
