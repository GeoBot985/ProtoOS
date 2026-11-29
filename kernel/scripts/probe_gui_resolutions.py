#!/usr/bin/env python3
"""Probe actual bootloader-selected GUI modes with bounded native QEMU boots."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import time


MODES = ((800, 600), (1024, 768), (1280, 720), (1920, 1080), (2560, 1440))
READY = "GUI|DESKTOP|READY|PASS"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def qmp_line(sock: socket.socket, buffered: bytes = b"") -> tuple[dict, bytes]:
    while b"\n" not in buffered:
        part = sock.recv(65536)
        if not part:
            raise RuntimeError("QMP socket closed before a complete response")
        buffered += part
    line, buffered = buffered.split(b"\n", 1)
    return json.loads(line), buffered


def qmp_execute(sock: socket.socket, buffered: bytes, command: str, request_id: int,
                arguments: dict | None = None) -> bytes:
    request: dict[str, object] = {"execute": command, "id": request_id}
    if arguments:
        request["arguments"] = arguments
    sock.sendall(json.dumps(request).encode() + b"\r\n")
    while True:
        response, buffered = qmp_line(sock, buffered)
        if response.get("id") == request_id:
            if "error" in response:
                raise RuntimeError(f"QMP {command} failed: {response['error']}")
            return buffered


def ppm_dimensions(path: Path) -> tuple[int, int]:
    match = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", path.read_bytes())
    if not match:
        raise RuntimeError("QEMU screenshot is not a P6/255 PPM")
    return int(match.group(1)), int(match.group(2))


def run_mode(qemu: str, image: Path, out: Path, width: int, height: int,
             timeout: float) -> dict:
    name = f"{width}x{height}"
    serial = out / f"{name}.serial.log"
    stdout = out / f"{name}.qemu-stdout.log"
    stderr = out / f"{name}.qemu-stderr.log"
    screenshot = out / f"{name}.ppm"
    for path in (serial, stdout, stderr, screenshot):
        path.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(prefix="protoos-qmp-"):
        # Reserve an ephemeral loopback port before launching QEMU.
        with socket.socket() as reservation:
            reservation.bind(("127.0.0.1", 0))
            port = reservation.getsockname()[1]
        command = [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
                   "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M",
                   "-display", "none", "-device", f"VGA,xres={width},yres={height}",
                   "-monitor", "none", "-qmp", f"tcp:127.0.0.1:{port},server=on,wait=off",
                   "-serial", f"file:{serial}", "-nic", "none", "-no-reboot", "-snapshot",
                   "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
                   "-drive", f"format=raw,file={image},if=ide"]
        out_stream = stdout.open("wb")
        err_stream = stderr.open("wb")
        process = subprocess.Popen(command, stdout=out_stream, stderr=err_stream)
        sock: socket.socket | None = None
        try:
            deadline = time.monotonic() + timeout
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    raise RuntimeError(f"QEMU exited before GUI ready with status {process.returncode}")
                text = serial.read_text(encoding="utf-8", errors="replace") if serial.exists() else ""
                if READY in text:
                    break
                time.sleep(0.05)
            else:
                raise TimeoutError(f"QEMU did not emit {READY} within {timeout}s")
            sock = socket.create_connection(("127.0.0.1", port), timeout=5)
            sock.settimeout(5)
            buffered = b""
            _, buffered = qmp_line(sock, buffered)  # QMP greeting.
            buffered = qmp_execute(sock, buffered, "qmp_capabilities", 1)
            buffered = qmp_execute(sock, buffered, "human-monitor-command", 2,
                                    {"command-line": f"screendump {screenshot}"})
            selected = ppm_dimensions(screenshot)
            text = serial.read_text(encoding="utf-8", errors="replace")
            serial_width = int(re.search(r"GUI\|DISPLAY\|WIDTH\|([0-9a-f]+)", text).group(1), 16)
            serial_height = int(re.search(r"GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)", text).group(1), 16)
            buffered = qmp_execute(sock, buffered, "quit", 3)
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
                raise TimeoutError("QEMU did not exit after QMP quit")
            return {"requested": [width, height], "selected_screenshot": list(selected),
                    "guest_reported": [serial_width, serial_height],
                    "matches_request": selected == (width, height) == (serial_width, serial_height),
                    "qemu_exit_status": process.returncode, "timed_out": False,
                    "serial_sha256": sha256(serial), "screenshot_sha256": sha256(screenshot),
                    "screenshot_bytes": screenshot.stat().st_size, "command": command}
        finally:
            if sock is not None:
                sock.close()
            if process.poll() is None:
                process.kill()
                process.wait()
            out_stream.close()
            err_stream.close()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--qemu", required=True)
    parser.add_argument("--image", required=True, type=Path)
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--out-dir", required=True, type=Path)
    parser.add_argument("--timeout", type=float, default=30)
    parser.add_argument("--modes", nargs="*", default=[f"{w}x{h}" for w, h in MODES])
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.source_sha):
        parser.error("--source-sha must be a full lowercase Git SHA")
    args.out_dir.mkdir(parents=True, exist_ok=True)
    results = []
    for mode in args.modes:
        width, height = (int(value) for value in mode.lower().split("x", 1))
        try:
            results.append(run_mode(args.qemu, args.image, args.out_dir, width, height,
                                    args.timeout))
        except Exception as exc:  # Preserve a per-mode failure and continue the matrix.
            results.append({"requested": [width, height], "verdict": "FAIL",
                            "error": f"{type(exc).__name__}: {exc}"})
    qemu_version = subprocess.check_output([args.qemu, "--version"], text=True).splitlines()[0]
    result = {"schema": "protoos-gui-resolution-probe-v1", "source_sha": args.source_sha,
              "qemu_version": qemu_version, "image_sha256": sha256(args.image),
              "image_bytes": args.image.stat().st_size, "modes": results,
              "verdict": "PASS" if all(item.get("matches_request") for item in results) else "PARTIAL"}
    result_path = args.out_dir / "resolution-probe.json"
    result_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    if result["verdict"] != "PASS":
        raise SystemExit(1)


if __name__ == "__main__":
    main()
