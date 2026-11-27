"""Native-Windows R6 framebuffer and PS/2 execution verification."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import sys
import threading
import time
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[2]
SPECIMEN = ROOT / "specimens" / "retro-r6" / "interactive.asm"
COMMITTED_COM = ROOT / "specimens" / "retro-r6" / "interactive.com"
SUCCESS_EXIT = 33
REJECT_EXIT = 35


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def tool(name: str, fallback: Path | None = None) -> str:
    found = shutil.which(name)
    if found:
        return found
    if fallback and fallback.is_file():
        return str(fallback)
    raise RuntimeError(f"required tool not found: {name}")


def run_logged(command: list[str], *, cwd: Path, env: dict[str, str], log: Path,
               timeout: float = 300) -> None:
    result = subprocess.run(command, cwd=cwd, env=env, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            timeout=timeout)
    log.write_text("COMMAND: " + subprocess.list2cmdline(command) + "\n"
                   + result.stdout + f"\nEXIT_CODE: {result.returncode}\n",
                   encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"command failed ({result.returncode}); see {log}")


def qmp_reader(stream, destination: queue.Queue[str], raw: list[str]) -> None:
    for line in iter(stream.readline, ""):
        raw.append(line.rstrip("\r\n"))
        destination.put(line)


def qmp_request(proc: subprocess.Popen[str], incoming: queue.Queue[str], request_id: int,
                execute: str, arguments: dict[str, object] | None = None,
                timeout: float = 5, request_log: list[str] | None = None) -> dict[str, object]:
    request: dict[str, object] = {"execute": execute, "id": request_id}
    if arguments is not None:
        request["arguments"] = arguments
    if request_log is not None:
        request_log.append(json.dumps({"direction": "send", **request}, sort_keys=True))
    assert proc.stdin is not None
    proc.stdin.write(json.dumps(request) + "\r\n")
    proc.stdin.flush()
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            line = incoming.get(timeout=min(0.2, max(0.01, deadline - time.monotonic())))
        except queue.Empty:
            if proc.poll() is not None:
                raise RuntimeError(f"QEMU exited during QMP request {execute}")
            continue
        try:
            response = json.loads(line)
        except json.JSONDecodeError:
            continue
        if response.get("id") == request_id:
            if "error" in response:
                raise RuntimeError(f"QMP {execute} failed: {response['error']}")
            return response
    raise TimeoutError(f"QMP request timed out: {execute}")


def guest_command(qemu: str, image: Path, payload: Path, serial: Path) -> list[str]:
    return [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
            "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
            "-display", "sdl", "-vga", "std", "-qmp", "stdio",
            "-serial", f"file:{serial}", "-nic", "none", "-no-reboot", "-snapshot",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-drive", f"format=raw,file={image},if=ide", "-fw_cfg",
            f"name=opt/org.protoos/application,file={payload}"]


def validate_guest(mode: str, text: str, exit_code: int | None, expected: str | None,
                   screenshot: Path | None, qmp_error: str | None) -> dict[str, object]:
    passed_marker = text.count("R6|SCENARIO|PASS")
    rejected_marker = text.count("R6|SCENARIO|REJECT|PASS")
    clean_count = text.count("R6|RESOURCE|CLEAN|PASS")
    common_clean = clean_count == 1 and "R6|RESOURCE|CLEAN|FAIL" not in text
    if mode.startswith("positive-"):
        key = mode[-1]
        char = ord(key)
        key_marker = f"R6|DOS|INPUT|PS2|CHAR|{char:016x}"
        output_ok = (f"Press a key: {key}" in text
                     and f"You pressed: {key}" in text
                     and text.count("R6|DOS|OUTPUT|BEGIN") == 1
                     and text.count("R6|DOS|OUTPUT|END") == 1)
        dos_counts_ok = ("R6|DOS|AH09|COUNT|0000000000000002" in text
                         and "R6|DOS|AH01|COUNT|0000000000000001" in text
                         and "R6|DOS|AH02|COUNT|0000000000000005" in text)
        screenshot_ok = mode == "positive-B"
        if mode == "positive-A" and screenshot and screenshot.is_file():
            screenshot_ok = ppm_stats(screenshot)["lit_pixels"] > 0
        passed = (exit_code == SUCCESS_EXIT and passed_marker == 1 and rejected_marker == 0
                  and common_clean and key_marker in text and output_ok and dos_counts_ok
                  and text.count("R6|DOS|WAITING_FOR_KEY|PS2") == 1
                  and text.count("R6|DOS|RETURNED_TO_PROTOOS|PASS") == 1
                  and screenshot_ok
                  and qmp_error is None)
    else:
        reason = "INPUT_TIMEOUT" if mode == "timeout" else "UNSUPPORTED_SCAN_CODE"
        passed = (exit_code == REJECT_EXIT and passed_marker == 0 and rejected_marker == 1
                  and common_clean and text.count("R6|DOS|REJECT|BEGIN") == 1
                  and text.count(reason) == 1
                  and text.count("R6|DOS|SUCCESS_MARKER|ABSENT") == 1)
    return {"mode": mode, "expected_key": expected, "exit_code": exit_code,
            "expected_exit_code": SUCCESS_EXIT if mode.startswith("positive-") else REJECT_EXIT,
            "scenario_pass_count": passed_marker, "scenario_reject_count": rejected_marker,
            "resource_cleanup_valid": common_clean, "qmp_error": qmp_error,
            "screenshot": str(screenshot) if screenshot and screenshot.exists() else None,
            "screenshot_sha256": sha(screenshot) if screenshot and screenshot.exists() else None,
            "screenshot_stats": ppm_stats(screenshot) if screenshot and screenshot.exists() else None,
            "pass": passed}


def run_graphical_case(mode: str, qemu: str, image: Path, payload: Path, out: Path,
                       timeout: float) -> dict[str, object]:
    case_dir = out / mode
    case_dir.mkdir(parents=True, exist_ok=True)
    serial = case_dir / "serial.log"
    stdout = case_dir / "qmp-stdout.log"
    stderr = case_dir / "qemu-stderr.log"
    screenshot = out / "screenshots" / f"{mode}.ppm" if mode == "positive-A" else None
    if screenshot:
        screenshot.parent.mkdir(parents=True, exist_ok=True)
        screenshot.unlink(missing_ok=True)
    for item in (serial, stdout, stderr):
        item.unlink(missing_ok=True)
    command = guest_command(qemu, image, payload, serial)
    started = time.perf_counter()
    proc = subprocess.Popen(command, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace",
                            bufsize=1)
    incoming: queue.Queue[str] = queue.Queue()
    qmp_raw: list[str] = []
    qmp_requests: list[str] = []
    stderr_lines: list[str] = []
    assert proc.stdout is not None and proc.stderr is not None
    reader = threading.Thread(target=qmp_reader, args=(proc.stdout, incoming, qmp_raw), daemon=True)
    err_reader = threading.Thread(target=lambda: stderr_lines.extend(proc.stderr), daemon=True)
    reader.start()
    err_reader.start()
    qmp_error: str | None = None
    sent_key = False
    captured = False
    serial_text = ""
    try:
        greeting = incoming.get(timeout=10)
        if '"QMP"' not in greeting:
            raise RuntimeError(f"invalid QMP greeting: {greeting.strip()}")
        qmp_request(proc, incoming, 1, "qmp_capabilities", request_log=qmp_requests)
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            serial_text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
            if mode.startswith("positive-") and "R6|DOS|WAITING_FOR_KEY|PS2" in serial_text and not sent_key:
                key = mode[-1].lower()
                qmp_request(proc, incoming, 2, "human-monitor-command",
                            {"command-line": f"sendkey shift-{key}"}, request_log=qmp_requests)
                sent_key = True
            if mode == "unsupported" and "R6|DOS|WAITING_FOR_KEY|PS2" in serial_text and not sent_key:
                qmp_request(proc, incoming, 2, "human-monitor-command",
                            {"command-line": "sendkey f1"}, request_log=qmp_requests)
                sent_key = True
            if screenshot and "R6|SCENARIO|PASS" in serial_text and not captured:
                target = screenshot.as_posix()
                response = qmp_request(proc, incoming, 3, "human-monitor-command",
                                       {"command-line": f'screendump "{target}"'},
                                       request_log=qmp_requests)
                captured = not bool(response.get("error"))
            code = proc.poll()
            if code is not None:
                break
            time.sleep(0.025)
        else:
            proc.kill()
            raise TimeoutError(f"QEMU case {mode} exceeded {timeout:.1f}s")
        code = proc.wait(timeout=2)
    except Exception as exc:
        qmp_error = str(exc)
        if proc.poll() is None:
            proc.kill()
        code = proc.wait(timeout=5)
    finally:
        if proc.stdout:
            proc.stdout.close()
        if proc.stderr:
            proc.stderr.close()
        if proc.stdin:
            proc.stdin.close()
        reader.join(timeout=1)
        err_reader.join(timeout=1)
        stdout.write_text("\n".join(qmp_raw) + "\n", encoding="utf-8")
        stderr.write_text("\n".join(stderr_lines), encoding="utf-8")
        (case_dir / "qmp-commands.jsonl").write_text("\n".join(qmp_requests) + "\n", encoding="utf-8")
    serial_text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
    expected = mode[-1] if mode.startswith("positive-") else None
    verdict = validate_guest(mode, serial_text, code, expected, screenshot, qmp_error)
    if mode in ("unsupported", "positive-A", "positive-B") and not sent_key:
        verdict["pass"] = False
    record = {"schema": "protoos-r6-qemu-run-v1", "source_sha": source_sha(),
              "worktree_dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True).strip()),
              "qemu_version": qemu_version(qemu), "command": command,
              "elapsed_seconds": time.perf_counter() - started,
              "qmp_key_injected": sent_key,
              "qemu_exit_code": code, "timed_out": qmp_error is not None and "exceeded" in qmp_error,
              "serial_file": serial.name, "serial_sha256": sha(serial) if serial.exists() else None,
              "stdout_file": stdout.name, "stderr_file": stderr.name,
              "serial_output": serial_text, **verdict}
    (case_dir / "result.json").write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if not record["pass"]:
        raise RuntimeError(f"strict R6 validation failed for {mode}; see {case_dir / 'result.json'}")
    print(f"R6 {mode}: PASS exit={code}", flush=True)
    return record


def source_sha() -> str:
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def qemu_version(qemu: str) -> str:
    return subprocess.check_output([qemu, "--version"], text=True).splitlines()[0]


def ppm_stats(path: Path) -> dict[str, int]:
    data = path.read_bytes()
    header = data.split(b"\n", 3)
    if len(header) != 4 or header[0] != b"P6" or header[2] != b"255":
        raise RuntimeError(f"QEMU screendump is not a P6/255 PPM image: {path}")
    width, height = (int(value) for value in header[1].split())
    pixels = header[3]
    if len(pixels) != width * height * 3:
        raise RuntimeError(f"QEMU screendump pixel length is inconsistent: {path}")
    lit_pixels = sum(1 for index in range(0, len(pixels), 3)
                     if pixels[index:index + 3] != b"\x00\x00\x00")
    return {"width": width, "height": height, "lit_pixels": lit_pixels}


def run_g0(qemu: str, image: Path, out: Path, timeout: float) -> dict[str, object]:
    g0 = out / "g0"
    g0.mkdir(parents=True, exist_ok=True)
    serial = g0 / "serial.log"
    stdout = g0 / "qemu-stdout.log"
    stderr = g0 / "qemu-stderr.log"
    command = [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
               "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
               "-monitor", "none", "-serial", f"file:{serial}", "-nic", "none", "-no-reboot",
               "-snapshot", "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
               "-drive", f"format=raw,file={image},if=ide"]
    try:
        result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                timeout=timeout)
        stdout.write_bytes(result.stdout)
        stderr.write_bytes(result.stderr)
        code = result.returncode
    except subprocess.TimeoutExpired as exc:
        stdout.write_bytes(exc.stdout or b"")
        stderr.write_bytes(exc.stderr or b"")
        code = None
    text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
    passed = (code == SUCCESS_EXIT and text.count("R6|G0|PASS") == 1
              and text.count("R6|G0|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS") == 1
              and text.count("R6|G0|FRAMEBUFFER|OWNERSHIP|NOT_USABLE|PASS") == 1
              and text.count("R6|G0|FRAMEBUFFER|WRITE_READBACK|RESTORED|PASS") == 1
              and text.count("R6|G0|PS2|CONTROLLER|PRESENT") == 1)
    record = {"schema": "protoos-r6-g0-v1", "source_sha": source_sha(),
              "qemu_version": qemu_version(qemu), "command": command,
              "exit_code": code, "timed_out": code is None,
              "serial_output": text, "serial_sha256": sha(serial) if serial.exists() else None,
              "pass": passed}
    (g0 / "result.json").write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if not passed:
        raise RuntimeError(f"R6 G0 failed; see {g0 / 'result.json'}")
    print("R6 G0 framebuffer/PS2 mapping: PASS", flush=True)
    return record


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--suite", choices=("all", "positive", "failure"), default="all")
    parser.add_argument("--timeout", type=float, default=35)
    parser.add_argument("--evidence-dir", type=Path,
                        default=Path(os.environ.get("LOCALAPPDATA", str(Path.home())))
                        / "ProtoOS/evidence/r6")
    args = parser.parse_args()
    if not 20 <= args.timeout <= 120:
        raise SystemExit("QEMU timeout must be between 20 and 120 seconds")
    cache = Path(os.environ.get("R6_CACHE_DIR", Path(os.environ.get("LOCALAPPDATA", str(Path.home())))
                               / "ProtoOS/cache/r6"))
    cache.mkdir(parents=True, exist_ok=True)
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    samples = cache / "specimens"
    samples.mkdir(parents=True, exist_ok=True)
    local = Path(os.environ.get("LOCALAPPDATA", str(Path.home())))
    nasm = tool("nasm", local / "ProtoOS/tools/nasm-2.16.01/nasm.exe")
    qemu = tool("qemu-system-x86_64", Path("C:/Program Files/qemu/qemu-system-x86_64.exe"))
    nasm_version = subprocess.check_output([nasm, "-v"], text=True).strip()
    qversion = qemu_version(qemu)
    if "2.16.01" not in nasm_version or "11.1.0" not in qversion:
        raise RuntimeError(f"R6 requires pinned NASM 2.16.01 and QEMU 11.1.0; got {nasm_version}, {qversion}")
    assembled = samples / "interactive.com"
    run_logged([nasm, "-f", "bin", str(SPECIMEN), "-o", str(assembled)], cwd=ROOT,
               env=os.environ.copy(), log=args.evidence_dir / "nasm-build.log")
    if assembled.read_bytes() != COMMITTED_COM.read_bytes():
        raise RuntimeError("NASM output differs from the committed interactive.com specimen")

    env = os.environ.copy()
    env.update({"RUSTUP_TOOLCHAIN": "nightly-2026-11-08", "RUST_MIN_STACK": str(8 * 1024 * 1024),
                "PROTOOS_NATIVE_WINDOWS": "1", "M01_CACHE_DIR": str(cache / "kernel"),
                "CARGO_TARGET_DIR": str(cache / "cargo-target"),
                "PROTOOS_M01_SOURCE_SHA": source_sha()})
    run_logged([sys.executable, str(ROOT / "kernel/scripts/build.py"), "--mode", "r6-g0"],
               cwd=ROOT, env=env, log=args.evidence_dir / "g0-build.log")
    g0_image = cache / "kernel/artifacts/m01-bios.img"
    g0_result = run_g0(qemu, g0_image, args.evidence_dir, args.timeout)

    run_logged([sys.executable, str(ROOT / "kernel/scripts/build.py"), "--mode", "r6"],
               cwd=ROOT, env=env, log=args.evidence_dir / "r6-build.log")
    image = cache / "kernel/artifacts/m01-bios.img"
    modes = []
    if args.suite in ("all", "positive"):
        modes.extend(("positive-A", "positive-B"))
    if args.suite in ("all", "failure"):
        modes.extend(("unsupported", "timeout"))
    results = [run_graphical_case(mode, qemu, image, assembled, args.evidence_dir, args.timeout)
               for mode in modes]

    environment = {"source_sha": source_sha(), "host": subprocess.check_output(["cmd", "/c", "ver"], text=True).strip(),
                   "python": sys.version, "python_executable": sys.executable,
                   "rustc": subprocess.check_output(["rustc", "--version", "--verbose"], text=True, env=env).strip(),
                   "cargo": subprocess.check_output(["cargo", "--version"], text=True, env=env).strip(),
                   "nasm": nasm_version, "nasm_path": nasm, "nasm_sha256": sha(Path(nasm)),
                   "qemu": qversion, "qemu_path": qemu, "qemu_sha256": sha(Path(qemu)),
                   "image_sha256": sha(image), "specimen_sha256": sha(assembled),
                   "g0_pass": g0_result["pass"], "pass": all(record["pass"] for record in results)}
    environment["pass"] = environment["pass"] and g0_result["pass"]
    (args.evidence_dir / "environment.json").write_text(json.dumps(environment, indent=2) + "\n", encoding="utf-8")
    suite = {"schema": "protoos-r6-qemu-suite-v1", "source_sha": source_sha(),
             "g0": g0_result, "runs": results, "pass": environment["pass"],
             "created_utc": datetime.now(timezone.utc).isoformat()}
    (args.evidence_dir / "suite-result.json").write_text(json.dumps(suite, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if not suite["pass"]:
        return 1
    print(f"R6 suite: PASS ({len(results)} graphical input/failure cases)", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
