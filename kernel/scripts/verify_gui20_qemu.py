#!/usr/bin/env python3
"""Run bounded native Windows/QEMU acceptance for GUI-20 mediation."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
from datetime import datetime, timezone

os.environ.setdefault("PROTOOS_NATIVE_WINDOWS", "1")
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT.parent
GENERATOR = REPO / "tools/retro/generate_gui20_fixture.py"
FW_NAME = "opt/org.protoos/application"
QEMU_EXIT = 33
CASES = (
    ("positive", "positive", "GUI20|RESULT|PASS"),
    ("unauthorized-port", "unauthorized-port", "GUI20|REJECT|UNAUTHORIZED-PORT"),
    ("outsb-supervisor", "outsb-supervisor", "GUI20|REJECT|OUTSB-SOURCE-NOT-OWNED"),
    ("outsb-unmapped", "outsb-unmapped", "GUI20|REJECT|OUTSB-SOURCE-UNMAPPED"),
    ("rep-outsb", "rep-outsb", "GUI20|REJECT|UNSUPPORTED-PREFIX"),
    ("unsupported", "unsupported", "GUI20|REJECT|UNSUPPORTED-INSTRUCTION"),
    ("budget", "budget", "GUI20|REJECT|BUDGET-EXHAUSTED"),
)


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def field(text: str, name: str) -> list[int]:
    return [int(value, 16) for value in re.findall(rf"^{re.escape(name)}([0-9a-fA-F]{{16}})$", text, re.MULTILINE)]


def validate_case(case: str, text: str, exit_code: int | None, timed_out: bool) -> tuple[bool, list[str]]:
    reasons: list[str] = []
    if timed_out or exit_code != QEMU_EXIT:
        reasons.append("QEMU did not exit through the expected bounded debug-exit path")
    if "|FAIL|" in text or "|PANIC|" in text:
        reasons.append("failure or panic marker present")
    common = (
        "GUI20|SCENARIO|SELF-AUTHORED-32BIT|PASS",
        "GUI20|USER|CPL3|",
        "GUI20|TRAP|CLEANUP|NO-LEAK|PASS",
        "R11|CLEANUP|NO-LEAK|PASS",
        "R11|KERNEL|CONTINUATION|PASS",
    )
    for marker in common:
        if marker not in text:
            reasons.append(f"missing marker {marker}")
    if case == "positive":
        for marker in (
            "GUI20|OP|CLI|APPLIED",
            "GUI20|OP|STI|APPLIED",
            "GUI20|OP|OUT-IMM-AL|APPLIED",
            "GUI20|OP|OUT-DX-AL|APPLIED",
            "GUI20|OP|IN-AL-IMM|APPLIED",
            "GUI20|OP|IN-AL-DX|APPLIED",
            "GUI20|OP|OUTSB|APPLIED",
        ):
            if text.count(marker) != 1:
                reasons.append(f"expected one {marker}")
        if text.count("GUI20|RESUME|CPL3|PASS") != 7:
            reasons.append("not all seven resumptions were witnessed after application-side instructions")
        expected = {
            "GUI20|FAULT|VECTOR|": [13] * 7,
            "GUI20|FAULT|ERROR|": [0] * 7,
            "GUI20|FAULT|CPL|": [3] * 7,
            "GUI20|OP|EIP-AFTER|": None,
            "GUI20|RESULT|EAX|": [42],
            "GUI20|RESULT|VIRTUAL-IF|": [1],
            "GUI20|RESULT|OPS-SUCCESS|": [7],
            "GUI20|RESULT|OPS-REJECTED|": [0],
            "GUI20|RESULT|OUTPUT-LEN|": [3],
            "GUI20|RESULT|OUTPUT-0|": [0x41],
            "GUI20|RESULT|OUTPUT-1|": [0x42],
            "GUI20|RESULT|OUTPUT-2|": [17],
            "GUI20|RESULT|REG-EBX|": [0x11223345],
            "GUI20|RESULT|REG-ECX|": [0x55667788],
            "GUI20|RESULT|REG-EBP|": [0x13572468],
            "GUI20|RESULT|REG-EDI|": [0x24681357],
            "GUI20|RESULT|REG-EDX|": [0xe0],
            "GUI20|RESULT|REG-ESI|": [0x40010009],
            "GUI20|RESULT|REG-EAX-IN|": [0x7654325a],
            "GUI20|RESULT|STACK-WITNESS|": [0xcafebabe],
        }
        for name, values in expected.items():
            actual = field(text, name)
            if values is None:
                if len(actual) != 7 or len(set(actual)) != 7:
                    reasons.append("fault EIP advancement records are missing, duplicated or not distinct")
            elif actual != values:
                reasons.append(f"{name} values differ: {actual}")
        rflags = field(text, "GUI20|FAULT|RFLAGS|")
        if len(rflags) != 7 or any((flags & (0x200 | 0x3000)) != 0 or (flags & 2) == 0 for flags in rflags):
            reasons.append("saved application IF/IOPL did not remain clear with reserved bit 1 set")
        if text.count("GUI20|TRAP|COMPLETION|CPL3|PASS") != 1:
            reasons.append("positive application completion marker missing or duplicated")
    else:
        expected = next(marker for name, _, marker in CASES if name == case)
        if text.count(expected) != 1:
            reasons.append(f"expected exactly one rejection marker {expected}")
        if text.count("GUI20|TRAP|REJECTION|CPL3|PASS") != 1:
            reasons.append("rejected operation did not reach the bounded terminal path")
        if "GUI20|TRAP|COMPLETION|CPL3|PASS" in text or "GUI20|RESULT|PASS" in text:
            reasons.append("rejected operation was reported as a successful application completion")
        vectors = field(text, "GUI20|FAULT|VECTOR|")
        errors = field(text, "GUI20|FAULT|ERROR|")
        if case == "budget":
            if len(vectors) != 65 or vectors != [13] * 65 or errors != [0] * 65:
                reasons.append("budget case did not record 64 resumable #GP operations and one bounded rejection")
            if field(text, "GUI20|RESULT|OPS-SUCCESS|") != []:
                reasons.append("budget negative unexpectedly emitted a positive result")
        elif vectors != [13] or errors != [0]:
            reasons.append("negative control did not produce exactly one user #GP with error code zero")
        fault_eip = field(text, "GUI20|FAULT|EIP|")
        terminal_eip = field(text, "GUI20|TRAP|EIP|")
        fault_esi = field(text, "GUI20|FAULT|ESI|")
        terminal_esi = field(text, "GUI20|TRAP|ESI|")
        if not fault_eip or terminal_eip != [fault_eip[-1]]:
            reasons.append("rejected instruction pointer advanced before terminal cleanup")
        if not fault_esi or terminal_esi != [fault_esi[-1]]:
            reasons.append("rejected operation changed ESI before terminal cleanup")
        rflags = field(text, "GUI20|FAULT|RFLAGS|")
        if any((flags & (0x200 | 0x3000)) != 0 or (flags & 2) == 0 for flags in rflags):
            reasons.append("negative control observed an invalid IF/IOPL return frame")
        expected_successes = 64 if case == "budget" else 0
        if field(text, "GUI20|REJECT|OPS-SUCCESS|") != [expected_successes]:
            reasons.append("rejected scenario successful-operation count differs")
        if field(text, "GUI20|REJECT|OPS-REJECTED|") != [1] or field(text, "GUI20|REJECT|OUTPUT-LEN|") != [0]:
            reasons.append("rejection state was not atomic or output buffer was not empty")
        if case in ("outsb-supervisor", "outsb-unmapped", "rep-outsb", "unsupported", "unauthorized-port"):
            if "GUI20|RESULT|OUTPUT-LEN|" in text:
                reasons.append("rejected operation emitted positive virtual-device result data")
    return not reasons, reasons


def qemu_command(qemu: str, image: Path, fixture: Path, serial: Path, timeout: int) -> list[str]:
    del timeout
    return [
        qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
        "-display", "none", "-monitor", "none", "-serial", f"file:{serial}",
        "-nic", "none", "-no-reboot", "-snapshot",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
        "-drive", f"format=raw,file={image},if=ide",
        "-fw_cfg", f"name={FW_NAME},file={fixture}",
    ]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=30)
    parser.add_argument("--nasm", default=None)
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.source_sha):
        raise SystemExit("--source-sha must be a full lowercase Git SHA")
    evidence = args.evidence_dir.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    qemu = qemu_path()
    qemu_ver = verify_qemu_version(qemu_version(qemu))
    nasm = args.nasm or shutil.which("nasm")
    if not nasm:
        local = os.environ.get("LOCALAPPDATA")
        candidate = Path(local) / "ProtoOS/tools/nasm-2.16.01/nasm.exe" if local else None
        nasm = str(candidate) if candidate and candidate.is_file() else None
    if not nasm:
        raise SystemExit("NASM not found; pass --nasm or add NASM to PATH")
    env = os.environ.copy()
    env.update({"PROTOOS_NATIVE_WINDOWS": "1", "PROTOOS_M01_SOURCE_SHA": args.source_sha,
                "RUSTUP_TOOLCHAIN": "nightly-2026-11-08"})
    cache = Path(env.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
    env["M01_CACHE_DIR"] = str(cache)
    build = subprocess.run([sys.executable, str(ROOT / "scripts/build.py"), "--mode", "gui20"],
                           cwd=ROOT, env=env, text=True, capture_output=True)
    (evidence / "build.stdout.log").write_text(build.stdout, encoding="utf-8")
    (evidence / "build.stderr.log").write_text(build.stderr, encoding="utf-8")
    if build.returncode:
        raise SystemExit(f"GUI-20 kernel build failed with {build.returncode}")
    build_result = json.loads((cache / "artifacts/build-result.json").read_text(encoding="utf-8"))
    image = Path(build_result["artifact"])
    results = []
    for case, fixture_mode, expected_marker in CASES:
        fixture = evidence / f"{case}.fixture.le"
        generation = subprocess.run(
            [sys.executable, str(GENERATOR), "--mode", fixture_mode, "--output", str(fixture), "--nasm", nasm],
            cwd=REPO, text=True, capture_output=True, check=True)
        (evidence / f"{case}.fixture-generation.log").write_text(generation.stdout + generation.stderr, encoding="utf-8")
        serial = evidence / f"{case}.serial.log"
        stdout = evidence / f"{case}.qemu.stdout.log"
        stderr = evidence / f"{case}.qemu.stderr.log"
        command = qemu_command(qemu, image, fixture, serial, args.timeout)
        start = time.perf_counter_ns()
        try:
            result = subprocess.run(command, capture_output=True, timeout=args.timeout, check=False)
            exit_code, timed_out = result.returncode, False
            out_bytes, err_bytes = result.stdout, result.stderr
        except subprocess.TimeoutExpired as exc:
            exit_code, timed_out = None, True
            out_bytes, err_bytes = exc.stdout or b"", exc.stderr or b""
        stdout.write_bytes(out_bytes if isinstance(out_bytes, bytes) else out_bytes.encode())
        stderr.write_bytes(err_bytes if isinstance(err_bytes, bytes) else err_bytes.encode())
        text = serial.read_text(errors="replace") if serial.exists() else ""
        passed, reasons = validate_case(case, text, exit_code, timed_out)
        results.append({
            "case": case, "fixture_mode": fixture_mode, "expected_marker": expected_marker,
            "pass": passed, "reasons": reasons, "exit_code": exit_code, "timed_out": timed_out,
            "elapsed_ns": time.perf_counter_ns() - start, "fixture_sha256": sha(fixture),
            "serial_sha256": sha(serial) if serial.exists() else None,
            "stdout_sha256": sha(stdout), "stderr_sha256": sha(stderr), "command": command,
        })
        if not passed:
            break
    summary = {
        "schema": "protoos-gui20-qemu-v1", "source_sha": args.source_sha,
        "environment": "Native Windows / QEMU isolated TCG acceptance",
        "qemu_path": qemu, "qemu_version": qemu_ver, "qemu_sha256": sha(Path(qemu)),
        "nasm_path": nasm, "nasm_sha256": sha(Path(nasm)),
        "rust_toolchain": "nightly-2026-11-08 (rustc 1.102.0-nightly)",
        "machine": "pc-i440fx-8.2; qemu64; TCG single-thread; 1 vCPU; 256 MiB",
        "networking": "disabled (-nic none)", "disk_changes": "temporary QEMU snapshot (-snapshot)",
        "host_shares_or_passthrough": False, "host_watchdog_seconds": args.timeout,
        "kernel_image_sha256": build_result["artifact_sha256"],
        "kernel_elf_sha256": build_result["kernel_elf_sha256"],
        "application_code_bytes": 0, "application_stack_bytes": 4096,
        "mediator_state_bytes": 0,
        "virtual_device_capacity": 32, "per_application_mediation_budget": 64,
        "positive_fixture_sha256": next((row["fixture_sha256"] for row in results if row["case"] == "positive"), None),
        "result": "PASS" if len(results) == len(CASES) and all(row["pass"] for row in results) else "FAIL",
        "results": results,
    }
    positive = next((row for row in results if row["case"] == "positive"), None)
    if positive:
        positive_text = (evidence / "positive.serial.log").read_text(encoding="utf-8", errors="replace")
        code_values = field(positive_text, "GUI20|RESOURCE|APP-CODE-BYTES|")
        state_values = field(positive_text, "GUI20|RESOURCE|MEDIATOR-STATE-BYTES|")
        stack_values = field(positive_text, "GUI20|USER|STACK-BYTES|")
        summary["application_code_bytes"] = code_values[0] if len(code_values) == 1 else None
        summary["mediator_state_bytes"] = state_values[0] if len(state_values) == 1 else None
        summary["application_stack_bytes"] = stack_values[0] if len(stack_values) == 1 else None
        summary["positive_mediated_operations"] = positive_text.count("GUI20|OP|CLI|APPLIED") + positive_text.count("GUI20|OP|STI|APPLIED") + positive_text.count("GUI20|OP|OUT-IMM-AL|APPLIED") + positive_text.count("GUI20|OP|OUT-DX-AL|APPLIED") + positive_text.count("GUI20|OP|IN-AL-IMM|APPLIED") + positive_text.count("GUI20|OP|IN-AL-DX|APPLIED") + positive_text.count("GUI20|OP|OUTSB|APPLIED")
        summary["positive_successful_resumptions"] = positive_text.count("GUI20|RESUME|CPL3|PASS")
    (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    (evidence / "verification-results.txt").write_text(
        "\n".join(f"{row['case']}: {'PASS' if row['pass'] else 'FAIL'} exit={row['exit_code']} fixture={row['fixture_sha256']}" for row in results) + "\n",
        encoding="utf-8")
    print(f"GUI-20 QEMU suite: {summary['result']} {len(results)}/{len(CASES)} cases; {qemu_ver}; source {args.source_sha}; evidence {evidence}")
    return 0 if summary["result"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
