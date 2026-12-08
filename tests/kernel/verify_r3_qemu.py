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
import shutil
import subprocess
import time
import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, qemu_path, qemu_version, verify_qemu_version, python_command

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-r3"))
MODES = {
    "positive": ("r3-positive", "positive", "R3|G3|PE32-CPL3-EXECUTION|PASS"),
    "fault-read": ("r3-fault-read", "fault-read", "R3|G4|SUPERVISOR-ACCESS|REJECTED|PASS"),
    "fault-write": ("r3-fault-write", "fault-write", "R3|G4|SUPERVISOR-ACCESS|REJECTED|PASS"),
    "wrong-result": ("r3-wrong-result", "wrong-result", "R3|G4|WRONG-RESULT|REJECTED|PASS"),
    "unsupported-import": ("r3-unsupported-import", "unsupported-import", "R3|G4|UNSUPPORTED-IMPORT|REJECTED|PASS"),
    "malformed-pe": ("r3-unsupported-import", "malformed-wx", "R3|G4|MALFORMED-PE|REJECTED|PASS"),
    "fail-acquisition": ("r3-fail-acquisition", "positive", "R3|G4|ROLLBACK|ACQUISITION|PASS"),
    "fail-copy": ("r3-fail-copy", "positive", "R3|G4|ROLLBACK|COPY|PASS"),
    "fail-mapping": ("r3-fail-mapping", "positive", "R3|G4|ROLLBACK|MAPPING|PASS"),
}
SUCCESS_EXIT = 33


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validate_output(mode: str, text: str, code: int | None, timed_out: bool) -> dict:
    expected = MODES[mode][2]
    reject_mode = mode in {"unsupported-import", "malformed-pe", "fail-acquisition", "fail-copy", "fail-mapping"}
    if reject_mode:
        rejection_kind = ("R3|REJECT|PE_UNSUPPORTED" if mode == "unsupported-import" else
                          "R3|REJECT|PE_MALFORMED" if mode == "malformed-pe" else None)
        markers = ["R3|START", "R3|REJECT|SAFE|PASS", "R3|REJECT|NO_USER_PTES|PASS",
                   *([rejection_kind] if rejection_kind else []), expected, "R3|MODE|PASS"]
    else:
        detail = (["R3|RESULT|"] if mode == "positive" else
                  ["R3|RESULT|REJECTED_VALUE|"] if mode == "wrong-result" else
                  ["R3|FAULT|CR2|", "R3|FAULT|ERROR|"])
        markers = ["R3|START", "R3|PE|ENTRY|", "R3|MAP|SUPERVISOR|PASS",
                   "R3|MAP|PERMISSIONS|PASS", "R3|MAP|ENTRY-BYTES|MATCH",
                   "R3|MAP|ENTRY-BYTES|COUNT|0000000000000008",
                   "R3|MAP|TRAP-BYTES|CD84", "R3|G2|LOAD-MAP|PASS",
                   "R3|KERNEL|CONTINUATION|PASS", "R3|SUPERVISOR|SENTINEL|INTACT|PASS", *detail,
                   expected, "R3|CPU|CS|", "R3|CPU|CPL|3", "R3|CLEANUP|PASS", "R3|MODE|PASS"]
    counts = {marker: text.count(marker) for marker in markers}
    order = [text.find(marker) for marker in markers]
    def value(label: str) -> int | None:
        match = re.findall(rf"^{re.escape(label)}([0-9a-f]{{16}})$", text, re.MULTILINE)
        return int(match[0], 16) if len(match) == 1 else None
    if reject_mode:
        counts = {marker: text.count(marker) for marker in markers}
        order = [text.find(marker) for marker in markers]
        passed = (not timed_out and code == SUCCESS_EXIT and all(v == 1 for v in counts.values())
                  and all(0 <= a < b for a, b in zip(order, order[1:]))
                  and "R3|FAIL|" not in text)
        return {"pass": passed, "marker_counts": counts,
                "markers_in_order": all(0 <= a < b for a, b in zip(order, order[1:])),
                "rollback_and_rejection_valid": passed}
    cs = value("R3|CPU|CS|")
    eip = value("R3|CPU|EIP|")
    esp = value("R3|CPU|ESP|")
    ss = value("R3|CPU|SS|")
    result = value("R3|RESULT|")
    rejected_result = value("R3|RESULT|REJECTED_VALUE|")
    owned_during = value("R3|RESOURCE|OWNED_DURING|")
    mapped_during = value("R3|RESOURCE|MAPPED_DURING|")
    owned_after = value("R3|RESOURCE|OWNED_AFTER|")
    mapped_after = value("R3|RESOURCE|MAPPED_AFTER|")
    completion_eip = value("R3|PE|COMPLETION_EIP|")
    cpu_valid = cs == 0x3B and ss == 0x1B and eip is not None and 0x40001000 <= eip < 0x40010000 \
        and esp is not None and 0x40020010 <= esp <= 0x40021000
    if mode == "positive":
        value_valid = result == 0x07F9AFD5
    elif mode == "wrong-result":
        value_valid = rejected_result is not None and rejected_result != 0x07F9AFD5
    else:
        fault_address, fault_error = value("R3|FAULT|CR2|"), value("R3|FAULT|ERROR|")
        value_valid = fault_address == 0x2000 and fault_error == (7 if mode == "fault-write" else 5)
    resource_valid = owned_during == 5 and mapped_during == 5 and owned_after == 0 and mapped_after == 0
    completion_valid = completion_eip is not None and 0x40001000 <= completion_eip < 0x40002000
    passed = (not timed_out and code == SUCCESS_EXIT and all(v == 1 for v in counts.values())
              and all(0 <= a < b for a, b in zip(order, order[1:]))
              and cpu_valid and value_valid and resource_valid and completion_valid
              and "R3|FAIL|" not in text and "R3|MODE|FAIL" not in text)
    return {"pass": passed, "marker_counts": counts,
            "markers_in_order": all(0 <= a < b for a, b in zip(order, order[1:])),
            "cpu_frame_valid": cpu_valid, "observed_result_valid": value_valid,
            "observed_cs": cs, "observed_eip": eip, "observed_esp": esp, "observed_ss": ss,
            "resource_accounting_valid": resource_valid, "completion_eip_valid": completion_valid}


