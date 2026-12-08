#!/usr/bin/env python3
"""Bounded native Windows/QEMU acceptance for protected INT 21h DOS services."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("PROTOOS_NATIVE_WINDOWS", "1")
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version
from gui21_evidence import QEMU_EXIT, validate_case

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
FAT_GENERATOR = REPO / "tools/retro/generate_gui21_fat.py"
APP_GENERATOR = REPO / "tools/retro/generate_gui21_fixture.py"
FW_NAME = "opt/org.protoos/application"
CASES = ("positive", "recoverable-errors", "invalid-memory", "bounds-handles",
         "cross-page", "unauthorized-int", "budget-exhaustion")


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def resolve_nasm(configured: str | None) -> str:
    if configured:
        return configured
    found = shutil.which("nasm")
    if found:
        return found
    local = os.environ.get("LOCALAPPDATA")
    candidate = Path(local) / "ProtoOS/tools/nasm-2.16.01/nasm.exe" if local else None
    if candidate and candidate.is_file():
        return str(candidate)
    raise SystemExit("NASM not found; pass --nasm or add NASM to PATH")


def run_logged(command: list[str], *, cwd: Path, env: dict[str, str], timeout: int | None = None) -> tuple[int | None, bool, str, str]:
    try:
        result = subprocess.run(command, cwd=cwd, env=env, text=True, capture_output=True,
                                timeout=timeout, check=False)
        return result.returncode, False, result.stdout, result.stderr
    except subprocess.TimeoutExpired as exc:
        out = exc.stdout or ""
        err = exc.stderr or ""
        if isinstance(out, bytes): out = out.decode(errors="replace")
        if isinstance(err, bytes): err = err.decode(errors="replace")
        return None, True, out, err


def qemu_command(qemu: str, image: Path, app: Path, serial: Path) -> list[str]:
    return [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single", "-cpu", "qemu64",
            "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none",
            "-serial", f"file:{serial}", "-nic", "none", "-no-reboot", "-snapshot",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-drive", f"format=raw,file={image},if=ide",
            "-fw_cfg", f"name={FW_NAME},file={app}"]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=30)
    parser.add_argument("--nasm")
    args = parser.parse_args()
    if len(args.source_sha) != 40 or any(c not in "0123456789abcdef" for c in args.source_sha):
        raise SystemExit("--source-sha must be a full lowercase Git SHA")
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if head != args.source_sha:
        raise SystemExit(f"source SHA {args.source_sha} does not match checked out HEAD {head}")
    if args.timeout < 1 or args.timeout > 120:
        raise SystemExit("--timeout must be in 1..120 seconds")

    evidence = args.evidence_dir.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    qemu = qemu_path()
    qemu_ver = verify_qemu_version(qemu_version(qemu))
    nasm = resolve_nasm(args.nasm)
    build_env = os.environ.copy()
    build_env.update({"PROTOOS_NATIVE_WINDOWS": "1", "PROTOOS_M01_SOURCE_SHA": args.source_sha,
                      "RUSTUP_TOOLCHAIN": "nightly-2026-11-08"})
    with tempfile.TemporaryDirectory(prefix="protoos-gui21-guest-") as temp:
        temporary = Path(temp)
        volume = temporary / "gui21-fat16.img"
        volume_manifest_path = temporary / "gui21-fat16.json"
        generator = subprocess.run([sys.executable, str(FAT_GENERATOR), "--output", str(volume),
                                    "--manifest", str(volume_manifest_path)], cwd=REPO,
                                   text=True, capture_output=True, check=True)
        volume_manifest = json.loads(volume_manifest_path.read_text(encoding="utf-8"))
        (evidence / "fat-volume-manifest.json").write_text(json.dumps(volume_manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        (evidence / "fat-volume-generation.log").write_text(generator.stdout + generator.stderr, encoding="utf-8")
        build_env["S01_RAMDISK_PATH"] = str(volume)
        build = subprocess.run([sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui21"],
                               cwd=ROOT, env=build_env, text=True, capture_output=True)
        (evidence / "build.stdout.log").write_text(build.stdout, encoding="utf-8")
        (evidence / "build.stderr.log").write_text(build.stderr, encoding="utf-8")
        if build.returncode:
            raise SystemExit(f"GUI-21 kernel build failed ({build.returncode}); see build logs")
        cache = Path(build_env.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
        build_result = json.loads((cache / "artifacts/build-result.json").read_text(encoding="utf-8"))
        image = Path(build_result["artifact"])
        rows = []
        fixture_dir = evidence / "fixtures"
        fixture_dir.mkdir(exist_ok=True)
        for case in CASES:
            fixture = fixture_dir / f"{case}.fixture.le"
            generated = subprocess.run([sys.executable, str(APP_GENERATOR), "--mode", case,
                                        "--output", str(fixture), "--nasm", nasm], cwd=REPO,
                                       text=True, capture_output=True, check=True)
            (fixture_dir / f"{case}.generation.log").write_text(generated.stdout + generated.stderr, encoding="utf-8")
            serial = evidence / f"{case}.serial.log"
            stdout = evidence / f"{case}.qemu.stdout.log"
            stderr = evidence / f"{case}.qemu.stderr.log"
            command = qemu_command(qemu, image, fixture, serial)
            start = time.perf_counter_ns()
            code, timed_out, out, err = run_logged(command, cwd=REPO, env=build_env, timeout=args.timeout)
            stdout.write_text(out, encoding="utf-8", errors="replace")
            stderr.write_text(err, encoding="utf-8", errors="replace")
            transcript = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
            passed, reasons = validate_case(case, transcript, code, timed_out)
            rows.append({"case": case, "pass": passed, "reasons": reasons, "exit_code": code,
                         "timed_out": timed_out, "elapsed_ns": time.perf_counter_ns() - start,
                         "fixture_bytes": fixture.stat().st_size, "fixture_sha256": sha(fixture), "serial_sha256": sha(serial) if serial.exists() else None,
                         "stdout_sha256": sha(stdout), "stderr_sha256": sha(stderr), "command": command})
            if not passed:
                break
        summary = {
            "schema": "protoos-gui21-qemu-v1", "source_sha": args.source_sha,
            "environment": "native Windows / QEMU TCG; isolated guest; local-only verification",
            "qemu_path": qemu, "qemu_version": qemu_ver, "qemu_sha256": sha(Path(qemu)),
            "nasm_path": nasm, "nasm_sha256": sha(Path(nasm)),
            "rust_toolchain": "nightly-2026-11-08", "machine": "pc-i440fx-8.2; qemu64; 1 vCPU; 256 MiB",
            "networking": "disabled (-nic none)", "disk_changes": "temporary QEMU snapshot (-snapshot)",
            "host_shares_or_passthrough": False, "host_watchdog_seconds": args.timeout,
            "kernel_image_sha256": build_result["artifact_sha256"], "kernel_elf_sha256": build_result["kernel_elf_sha256"],
            "filesystem": volume_manifest,
            "application_stack_bytes": 4096, "handle_capacity": 4,
            "read_staging_bytes": 1024, "string_staging_bytes": 256,
            "service_call_budget": 128, "configured_guest_ram_bytes": 256 * 1024 * 1024,
            "configured_ram_is_not_measured_usage": True, "results": rows,
            "result": "PASS" if len(rows) == len(CASES) and all(row["pass"] for row in rows) else "FAIL",
        }
        (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        (evidence / "verification-results.txt").write_text(
            "\n".join(f"{row['case']}: {'PASS' if row['pass'] else 'FAIL'} exit={row['exit_code']} fixture={row['fixture_sha256']}" for row in rows) + "\n",
            encoding="utf-8")
    print(f"GUI-21 QEMU suite: {summary['result']} {len(rows)}/{len(CASES)} cases; {qemu_ver}; source {args.source_sha}; evidence {evidence}")
    return 0 if summary["result"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
