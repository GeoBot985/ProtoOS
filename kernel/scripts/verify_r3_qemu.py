#!/usr/bin/env python3
"""Build and verify bounded R3 PE32 execution modes in independent QEMU boots."""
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

ROOT = Path(__file__).resolve().parents[1]
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-r3"))
MODES = {
    "positive": ("r3-positive", "positive", "R3|G3|PE32-CPL3-EXECUTION|PASS"),
    "fault-read": ("r3-fault-read", "fault-read", "R3|G4|SUPERVISOR-ACCESS|REJECTED|PASS"),
    "fault-write": ("r3-fault-write", "fault-write", "R3|G4|SUPERVISOR-ACCESS|REJECTED|PASS"),
    "wrong-result": ("r3-wrong-result", "wrong-result", "R3|G4|WRONG-RESULT|REJECTED|PASS"),
}
SUCCESS_EXIT = 33


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validate_output(mode: str, text: str, code: int | None, timed_out: bool) -> dict:
    expected = MODES[mode][2]
    markers = ["R3|START", "R3|PE|ENTRY|", "R3|G2|LOAD-MAP|PASS", expected,
               "R3|CPU|CS|", "R3|CPU|CPL|3", "R3|CLEANUP|PASS", "R3|MODE|PASS"]
    counts = {marker: text.count(marker) for marker in markers}
    order = [text.find(marker) for marker in markers]
    def value(label: str) -> int | None:
        match = re.findall(rf"^{re.escape(label)}([0-9a-f]{{16}})$", text, re.MULTILINE)
        return int(match[0], 16) if len(match) == 1 else None
    cs = value("R3|CPU|CS|")
    eip = value("R3|CPU|EIP|")
    esp = value("R3|CPU|ESP|")
    ss = value("R3|CPU|SS|")
    result = value("R3|RESULT|")
    rejected_result = value("R3|RESULT|REJECTED_VALUE|")
    cpu_valid = cs == 0x3B and ss == 0x1B and eip is not None and 0x40001000 <= eip < 0x40010000 \
        and esp is not None and 0x40020010 <= esp <= 0x40021000
    if mode == "positive":
        value_valid = result == 0x07F9AFD5
    elif mode == "wrong-result":
        value_valid = rejected_result is not None and rejected_result != 0x07F9AFD5
    else:
        fault_address, fault_error = value("R3|FAULT|CR2|"), value("R3|FAULT|ERROR|")
        value_valid = fault_address == 0x2000 and fault_error == (7 if mode == "fault-write" else 5)
    passed = (not timed_out and code == SUCCESS_EXIT and all(v == 1 for v in counts.values())
              and all(0 <= a < b for a, b in zip(order, order[1:]))
              and cpu_valid and value_valid
              and "R3|FAIL|" not in text and "R3|MODE|FAIL" not in text)
    return {"pass": passed, "marker_counts": counts,
            "markers_in_order": all(0 <= a < b for a, b in zip(order, order[1:])),
            "cpu_frame_valid": cpu_valid, "observed_result_valid": value_valid,
            "observed_cs": cs, "observed_eip": eip, "observed_esp": esp, "observed_ss": ss}


