#!/usr/bin/env python3
"""Native Windows/QEMU acceptance for the bounded GUI-18 specimen."""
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
FIXTURE = REPO / "specimens/retro-gui18/synthetic.le"
FW_NAME = "opt/org.protoos/application"
QEMU_EXIT = 33

CASES = (
    ("positive", "gui18-positive", "gui18-positive", None),
    ("code-page-write", "gui18-code-page-write", "gui18-code-page-write", None),
    ("kernel-read", "gui18-kernel-read", "gui18-kernel-read", None),
    ("data-exec", "gui18-data-exec", "gui18-data-exec", None),
    ("selector-privilege", "gui18-selector-privilege", "gui18-selector-privilege", None),
    ("invalid-pair", "gui18-positive", "gui18-positive", "pair"),
    ("invalid-selector", "gui18-positive", "gui18-positive", "selector"),
    ("fail-after-map", "gui18-fail-after-map", "gui18-positive", None),
)


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def generate_fixture(mode: str, output: Path, nasm: str) -> tuple[str, str]:
    command = [sys.executable, str(GENERATOR), "--mode", mode, "--output", str(output), "--nasm", nasm]
    result = subprocess.run(command, cwd=REPO, text=True, capture_output=True, check=True)
    return sha(output), "COMMAND: " + " ".join(command) + "\n" + result.stdout + result.stderr


def mutate_fixture(kind: str, source: bytes) -> tuple[bytes, str]:
    data = bytearray(source)
    h = int.from_bytes(data[0x3C:0x40], "little")
    fixpage = h + int.from_bytes(data[h + 0x68:h + 0x6c], "little")
    fixrec = h + int.from_bytes(data[h + 0x6c:h + 0x70], "little")
    if kind == "pair":
        second_page_start = int.from_bytes(data[fixpage + 4:fixpage + 8], "little")
        for index in range(2, 5):
            data[fixpage + index * 4:fixpage + index * 4 + 4] = second_page_start.to_bytes(4, "little")
        data[h + 0x30:h + 0x34] = (34).to_bytes(4, "little")
        return bytes(data), "RELOCATION-OVERLAP"
    if kind == "selector":
        data[fixrec + 4] = 3
        return bytes(data), "RELOCATION-TARGET"
    raise ValueError(f"unknown fixture mutation: {kind}")


def run_qemu(qemu: str, image: Path, payload: Path, case: str, evidence: Path, timeout: int) -> dict:
    serial = evidence / f"{case}.serial.log"
    stdout = evidence / f"{case}.qemu.stdout.log"
    stderr = evidence / f"{case}.qemu.stderr.log"
    command = [
        qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
        "-display", "none", "-monitor", "none", "-serial", f"file:{serial}",
        "-nic", "none", "-no-reboot", "-snapshot",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
        "-drive", f"format=raw,file={image},if=ide",
        "-fw_cfg", f"name={FW_NAME},file={payload}",
    ]
    start = time.perf_counter_ns()
    timed_out = False
    try:
        result = subprocess.run(command, capture_output=True, timeout=timeout, check=False)
        code, out_bytes, err_bytes = result.returncode, result.stdout, result.stderr
    except subprocess.TimeoutExpired as exc:
        timed_out, code = True, None
        out_bytes, err_bytes = exc.stdout or b"", exc.stderr or b""
    stdout.write_bytes(out_bytes if isinstance(out_bytes, bytes) else out_bytes.encode())
    stderr.write_bytes(err_bytes if isinstance(err_bytes, bytes) else err_bytes.encode())
    serial_text = serial.read_text(errors="replace") if serial.exists() else ""
    return {
        "command": command, "exit_code": code, "timed_out": timed_out,
        "elapsed_ns": time.perf_counter_ns() - start,
        "payload_sha256": sha(payload), "serial_path": str(serial),
        "serial_sha256": sha(serial) if serial.exists() else None,
        "stdout_path": str(stdout), "stdout_sha256": sha(stdout),
        "stderr_path": str(stderr), "stderr_sha256": sha(stderr),
        "serial_text": serial_text,
    }


