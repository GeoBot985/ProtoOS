"""Strict native-Windows/QEMU acceptance harness for the bounded R5 guest."""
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

ROOT = Path(__file__).resolve().parents[2]
SAMPLES = ROOT / "specimens" / "retro-r5"
EXPECTED = b"Hello from ProtoOS DOS\r\n"
CASES = {
    "positive": ("hello.com", "R5|SCENARIO|PASS", 33),
    "empty": ("empty.com", "INPUT_REJECTED", 35),
    "bad-service": ("bad_service.com", "DOS_FUNCTION", 35),
    "bad-interrupt": ("bad_interrupt.com", "INTERRUPT", 35),
    "bad-opcode": ("bad_opcode.com", "OPCODE", 35),
    "invalid-memory": ("invalid_memory.com", "DATA_BOUNDS", 35),
    "unterminated": ("unterminated.com", "UNTERMINATED_STRING", 35),
    "instruction-budget": ("infinite_loop.com", "INSTRUCTION_BUDGET", 35),
    "truncated": ("truncated.com", "TRUNCATED", 35),
    "oversized": ("oversized.com", "TOO_LARGE", 35),
}


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tool(name: str, fallback: Path | None = None) -> str:
    found = shutil.which(name)
    if found:
        return found
    if fallback and fallback.is_file():
        return str(fallback)
    raise RuntimeError(f"tool not found: {name}")


def prepare_samples(nasm: str, work: Path) -> dict[str, Path]:
    built: dict[str, Path] = {}
    for source in ("hello", "bad_service", "bad_interrupt", "bad_opcode", "invalid_memory", "unterminated", "infinite_loop"):
        out = work / f"{source}.com"
        subprocess.run([nasm, "-f", "bin", str(SAMPLES / f"{source}.asm"), "-o", str(out)], check=True)
        built[source.replace("_", "-")] = out
    committed = (SAMPLES / "hello.com").read_bytes()
    if built["hello"].read_bytes() != committed:
        raise RuntimeError("assembled hello.com differs from the committed independently assembled specimen")
    built["empty"] = work / "empty.com"
    built["empty"].write_bytes(b"")
    built["truncated"] = work / "truncated.com"
    built["truncated"].write_bytes(b"\xb8")
    built["oversized"] = work / "oversized.com"
    built["oversized"].write_bytes(bytes(65_300))
    built["positive"] = built["hello"]
    built["instruction-budget"] = built["infinite-loop"]
    return built


