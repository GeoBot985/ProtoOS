"""One positive and one page-protection R8 run using native Windows/QEMU."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import time

sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, verify_qemu_version

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
SCRIPTS = ROOT.parent / "tools/kernel"
SPECIMENS = REPO / "specimens" / "retro-r8"
APP_NAME = "opt/org.protoos/application"
EXPECTED_EXIT = 33


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(message)


def validate(mode: str, text: str, exit_code: int | None, timed_out: bool) -> dict:
    markers = ["M01|TEST|SENTINELS|INTACT|PASS", "M02|BOOT|PASS", "R8|G0|PRIVATE-CPL3-MAP|PASS"]
    if mode == "r8-positive":
        markers += ["R8|SERVICE|EXPERIMENTAL-CALL|PASS", "R8|APP|PRIVATE-MEMORY-READBACK|PASS",
                    "R8|APP|CONTROLLED-TERMINATION|PASS", "R8|KERNEL|CONTINUATION|PASS", "R8|MODE|PASS"]
    else:
        markers += ["R8|NEGATIVE|ERROR|0000000000000007", "R8|NEGATIVE|USER-WRITE-CODE|DENIED|PASS", "R8|MODE|PASS"]
    counts = {marker: text.count(marker) for marker in markers}
    positions = [text.find(marker) for marker in markers]
    if mode == "r8-fault-code-write":
        fault = [line for line in text.splitlines() if line.startswith("R8|NEGATIVE|CR2|")]
        fault_valid = len(fault) == 1 and fault[0].endswith("40001000")
    else:
        fault_valid = "R8|NEGATIVE|" not in text
    trap_count = 1 if mode == "r8-fault-code-write" else 2
    trap_evidence_valid = (text.count("R8|TRAP|CS|000000000000003b") == trap_count
                           and text.count("R8|TRAP|CPL|3") == trap_count
                           and text.count("R8|TRAP|VECTOR|0000000000000084") == (0 if mode == "r8-fault-code-write" else 2)
                           and text.count("R8|TRAP|VECTOR|000000000000000e") == (1 if mode == "r8-fault-code-write" else 0))
    passed = (not timed_out and exit_code == EXPECTED_EXIT and all(n == 1 for n in counts.values())
              and all(a >= 0 and a < b for a, b in zip(positions, positions[1:])) and fault_valid
              and trap_evidence_valid and "R8|FAIL|" not in text and "|PANIC|" not in text)
    return {"pass": passed, "expected_marker_counts": counts, "ordered": all(a >= 0 and a < b for a, b in zip(positions, positions[1:])),
            "fault_address_valid": fault_valid, "trap_evidence_valid": trap_evidence_valid,
            "exit_code": exit_code, "timed_out": timed_out}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=40)
    args = parser.parse_args()
    require(len(args.source_sha) == 40 and all(c in "0123456789abcdef" for c in args.source_sha), "invalid source SHA")
    evidence = args.evidence_dir.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    cache = Path(os.environ.get("R8_CACHE_DIR", Path.home() / ".cache/protoos-r8"))
    artifacts = cache / "artifacts"
    artifacts.mkdir(parents=True, exist_ok=True)
    local_nasm = Path(os.environ.get("LOCALAPPDATA", "")) / "ProtoOS/tools/nasm-2.16.01/nasm.exe"
    nasm = os.environ.get("PROTOOS_NASM") or shutil.which("nasm") or (str(local_nasm) if local_nasm.is_file() else None)
    qemu = shutil.which("qemu-system-x86_64")
    require(nasm is not None and qemu is not None, "NASM and QEMU must be available on PATH")
    nasm_version = subprocess.check_output([nasm, "-v"], text=True).strip()
    require(nasm_version == "NASM version 2.16.01 compiled on Dec 21 2022", f"expected pinned NASM 2.16.01, got: {nasm_version}")
    qemu_version = verify_qemu_version(subprocess.check_output([qemu, "--version"], text=True).splitlines()[0])
    rustc, cargo = shutil.which("rustc"), shutil.which("cargo")
    require(rustc is not None and cargo is not None, "Rust and Cargo must be available on PATH")
    environment = {
        "schema": "protoos-r8-environment-v1", "source_sha": args.source_sha,
        "host": platform.platform(), "python": sys.version,
        "rustc": subprocess.check_output([rustc, "--version", "--verbose"], text=True),
        "cargo": subprocess.check_output([cargo, "--version"], text=True).strip(),
        "nasm": nasm_version, "qemu": qemu_version,
        "executables": {name: {"path": str(Path(path).resolve()), "sha256": sha256(Path(path))}
                        for name, path in (("rustc", rustc), ("cargo", cargo), ("nasm", nasm), ("qemu-system-x86_64", qemu))},
        "execution_environment": "native Windows / QEMU 11.1 experimental evidence" if WINDOWS_NATIVE else "Linux/QEMU",
    }
    (evidence / "environment.json").write_text(json.dumps(environment, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    results = []
    for mode, source_name in (("r8-positive", "native.asm"), ("r8-fault-code-write", "fault-code-write.asm")):
        source = SPECIMENS / source_name
        fixture = evidence / f"{mode}.bin"
        asm = [nasm, "-f", "bin", "-o", str(fixture), str(source)]
        asm_result = subprocess.run(asm, capture_output=True, text=True, check=False)
        (evidence / f"{mode}.nasm.stdout.log").write_text(asm_result.stdout, encoding="utf-8")
        (evidence / f"{mode}.nasm.stderr.log").write_text(asm_result.stderr, encoding="utf-8")
        require(asm_result.returncode == 0, f"NASM failed for {source_name}: {asm_result.stderr}")
        env = os.environ.copy()
        env["PROTOOS_M01_SOURCE_SHA"] = args.source_sha
        env["M01_CACHE_DIR"] = str(cache)
        env["R8_CACHE_DIR"] = str(cache)
        build = subprocess.run([sys.executable, str(SCRIPTS / "build.py"), "--mode", mode], cwd=ROOT,
                               env=env, capture_output=True, text=True, check=False)
        (evidence / f"{mode}.build.stdout.log").write_text(build.stdout, encoding="utf-8")
        (evidence / f"{mode}.build.stderr.log").write_text(build.stderr, encoding="utf-8")
        require(build.returncode == 0, f"build failed for {mode}; see evidence log")
        build_result = json.loads((artifacts / "build-result.json").read_text())
        image = Path(build_result["artifact"])
        serial_path = evidence / f"{mode}.serial.log"
        stdout_path, stderr_path = evidence / f"{mode}.qemu.stdout.log", evidence / f"{mode}.qemu.stderr.log"
        command = [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single", "-cpu", "qemu64",
                   "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none",
                   "-serial", f"file:{serial_path}", "-nic", "none", "-no-reboot", "-device",
                   "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive", f"format=raw,file={image},if=ide",
                   "-fw_cfg", f"name={APP_NAME},file={fixture}"]
        started = time.perf_counter_ns()
        try:
            proc = subprocess.run(command, capture_output=True, timeout=args.timeout, check=False)
            exit_code, timed_out = proc.returncode, False
            stdout, stderr = proc.stdout, proc.stderr
        except subprocess.TimeoutExpired as ex:
            exit_code, timed_out = None, True
            stdout = ex.stdout if isinstance(ex.stdout, bytes) else b""
            stderr = ex.stderr if isinstance(ex.stderr, bytes) else b""
        stdout_path.write_bytes(stdout)
        stderr_path.write_bytes(stderr)
        serial = serial_path.read_text(errors="replace") if serial_path.exists() else ""
        verdict = validate(mode, serial, exit_code, timed_out)
        result = {"schema": "protoos-r8-qemu-v1", "source_sha": args.source_sha, "mode": mode,
                  "execution_environment": "native Windows / QEMU 11.1 experimental evidence" if WINDOWS_NATIVE else "Linux/QEMU",
                  "commands": {"assemble": asm, "build": [sys.executable, str(SCRIPTS / "build.py"), "--mode", mode], "qemu": command},
                  "nasm_version": nasm_version,
                  "qemu_version": qemu_version,
                  "fixture": {"path": str(fixture), "bytes": fixture.stat().st_size, "sha256": sha256(fixture)},
                  "image": {"path": str(image), "bytes": image.stat().st_size, "sha256": sha256(image)},
                  "timeout_seconds": args.timeout, "elapsed_ns": time.perf_counter_ns() - started,
                  "serial_path": str(serial_path), "serial_sha256": sha256(serial_path) if serial_path.exists() else None,
                  "qemu_stdout_path": str(stdout_path), "qemu_stdout_sha256": sha256(stdout_path),
                  "qemu_stderr_path": str(stderr_path), "qemu_stderr_sha256": sha256(stderr_path),
                  "serial_output": serial, **verdict}
        output = evidence / f"{mode}.result.json"
        output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        results.append(result)
        require(verdict["pass"], f"{mode} failed acceptance: {json.dumps(verdict, sort_keys=True)}; see {output}")
        print(f"R8 {mode}: PASS; QEMU exit {exit_code}; result {output}", flush=True)
    summary = {"schema": "protoos-r8-suite-v1", "source_sha": args.source_sha, "result": "PASS", "cases": [r["mode"] for r in results]}
    (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