def ordered_once(text: str, markers: list[str]) -> list[str]:
    reasons: list[str] = []
    positions = []
    for marker in markers:
        if text.count(marker) != 1:
            reasons.append(f"missing or duplicate marker: {marker}")
        positions.append(text.find(marker))
    if all(position >= 0 for position in positions) and positions != sorted(positions):
        reasons.append("required evidence markers are out of order")
    return reasons


def markers_ok(case: str, run: dict, parser_error: str | None) -> tuple[bool, list[str]]:
    text = run["serial_text"]
    reasons: list[str] = []
    if run["timed_out"] or run["exit_code"] != QEMU_EXIT:
        reasons.append(f"QEMU exit/timeout mismatch: {run['exit_code']}/{run['timed_out']}")
    if "R11|FAIL|" in text:
        reasons.append("guest emitted an R11 failure marker")
    if parser_error:
        reasons += ordered_once(text, [
            "R11|START", "R11|IMAGE|REJECTED", f"R11|ERROR|{parser_error}",
            "R11|REJECT|NO-ALLOCATION|PASS", "R11|RESULT|PASS",
        ])
        if any(marker in text for marker in ("R11|OBJECTS|ALLOCATED", "R11|USER|ENTER", "R11|TRAP|")):
            reasons.append("malformed LE image allocated, mapped, or entered")
        return not reasons, reasons

    if text.count("R18|IMAGE|SELF-AUTHORED-LE|PASS") != 1:
        reasons.append("GUI-18 specimen identity marker missing or duplicated")
    cr3 = re.findall(r"R11\|(?:ADDRESS-SPACE|TRAP)\|CR3\|([0-9a-fA-F]{16})", text)
    if case == "fail-after-map":
        reasons += ordered_once(text, [
            "R11|MAPPING|USER-RX-RW-NX|PASS", "R11|INJECT|AFTER-MAP|CLEANUP|PASS",
            "R11|CLEANUP|NO-LEAK|PASS", "R11|RESULT|PASS",
        ])
        if "R11|USER|ENTER" in text or "R11|TRAP|" in text:
            reasons.append("post-map failure was injected after application entry")
        return not reasons, reasons

    if len(cr3) != 2 or cr3[0] != cr3[1] or cr3[0] == "0000000000000000":
        reasons.append("private CR3 entry/trap evidence is missing or inconsistent")
    if "R11|KERNEL|CONTINUATION|PASS" not in text or "R11|CLEANUP|NO-LEAK|PASS" not in text:
        reasons.append("kernel return or resource cleanup evidence missing")
    if "R11|ISOLATION|KERNEL-SENTINEL|INTACT|PASS" not in text:
        reasons.append("supervisor sentinel evidence missing")

    if case == "positive":
        expected = [
            "R18|IMAGE|SELF-AUTHORED-LE|PASS", "R18|FIXUPS|RECORDS|0000000000000003",
            "R18|FIXUPS|LOGICAL|0000000000000002",
            "R18|FIXUP|CROSS-PAGE-POINTER|0000000040010008",
            "R18|FIXUP|SELECTOR16|000000000000001b",
            "R18|DESCRIPTOR|RAW|00cff2000000ffff",
            "R18|DESCRIPTOR|SELECTOR|000000000000001b",
            "R18|DESCRIPTOR|BASE|0000000000000000",
            "R18|DESCRIPTOR|LIMIT|00000000ffffffff",
            "R18|DESCRIPTOR|ACCESS|00000000000000f2",
            "R18|DESCRIPTOR|FLAT-USER-DATA|VERIFIED",
            "R18|RELOCATION|CROSS-PAGE-WRITTEN-ONCE|PASS",
            "R18|RELOCATION|EFFECTIVE-LINEAR-ADDRESS|0000000040010008",
            "R18|USER|CPL3-ENTER|PASS", "R11|TRAP|CPL|3",
            "R11|TRAP|VECTOR|0000000000000084",
            "R18|APPLICATION|RESULT|000000000000002a",
            "R18|APPLICATION|CROSS-PAGE-AND-SELECTOR-CONSUMED|PASS",
            "R11|KERNEL|CONTINUATION|PASS", "R11|CLEANUP|NO-LEAK|PASS",
            "R11|RESULT|PASS",
        ]
        reasons += ordered_once(text, expected)
        if text.count("R11|TRAP|CR3|") != 1:
            reasons.append("CPL3 completion trap CR3 marker missing or duplicated")
        if "R11|USER|CS|0000003B" not in text:
            reasons.append("compatibility code selector evidence missing")
        return not reasons, reasons

    negatives = {
        "code-page-write": ("CODE-WRITE|CPL3-DENIED|PASS", "0000000000000007", 0x40001000),
        "kernel-read": ("KERNEL-READ|CPL3-DENIED|PASS", "0000000000000005", None),
        "data-exec": ("DATA-EXEC|NX-FAULT|PASS", "0000000000000015", 0x40010000),
    }
    if case == "selector-privilege":
        reasons += ordered_once(text, [
            "R18|DESCRIPTOR|PRIVILEGED-DATA|VERIFIED",
            "R18|FAULT|VECTOR|000000000000000d",
            "R18|FAULT|ERROR|0000000000000010",
            "R18|NEGATIVE|SELECTOR-PRIVILEGE|EXPECTED-GP|PASS",
            "R11|KERNEL|CONTINUATION|PASS", "R11|CLEANUP|NO-LEAK|PASS", "R11|RESULT|PASS",
        ])
        if "R11|TRAP|COMPLETION|CPL3|PASS" in text:
            reasons.append("selector fault was followed by a completion trap")
    else:
        fault, expected_error, expected_cr2 = negatives[case]
        if text.count(f"R11|NEGATIVE|{fault}") != 1:
            reasons.append("expected isolated fault marker missing or duplicated")
        if text.count(f"R11|FAULT|ERROR|{expected_error}") != 1:
            reasons.append("fault error code did not match the scenario")
        cr2_values = re.findall(r"R11\|FAULT\|CR2\|([0-9a-fA-F]{16})", text)
        if len(cr2_values) != 1:
            reasons.append("expected single CR2 fault address missing")
        elif expected_cr2 is not None and int(cr2_values[0], 16) != expected_cr2:
            reasons.append("fault CR2 did not match the protected target")
    return not reasons, reasons


