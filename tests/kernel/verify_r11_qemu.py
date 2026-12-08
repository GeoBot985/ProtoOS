#!/usr/bin/env python3
"""Build and execute the bounded R11 LE cases under native Windows QEMU."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

os.environ.setdefault("PROTOOS_NATIVE_WINDOWS", "1")
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
GENERATOR = REPO / "tools/retro/generate_r11_fixture.py"
FIXTURE = REPO / "specimens/retro-r11/synthetic.le"
FW_NAME = "opt/org.protoos/application"
QEMU_EXIT = 33

CASES = (
    ("positive", "r11-positive", "positive", None),
    ("wrong-result", "r11-wrong-result", "wrong-result", None),
    ("code-page-write", "r11-code-page-write", "code-page-write", None),
    ("kernel-read", "r11-kernel-read", "kernel-read", None),
    ("kernel-write", "r11-kernel-write", "kernel-write", None),
    ("data-exec", "r11-data-exec", "data-exec", None),
    ("invalid-relocation", "r11-invalid-relocation", "positive", "RELOCATION-TARGET"),
    ("offset16", "r11-offset16", "positive", "OFFSET16-UNSUPPORTED"),
    ("invalid-entry", "r11-invalid-entry", "positive", "ENTRY"),
    ("fail-after-map", "r11-fail-after-map", "positive", None),
)


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def generate_fixture(mode: str, output: Path, nasm: str) -> tuple[Path, str, str]:
    command = [sys.executable, str(GENERATOR), "--mode", mode, "--output", str(output), "--nasm", nasm]
    result = subprocess.run(command, cwd=REPO, text=True, capture_output=True, check=True)
    output.write_bytes(output.read_bytes())
    return output, sha(output), "COMMAND: " + " ".join(command) + "\n" + result.stdout + result.stderr


def mutate_fixture(name: str, raw: bytes) -> tuple[bytes, str]:
    data = bytearray(raw)
    header = int.from_bytes(data[0x3C:0x40], "little")
    record = header + int.from_bytes(data[header + 0x6C : header + 0x70], "little")
    if name == "invalid-relocation":
        data[record + 4] = 3
    elif name == "offset16":
        data[record] = 5
    elif name == "invalid-entry":
        data[header + 0x1C : header + 0x20] = (8192).to_bytes(4, "little")
    else:
        raise ValueError(name)
    errors = {
        "invalid-relocation": "RELOCATION-TARGET",
        "offset16": "OFFSET16-UNSUPPORTED",
        "invalid-entry": "ENTRY",
    }
    return bytes(data), errors[name]


def run_qemu(qemu: str, image: Path, payload: Path, case: str, evidence: Path, timeout: int) -> dict:
    serial = evidence / f"{case}.serial.log"
    stdout = evidence / f"{case}.qemu.stdout.log"
    stderr = evidence / f"{case}.qemu.stderr.log"
    command = [
        qemu,
        "-machine", "pc-i440fx-8.2",
        "-accel", "tcg,thread=single",
        "-cpu", "qemu64",
        "-smp", "1,maxcpus=1",
        "-m", "256M",
        "-display", "none",
        "-monitor", "none",
        "-serial", f"file:{serial}",
        "-nic", "none",
        "-no-reboot",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
        "-drive", f"format=raw,file={image},if=ide",
        "-fw_cfg", f"name={FW_NAME},file={payload}",
    ]
    start = time.perf_counter_ns()
    timed_out = False
    try:
        result = subprocess.run(command, capture_output=True, timeout=timeout, check=False)
        code = result.returncode
        out_bytes, err_bytes = result.stdout, result.stderr
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        code = None
        out_bytes = exc.stdout or b""
        err_bytes = exc.stderr or b""
    stdout.write_bytes(out_bytes if isinstance(out_bytes, bytes) else out_bytes.encode())
    stderr.write_bytes(err_bytes if isinstance(err_bytes, bytes) else err_bytes.encode())
    serial_text = serial.read_text(errors="replace") if serial.exists() else ""
    return {
        "command": command,
        "exit_code": code,
        "timed_out": timed_out,
        "elapsed_ns": time.perf_counter_ns() - start,
        "serial_path": str(serial),
        "serial_sha256": sha(serial) if serial.exists() else None,
        "stdout_path": str(stdout),
        "stdout_sha256": sha(stdout),
        "stderr_path": str(stderr),
        "stderr_sha256": sha(stderr),
        "serial_text": serial_text,
    }


def markers_ok(case: str, run: dict, expected_error: str | None) -> tuple[bool, list[str]]:
    text = run["serial_text"]
    reasons: list[str] = []
    if run["timed_out"] or run["exit_code"] != QEMU_EXIT:
        reasons.append(f"QEMU exit/timeout mismatch: {run['exit_code']}/{run['timed_out']}")
    if text.count("R11|FAIL|"):
        reasons.append("guest emitted an R11 failure marker")

    # These cases enter the private LE address space. Verify both the CR3
    # observed before entry and the CR3 captured by the CPL3 trap agree, and
    # require evidence that kernel continuation was reached after the trap.
    if not expected_error and case != "fail-after-map":
        cr3_markers = ("R11|ADDRESS-SPACE|CR3|", "R11|TRAP|CR3|")
        cr3_values: list[int] = []
        for marker in cr3_markers:
            matches = re.findall(re.escape(marker) + r"([0-9a-fA-F]{16})", text)
            if len(matches) != 1:
                reasons.append(f"{marker} missing, duplicated, or malformed")
            else:
                cr3_values.append(int(matches[0], 16))
        if len(cr3_values) == 2 and (cr3_values[0] == 0 or cr3_values[0] != cr3_values[1]):
            reasons.append("private CR3 at entry differs from the CPL3 trap CR3")
        if text.count("R11|KERNEL|CONTINUATION|PASS") != 1:
            reasons.append("kernel continuation evidence missing or duplicated")
    if expected_error:
        required = [
            "R11|IMAGE|REJECTED",
            f"R11|ERROR|{expected_error}",
            "R11|REJECT|NO-ALLOCATION|PASS",
            "R11|RESULT|PASS",
        ]
        if any(text.count(marker) != 1 for marker in required):
            reasons.append("parser-negative markers missing, duplicated, or contradictory")
        if any(marker in text for marker in ("R11|USER|ENTER", "R11|MAPPING|", "R11|TRAP|")):
            reasons.append("invalid image reached mapping or execution")
        return not reasons, reasons

    common = ["R11|START", "R11|LE|SUPPORTED-SUBSET|PASS", "R11|LE|LOADED|PASS"]
    if any(text.count(marker) != 1 for marker in common):
        reasons.append("load markers missing or duplicated")
    if text.count("R11|RESULT|PASS") != 1:
        reasons.append("result PASS marker missing or duplicated")
    if case == "positive":
        ordered = [
            "R11|START",
            "R11|LE|LOADED|PASS",
            "R11|MAPPING|USER-RX-RW-NX|PASS",
            "R11|RELOCATIONS|PASS",
            "R11|USER|ENTER",
            "R11|TRAP|CPL|3",
            "R11|TRAP|CR3|",
            "R11|TRAP|COMPLETION|CPL3|PASS",
            "R11|RESULT|VALUE|000000000000002a",
            "R11|DATA|RESULT|PASS",
            "R11|ISOLATION|KERNEL-SENTINEL|INTACT|PASS",
            "R11|KERNEL|CONTINUATION|PASS",
            "R11|CLEANUP|NO-LEAK|PASS",
            "R11|RESULT|PASS",
        ]
        if any(text.count(m) != 1 for m in ordered):
            reasons.append("positive acceptance marker missing or duplicated")
        if ordered != sorted(ordered, key=text.find):
            reasons.append("positive acceptance markers are out of order")
        if "R11|USER|CS|0000003B" not in text or "R11|USER|DESCRIPTOR|COMPAT32|PASS" not in text:
            reasons.append("compatibility code selector/mode evidence missing")
    elif case == "wrong-result":
        required = ["R11|TRAP|CPL|3", "R11|TRAP|COMPLETION|CPL3|PASS", "R11|RESULT|VALUE|000000000000002b", "R11|NEGATIVE|WRONG-RESULT|REJECTED|PASS", "R11|KERNEL|CONTINUATION|PASS", "R11|CLEANUP|NO-LEAK|PASS"]
        if any(text.count(m) != 1 for m in required):
            reasons.append("wrong-result negative was not explicitly rejected")
        ordered = ["R11|LE|LOADED|PASS", "R11|USER|ENTER", "R11|TRAP|CPL|3", "R11|TRAP|COMPLETION|CPL3|PASS", "R11|RESULT|VALUE|000000000000002b", "R11|NEGATIVE|WRONG-RESULT|REJECTED|PASS", "R11|KERNEL|CONTINUATION|PASS", "R11|CLEANUP|NO-LEAK|PASS", "R11|RESULT|PASS"]
        if any(text.count(m) != 1 for m in ordered) or ordered != sorted(ordered, key=text.find):
            reasons.append("wrong-result evidence missing, duplicated, or out of order")
    elif case in {"code-page-write", "kernel-read", "kernel-write", "data-exec"}:
        kind = {
            "code-page-write": "CODE-WRITE|CPL3-DENIED|PASS",
            "kernel-read": "KERNEL-READ|CPL3-DENIED|PASS",
            "kernel-write": "KERNEL-WRITE|CPL3-DENIED|PASS",
            "data-exec": "DATA-EXEC|NX-FAULT|PASS",
        }[case]
        required = ["R11|TRAP|CPL|3", f"R11|NEGATIVE|{kind}", "R11|ISOLATION|KERNEL-SENTINEL|INTACT|PASS", "R11|KERNEL|CONTINUATION|PASS", "R11|CLEANUP|NO-LEAK|PASS"]
        if any(text.count(marker) != 1 for marker in required):
            reasons.append("expected protection fault or cleanup evidence missing")
        if "R11|TRAP|COMPLETION|CPL3|PASS" in text:
            reasons.append("faulting application also reported successful completion")
        expected_code = {"code-page-write": "0000000000000007", "kernel-read": "0000000000000005", "kernel-write": "0000000000000007", "data-exec": "0000000000000015"}[case]
        if text.count(f"R11|FAULT|ERROR|{expected_code}") != 1:
            reasons.append("page-fault error code does not match expected access")
        cr2 = re.findall(r"R11\|FAULT\|CR2\|([0-9a-fA-F]{16})", text)
        if len(cr2) != 1:
            reasons.append("page-fault CR2 missing, duplicated, or malformed")
        elif case == "code-page-write" and int(cr2[0], 16) != 0x40001000:
            reasons.append("code-write CR2 does not identify the protected code page")
        elif case == "data-exec" and int(cr2[0], 16) != 0x40010000:
            reasons.append("data-exec CR2 does not identify the NX data page")
        elif case in {"kernel-read", "kernel-write"}:
            sentinel = re.findall(r"R11\|TEST\|SENTINEL-ADDRESS\|([0-9a-fA-F]{16})", text)
            if len(sentinel) != 1 or (len(cr2) == 1 and int(cr2[0], 16) != int(sentinel[0], 16)):
                reasons.append("kernel-access CR2 does not match the supervisor sentinel")
        ordered = ["R11|LE|LOADED|PASS", "R11|USER|ENTER", "R11|TRAP|CPL|3", "R11|FAULT|CR2|", f"R11|FAULT|ERROR|{expected_code}", f"R11|NEGATIVE|{kind}", "R11|ISOLATION|KERNEL-SENTINEL|INTACT|PASS", "R11|KERNEL|CONTINUATION|PASS", "R11|CLEANUP|NO-LEAK|PASS", "R11|RESULT|PASS"]
        if any(text.count(m) != 1 for m in ordered) or ordered != sorted(ordered, key=text.find):
            reasons.append("fault evidence missing, duplicated, or out of order")
    elif case == "fail-after-map":
        required = ["R11|MAPPING|USER-RX-RW-NX|PASS", "R11|INJECT|AFTER-MAP|CLEANUP|PASS", "R11|CLEANUP|NO-LEAK|PASS"]
        if any(text.count(m) != 1 for m in required):
            reasons.append("post-map failure-injection cleanup evidence missing")
        if "R11|USER|ENTER" in text or "R11|TRAP|" in text:
            reasons.append("failure injection ran after application entry")
    return not reasons, reasons


def main() -> None:
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=60)
    parser.add_argument("--nasm", default=None)
    parser.add_argument("--case", choices=tuple(item[0] for item in CASES), help="run one focused case instead of the full matrix")
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.source_sha):
        raise SystemExit("--source-sha must be a full lowercase Git SHA")
    ev = args.evidence_dir.resolve()
    ev.mkdir(parents=True, exist_ok=True)
    cache = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-r11"))
    cache.mkdir(parents=True, exist_ok=True)
    nasm = args.nasm or shutil.which("nasm")
    if not nasm:
        local = os.environ.get("LOCALAPPDATA")
        candidate = Path(local) / "ProtoOS/tools/nasm-2.16.01/nasm.exe" if local else None
        nasm = str(candidate) if candidate and candidate.is_file() else None
    if not nasm:
        raise SystemExit("NASM not found; pass --nasm or add NASM to PATH")
    qemu = qemu_path()
    qemu_ver = verify_qemu_version(qemu_version(qemu))
    qemu_sha = sha(Path(qemu))
    env = os.environ.copy()
    env["PROTOOS_M01_SOURCE_SHA"] = args.source_sha
    env["M01_CACHE_DIR"] = str(cache)
    env["RUSTUP_TOOLCHAIN"] = "nightly-2026-11-08"
    results = []
    cases = [item for item in CASES if item[0] == args.case] if args.case else CASES
    for case, build_mode, app_mode, parser_error in cases:
        payload = ev / f"{case}.fixture.le"
        _, fixture_sha, generation_log = generate_fixture(app_mode, payload, nasm)
        if parser_error:
            mutated, actual_error = mutate_fixture(case, payload.read_bytes())
            payload.write_bytes(mutated)
            if actual_error != parser_error:
                raise SystemExit(f"wrong mutation expectation for {case}")
            fixture_sha = sha(payload)
            generation_log += f"MUTATION: {case} expected_error={actual_error}\n"
        (ev / f"{case}.fixture-generation.log").write_text(generation_log, encoding="utf-8")
        build_command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", build_mode]
        built = subprocess.run(build_command, cwd=ROOT, env=env, text=True, capture_output=True)
        (ev / f"{case}.build.stdout.log").write_text(built.stdout, encoding="utf-8")
        (ev / f"{case}.build.stderr.log").write_text(built.stderr, encoding="utf-8")
        if built.returncode:
            results.append({"case": case, "pass": False, "stage": "build", "exit_code": built.returncode, "fixture_sha256": fixture_sha})
            (ev / "summary.json").write_text(json.dumps({"schema": "protoos-r11-qemu-v1", "source_sha": args.source_sha, "result": "FAIL", "results": results}, indent=2) + "\n")
            raise SystemExit(f"R11 {case} build failed; see raw build output")
        build = json.loads((cache / "artifacts/build-result.json").read_text())
        image = Path(build["artifact"])
        result = run_qemu(qemu, image, payload, case, ev, args.timeout)
        ok, reasons = markers_ok(case, result, parser_error)
        if case == "positive":
            shutil.copy2(FIXTURE, ev / "synthetic.le")
        results.append({
            "case": case,
            "build_mode": build_mode,
            "pass": ok,
            "reasons": reasons,
            "source_sha": args.source_sha,
            "fixture_sha256": fixture_sha,
            "kernel_image_sha256": sha(image),
            "kernel_image_bytes": image.stat().st_size,
            "kernel_elf_sha256": sha(Path(build["kernel_elf"])),
            "kernel_elf_bytes": Path(build["kernel_elf"]).stat().st_size,
            "qemu_sha256": qemu_sha,
            "qemu_version": qemu_ver,
            **{key: value for key, value in result.items() if key != "serial_text"},
        })
        if not ok:
            (ev / "summary.json").write_text(json.dumps({"schema": "protoos-r11-qemu-v1", "source_sha": args.source_sha, "qemu_version": qemu_ver, "result": "FAIL", "results": results}, indent=2, sort_keys=True) + "\n")
            raise SystemExit(f"R11 {case} QEMU acceptance failed: {reasons}; see {ev / f'{case}.serial.log'}")
    summary = {
        "schema": "protoos-r11-qemu-v1",
        "source_sha": args.source_sha,
        "environment": "Native Windows / QEMU 11.1 experimental acceptance evidence",
        "qemu_version": qemu_ver,
        "qemu_path": qemu,
        "qemu_sha256": qemu_sha,
        "machine": "pc-i440fx-8.2; qemu64; TCG single-thread; 1 vCPU; 256 MiB",
        "result": "PASS" if all(item["pass"] for item in results) else "FAIL",
        "results": results,
    }
    (ev / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    (ev / "verification-results.txt").write_text(
        "\n".join(f"{item['case']}: {'PASS' if item['pass'] else 'FAIL'} exit={item.get('exit_code')} timed_out={item.get('timed_out')} fixture_sha256={item['fixture_sha256']}" for item in results) + "\n",
        encoding="utf-8",
    )
    print(f"R11 QEMU suite: {summary['result']} {len(results)} cases; QEMU {qemu_ver}; source {args.source_sha}; evidence {ev}")


if __name__ == "__main__":
    main()