def run_one(mode: str, index: int, timeout_s: float, evidence: Path, env: dict[str, str]) -> dict:
    build_mode, fixture_mode, _ = MODES[mode]
    fixture_dir = evidence / "fixtures" / mode
    fixture_dir.mkdir(parents=True, exist_ok=True)
    child_env = env.copy()
    child_env["R3_OUTPUT_DIR"] = str(fixture_dir)
    child_env["CARGO_TARGET_DIR"] = str(CACHE / "cargo-target")
    build_cmd = ["python3", str(ROOT / "scripts/build.py"), "--mode", build_mode]
    fixture_cmd = ["python3", str(ROOT / "scripts/build_r3_fixture.py"), "--variant", fixture_mode]
    subprocess.run(fixture_cmd, cwd=ROOT.parent, env=child_env, check=True)
    subprocess.run(build_cmd, cwd=ROOT, env=child_env, check=True)
    image = CACHE / "artifacts/m01-bios.img"
    pe = fixture_dir / "minimal-pe32.exe"
    serial = evidence / f"{mode}-{index}.serial.log"
    stdout_path = evidence / f"{mode}-{index}.qemu-stdout.log"
    stderr_path = evidence / f"{mode}-{index}.qemu-stderr.log"
    for path in (serial, stdout_path, stderr_path):
        path.unlink(missing_ok=True)
    command = ["qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
               "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
               "-monitor", "none", "-serial", f"file:{serial}", "-nic", "none", "-no-reboot",
               "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive",
               f"format=raw,file={image},if=ide", "-fw_cfg",
               f"name=opt/org.protoos/application,file={pe}"]
    started = time.perf_counter_ns()
    try:
        proc = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout_s)
        code, out, err, timed_out = proc.returncode, proc.stdout, proc.stderr, False
    except subprocess.TimeoutExpired as exc:
        code, out, err, timed_out = None, exc.stdout or b"", exc.stderr or b"", True
    stdout_path.write_bytes(out)
    stderr_path.write_bytes(err)
    serial_text = serial.read_text(errors="replace") if serial.exists() else ""
    verdict = validate_output(mode, serial_text, code, timed_out)
    result = {"mode": mode, "run": index, "source_sha": env["PROTOOS_M01_SOURCE_SHA"],
              "fixture": str(pe), "fixture_sha256": sha256(pe), "kernel_image_sha256": sha256(image),
              "qemu_version": subprocess.check_output(["qemu-system-x86_64", "--version"], text=True).splitlines()[0],
              "command": command, "exit_code": code, "expected_exit_code": SUCCESS_EXIT,
              "timed_out": timed_out, "serial_output": serial_text,
              "serial_sha256": sha256(serial) if serial.exists() else None,
              "stdout_sha256": sha256(stdout_path), "stderr_sha256": sha256(stderr_path),
              "elapsed_ns": time.perf_counter_ns() - started, **verdict}
    (evidence / f"{mode}-{index}.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    if not verdict["pass"]:
        raise RuntimeError(f"R3 {mode} run {index} failed: {json.dumps(result, sort_keys=True)}")
    return result


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--suite", choices=("all", *MODES), default="all")
    ap.add_argument("--runs-per-mode", type=int, default=3)
    ap.add_argument("--timeout", type=float, default=30)
    ap.add_argument("--evidence-dir", type=Path, default=CACHE / "r3-evidence")
    args = ap.parse_args()
    if args.runs_per_mode != 3 or not 0 < args.timeout <= 60:
        raise SystemExit("R3 requires exactly three cold boots and a timeout in (0, 60]")
    if os.name != "posix":
        raise SystemExit("R3 QEMU verification requires the pinned Linux runner")
    source_sha = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
    if len(source_sha) != 40 or any(c not in "0123456789abcdef" for c in source_sha):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the exact 40-character source commit")
    if not subprocess.check_output(["qemu-system-x86_64", "--version"], text=True).startswith("QEMU emulator version 8.2.2"):
        raise SystemExit("pinned QEMU 8.2.2 is required")
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    modes = list(MODES) if args.suite == "all" else [args.suite]
    env = os.environ.copy()
    records = [run_one(mode, i, args.timeout, args.evidence_dir, env)
               for mode in modes for i in range(1, args.runs_per_mode + 1)]
    payload = {"schema": "protoos-r3-qemu-v1", "source_sha": source_sha,
               "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "host": platform.platform(), "qemu_version": records[0]["qemu_version"],
               "runs_per_mode": args.runs_per_mode, "result": "PASS", "runs": records}
    (args.evidence_dir / "suite.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")
    print(f"R3 SUITE PASS: {len(records)} guest boots across {len(modes)} modes")


if __name__ == "__main__":
    main()