def host_reference(fixture: bytes) -> dict:
    sys.path.insert(0, str(REPO / "tools"))
    import le_fixup_decoder
    import le_image_layout
    from le_complete_relocation import apply_complete

    layout = le_image_layout.build_load_plan(fixture, "gui18-synthetic.le")
    decoded = le_fixup_decoder.decode(fixture, layout)
    a = apply_complete(fixture, layout, decoded, {1: 0x40000000, 2: 0x40010000}, {1: 0x1B, 2: 0x1B})
    b = apply_complete(fixture, layout, decoded, {1: 0x50000000, 2: 0x50010000}, {1: 0x33, 2: 0x43})
    return {
        "fixture_sha256": hashlib.sha256(fixture).hexdigest(),
        "decoded_records": decoded["coverage"]["records_decoded"],
        "source_types": decoded["counts_by_source_type"],
        "placement_a": {"object_bases": {"1": "0x40000000", "2": "0x40010000"},
                        "selectors": {"1": "0x1b", "2": "0x1b"},
                        "relocated_pointer": "0x40010008", "selector": "0x1b",
                        "result_fixture_data": [17, 25],
                        "records_accounted": a["records_accounted"],
                        "logical_operations": a["logical_relocation_operations"],
                        "merged_cross_page_pairs": a["merged_cross_page_representations"],
                        "selector_writes": a["selector_writes"],
                        "independent_write_set_match": a["independent_write_set_match"]},
        "placement_b": {"object_bases": {"1": "0x50000000", "2": "0x50010000"},
                        "selectors": {"1": "0x33", "2": "0x43"},
                        "relocated_pointer": "0x50010008", "selector": "0x43",
                        "independent_write_set_match": b["independent_write_set_match"]},
        "python_reference_is_host_only": True,
    }


