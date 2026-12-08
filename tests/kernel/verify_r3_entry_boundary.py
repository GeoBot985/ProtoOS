#!/usr/bin/env python3
"""Execute the entry-at-page-boundary PE32 case in three cold QEMU boots."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, qemu_version, verify_qemu_version, python_command
import time

from verify_r3_qemu import CACHE, ROOT, SUCCESS_EXIT, sha256

ENTRY_VA = 0x40001FFE
COMPLETION_RVA = 0x3005
RESULT = 0x07F9AFD5
EXPECTED_PAGES = [0x40000000, 0x40001000, 0x40003000, 0x40020000]


def marker_count(text: str, marker: str) -> int:
    return sum(line == marker for line in text.splitlines())


def validate(text: str, exit_code: int | None, timed_out: bool) -> dict[str, object]:
    expected_markers = [
        "R3|START",
        "R3|PE|ENTRY|0000000040001ffe",
        "R3|PE|COMPLETION_EIP|0000000040003005",
        "R3|MAP|SUPERVISOR|PASS",
        "R3|MAP|PERMISSIONS|PASS",
        "R3|MAP|ENTRY-BYTES|MATCH",
        "R3|MAP|ENTRY-BYTES|COUNT|0000000000000002",
        "R3|MAP|TRAP-BYTES|CD84",
        "R3|G2|LOAD-MAP|PASS",
        "R3|KERNEL|CONTINUATION|PASS",
        "R3|SUPERVISOR|SENTINEL|INTACT|PASS",
        f"R3|RESULT|{RESULT:016x}",
        "R3|G3|PE32-CPL3-EXECUTION|PASS",
        "R3|CPU|CPL|3",
        "R3|CLEANUP|PASS",
        "R3|MODE|PASS",
    ]
    counts = {marker: marker_count(text, marker) for marker in expected_markers}
    positions = [text.find(marker) for marker in expected_markers]
    mapped_pages = [int(value, 16) for value in re.findall(r"^R3\|MAP\|PAGE_VA\|([0-9a-f]{16})$", text, re.M)]
    resource = {
        "owned_during": re.findall(r"^R3\|RESOURCE\|OWNED_DURING\|([0-9a-f]{16})$", text, re.M),
        "mapped_during": re.findall(r"^R3\|RESOURCE\|MAPPED_DURING\|([0-9a-f]{16})$", text, re.M),
        "owned_after": re.findall(r"^R3\|RESOURCE\|OWNED_AFTER\|([0-9a-f]{16})$", text, re.M),
        "mapped_after": re.findall(r"^R3\|RESOURCE\|MAPPED_AFTER\|([0-9a-f]{16})$", text, re.M),
    }
    cpu_eip = re.findall(r"^R3\|CPU\|EIP\|([0-9a-f]{16})$", text, re.M)
    page_plan_valid = (
        mapped_pages == EXPECTED_PAGES
        and 0x40002000 not in mapped_pages
        and marker_count(text, "R3|PE|IMAGE_PAGES|0000000000000003") == 1
    )
    resource_valid = (
        resource["owned_during"] == ["0000000000000004"]
        and resource["mapped_during"] == ["0000000000000004"]
        and resource["owned_after"] == ["0000000000000000"]
        and resource["mapped_after"] == ["0000000000000000"]
    )
    result_valid = len(cpu_eip) == 1 and int(cpu_eip[0], 16) == 0x40003007
    pass_result = (
        not timed_out
        and exit_code == SUCCESS_EXIT
        and all(value == 1 for value in counts.values())
        and all(0 <= a < b for a, b in zip(positions, positions[1:]))
        and page_plan_valid
        and resource_valid
        and result_valid
        and "R3|FAULT|" not in text
        and "R3|REJECT|" not in text
        and "R3|FAIL|" not in text
        and "PANIC" not in text
    )
    return {
        "pass": pass_result,
        "marker_counts": counts,
        "markers_in_order": all(0 <= a < b for a, b in zip(positions, positions[1:])),
        "observed_page_vas": [f"0x{value:08x}" for value in mapped_pages],
        "unmapped_gap_page_absent": 0x40002000 not in mapped_pages,
        "page_plan_valid": page_plan_valid,
        "resource_accounting": resource,
        "resource_accounting_valid": resource_valid,
        "observed_eip": cpu_eip[0] if len(cpu_eip) == 1 else None,
        "completion_return_valid": result_valid,
        "no_fault_rejection_or_panic": "R3|FAULT|" not in text and "R3|REJECT|" not in text
        and "R3|FAIL|" not in text and "PANIC" not in text,
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--timeout", type=float, default=30)
    parser.add_argument("--evidence-dir", type=Path, default=CACHE / "r3-boundary-evidence")
    args = parser.parse_args()
    if args.runs != 3 or not 0 < args.timeout <= 60:
        raise SystemExit("boundary regression requires exactly three cold boots and a timeout in (0, 60]")
    source_sha = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
    if not re.fullmatch(r"[0-9a-f]{40}", source_sha):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the exact source commit SHA")
    observed_qemu_version = verify_qemu_version()

    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    fixture_dir = args.evidence_dir / "fixture"
    fixture_dir.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["R3_BOUNDARY_OUTPUT_DIR"] = str(fixture_dir)
    # The standard R3 suite ends on the injected r3-fail-mapping build. Use a
    # separate Cargo cache so this boundary case cannot reuse that kernel ELF.
    env["CARGO_TARGET_DIR"] = str(CACHE / "entry-boundary-cargo-target")
    fixture_command = [python_command(), str(ROOT.parent / "tools/kernel/build_r3_entry_boundary.py"), "--output-dir", str(fixture_dir)]
    subprocess.run(fixture_command, cwd=ROOT.parent, env=env, check=True)
    pe = fixture_dir / "entry-page-boundary.exe"

    build_command = [python_command(), str(ROOT.parent / "tools/kernel/build.py"), "--mode", "r3-positive"]
    subprocess.run(build_command, cwd=ROOT, env=env, check=True)
    image = CACHE / "artifacts/m01-bios.img"
    kernel_elf = CACHE / "artifacts/kernel.elf"
    build_json = CACHE / "artifacts/build-result.json"
    if not all(path.is_file() and path.stat().st_size for path in (image, kernel_elf, build_json)):
        raise SystemExit("R3 kernel build did not produce nonempty image, ELF, and build result")

    command = [
        "qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
        "-monitor", "none", "-nic", "none", "-no-reboot", "-device",
        "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive", f"format=raw,file={image},if=ide",
        "-fw_cfg", f"name=opt/org.protoos/application,file={pe}",
    ]
    records = []
    for index in range(1, args.runs + 1):
        serial = args.evidence_dir / f"boundary-{index}.serial.log"
        stdout_path = args.evidence_dir / f"boundary-{index}.qemu-stdout.log"
        stderr_path = args.evidence_dir / f"boundary-{index}.qemu-stderr.log"
        for path in (serial, stdout_path, stderr_path):
            path.unlink(missing_ok=True)
        started = time.perf_counter_ns()
        try:
            result = subprocess.run(command + ["-serial", f"file:{serial}"], stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE, timeout=args.timeout)
            exit_code, stdout, stderr, timed_out = result.returncode, result.stdout, result.stderr, False
        except subprocess.TimeoutExpired as error:
            exit_code = None
            stdout = error.stdout if isinstance(error.stdout, bytes) else b""
            stderr = error.stderr if isinstance(error.stderr, bytes) else b""
            timed_out = True
        stdout_path.write_bytes(stdout)
        stderr_path.write_bytes(stderr)
        serial_text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
        verdict = validate(serial_text, exit_code, timed_out)
        record = {
            "source_sha": source_sha,
            "run": index,
            "qemu_version": observed_qemu_version,
            "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
            "command": command + ["-serial", f"file:{serial}"],
            "exit_code": exit_code,
            "expected_exit_code": SUCCESS_EXIT,
            "timed_out": timed_out,
            "fixture_sha256": sha256(pe),
            "kernel_image_sha256": sha256(image),
            "kernel_elf_sha256": sha256(kernel_elf),
            "build_result": json.loads(build_json.read_text(encoding="utf-8")),
            "serial_output": serial_text,
            "serial_sha256": sha256(serial) if serial.exists() else None,
            "stdout_sha256": sha256(stdout_path),
            "stderr_sha256": sha256(stderr_path),
            "elapsed_ns": time.perf_counter_ns() - started,
            **verdict,
        }
        result_path = args.evidence_dir / f"boundary-{index}.json"
        result_path.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(record, indent=2, sort_keys=True), flush=True)
        if not verdict["pass"]:
            raise SystemExit(f"boundary cold boot {index} failed; see {result_path}")
        records.append(record)

    summary = {
        "schema": "protoos-r3-entry-boundary-qemu-v1",
        "source_sha": source_sha,
        "qemu_version": observed_qemu_version,
        "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "runs": len(records),
        "result": "PASS",
        "entry_va": f"0x{ENTRY_VA:08x}",
        "entry_file_backed_bytes": 2,
        "entry_comparison_bytes": 2,
        "unmapped_gap_page_va": "0x40002000",
        "completion_trap_rva": f"0x{COMPLETION_RVA:04x}",
        "runs_evidence": [f"boundary-{index}.json" for index in range(1, args.runs + 1)],
    }
    (args.evidence_dir / "boundary-suite.json").write_text(
        json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"R3 ENTRY BOUNDARY PASS: {args.runs} cold QEMU boots; page 0x40002000 remained unmapped")


if __name__ == "__main__":
    main()
