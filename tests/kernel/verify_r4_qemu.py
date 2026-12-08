#!/usr/bin/env python3
"""Build and validate bounded R4 PE32 import execution in fresh QEMU boots."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time
import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version, python_command

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-r4"))
SUCCESS_EXIT = 33
EXPECTED_RESULT = 0x482396A6
EXPECTED_TICK = 0x12345678
IMAGE_BASE = 0x40000000
IMAGE_LIMIT = 0x40010000
STACK_BASE = 0x40020000
EXIT_THUNK_EIP = 0x40010016

# mode: kernel feature, specimen build layout, expected outcome kind, pass marker
MODES = {
    "positive": ("r4-positive", "positive", "positive", "R4|G3|PE32-IMPORT-CALLS|PASS"),
    "order": ("r4-order", "order", "positive", "R4|G3|PE32-IMPORT-CALLS|PASS"),
    "iat-location": ("r4-iat-location", "iat-location", "positive", "R4|G3|PE32-IMPORT-CALLS|PASS"),
    "wrong-result": ("r4-wrong-result", "wrong-result", "wrong-result", "R4|G4|WRONG-RESULT|REJECTED|PASS"),
    "invalid-origin": ("r4-invalid-origin", "invalid-origin", "invalid-origin", "R4|G4|COMPLETION-ORIGIN|REJECTED|PASS"),
    "fault-read": ("r4-fault-read", "fault-read", "fault-read", "R4|G4|SUPERVISOR-ACCESS|REJECTED|PASS"),
    "unsupported-import": ("r4-unsupported-import", "positive", "unsupported", "R4|G4|UNSUPPORTED-IMPORT|REJECTED|PASS"),
    "rollback-acquisition": ("r4-fail-acquisition", "positive", "rollback-acquisition", "R4|G4|ROLLBACK|ACQUISITION|PASS"),
    "rollback-copy": ("r4-fail-copy", "positive", "rollback-copy", "R4|G4|ROLLBACK|COPY|PASS"),
    "rollback-binding": ("r4-fail-binding", "positive", "rollback-binding", "R4|G4|ROLLBACK|BINDING|PASS"),
    "rollback-mapping": ("r4-fail-mapping", "positive", "rollback-mapping", "R4|G4|ROLLBACK|MAPPING|PASS"),
    "rollback-permissions": ("r4-fail-permissions", "positive", "rollback-permissions", "R4|G4|ROLLBACK|PERMISSIONS|PASS"),
}
POSITIVE = {"positive", "order", "iat-location"}

def sha(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

def command(args: list[str], cwd: Path, env: dict[str, str], log: Path | None = None) -> str:
    print("COMMAND:", " ".join(args), flush=True)
    proc = subprocess.run(args, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if proc.stdout:
        print(proc.stdout, end="" if proc.stdout.endswith("\n") else "\n", flush=True)
    if log:
        log.write_text("COMMAND: " + " ".join(args) + "\nEXIT_CODE: " + str(proc.returncode) + "\n" + proc.stdout,
                       encoding="utf-8")
    if proc.returncode:
        raise RuntimeError(f"command failed with {proc.returncode}: {' '.join(args)}")
    return proc.stdout

def value(text: str, label: str) -> int | None:
    hits = re.findall(rf"^{re.escape(label)}([0-9a-f]{{16}})$", text, re.MULTILINE)
    return int(hits[0], 16) if len(hits) == 1 else None

def validate(mode: str, text: str, code: int | None, timed_out: bool,
             specimen: dict[str, object]) -> dict[str, object]:
    kind, marker = MODES[mode][2], MODES[mode][3]
    expected_markers = ["R4|START", marker, "R4|MODE|PASS"]
    if kind in POSITIVE or kind in {"wrong-result", "invalid-origin", "fault-read"}:
        expected_markers = [
            "R4|START", "R4|IMPORT|DLL|KERNEL32.DLL", "R4|MAP|ENTRY-BYTES|MATCH",
            "R4|THUNK|RX|PASS", "R4|THUNK|BYTES|PASS", "R4|IAT|PATCHED|PASS",
            "R4|G2|LOAD-MAP|PASS", "R4|KERNEL|CONTINUATION|PASS",
            "R4|SUPERVISOR|SENTINEL|INTACT|PASS", marker,
            "R4|CPU|CS|", "R4|CPU|SS|", "R4|CPU|CPL|3", "R4|RESOURCE|OWNED_AFTER|",
            "R4|RESOURCE|MAPPED_AFTER|", "R4|CLEANUP|PASS", "R4|MODE|PASS",
        ]
    elif kind == "unsupported":
        expected_markers = ["R4|START", "R4|RESOURCE|OWNED_AFTER|", "R4|RESOURCE|MAPPED_AFTER|",
                            "R4|REJECT|SAFE|PASS", "R4|REJECT|NO_USER_PTES|PASS",
                            "R4|REJECT|PE_UNSUPPORTED", marker, "R4|MODE|PASS"]
    else:
        rejection = {
            "rollback-acquisition": "FRAME_ACQUIRE", "rollback-copy": "IMAGE_COPY",
            "rollback-binding": "BINDING", "rollback-mapping": "PAGE_MAPPING",
            "rollback-permissions": "PERMISSION_VALIDATION",
        }[mode]
        expected_markers = ["R4|START", "R4|RESOURCE|OWNED_AFTER|", "R4|RESOURCE|MAPPED_AFTER|",
                            "R4|REJECT|SAFE|PASS", "R4|REJECT|NO_USER_PTES|PASS",
                            f"R4|REJECT|{rejection}", marker, "R4|MODE|PASS"]
    counts = {m: text.count(m) for m in expected_markers}
    positions = [text.find(m) for m in expected_markers]
    ordered = all(0 <= a < b for a, b in zip(positions, positions[1:]))
    accepted = kind in POSITIVE or kind in {"wrong-result", "invalid-origin", "fault-read"}
    function_markers = ["R4|IMPORT|FUNCTION|GetTickCount", "R4|IMPORT|FUNCTION|ExitProcess"]
    function_positions = [text.find(item) for item in function_markers]
    identity_ok = (not accepted or all(text.count(item) == 1 for item in function_markers)
                   and all(positions[1] < pos < positions[2] for pos in function_positions))
    no_failure = "R4|FAIL|" not in text and "M01|BOOT|FAIL" not in text and "PANIC" not in text
    common = (not timed_out and code == SUCCESS_EXIT and all(n == 1 for n in counts.values())
              and ordered and identity_ok and no_failure)
    result: dict[str, object] = {"pass": False, "marker_counts": counts, "markers_in_order": ordered,
                                "function_identity_markers_valid": identity_ok}
    if accepted:
        image_pages = value(text, "R4|PE|IMAGE_PAGES|")
        owned_during = value(text, "R4|RESOURCE|OWNED_DURING|")
        mapped_during = value(text, "R4|RESOURCE|MAPPED_DURING|")
        owned_after = value(text, "R4|RESOURCE|OWNED_AFTER|")
        mapped_after = value(text, "R4|RESOURCE|MAPPED_AFTER|")
        cs, ss, eip, esp, vector = (value(text, f"R4|CPU|{k}|") for k in ("CS", "SS", "EIP", "ESP", "VECTOR"))
        resource_ok = image_pages is not None and owned_during == image_pages + 2 and mapped_during == image_pages + 2 \
            and owned_after == 0 and mapped_after == 0
        cpu_base = cs == 0x3B and ss == 0x1B and esp is not None and STACK_BASE + 16 <= esp <= STACK_BASE + 4096
        slots_ok = True
        for item in specimen.get("imports", []):
            name = item["name"]
            slot = value(text, f"R4|IAT|{name}|")
            slots_ok &= slot == int(item["iat_va"])
        if kind in POSITIVE:
            cpu_ok = cpu_base and vector == 132 and eip == EXIT_THUNK_EIP
            result_ok = value(text, "R4|RESULT|") == EXPECTED_RESULT
            exact_hex_count = lambda label: len(re.findall(rf"^{re.escape(label)}[0-9a-f]{{16}}$", text, re.MULTILINE))
            extra = exact_hex_count("R4|IAT|SLOT|") == 2 and exact_hex_count("R4|IAT|ORIGINAL|") == 2 \
                and exact_hex_count("R4|IAT|PATCHED|") == 2 and value(text, "R4|CPU|TICK_RETURN|") == EXPECTED_TICK
        elif kind == "wrong-result":
            cpu_ok = cpu_base and vector == 132 and eip == EXIT_THUNK_EIP
            result_ok = value(text, "R4|RESULT|REJECTED_VALUE|") == (EXPECTED_RESULT ^ 1)
            extra = slots_ok
        elif kind == "invalid-origin":
            cpu_ok = cpu_base and vector == 132 and eip is not None and IMAGE_BASE <= eip < IMAGE_LIMIT and eip != EXIT_THUNK_EIP
            result_ok = value(text, "R4|RESULT|INVALID-ORIGIN|") == EXPECTED_RESULT
            extra = slots_ok
        else:
            cpu_ok = cpu_base and vector == 14 and value(text, "R4|FAULT|CR2|") == 0x2000 and value(text, "R4|FAULT|ERROR|") == 5
            result_ok, extra = True, slots_ok
        result.update({"cpu_frame_valid": cpu_ok, "result_valid": result_ok,
                       "resource_accounting_valid": resource_ok, "iat_slots_match_specimen": bool(slots_ok),
                       "image_pages": image_pages, "owned_during": owned_during, "mapped_during": mapped_during,
                       "owned_after": owned_after, "mapped_after": mapped_after})
        result["pass"] = common and resource_ok and cpu_ok and result_ok and bool(extra) and slots_ok
    else:
        owned_after = value(text, "R4|RESOURCE|OWNED_AFTER|")
        mapped_after = value(text, "R4|RESOURCE|MAPPED_AFTER|")
        result.update({"resource_accounting_valid": owned_after == 0 and mapped_after == 0,
                       "no_guest_entry": "R4|PE|ENTRY|" not in text})
        result["pass"] = common and owned_after == 0 and mapped_after == 0 and "R4|PE|ENTRY|" not in text
    return result

def prepare(mode: str, evidence: Path, env: dict[str, str]) -> tuple[Path, Path, dict[str, object]]:
    feature, specimen_mode, _, _ = MODES[mode]
    fixture_dir = evidence / "specimens" / mode
    fixture_dir.mkdir(parents=True, exist_ok=True)
    child = env.copy()
    child["R4_OUTPUT_DIR"] = str(fixture_dir)
    child["CARGO_TARGET_DIR"] = str(CACHE / "cargo-target")
    command([python_command(), str(ROOT.parent / "tools/kernel/build_r4_specimen.py"), "--mode", specimen_mode], ROOT.parent, child,
            fixture_dir / "build.log")
    exe = fixture_dir / "minimal-pe32.exe"
    report = json.loads((fixture_dir / "specimen-report.json").read_text(encoding="utf-8"))
    if mode == "unsupported-import":
        data = bytearray(exe.read_bytes())
        at = int(report["dll_name_file_offset"])
        if data[at:at+12] != b"KERNEL32.DLL": raise RuntimeError("specimen DLL name differs before mutation")
        data[at] = ord("X")
        exe = fixture_dir / "unknown-dll-pe32.exe"
        exe.write_bytes(data)
        report["dll"] = "XERNEL32.DLL"
    kernel_log = evidence / "builds" / mode / "kernel-build.log"
    kernel_log.parent.mkdir(parents=True, exist_ok=True)
    command([python_command(), str(ROOT.parent / "tools/kernel/build.py"), "--mode", feature], ROOT, child, kernel_log)
    artifacts = CACHE / "artifacts"
    image = evidence / "builds" / mode / "m01-bios.img"
    elf = evidence / "builds" / mode / "kernel.elf"
    shutil.copy2(artifacts / "m01-bios.img", image)
    shutil.copy2(artifacts / "kernel.elf", elf)
    build_json = json.loads((artifacts / "build-result.json").read_text(encoding="utf-8"))
    return image, exe, {"report": report, "build": build_json, "kernel_elf": elf}

def execute(mode: str, index: int, image: Path, pe: Path, meta: dict[str, object], evidence: Path,
            env: dict[str, str], timeout: float) -> dict[str, object]:
    outdir = evidence / "runs"
    outdir.mkdir(parents=True, exist_ok=True)
    prefix = f"{mode}-{index}"
    serial = outdir / f"{prefix}.serial.txt"
    stdout = outdir / f"{prefix}.stdout.bin"
    stderr = outdir / f"{prefix}.stderr.bin"
    serial.unlink(missing_ok=True)
    command_line = ["qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
        "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none",
        "-serial", f"file:{serial}", "-nic", "none", "-no-reboot", "-snapshot", "-device",
        "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive", f"format=raw,file={image},if=ide", "-fw_cfg",
        f"name=opt/org.protoos/application,file={pe}"]
    started = time.perf_counter_ns()
    try:
        proc = subprocess.run(command_line, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout, env=env)
        code, out, err, timed_out = proc.returncode, proc.stdout, proc.stderr, False
    except subprocess.TimeoutExpired as exc:
        code, out, err, timed_out = None, exc.stdout or b"", exc.stderr or b"", True
    stdout.write_bytes(out)
    stderr.write_bytes(err)
    serial_text = serial.read_text(errors="replace") if serial.exists() else ""
    verdict = validate(mode, serial_text, code, timed_out, meta["report"])
    observed_qemu_version = qemu_version()
    result = {"schema":"protoos-r4-qemu-run-v1", "mode":mode, "run":index,
        "source_sha":env["PROTOOS_M01_SOURCE_SHA"], "qemu_version":observed_qemu_version, "command":command_line,
        "exit_code":code, "expected_exit_code":SUCCESS_EXIT, "timed_out":timed_out,
        "specimen":str(pe), "specimen_sha256":sha(pe), "kernel_image_sha256":sha(image),
        "kernel_image_bytes":image.stat().st_size, "kernel_elf_sha256":sha(meta["kernel_elf"]),
        "kernel_elf_bytes":meta["kernel_elf"].stat().st_size,
        "specimen_report":meta["report"], "build_result":meta["build"],
        "serial_output":serial_text, "serial_sha256":sha(serial) if serial.exists() else None,
        "stdout_sha256":sha(stdout), "stderr_sha256":sha(stderr),
        "elapsed_ns":time.perf_counter_ns()-started, **verdict}
    path = outdir / f"{prefix}.json"
    path.write_text(json.dumps(result, indent=2, sort_keys=True)+"\n", encoding="utf-8")
    print(f"R4 RUN {mode} {index}: {'PASS' if verdict['pass'] else 'FAIL'}; exit={code}; sha={result['specimen_sha256']}", flush=True)
    if not verdict["pass"]: raise RuntimeError(f"R4 {mode} run {index} failed: {json.dumps(result, sort_keys=True)}")
    return result

def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--suite", choices=("all", *MODES), default="all")
    ap.add_argument("--runs-per-mode", type=int, default=3)
    ap.add_argument("--timeout", type=float, default=30)
    ap.add_argument("--evidence-dir", type=Path, default=CACHE / "evidence")
    args = ap.parse_args()
    if args.runs_per_mode != 3 or not 0 < args.timeout <= 60: raise SystemExit("R4 requires exactly three cold boots and timeout <= 60s")
    if not re.fullmatch(r"[0-9a-f]{40}", os.environ.get("PROTOOS_M01_SOURCE_SHA", "")): raise SystemExit("missing exact source SHA")
    verify_qemu_version()
    if not shutil.which(qemu_path()) or not python_command(): raise SystemExit("QEMU or Python unavailable")
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT.parent, text=True).strip()
    if source_sha != os.environ["PROTOOS_M01_SOURCE_SHA"]: raise SystemExit("environment source SHA differs from checked-out source")
    modes = list(MODES) if args.suite == "all" else [args.suite]
    records = []
    env = os.environ.copy()
    for mode in modes:
        image, pe, meta = prepare(mode, args.evidence_dir, env)
        for run_index in range(1, args.runs_per_mode + 1):
            records.append(execute(mode, run_index, image, pe, meta, args.evidence_dir, env, args.timeout))
    aggregate = {"schema":"protoos-r4-qemu-suite-v1", "source_sha":source_sha, "modes":modes,
                 "runs_per_mode":args.runs_per_mode, "passes":len(records), "failures":0,
                 "qemu_version":qemu_version(),
                 "results":records}
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    (args.evidence_dir/"suite-result.json").write_text(json.dumps(aggregate,indent=2,sort_keys=True)+"\n",encoding="utf-8")
    print(f"R4 SUITE PASS: {len(records)} cold boots across {len(modes)} modes", flush=True)

if __name__ == "__main__": main()