def main() -> int:
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=60)
    parser.add_argument("--nasm", default=None)
    parser.add_argument("--case", choices=tuple(row[0] for row in CASES))
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.source_sha):
        raise SystemExit("--source-sha must be a full lowercase Git SHA")
    evidence = args.evidence_dir.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    qemu = qemu_path()
    qemu_ver = verify_qemu_version(qemu_version(qemu))
    qemu_sha = sha(Path(qemu))
    nasm = args.nasm or shutil.which("nasm")
    if not nasm:
        local = os.environ.get("LOCALAPPDATA")
        candidate = Path(local) / "ProtoOS/tools/nasm-2.16.01/nasm.exe" if local else None
        nasm = str(candidate) if candidate and candidate.is_file() else None
    if not nasm:
        raise SystemExit("NASM not found; pass --nasm or add NASM to PATH")
    cases = [row for row in CASES if row[0] == args.case] if args.case else list(CASES)
    env = os.environ.copy()
    env.update({"PROTOOS_NATIVE_WINDOWS": "1", "PROTOOS_M01_SOURCE_SHA": args.source_sha,
                "RUSTUP_TOOLCHAIN": "nightly-2026-11-08"})
    cache = Path(env.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
    env["M01_CACHE_DIR"] = str(cache)
    results = []
    fixture_log = None
    for case, build_mode, generator_mode, mutation in cases:
        payload = evidence / f"{case}.fixture.le"
        _, generation = generate_fixture(generator_mode, payload, nasm)
        parser_error = None
        if mutation:
            changed, parser_error = mutate_fixture(mutation, payload.read_bytes())
            payload.write_bytes(changed)
            generation += f"MUTATION: {mutation}; expected={parser_error}\n"
        (evidence / f"{case}.fixture-generation.log").write_text(generation, encoding="utf-8")
        if case == "positive":
            fixture_log = host_reference(payload.read_bytes())
            (evidence / "host-reference.json").write_text(json.dumps(fixture_log, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        build = subprocess.run([sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", build_mode],
                               cwd=ROOT, env=env, text=True, capture_output=True)
        (evidence / f"{case}.build.stdout.log").write_text(build.stdout, encoding="utf-8")
        (evidence / f"{case}.build.stderr.log").write_text(build.stderr, encoding="utf-8")
        if build.returncode:
            results.append({"case": case, "pass": False, "stage": "build", "exit_code": build.returncode})
            break
        build_result = json.loads((cache / "artifacts/build-result.json").read_text())
        image = Path(build_result["artifact"])
        outcome = run_qemu(qemu, image, payload, case, evidence, args.timeout)
        ok, reasons = markers_ok(case, outcome, parser_error)
        results.append({"case": case, "pass": ok, "reasons": reasons,
                        "build_mode": build_mode, "source_sha": args.source_sha,
                        "fixture_sha256": sha(payload),
                        "kernel_image_sha256": sha(image),
                        "kernel_elf_sha256": build_result["kernel_elf_sha256"],
                        "qemu_sha256": qemu_sha, "qemu_version": qemu_ver,
                        **{key: value for key, value in outcome.items() if key != "serial_text"}})
        if not ok:
            break
    summary = {
        "schema": "protoos-gui18-qemu-v1", "source_sha": args.source_sha,
        "environment": "Native Windows / QEMU 11.1 experimental acceptance",
        "qemu_path": qemu, "qemu_version": qemu_ver, "qemu_sha256": qemu_sha,
        "nasm_path": nasm, "nasm_sha256": sha(Path(nasm)),
        "rust_toolchain": "nightly-2026-11-08 (rustc 1.102.0-nightly)",
        "machine": "pc-i440fx-8.2; qemu64; TCG single-thread; 1 vCPU; 256 MiB",
        "networking": "disabled (-nic none)", "disk_changes": "temporary QEMU snapshot (-snapshot)",
        "host_shares_or_passthrough": False,
        "host_watchdog_seconds": args.timeout,
        "result": "PASS" if results and all(row["pass"] for row in results) else "FAIL",
        "results": results,
    }
    (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    (evidence / "verification-results.txt").write_text(
        "\n".join(f"{row['case']}: {'PASS' if row['pass'] else 'FAIL'} exit={row.get('exit_code')} fixture={row.get('fixture_sha256')}" for row in results) + "\n",
        encoding="utf-8")
    print(f"GUI-18 QEMU suite: {summary['result']} {len(results)}/{len(cases)} cases; {qemu_ver}; source {args.source_sha}; evidence {evidence}")
    return 0 if summary["result"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
