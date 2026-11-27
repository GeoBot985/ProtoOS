"""Native-Windows R7 guest-VRAM, framebuffer and keyboard acceptance run."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import time
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[2]
GRAPHICS_ASM = ROOT / "specimens/retro-r7/graphics.asm"
GRAPHICS_COM = ROOT / "specimens/retro-r7/graphics.com"
INVALID_ASM = ROOT / "specimens/retro-r7/invalid-mode.asm"
INVALID_COM = ROOT / "specimens/retro-r7/invalid-mode.com"
PASS_EXIT = 33
FAIL_EXIT = 35
KEYS = ["d", "d", "d", "d", "s", "s", "esc"]
EXPECTED_POSITIONS = [(152, 92), (153, 92), (154, 92), (155, 92),
                      (156, 92), (156, 93), (156, 94)]


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def source_sha() -> str:
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def qemu_version(qemu: str) -> str:
    return subprocess.check_output([qemu, "--version"], text=True).splitlines()[0]


def require(condition: bool, reason: str) -> None:
    if not condition:
        raise RuntimeError(reason)


def run_logged(command: list[str], log: Path, env: dict[str, str]) -> None:
    result = subprocess.run(command, cwd=ROOT, env=env, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            timeout=300)
    log.write_text("COMMAND: " + subprocess.list2cmdline(command) + "\n"
                   + result.stdout + f"\nEXIT_CODE: {result.returncode}\n",
                   encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"build command failed; see {log}")


def qmp_read(reader, expected_id: int, timeout: float = 10) -> dict:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        line = reader.readline()
        if not line:
            time.sleep(0.01)
            continue
        message = json.loads(line)
        if message.get("id") == expected_id:
            if "error" in message:
                raise RuntimeError(f"QMP request failed: {message['error']}")
            return message.get("return", {})
    raise TimeoutError(f"QMP response {expected_id} timed out")


def qmp_send(sock, reader, record: list[dict], request_id: int,
             execute: str, arguments: dict | None = None) -> dict:
    request = {"execute": execute, "id": request_id}
    if arguments is not None:
        request["arguments"] = arguments
    record.append(request)
    sock.sendall(json.dumps(request).encode("utf-8") + b"\r\n")
    return qmp_read(reader, request_id)


def ppm_image(path: Path) -> tuple[int, int, bytes]:
    data = path.read_bytes()
    parts = data.split(b"\n", 3)
    require(len(parts) == 4 and parts[0] == b"P6" and parts[2] == b"255",
            f"invalid QEMU PPM screenshot {path}")
    width, height = (int(value) for value in parts[1].split())
    pixels = parts[3]
    require(len(pixels) == width * height * 3, f"invalid PPM pixel count {path}")
    return width, height, pixels


def red_bounds(path: Path) -> tuple[int, int, int, int, int]:
    width, height, pixels = ppm_image(path)
    min_x, min_y, max_x, max_y, count = width, height, 0, 0, 0
    for offset in range(0, len(pixels), 3):
        red, green, blue = pixels[offset:offset + 3]
        if red >= 240 and 75 <= green <= 95 and 75 <= blue <= 95:
            x = (offset // 3) % width
            y = (offset // 3) // width
            min_x = min(min_x, x)
            max_x = max(max_x, x)
            min_y = min(min_y, y)
            max_y = max(max_y, y)
            count += 1
    return min_x, max_x, min_y, max_y, count


def launch_qemu(qemu: str, image: Path, specimen: Path, serial: Path,
                qmp_port: int | None) -> tuple[list[str], subprocess.Popen]:
    command = [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
               "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
               "-display", "sdl" if qmp_port is not None else "none", "-vga", "std",
               "-monitor", "none", "-serial", f"file:{serial}", "-nic", "none",
               "-no-reboot", "-snapshot", "-device",
               "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive",
               f"format=raw,file={image},if=ide", "-fw_cfg",
               f"name=opt/org.protoos/application,file={specimen}"]
    if qmp_port is not None:
        command.extend(["-qmp", f"tcp:127.0.0.1:{qmp_port},server=on,wait=off"])
    return command, subprocess.Popen(command, cwd=ROOT, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE)


def run_interactive(qemu: str, image: Path, specimen: Path, out: Path,
                    timeout: float) -> dict:
    case = out / "interactive"
    case.mkdir(parents=True, exist_ok=True)
    serial = case / "serial.log"
    stdout_path = case / "qemu-stdout.log"
    stderr_path = case / "qemu-stderr.log"
    screenshots = out / "screenshots"
    screenshots.mkdir(parents=True, exist_ok=True)
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    command, proc = launch_qemu(qemu, image, specimen, serial, port)
    qmp_events: list[str] = []
    qmp_commands: list[dict] = []
    stdout_lines: list[bytes] = []
    stderr_lines: list[bytes] = []

    def drain(pipe, target):
        for line in iter(pipe.readline, b""):
            target.append(line)

    import threading
    out_thread = threading.Thread(target=drain, args=(proc.stdout, stdout_lines), daemon=True)
    err_thread = threading.Thread(target=drain, args=(proc.stderr, stderr_lines), daemon=True)
    out_thread.start()
    err_thread.start()
    qmp = None
    reader = None
    sent_waits: set[int] = set()
    screenshot_frames: set[int] = set()
    frame_snapshots: dict[int, Path] = {}
    started = time.monotonic()
    qmp_error = None
    timed_out = False
    try:
        deadline = time.monotonic() + 20
        while qmp is None and time.monotonic() < deadline:
            if proc.poll() is not None:
                raise RuntimeError("QEMU exited before QMP connected")
            try:
                qmp = socket.create_connection(("127.0.0.1", port), timeout=1)
            except OSError:
                time.sleep(0.05)
        require(qmp is not None, "QMP connection did not open")
        qmp.settimeout(10)
        reader = qmp.makefile("r", encoding="utf-8", newline="\n")
        greeting = json.loads(reader.readline())
        require("QMP" in greeting, "missing QMP greeting")
        qmp_send(qmp, reader, qmp_commands, 1, "qmp_capabilities")

        while time.monotonic() < started + timeout:
            text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
            for match in re.finditer(r"R7\|FRAME\|INDEX\|([0-9a-fA-F]{16})", text):
                frame = int(match.group(1), 16)
                if frame in (0, 4) and frame not in screenshot_frames:
                    target = screenshots / f"frame-{frame}.ppm"
                    command_line = f'screendump "{target.as_posix()}"'
                    response = qmp_send(qmp, reader, qmp_commands, 2 + frame,
                                        "human-monitor-command", {"command-line": command_line})
                    screenshot_frames.add(frame)
                    frame_snapshots[frame] = target
                    qmp_events.append(json.dumps({"frame": frame, "screenshot": str(target),
                                                  "qmp_return": response}, sort_keys=True))
            waits = [int(value, 16) for value in re.findall(
                r"R7\|INPUT\|WAIT\|([0-9a-fA-F]{16})", text)]
            for wait_index in waits:
                if wait_index in sent_waits:
                    continue
                if wait_index > len(KEYS):
                    raise RuntimeError(f"unexpected guest input wait #{wait_index}")
                key = KEYS[wait_index - 1]
                qmp_send(qmp, reader, qmp_commands, 100 + wait_index,
                         "human-monitor-command", {"command-line": f"sendkey {key}"})
                qmp_events.append(json.dumps({"wait": wait_index, "key": key}))
                sent_waits.add(wait_index)
            code = proc.poll()
            if code is not None:
                break
            time.sleep(0.02)
        else:
            timed_out = True
            proc.kill()
        code = proc.wait(timeout=5)
    except Exception as exc:
        qmp_error = str(exc)
        if proc.poll() is None:
            proc.kill()
        code = proc.wait(timeout=5)
    finally:
        if reader is not None:
            reader.close()
        if qmp is not None:
            qmp.close()
        out_thread.join(timeout=1)
        err_thread.join(timeout=1)
        stdout_path.write_bytes(b"".join(stdout_lines))
        stderr_path.write_bytes(b"".join(stderr_lines))
        (case / "qmp-events.jsonl").write_text("\n".join(qmp_events) + "\n", encoding="utf-8")
        (case / "qmp-commands.json").write_text(json.dumps(qmp_commands, indent=2) + "\n",
                                                   encoding="utf-8")
    transcript = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
    frames = []
    frame_records = re.findall(
        r"R7\|FRAME\|INDEX\|([0-9a-fA-F]{16})\s*\n"
        r"R7\|FRAME\|X_MIN\|([0-9a-fA-F]{16})\s*\n"
        r"R7\|FRAME\|X_MAX\|([0-9a-fA-F]{16})\s*\n"
        r"R7\|FRAME\|Y_MIN\|([0-9a-fA-F]{16})\s*\n"
        r"R7\|FRAME\|Y_MAX\|([0-9a-fA-F]{16})\s*\n"
        r"R7\|FRAME\|SPRITE_PIXELS\|([0-9a-fA-F]{16})\s*\n"
        r"R7\|FRAME\|VRAM_FNV1A64\|([0-9a-fA-F]{16})", transcript)
    for record in frame_records:
        frames.append({"index": int(record[0], 16), "x_min": int(record[1], 16),
                       "x_max": int(record[2], 16), "y_min": int(record[3], 16),
                       "y_max": int(record[4], 16), "sprite_pixels": int(record[5], 16),
                       "vram_fnv1a64": record[6].lower()})
    keys = [int(value, 16) for value in re.findall(
        r"R7\|INPUT\|KEY\|([0-9a-fA-F]{16})", transcript)]
    strict = (qmp_error is None and not timed_out and code == PASS_EXIT
              and len(sent_waits) == len(KEYS) and keys == [ord("d")] * 4 + [ord("s")] * 2 + [27]
              and len(frames) == len(KEYS)
              and [frame["index"] for frame in frames] == list(range(len(KEYS)))
              and [(frame["x_min"], frame["y_min"]) for frame in frames] == EXPECTED_POSITIONS
              and all(frame["sprite_pixels"] == 256 and frame["x_max"] - frame["x_min"] == 15
                      and frame["y_max"] - frame["y_min"] == 15 for frame in frames)
              and len({frame["vram_fnv1a64"] for frame in frames}) == len(frames)
              and transcript.count("R7|BIOS|MODE13|SELECTED|PASS") == 1
              and transcript.count("R7|DOS|ESCAPE_EXIT|PASS") == 1
              and transcript.count("R7|DOS|RETURNED_TO_PROTOOS|PASS") == 1
              and transcript.count("R7|RESOURCE|CLEAN|PASS") == 1
              and transcript.count("R7|SCENARIO|PASS") == 1)
    screenshots_meta = {}
    for frame_id, path in frame_snapshots.items():
        if path.exists():
            width, height, _pixels = ppm_image(path)
            screenshots_meta[str(frame_id)] = {"path": str(path), "sha256": sha(path),
                                               "dimensions": [width, height],
                                               "red_bounds": list(red_bounds(path))}
        else:
            strict = False
            screenshots_meta[str(frame_id)] = {"missing": True}
    if 0 not in frame_snapshots or 4 not in frame_snapshots:
        strict = False
    elif frame_snapshots[0].exists() and frame_snapshots[4].exists():
        first = red_bounds(frame_snapshots[0])
        moved = red_bounds(frame_snapshots[4])
        strict &= first[4] > 0 and moved[4] > 0 and first[:4] != moved[:4]
        strict &= moved[0] > first[0] and moved[1] > first[1]

    decoded_events = [json.loads(event) for event in qmp_events]
    result = {"schema": "protoos-r7-interactive-v1", "source_sha": source_sha(),
              "qemu_version": qemu_version(qemu), "command": command,
              "qemu_exit_code": code, "expected_exit_code": PASS_EXIT,
              "elapsed_seconds": round(time.monotonic() - started, 3),
              "timed_out": timed_out, "qmp_error": qmp_error,
              "keys_sent": [event["key"] for event in decoded_events if "key" in event],
              "guest_keys": keys, "frames": frames, "screenshots": screenshots_meta,
              "serial_path": str(serial), "serial_sha256": sha(serial) if serial.exists() else None,
              "serial_output": transcript, "pass": bool(strict)}
    (case / "result.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n",
                                       encoding="utf-8")
    if not strict:
        raise RuntimeError(f"R7 interactive validation failed; see {case / 'result.json'}")
    print("R7 interactive guest VGA + keyboard: PASS", flush=True)
    return result


def run_invalid_mode(qemu: str, image: Path, specimen: Path, out: Path,
                     timeout: float) -> dict:
    case = out / "unsupported-mode"
    case.mkdir(parents=True, exist_ok=True)
    serial = case / "serial.log"
    command, proc = launch_qemu(qemu, image, specimen, serial, None)
    try:
        code = proc.wait(timeout=timeout)
        timed_out = False
    except subprocess.TimeoutExpired:
        proc.kill()
        code = proc.wait(timeout=5)
        timed_out = True
    transcript = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
    passed = (not timed_out and code == FAIL_EXIT
              and transcript.count("R7|DOS|UNSUPPORTED_VIDEO_MODE|0000000000000012") == 1
              and transcript.count("R7|DOS|SUCCESS_MARKER|ABSENT") == 1
              and transcript.count("R7|RESOURCE|CLEAN|PASS") == 1
              and transcript.count("R7|SCENARIO|REJECT|PASS") == 1
              and "R7|BIOS|MODE13|SELECTED|PASS" not in transcript)
    result = {"schema": "protoos-r7-negative-v1", "source_sha": source_sha(),
              "qemu_version": qemu_version(qemu), "command": command,
              "qemu_exit_code": code, "expected_exit_code": FAIL_EXIT,
              "timed_out": timed_out,
              "serial_sha256": sha(serial) if serial.exists() else None,
              "serial_output": transcript, "pass": passed}
    (case / "result.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n",
                                       encoding="utf-8")
    if not passed:
        raise RuntimeError(f"R7 unsupported-mode test failed; see {case / 'result.json'}")
    print("R7 unsupported video mode: PASS (clean rejection)", flush=True)
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--timeout", type=float, default=60)
    parser.add_argument("--evidence-dir", type=Path,
                        default=Path(os.environ.get("LOCALAPPDATA", str(Path.home())))
                        / "ProtoOS/evidence/r7")
    args = parser.parse_args()
    if not 20 <= args.timeout <= 180:
        raise SystemExit("timeout must be between 20 and 180 seconds")
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    local = Path(os.environ.get("LOCALAPPDATA", str(Path.home())))
    nasm = shutil.which("nasm") or str(local / "ProtoOS/tools/nasm-2.16.01/nasm.exe")
    qemu = shutil.which("qemu-system-x86_64") or "C:/Program Files/qemu/qemu-system-x86_64.exe"
    require(Path(nasm).is_file(), f"NASM not found: {nasm}")
    require(Path(qemu).is_file(), f"QEMU not found: {qemu}")
    nasm_version = subprocess.check_output([nasm, "-v"], text=True).strip()
    qversion = qemu_version(qemu)
    require("2.16.01" in nasm_version and "11.1.0" in qversion,
            f"pinned tool mismatch: {nasm_version}; {qversion}")
    build_dir = args.evidence_dir / "assembly"
    build_dir.mkdir(exist_ok=True)
    for source, committed, name in ((GRAPHICS_ASM, GRAPHICS_COM, "graphics.com"),
                                     (INVALID_ASM, INVALID_COM, "invalid-mode.com")):
        assembled = build_dir / name
        result = subprocess.run([nasm, "-f", "bin", str(source), "-o", str(assembled)],
                                cwd=ROOT, capture_output=True, text=True, timeout=30)
        require(result.returncode == 0, f"NASM assembly failed: {result.stdout}{result.stderr}")
        require(assembled.read_bytes() == committed.read_bytes(),
                f"assembled output differs from committed fixture {committed.name}")
    (args.evidence_dir / "nasm-build.json").write_text(json.dumps({
        "nasm": nasm_version, "nasm_path": nasm,
        "graphics_sha256": sha(GRAPHICS_COM), "invalid_mode_sha256": sha(INVALID_COM),
        "source_sha": source_sha()}, indent=2) + "\n", encoding="utf-8")

    cache = Path(os.environ.get("R7_CACHE_DIR", local / "ProtoOS/cache/r7"))
    cache.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env.update({"PROTOOS_NATIVE_WINDOWS": "1", "RUSTUP_TOOLCHAIN": "nightly-2026-11-08",
                "RUST_MIN_STACK": str(8 * 1024 * 1024),
                "PROTOOS_M01_SOURCE_SHA": source_sha(),
                "M01_CACHE_DIR": str(cache / "kernel"),
                "CARGO_TARGET_DIR": str(cache / "cargo-target")})
    run_logged([sys.executable, str(ROOT / "kernel/scripts/build.py"), "--mode", "r7"],
               args.evidence_dir / "build.log", env)
    image = cache / "kernel/artifacts/m01-bios.img"
    require(image.is_file() and image.stat().st_size > 0, "R7 boot image missing")
    interactive = run_interactive(qemu, image, GRAPHICS_COM, args.evidence_dir, args.timeout)
    invalid = run_invalid_mode(qemu, image, INVALID_COM, args.evidence_dir, args.timeout)
    env_record = {"source_sha": source_sha(), "host": subprocess.check_output(["cmd", "/c", "ver"], text=True).strip(),
                  "rustc": subprocess.check_output(["rustc", "--version", "--verbose"], text=True, env=env).strip(),
                  "cargo": subprocess.check_output(["cargo", "--version"], text=True, env=env).strip(),
                  "nasm": nasm_version, "nasm_sha256": sha(Path(nasm)),
                  "qemu": qversion, "qemu_sha256": sha(Path(qemu)),
                  "image_sha256": sha(image), "graphics_com_sha256": sha(GRAPHICS_COM),
                  "invalid_com_sha256": sha(INVALID_COM), "pass": interactive["pass"] and invalid["pass"]}
    (args.evidence_dir / "environment.json").write_text(json.dumps(env_record, indent=2) + "\n",
                                                         encoding="utf-8")
    suite = {"schema": "protoos-r7-suite-v1", "source_sha": source_sha(),
             "interactive": interactive, "unsupported_mode": invalid,
             "pass": env_record["pass"], "created_utc": datetime.now(timezone.utc).isoformat()}
    (args.evidence_dir / "suite-result.json").write_text(json.dumps(suite, indent=2, sort_keys=True) + "\n",
                                                         encoding="utf-8")
    if not suite["pass"]:
        return 1
    print("R7 suite: PASS", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
