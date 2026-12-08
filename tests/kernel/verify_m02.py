#!/usr/bin/env python3
"""Strict M-02 source-attributed QEMU transcript and artifact validator."""
from __future__ import annotations

from datetime import datetime, timezone
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m02"))
EVIDENCE = Path(os.environ.get("M01_EVIDENCE_DIR", CACHE / "evidence"))
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
SUCCESS_EXIT = 33
EXPECTED_FAULTS = {
    22: (0x0000_0080_0100_7000, 4),
    24: (0x0000_0080_0200_7000, 4),
    27: (0x0000_0080_0100_7000, 4),
    25: (0x0000_0080_0200_7000, 7),
    26: (0x0000_0080_0200_7000, 0x15),
}


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def single_hex(text: str, prefix: str) -> int | None:
    values = re.findall(rf"^{re.escape(prefix)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE)
    return int(values[0], 16) if len(values) == 1 else None


def parse_faults(text: str) -> dict[int, dict[str, int]]:
    faults: dict[int, dict[str, int]] = {}
    current = None
    for line in text.splitlines():
        found = re.fullmatch(r"M02\|FAULT\|TEST_ID\|([0-9a-f]{16})", line)
        if found:
            current = int(found.group(1), 16)
            if current in faults:
                raise ValueError("duplicate M-02 fault test id")
            faults[current] = {}
            continue
        found = re.fullmatch(r"M02\|FAULT\|(VECTOR|CPL|CR2|ERROR)\|([0-9a-f]{16})", line)
        if found and current is not None:
            key = {"VECTOR": "vector", "CPL": "cpl", "CR2": "cr2", "ERROR": "error"}[found.group(1)]
            faults[current][key] = int(found.group(2), 16)
            if key == "error":
                current = None
    return faults


def parse_map(text: str) -> list[tuple[int, int, str]]:
    starts = re.findall(r"^M02\|MAP\|START\|([0-9a-f]{16})$", text, re.MULTILINE)
    ends = re.findall(r"^M02\|MAP\|END\|([0-9a-f]{16})$", text, re.MULTILINE)
    kinds = re.findall(r"^M02\|MAP\|KIND\|(USABLE|RESERVED|UNKNOWN)$", text, re.MULTILINE)
    if not starts or len(starts) != len(ends) or len(starts) != len(kinds):
        return []
    return [(int(start, 16), int(end, 16), kind) for start, end, kind in zip(starts, ends, kinds)]


def validate_output(text: str, exit_code: int | None, timed_out: bool = False) -> dict:
    markers = [
        "M02|START", "M02|MAP|KIND|USABLE", "M02|ALLOC|INITIAL_FREE|",
        "M02|ALLOC|INITIAL_OWNED|", "M02|ALLOC|INITIAL_MAPPED|",
        "M02|ALLOC|A|PFN|", "M02|ALLOC|A|OWNER|", "M02|ALLOC|A|GENERATION|",
        "M02|TEST|WRONG_OWNER|", "M02|TEST|INVALID_MAPPING_ADDRESS|", "M02|TEST|INVALID_PROTECTION|",
        "M02|TEST|OCCUPIED_MAPPING|", "M02|TEST|PREMATURE_RELEASE|",
        "M02|TEST|USER_WRITE_READBACK|", "M02|TEST|OLD_ADDRESS_FAULT|", "M02|TEST|RELEASE_A|",
        "M02|ALLOC|B|PFN|", "M02|ALLOC|B|OWNER|", "M02|ALLOC|B|GENERATION|",
        "M02|REUSE|A_PFN|", "M02|REUSE|B_PFN|", "M02|REUSE|A_GENERATION|", "M02|REUSE|B_GENERATION|",
        "M02|TEST|STALE_LEASE|", "M02|TEST|ZERO_BEFORE_REUSE|", "M02|TEST|CROSS_CONTEXT|",
        "M02|TEST|POST_REUSE_OLD_ADDRESS|", "M02|TEST|READ_ONLY_WRITE|", "M02|TEST|NX_EXECUTION|",
        "M02|TEST|RELEASE_B|", "M02|TEST|DOUBLE_RELEASE|",
        "M02|ALLOC|FINAL_FREE|", "M02|ALLOC|FINAL_OWNED|", "M02|ALLOC|FINAL_MAPPED|",
        "M02|METADATA|BYTES|", "M02|ALLOC|HIGH_WATER|", "M02|BOOT|PASS", "M01|BOOT|PASS",
    ]
    counts = {marker: text.count(marker) for marker in markers}
    marker_counts_valid = all(
        count == 1 for marker, count in counts.items() if marker != "M02|MAP|KIND|USABLE"
    ) and counts["M02|MAP|KIND|USABLE"] >= 1
    positions = [text.find(marker) for marker in markers]
    order_ok = all(pos >= 0 for pos in positions) and all(a < b for a, b in zip(positions, positions[1:]))
    try:
        faults = parse_faults(text)
    except ValueError:
        faults = {}
    fault_order = [int(v, 16) for v in re.findall(r"^M02\|FAULT\|TEST_ID\|([0-9a-f]{16})$", text, re.MULTILINE)]
    expected_faults = {
        test_id: {"vector": 14, "cpl": 3, "cr2": address, "error": error}
        for test_id, (address, error) in EXPECTED_FAULTS.items()
    }
    map_regions = parse_map(text)
    lease_a = single_hex(text, "M02|ALLOC|A|PFN|")
    lease_b = single_hex(text, "M02|ALLOC|B|PFN|")
    owner_a = single_hex(text, "M02|ALLOC|A|OWNER|")
    owner_b = single_hex(text, "M02|ALLOC|B|OWNER|")
    generation_a = single_hex(text, "M02|ALLOC|A|GENERATION|")
    generation_b = single_hex(text, "M02|ALLOC|B|GENERATION|")
    frame_phys = lease_a * 4096 if lease_a is not None else None
    eligible = frame_phys is not None and any(
        kind == "USABLE" and start <= frame_phys and frame_phys + 4096 <= end
        for start, end, kind in map_regions
    ) and not any(
        kind != "USABLE" and start < frame_phys + 4096 and frame_phys < end
        for start, end, kind in map_regions
    )
    completion_ids = [int(v, 16) for v in re.findall(r"^M02\|USER\|COMPLETION\|TEST_ID\|([0-9a-f]{16})$", text, re.MULTILINE)]
    completion_owners = re.findall(r"^M02\|USER\|(A|B)\|CPL3\|COMPLETE$", text, re.MULTILINE)
    perf_ops = ("ALLOC", "ZERO", "MAP", "UNMAP_INVALIDATE", "RELEASE")
    perf_indices = {
        op: [int(v, 16) for v in re.findall(rf"^M02\|PERF\|{op}\|([0-9a-f]{{16}})$", text, re.MULTILINE)]
        for op in perf_ops
    }
    perf_events = re.findall(r"^M02\|PERF\|(ALLOC|ZERO|MAP|UNMAP_INVALIDATE|RELEASE)\|([0-9a-f]{16})$\r?\nM02\|PERF\|CYCLES\|([0-9a-f]{16})$", text, re.MULTILINE)
    expected_perf_events = [(op, f"{index:016x}") for index in range(5) for op in perf_ops]
    observed_perf_events = [(op, index) for op, index, _cycles in perf_events]
    perf_cycles = [int(cycles, 16) for _op, _index, cycles in perf_events]
    performance_valid = all(values == list(range(5)) for values in perf_indices.values()) and observed_perf_events == expected_perf_events and len(perf_cycles) == 25 and all(v > 0 for v in perf_cycles)
    perf_results = {}
    for op in perf_ops:
        values = [int(cycles, 16) for event_op, _index, cycles in perf_events if event_op == op]
        ordered = sorted(values)
        perf_results[op] = {
            "samples_tsc_cycles": values,
            "median_tsc_cycles": ordered[len(ordered) // 2] if ordered else None,
            "max_tsc_cycles": max(values) if values else None,
        }
    initial_free = single_hex(text, "M02|ALLOC|INITIAL_FREE|")
    final_free = single_hex(text, "M02|ALLOC|FINAL_FREE|")
    final_owned = single_hex(text, "M02|ALLOC|FINAL_OWNED|")
    final_mapped = single_hex(text, "M02|ALLOC|FINAL_MAPPED|")
    metadata_bytes = single_hex(text, "M02|METADATA|BYTES|")
    high_water = single_hex(text, "M02|ALLOC|HIGH_WATER|")
    passed = (
        not timed_out and exit_code == SUCCESS_EXIT and order_ok
        and marker_counts_valid
        and faults == expected_faults and fault_order == [22, 24, 27, 25, 26] and eligible
        and lease_a == lease_b and owner_a == 1 and owner_b == 2
        and generation_a is not None and generation_b is not None and generation_b > generation_a
        and completion_ids == [21, 23] and completion_owners == ["A", "B"]
        and initial_free is not None and initial_free > 0 and final_free == initial_free
        and single_hex(text, "M02|ALLOC|INITIAL_OWNED|") == 0
        and single_hex(text, "M02|ALLOC|INITIAL_MAPPED|") == 0
        and final_owned == 0 and final_mapped == 0 and high_water == 1
        and metadata_bytes == 344104 and performance_valid
        and text.count("M02|MAP|KIND|UNKNOWN") >= 1
        and "M02|FAIL|" not in text and "M01|EXCEPTION|FAIL|" not in text
        and "M01|BOOT|FAIL|panic" not in text and "M02|BOOT|PASS" in text
    )
    return {
        "pass": passed, "exit_code": exit_code, "timed_out": timed_out,
        "marker_counts": counts, "marker_counts_valid": marker_counts_valid, "markers_in_order": order_ok,
        "faults_by_test": faults, "fault_provenance_valid": faults == expected_faults,
        "fault_event_order": fault_order,
        "memory_map_regions": [{"start": start, "end": end, "kind": kind} for start, end, kind in map_regions],
        "allocated_frame_eligible": eligible, "frame_a": lease_a, "frame_b": lease_b,
        "owner_a": owner_a, "owner_b": owner_b, "generation_a": generation_a, "generation_b": generation_b,
        "completion_ids": completion_ids, "completion_owners": completion_owners,
        "initial_free": initial_free, "final_free": final_free, "final_owned": final_owned,
        "final_mapped": final_mapped, "high_water": high_water, "metadata_bytes": metadata_bytes,
        "performance_samples": perf_results, "performance_samples_valid": performance_valid,
    }


def host_test_outcome(evidence: Path, source: str) -> dict:
    capture = evidence / "m02-host-tests.json"
    if not capture.is_file():
        return {"result": "NOT RUN"}
    row = json.loads(capture.read_text(encoding="utf-8"))
    log = evidence / "m02-host-tests.log"
    if (row.get("source_sha") != source or not row.get("command") or not log.is_file()
            or sha256(log) != row.get("log_sha256")):
        return {"result": "UNVERIFIED"}
    outcome = "FAIL"
    if row.get("exit_code") == 0 and re.search(r"test result: ok\. [1-9][0-9]* passed; 0 failed", log.read_text(encoding="utf-8")):
        outcome = "PASS"
    return {**row, "result": outcome}


def capture_host_tests() -> None:
    repo = ROOT.parent
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo, text=True).strip()
    if head != SOURCE_SHA or subprocess.run(["git", "diff", "--quiet", "HEAD", "--"], cwd=repo).returncode:
        raise SystemExit("host tests require the clean tested source")
    binary = CACHE / "m02-host-tests.exe"
    compile_command = ["rustc", "--edition", "2024", "--test", str(ROOT / "tests/m02_frames_host.rs"), "-o", str(binary)]
    subprocess.run(compile_command, cwd=repo, check=True)
    command = [str(binary)]
    run = subprocess.run(command, cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
    log = EVIDENCE / "m02-host-tests.log"
    log.write_bytes(run.stdout)
    row = {"source_sha": head, "compile_command": compile_command, "command": command,
           "exit_code": run.returncode, "log_sha256": sha256(log)}
    (EVIDENCE / "m02-host-tests.json").write_text(json.dumps(row, indent=2) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--run-host-tests", action="store_true")
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the tested 40-character source SHA")
    build_path = CACHE / "artifacts/build-result.json"
    runs_path = EVIDENCE / "g4-runs.json"
    if not build_path.is_file() or not runs_path.is_file():
        raise SystemExit("missing build-result.json or three-run QEMU evidence; run build.py and run_qemu.py first")
    build = json.loads(build_path.read_text(encoding="utf-8"))
    runs = json.loads(runs_path.read_text(encoding="utf-8"))
    if build.get("source_sha") != SOURCE_SHA or runs.get("source_sha") != SOURCE_SHA:
        raise SystemExit("build and run artifacts do not match PROTOOS_M01_SOURCE_SHA")
    if runs.get("repetitions") != 3 or len(runs.get("runs", [])) != 3:
        raise SystemExit("exactly three source-attributed QEMU runs are required")
    records = []
    for index in range(1, 4):
        serial_path = EVIDENCE / f"g4-run-{index}.serial.log"
        stdout_path = EVIDENCE / f"g4-run-{index}.qemu-stdout.log"
        stderr_path = EVIDENCE / f"g4-run-{index}.qemu-stderr.log"
        if not all(path.is_file() for path in (serial_path, stdout_path, stderr_path)):
            raise SystemExit(f"run {index} lacks raw serial/stdout/stderr output")
        run_meta = runs["runs"][index - 1]
        outcome = validate_output(serial_path.read_text(encoding="utf-8", errors="replace"), run_meta.get("exit_code"), run_meta.get("timed_out", False))
        record = {
            "run": index, "qemu_command": run_meta.get("command"), **outcome,
            "serial_log": serial_path.name, "serial_sha256": sha256(serial_path),
            "qemu_stdout_log": stdout_path.name, "qemu_stdout_sha256": sha256(stdout_path),
            "qemu_stderr_log": stderr_path.name, "qemu_stderr_sha256": sha256(stderr_path),
        }
        if not outcome["pass"]:
            raise SystemExit(f"M-02 run {index} failed strict evidence validation: {json.dumps(record, sort_keys=True)}")
        records.append(record)
    if args.run_host_tests:
        capture_host_tests()
    host = host_test_outcome(EVIDENCE, SOURCE_SHA)
    result = {
        "schema": "protoos-m02-evidence-v1", "source_sha": SOURCE_SHA,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "rustc": build["rustc"], "cargo": build["cargo"], "target": build["target"],
        "qemu_version": runs["qemu_version"], "guest": runs["guest"],
        "build_command": "python3 tools/kernel/build.py (locked cargo -Z bindeps build)",
        "build_exit_code": build["exit_code"], "image_bytes": build["artifact_bytes"],
        "image_sha256": build["artifact_sha256"],
        "host_test_result": host["result"], "host_test_evidence": host, "runs": records, "result": "PASS",
        "timing_note": "TSC cycles are QEMU TCG observations, not calibrated hardware latency, power or energy measurements.",
    }
    out = EVIDENCE / "m02-results.json"
    out.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(f"M-02 PASS: 3 source-attributed QEMU runs; same-PFN reuse, zeroing, protection, revocation and cleanup verified. Evidence: {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