def prepare_mode(mode: str, evidence: Path, env: dict[str, str]) -> tuple[Path, Path, dict[str, str]]:
    build_mode, fixture_mode, _ = MODES[mode]
    fixture_dir = evidence / "fixtures" / mode
    fixture_dir.mkdir(parents=True, exist_ok=True)
    child_env = env.copy()
    child_env["R3_OUTPUT_DIR"] = str(fixture_dir)
    child_env["CARGO_TARGET_DIR"] = str(CACHE / "cargo-target")
    build_cmd = [python_command(), str(ROOT.parent / "tools/kernel/build.py"), "--mode", build_mode]
    fixture_cmd = [python_command(), str(ROOT.parent / "tools/kernel/build_r3_fixture.py"), "--variant", fixture_mode]
    subprocess.run(fixture_cmd, cwd=ROOT.parent, env=child_env, check=True)
    subprocess.run(build_cmd, cwd=ROOT, env=child_env, check=True)
    image = CACHE / "artifacts/m01-bios.img"
    kernel_elf = CACHE / "artifacts/kernel.elf"
    build_result = CACHE / "artifacts/build-result.json"
    build_dir = evidence / "builds" / mode
    build_dir.mkdir(parents=True, exist_ok=True)
    preserved_image = build_dir / "m01-bios.img"
    preserved_kernel = build_dir / "kernel.elf"
    shutil.copy2(image, preserved_image)
    shutil.copy2(kernel_elf, preserved_kernel)
    if build_result.exists():
        shutil.copy2(build_result, build_dir / "build-result.json")
    pe = fixture_dir / "minimal-pe32.exe"
    return preserved_image, preserved_kernel, pe, child_env


def prepare_baseline(evidence: Path, env: dict[str, str]) -> dict[str, object]:
    child_env = env.copy()
    child_env["CARGO_TARGET_DIR"] = str(CACHE / "cargo-target")
    subprocess.run([python_command(), str(ROOT.parent / "tools/kernel/build.py"), "--mode", "baseline"],
                   cwd=ROOT, env=child_env, check=True)
    source_dir = CACHE / "artifacts"
    baseline_dir = evidence / "builds" / "baseline"
    baseline_dir.mkdir(parents=True, exist_ok=True)
    output = {}
    for name in ("m01-bios.img", "kernel.elf", "build-result.json"):
        src = source_dir / name
        dst = baseline_dir / name
        shutil.copy2(src, dst)
        if name != "build-result.json":
            output[name] = {"path": str(dst), "bytes": dst.stat().st_size, "sha256": sha256(dst)}
    return output


def run_one(mode: str, index: int, timeout_s: float, evidence: Path,
            image: Path, kernel_elf: Path, pe: Path, env: dict[str, str]) -> dict:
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
              "kernel_image_bytes": image.stat().st_size,
              "kernel_elf": str(kernel_elf), "kernel_elf_sha256": sha256(kernel_elf),
              "kernel_elf_bytes": kernel_elf.stat().st_size,
              "qemu_version": qemu_version(),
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
    if os.name != "posix" and not WINDOWS_NATIVE:
        raise SystemExit("R3 QEMU verification requires pinned Linux or explicitly selected native Windows mode")
    source_sha = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
    if len(source_sha) != 40 or any(c not in "0123456789abcdef" for c in source_sha):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the exact 40-character source commit")
    verify_qemu_version()
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    modes = list(MODES) if args.suite == "all" else [args.suite]
    env = os.environ.copy()
    baseline_measurement = prepare_baseline(args.evidence_dir, env)
    records = []
    for mode in modes:
        image, kernel_elf, pe, mode_env = prepare_mode(mode, args.evidence_dir, env)
        for i in range(1, args.runs_per_mode + 1):
            records.append(run_one(mode, i, args.timeout, args.evidence_dir,
                                   image, kernel_elf, pe, mode_env))
    payload = {"schema": "protoos-r3-qemu-v1", "source_sha": source_sha,
               "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "host": platform.platform(), "qemu_version": records[0]["qemu_version"],
               "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
               "runs_per_mode": args.runs_per_mode, "result": "PASS", "runs": records,
               "baseline_build": baseline_measurement,
               "r3_positive_build": {"kernel_image_bytes": records[0]["kernel_image_bytes"],
                                     "kernel_image_sha256": records[0]["kernel_image_sha256"],
                                     "kernel_elf_bytes": records[0]["kernel_elf_bytes"],
                                     "kernel_elf_sha256": records[0]["kernel_elf_sha256"]},
               "size_delta_bytes": {
                   "boot_image": records[0]["kernel_image_bytes"] - baseline_measurement["m01-bios.img"]["bytes"],
                   "kernel_elf": records[0]["kernel_elf_bytes"] - baseline_measurement["kernel.elf"]["bytes"],
               }}
    (args.evidence_dir / "suite.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")
    print(f"R3 SUITE PASS: {len(records)} guest boots across {len(modes)} modes")


if __name__ == "__main__":
    main()