def validate(mode: str, serial: str, exit_code: int, image: Path, payload: Path, run: int,
             qemu_version: str) -> dict[str, object]:
    expected_marker = CASES[mode][1]
    expected_exit = CASES[mode][2]
    exact_markers = {marker: serial.count(marker) for marker in (
        "R5|SCENARIO|PASS", "R5|SCENARIO|REJECT|PASS", "R5|DOS|RETURNED_TO_PROTOOS|PASS",
        "R5|RESOURCE|CLEAN|PASS", "R5|DOS|OUTPUT|BEGIN", "R5|DOS|OUTPUT|END",
        "R5|DOS|RUNTIME_MEMORY_BYTES|")}
    memory_match = re.search(r"R5\|DOS\|RUNTIME_MEMORY_BYTES\|([0-9A-F]{16})", serial)
    runtime_memory_bytes = int(memory_match.group(1), 16) if memory_match else None
    if mode == "positive":
        output_block = "R5|DOS|OUTPUT|BEGIN\nHello from ProtoOS DOS\n\nR5|DOS|OUTPUT|END"
        output_ok = serial.count(output_block) == 1
        result_ok = ("R5|DOS|EXIT|000000000000002a" in serial
                     and "R5|DOS|INSTRUCTIONS|0000000000000009" in serial
                     and "R5|DOS|INT21|AH09|COUNT|0000000000000001" in serial
                     and "R5|DOS|INT21|AH4C|COUNT|0000000000000001" in serial
                    and "R5|DOS|LOAD|MATCH|PASS" in serial
                    and exact_markers["R5|DOS|RUNTIME_MEMORY_BYTES|"] == 1
                    and runtime_memory_bytes is not None
                    and 1_048_576 <= runtime_memory_bytes <= 1_052_672)
        markers_ok = exact_markers["R5|SCENARIO|PASS"] == 1 and exact_markers["R5|SCENARIO|REJECT|PASS"] == 0
        resource_ok = (exact_markers["R5|RESOURCE|CLEAN|PASS"] == 1
                       and "R5|RESOURCE|CLEAN|FAIL" not in serial)
        passed = exit_code == expected_exit and output_ok and result_ok and markers_ok and resource_ok
    else:
        output_ok = "Hello from ProtoOS DOS" not in serial
        result_ok = f"R5|DOS|REJECT|BEGIN\n{expected_marker}\n" in serial
        result_ok = result_ok and serial.count("R5|DOS|SUCCESS_MARKER|ABSENT") == 1
        markers_ok = exact_markers["R5|SCENARIO|REJECT|PASS"] == 1 and exact_markers["R5|SCENARIO|PASS"] == 0
        resource_ok = (exact_markers["R5|RESOURCE|CLEAN|PASS"] == 1
                       and "R5|RESOURCE|CLEAN|FAIL" not in serial)
        passed = exit_code == expected_exit and output_ok and result_ok and markers_ok and resource_ok
    return {"schema": "protoos-r5-qemu-run-v1", "mode": mode, "run": run,
            "source_sha": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
            "worktree_dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True).strip()),
            "qemu_version": qemu_version,
            "command": None, "exit_code": exit_code, "expected_exit_code": expected_exit,
            "timed_out": False, "specimen_sha256": sha(payload), "kernel_sha256": sha(image),
            "serial_output": serial, "exact_marker_counts": exact_markers,
            "output_valid": output_ok, "exit_and_instruction_results_valid": result_ok,
            "runtime_memory_bytes": runtime_memory_bytes,
            "resource_cleanup_valid": resource_ok, "pass": passed}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--suite", choices=("all", *CASES), default="all")
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--timeout", type=float, default=20)
    ap.add_argument("--evidence-dir", type=Path, default=Path(os.environ.get("LOCALAPPDATA", str(Path.home()))) / "ProtoOS/evidence/r5")
    args = ap.parse_args()
    if args.runs != 3 or not 0 < args.timeout <= 60:
        raise SystemExit("R5 requires three cold positive boots and timeout <= 60s")
    cache = Path(os.environ.get("R5_CACHE_DIR", Path(os.environ.get("LOCALAPPDATA", str(Path.home()))) / "ProtoOS/cache/r5"))
    cache.mkdir(parents=True, exist_ok=True)
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    (cache / "specimens").mkdir(parents=True, exist_ok=True)
    llvm_root = Path(os.environ.get("PROTOOS_LLVM_ROOT", Path(os.environ.get("LOCALAPPDATA", "")) / "Programs/LLVM/bin"))
    clang = tool("clang", llvm_root / "clang.exe")
    lld = tool("ld.lld", llvm_root / "ld.lld.exe")
    nasm = tool("nasm", Path(os.environ.get("LOCALAPPDATA", "")) / "ProtoOS/tools/nasm-2.16.01/nasm.exe")
    nasm_version = subprocess.check_output([nasm, "-v"], text=True).strip()
    if "2.16.01" not in nasm_version:
        raise RuntimeError(f"expected pinned NASM 2.16.01, got {nasm_version}")
    samples = prepare_samples(nasm, cache / "specimens")
    env = os.environ.copy()
    env.update({"PROTOOS_NATIVE_WINDOWS": "1", "PROTOOS_M01_SOURCE_SHA": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "M01_CACHE_DIR": str(cache / "kernel"), "CARGO_TARGET_DIR": str(cache / "cargo-target")})
    env.setdefault("RUSTUP_TOOLCHAIN", "nightly-2026-11-08")
    host_env = env.copy()
    host_env["RUST_MIN_STACK"] = str(8 * 1024 * 1024)
    host_env["CARGO_TARGET_DIR"] = str(cache / "dos16-target")
    host_log = args.evidence_dir / "host-tests.log"
    host = subprocess.run(["cargo", "test", "--manifest-path", str(ROOT / "dos16/Cargo.toml")], cwd=ROOT, env=host_env,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    host_log.write_text(f"COMMAND: cargo test --manifest-path dos16/Cargo.toml\n{host.stdout}\nEXIT_CODE: {host.returncode}\n", encoding="utf-8")
    if host.returncode:
        raise RuntimeError(f"DOS16 host tests failed; see {host_log}")
    disasm = tool("ndisasm", Path(nasm).with_name("ndisasm.exe"))
    specimen_log = args.evidence_dir / "specimen-disassembly.txt"
    dis = subprocess.run([disasm, "-b", "16", "-o", "0x100", str(SAMPLES / "hello.com")], check=True,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    specimen_log.write_text(f"COMMAND: ndisasm -b 16 -o 0x100 specimens/retro-r5/hello.com\n{dis.stdout}\n", encoding="utf-8")
    build_cmd = [sys.executable, str(ROOT / "kernel/scripts/build.py"), "--mode", "r5"]
    build = subprocess.run(build_cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (args.evidence_dir / "kernel-build.log").write_text("COMMAND: " + " ".join(build_cmd) + "\n" + build.stdout + f"\nEXIT_CODE: {build.returncode}\n", encoding="utf-8")
    if build.returncode:
        raise RuntimeError("R5 kernel build failed; see kernel-build.log")
    image = cache / "kernel/artifacts/m01-bios.img"
    if not image.is_file():
        raise RuntimeError(f"R5 kernel image missing: {image}")
    qemu = tool("qemu-system-x86_64")
    qemu_version = subprocess.check_output([qemu, "--version"], text=True).splitlines()[0]
    if "11.1.0" not in qemu_version:
        raise RuntimeError(f"expected QEMU 11.1.0, got {qemu_version}")
    environment = {"python": sys.version, "python_executable": sys.executable,
                   "nasm": nasm_version, "nasm_path": nasm, "qemu": qemu_version, "qemu_path": qemu,
                   "rustup_toolchain": env.get("RUSTUP_TOOLCHAIN"), "source_sha": env["PROTOOS_M01_SOURCE_SHA"],
                   "rustc": subprocess.check_output(["rustc", "--version", "--verbose"], text=True, env=env).strip(),
                   "cargo": subprocess.check_output(["cargo", "--version"], text=True, env=env).strip(),
                   "clang": subprocess.check_output([clang, "--version"], text=True).splitlines()[0],
                   "clang_path": clang,
                   "lld": subprocess.check_output([lld, "--version"], text=True).strip(),
                   "lld_path": lld,
                   "host": subprocess.check_output(["cmd", "/c", "ver"], text=True).strip(),
                   "clang_sha256": sha(Path(clang)), "lld_sha256": sha(Path(lld)),
                   "nasm_sha256": sha(Path(nasm)), "qemu_sha256": sha(Path(qemu))}
    (args.evidence_dir / "environment.json").write_text(json.dumps(environment, indent=2) + "\n", encoding="utf-8")
    modes = [args.suite] if args.suite != "all" else list(CASES)
    results = []
    for mode in modes:
        payload = samples[mode]
        repeats = args.runs if mode == "positive" else 1
        for index in range(1, repeats + 1):
            serial_path = args.evidence_dir / f"{mode}-{index}.serial.txt"
            stdout_path = args.evidence_dir / f"{mode}-{index}.stdout.bin"
            stderr_path = args.evidence_dir / f"{mode}-{index}.stderr.txt"
            cmd = [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single", "-cpu", "qemu64",
                   "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none",
                   "-serial", f"file:{serial_path}", "-nic", "none", "-no-reboot", "-snapshot", "-device",
                   "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive", f"format=raw,file={image},if=ide", "-fw_cfg",
                   f"name=opt/org.protoos/application,file={payload}"]
            started = time.perf_counter_ns()
            try:
                proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=args.timeout)
                code = proc.returncode
                stderr_path.write_bytes(proc.stderr)
                stdout_path.write_bytes(proc.stdout)
            except subprocess.TimeoutExpired as exc:
                stderr_path.write_bytes(exc.stderr or b"")
                stdout_path.write_bytes(exc.stdout or b"")
                raise RuntimeError(f"{mode} timed out after {args.timeout}s") from exc
            serial = serial_path.read_text(errors="replace") if serial_path.exists() else ""
            record = validate(mode, serial, code, image, payload, index, qemu_version)
            record.update({"command": cmd, "elapsed_ns": time.perf_counter_ns() - started,
                           "stderr_path": str(stderr_path), "stdout_path": str(stdout_path), "serial_path": str(serial_path)})
            out = args.evidence_dir / f"{mode}-{index}.json"
            out.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            results.append(record)
            print(f"R5 {mode} run {index}: {'PASS' if record['pass'] else 'FAIL'} exit={code}", flush=True)
            if not record["pass"]:
                raise RuntimeError(f"strict validator rejected {mode} run {index}: {out}")
    summary = {"schema": "protoos-r5-qemu-suite-v1", "source_sha": env["PROTOOS_M01_SOURCE_SHA"],
               "runs": results, "pass": all(row["pass"] for row in results)}
    (args.evidence_dir / "suite-result.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    manifest = []
    for path in sorted(args.evidence_dir.iterdir()):
        if path.is_file() and path.name != "evidence-manifest.json":
            manifest.append({"path": path.name, "size_bytes": path.stat().st_size, "sha256": sha(path)})
    (args.evidence_dir / "evidence-manifest.json").write_text(json.dumps({"source_sha": env["PROTOOS_M01_SOURCE_SHA"], "files": manifest}, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
