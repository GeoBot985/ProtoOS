#!/usr/bin/env python3
"""Build and verify the isolated native framebuffer GUI mode and headless baseline."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import time
import zlib
import struct

from protoos_native_toolchain import (
    WINDOWS_NATIVE, qemu_path, qemu_path_arg, qemu_version, verify_qemu_version,
)
import run_qemu

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT.parent
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-gui"))
ARTIFACTS = CACHE / "artifacts"
EVIDENCE = Path(os.environ.get("GUI_EVIDENCE_DIR", CACHE / "evidence"))
TIMEOUT = 35
SUCCESS_EXIT = run_qemu.SUCCESS_EXIT


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def git_source_sha() -> str:
    result = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if subprocess.check_output(["git", "status", "--porcelain=v1"], cwd=REPO, text=True).strip():
        raise RuntimeError("verification requires a clean tracked/untracked worktree")
    return result


def run_build(mode: str, source_sha: str) -> dict:
    env = os.environ.copy()
    env["PROTOOS_M01_SOURCE_SHA"] = source_sha
    env["PROTOOS_NATIVE_WINDOWS"] = "1" if WINDOWS_NATIVE else env.get("PROTOOS_NATIVE_WINDOWS", "")
    env["M01_CACHE_DIR"] = str(CACHE)
    command = [sys.executable, str(ROOT / "scripts/build.py"), "--mode", mode]
    print("BUILD:", " ".join(command), flush=True)
    subprocess.run(command, cwd=REPO, env=env, check=True)
    result_path = ARTIFACTS / "build-result.json"
    result = json.loads(result_path.read_text(encoding="utf-8"))
    if result.get("source_sha") != source_sha or result.get("mode") != mode:
        raise RuntimeError(f"build record does not match {mode} at {source_sha}")
    return result


def wait_serial(path: Path, marker: str, process: subprocess.Popen, timeout: float) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if marker in text:
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before marker {marker!r} with status {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for serial marker {marker!r}")


def qmp_read_line(sock: socket.socket, buffer: bytes) -> tuple[dict, bytes]:
    while b"\n" not in buffer:
        chunk = sock.recv(65536)
        if not chunk:
            raise RuntimeError("QMP socket closed")
        buffer += chunk
    line, buffer = buffer.split(b"\n", 1)
    return json.loads(line), buffer


def qmp_execute(sock: socket.socket, buffer: bytes, command: str, arguments: dict | None = None,
                request_id: int = 1) -> tuple[dict, bytes]:
    payload: dict[str, object] = {"execute": command, "id": request_id}
    if arguments:
        payload["arguments"] = arguments
    sock.sendall(json.dumps(payload).encode("utf-8") + b"\r\n")
    while True:
        response, buffer = qmp_read_line(sock, buffer)
        if response.get("id") == request_id:
            if "error" in response:
                raise RuntimeError(f"QMP {command} failed: {response['error']}")
            return response, buffer


def launch_gui(qemu: str, image: Path, serial: Path, stdout: Path, stderr: Path,
               qmp_port: int) -> tuple[list[str], subprocess.Popen]:
    command = [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
               "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
               "-display", "none", "-vga", "std", "-monitor", "none",
               "-qmp", f"tcp:127.0.0.1:{qmp_port},server=on,wait=off",
               "-serial", f"file:{qemu_path_arg(serial)}", "-nic", "none", "-no-reboot", "-snapshot",
               "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
               "-drive", f"format=raw,file={qemu_path_arg(image)},if=ide"]
    out = stdout.open("wb")
    err = stderr.open("wb")
    proc = subprocess.Popen(command, cwd=REPO, stdout=out, stderr=err)
    proc._gui_log_streams = (out, err)  # close after QEMU exits
    return command, proc


def read_qmp(port: int, deadline_seconds: float = 15.0) -> socket.socket:
    deadline = time.monotonic() + deadline_seconds
    last_error: OSError | None = None
    while time.monotonic() < deadline:
        try:
            sock = socket.create_connection(("127.0.0.1", port), timeout=2)
            sock.settimeout(5)
            return sock
        except OSError as exc:
            last_error = exc
            time.sleep(0.05)
    raise RuntimeError(f"could not connect to QMP: {last_error}")


def parse_ppm(path: Path) -> tuple[int, int, bytes]:
    data = path.read_bytes()
    match = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", data)
    if not match:
        raise RuntimeError("QEMU screendump is not a P6/255 PPM")
    width, height = int(match.group(1)), int(match.group(2))
    pixels = data[match.end():]
    if width == 0 or height == 0 or len(pixels) != width * height * 3:
        raise RuntimeError("QEMU PPM dimensions/pixel length are inconsistent")
    return width, height, pixels


def write_png(path: Path, width: int, height: int, pixels: bytes) -> None:
    def chunk(kind: bytes, payload: bytes) -> bytes:
        crc = zlib.crc32(kind + payload) & 0xffffffff
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", crc)
    rows = b"".join(b"\0" + pixels[y * width * 3:(y + 1) * width * 3] for y in range(height))
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    path.write_bytes(png)


def marker_hex(text: str, name: str) -> int:
    matches = re.findall(rf"^{re.escape(name)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE)
    if len(matches) != 1:
        raise RuntimeError(f"expected one {name} marker, found {len(matches)}")
    return int(matches[0], 16)


def qemu_baseline(qemu: str, image: Path, serial: Path, stdout: Path, stderr: Path,
                  timeout: float) -> dict:
    command = run_qemu.qemu_command(image, serial)
    print("QEMU BASELINE:", " ".join(command), flush=True)
    with stdout.open("wb") as out, stderr.open("wb") as err:
        proc = subprocess.Popen(command, cwd=REPO, stdout=out, stderr=err)
        try:
            proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            proc.kill(); proc.wait()
            raise TimeoutError("headless baseline QEMU timed out")
    text = serial.read_text(encoding="utf-8", errors="replace")
    result = run_qemu.validate_output(text, proc.returncode, False)
    if not result.get("pass"):
        raise RuntimeError(f"headless baseline rejected: {result}")
    return {"command": command, "exit_code": proc.returncode, "timed_out": False,
            "serial_sha256": sha256(serial), "serial_bytes": len(text), "validation": result}


def qemu_gui(qemu: str, image: Path, serial: Path, ppm: Path,
             stdout: Path, stderr: Path, timeout: float) -> dict:
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0)); port = listener.getsockname()[1]
    command, proc = launch_gui(qemu, image, serial, stdout, stderr, port)
    sock: socket.socket | None = None
    try:
        text = wait_serial(serial, "GUI|DESKTOP|READY|PASS", proc, timeout)
        sock = read_qmp(port)
        buffer = b""
        greeting, buffer = qmp_read_line(sock, buffer)
        if "QMP" not in greeting:
            raise RuntimeError(f"invalid QMP greeting: {greeting}")
        _, buffer = qmp_execute(sock, buffer, "qmp_capabilities", request_id=1)
        _, buffer = qmp_execute(sock, buffer, "human-monitor-command",
                                {"command-line": f"screendump {qemu_path_arg(ppm)}"}, request_id=2)
        if not ppm.is_file() or ppm.stat().st_size == 0:
            raise RuntimeError("QEMU did not create the requested framebuffer capture")
        width, height, pixels = parse_ppm(ppm)
        unique_sample = len(set(pixels[::max(3, len(pixels) // 65536)]))
        if width < 320 or height < 240 or unique_sample < 16:
            raise RuntimeError(f"framebuffer capture is blank/too small ({width}x{height}, sample={unique_sample})")
        required = ["M01|BOOT|PASS", "GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS",
                    "GUI|DESKTOP|READY|PASS"]
        counts = {marker: text.count(marker) for marker in required}
        if any(count != 1 for count in counts.values()):
            raise RuntimeError(f"native GUI serial marker counts invalid: {counts}")
        width_guest = marker_hex(text, "GUI|DISPLAY|WIDTH|")
        height_guest = marker_hex(text, "GUI|DISPLAY|HEIGHT|")
        stride = marker_hex(text, "GUI|DISPLAY|STRIDE_BYTES|")
        bpp = marker_hex(text, "GUI|DISPLAY|BYTES_PER_PIXEL|")
        full = marker_hex(text, "GUI|RENDER|FULL_SCREEN_REPAINTS|")
        damage = marker_hex(text, "GUI|RENDER|DAMAGE_REPAINTS|")
        idle = marker_hex(text, "GUI|RENDER|IDLE_REPAINTS|")
        if (width_guest, height_guest) != (width, height) or stride < width * bpp or bpp != 3:
            raise RuntimeError("guest framebuffer metadata does not match QEMU screenshot")
        if (full, damage, idle) != (1, 0, 0):
            raise RuntimeError(f"unexpected native paint counts {(full, damage, idle)}")
        sock.sendall(b'{"execute":"quit","id":3}\r\n')
        sock.close(); sock = None
        try:
            code = proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            proc.kill(); proc.wait()
            raise TimeoutError("QEMU did not exit after QMP quit")
        if code != 0:
            raise RuntimeError(f"QEMU returned {code} after QMP quit")
        return {"command": command, "qmp_quit_exit_code": code, "timed_out": False,
                "guest_framebuffer": {"width": width_guest, "height": height_guest,
                                      "stride_bytes": stride, "bytes_per_pixel": bpp},
                "qemu_capture": {"width": width, "height": height,
                                 "ppm_sha256": sha256(ppm), "ppm_bytes": ppm.stat().st_size,
                                 "sampled_unique_channel_values": unique_sample},
                "paint_counts": {"full_screen": full, "damage": damage, "idle": idle},
                "marker_counts": counts, "serial_sha256": sha256(serial),
                "serial_bytes": len(text), "exit_is_host_qmp_quit": True}
    finally:
        if sock:
            sock.close()
        if proc.poll() is None:
            proc.kill(); proc.wait()
        streams = getattr(proc, "_gui_log_streams", ())
        for stream in streams:
            stream.close()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--timeout", type=float, default=TIMEOUT)
    args = parser.parse_args()
    if not WINDOWS_NATIVE:
        raise SystemExit("GUI QEMU verifier expects the existing native Windows/QEMU 11.1 path")
    source_sha = git_source_sha()
    qemu = qemu_path()
    observed_qemu = verify_qemu_version(qemu_version(qemu))
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    baseline_build = run_build("baseline", source_sha)
    baseline = qemu_baseline(qemu, Path(baseline_build["artifact"]), EVIDENCE / "headless.serial.log",
                             EVIDENCE / "headless.qemu-stdout.log", EVIDENCE / "headless.qemu-stderr.log",
                             args.timeout)
    gui_build = run_build("gui", source_sha)
    ppm_cache = CACHE / "gui-native.ppm"
    gui = qemu_gui(qemu, Path(gui_build["artifact"]), EVIDENCE / "gui.serial.log", ppm_cache,
                   EVIDENCE / "gui.qemu-stdout.log", EVIDENCE / "gui.qemu-stderr.log", args.timeout)
    width, height, pixels = parse_ppm(ppm_cache)
    screenshot = EVIDENCE / "gui-desktop.png"
    write_png(screenshot, width, height, pixels)
    result = {"schema": "protoos-gui-qemu-v1", "source_sha": source_sha,
              "qemu_version": observed_qemu,
              "environment": {"platform": sys.platform, "python": sys.version.split()[0],
                              "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()},
              "baseline_build": baseline_build, "baseline_qemu": baseline,
              "gui_build": gui_build, "gui_qemu": gui,
              "screenshot": {"path": screenshot.name, "sha256": sha256(screenshot),
                             "bytes": screenshot.stat().st_size},
              "verdict": "PASS"}
    result_path = EVIDENCE / "result.json"
    result_path.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    commands = {"source_sha": source_sha,
                "baseline_qemu": baseline["command"], "gui_qemu": gui["command"],
                "builds": ["python kernel/scripts/build.py --mode baseline",
                           "python kernel/scripts/build.py --mode gui"]}
    (EVIDENCE / "commands.json").write_text(json.dumps(commands, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
