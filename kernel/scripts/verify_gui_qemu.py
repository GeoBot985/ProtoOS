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
EVIDENCE = Path(os.environ.get("GUI_EVIDENCE_DIR", ROOT / "docs/gui/evidence/gui-03"))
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


def wait_serial_after(path: Path, marker: str, offset: int, process: subprocess.Popen,
                      timeout: float) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if len(text) > offset and marker in text[offset:]:
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before new marker {marker!r} with status {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for new serial marker {marker!r}")


def serial_offset(path: Path) -> int:
    # Use decoded character offsets because wait_serial_after searches the
    # newline-normalized text returned by Path.read_text().
    return len(path.read_text(encoding="utf-8", errors="replace")) if path.exists() else 0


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


def qmp_events(sock: socket.socket, buffer: bytes, events: list[dict], request_id: int) -> bytes:
    _, buffer = qmp_execute(sock, buffer, "input-send-event", {"events": events}, request_id)
    return buffer


def mouse_relative(dx: int, dy: int) -> list[dict]:
    events = []
    if dx:
        events.append({"type": "rel", "data": {"axis": "x", "value": dx}})
    if dy:
        events.append({"type": "rel", "data": {"axis": "y", "value": dy}})
    return events


def mouse_move_chunks(dx: int, dy: int) -> list[list[dict]]:
    chunks = []
    while dx or dy:
        step_x = max(-80, min(80, dx))
        step_y = max(-80, min(80, dy))
        chunks.append(mouse_relative(step_x, step_y))
        dx -= step_x
        dy -= step_y
    return chunks


def mouse_button(down: bool) -> dict:
    return {"type": "btn", "data": {"button": "left", "down": down}}


def key_event(qcode: str, down: bool) -> dict:
    return {"type": "key", "data": {"key": {"type": "qcode", "data": qcode}, "down": down}}


def qmp_screendump(sock: socket.socket, buffer: bytes, path: Path, request_id: int) -> bytes:
    _, buffer = qmp_execute(sock, buffer, "human-monitor-command",
                            {"command-line": f"screendump {qemu_path_arg(path)}"}, request_id)
    if not path.is_file() or path.stat().st_size == 0:
        raise RuntimeError(f"QEMU did not create requested capture {path.name}")
    return buffer


def pixel_difference(left: bytes, right: bytes) -> int:
    if len(left) != len(right):
        return max(len(left), len(right))
    return sum(a != b for a, b in zip(left, right)) // 3


def pixel_at(pixels: bytes, width: int, x: int, y: int) -> tuple[int, int, int]:
    offset = (y * width + x) * 3
    return tuple(pixels[offset:offset + 3])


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


def app_signals(text: str) -> list[tuple[int, int, int, int]]:
    pattern = (r"GUI\|APP\|SIGNAL\|WINDOW\|([0-9a-f]{16})\r?\n"
               r"GUI\|APP\|SIGNAL\|APPLICATION\|([0-9a-f]{16})\r?\n"
               r"GUI\|APP\|SIGNAL\|CODE\|([0-9a-f]{16})\r?\n"
               r"GUI\|APP\|SIGNAL\|VALUE\|([0-9a-f]{16})\r?\n")
    return [tuple(int(value, 16) for value in match) for match in re.findall(pattern, text)]


def require_window_marker(text: str, event: str, window_id: int) -> None:
    if not re.search(rf"GUI\|WINDOW\|{re.escape(event)}\|0*{window_id:x}\r?\n", text, re.IGNORECASE):
        raise RuntimeError(f"expected {event} marker for window {window_id:#x}")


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


def qemu_gui(qemu: str, image: Path, serial: Path, evidence: Path,
             stdout: Path, stderr: Path, timeout: float) -> dict:
    evidence.mkdir(parents=True, exist_ok=True)
    # A ready marker from a prior run must never satisfy this run's wait.
    for stale in (serial, stdout, stderr,
                  evidence / "gui-01-initial.ppm",
                  evidence / "gui-02-window-moved.ppm",
                  evidence / "gui-03-theme-changed.ppm",
                  evidence / "gui-04-calculator-closed.ppm"):
        stale.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0)); port = listener.getsockname()[1]
    command, proc = launch_gui(qemu, image, serial, stdout, stderr, port)
    sock: socket.socket | None = None
    try:
        text = wait_serial(serial, "GUI|INPUT|IRQ|READY|PASS", proc, timeout)
        sock = read_qmp(port)
        buffer = b""
        greeting, buffer = qmp_read_line(sock, buffer)
        if "QMP" not in greeting:
            raise RuntimeError(f"invalid QMP greeting: {greeting}")
        _, buffer = qmp_execute(sock, buffer, "qmp_capabilities", request_id=1)
        text = wait_serial(serial, "GUI|WORK|PROGRESS|0000000000000014", proc, timeout)
        for index, event_group in enumerate(mouse_move_chunks(8, 0), start=1000):
            buffer = qmp_events(sock, buffer, event_group, index)
        text = wait_serial(serial, "GUI|INPUT|MOUSE|PASS", proc, timeout)
        if "GUI|WORK|COOPERATIVE|COMPLETE|PASS" in text:
            raise RuntimeError("native mouse input was not handled while cooperative work remained active")
        text = wait_serial(serial, "GUI|WORK|PROGRESS|0000000000000028", proc, timeout)
        progress_marker = "GUI|WORK|PROGRESS|0000000000000014"
        mouse_marker = "GUI|INPUT|MOUSE|PASS"
        next_progress_marker = "GUI|WORK|PROGRESS|0000000000000028"
        if not progress_marker in text or not (text.index(progress_marker) < text.index(mouse_marker)
                                               < text.index(next_progress_marker)):
            raise RuntimeError("native input was not processed between cooperative progress chunks")
        if "GUI|WORK|COOPERATIVE|COMPLETE|PASS" in text:
            raise RuntimeError("cooperative task completed before the interleaved input check")
        cooperative_interleaving = {
            "progress_before_input": 20,
            "progress_after_input": 40,
            "mouse_irq_and_dispatch_before_completion": True,
        }
        text = wait_serial(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", proc, timeout)
        initial_ppm = evidence / "gui-01-initial.ppm"
        buffer = qmp_screendump(sock, buffer, initial_ppm, 2)
        width, height, pixels = parse_ppm(initial_ppm)
        sample_step = max(1, (width * height) // 65536)
        unique_sample = len({tuple(pixels[index * 3:index * 3 + 3])
                             for index in range(0, width * height, sample_step)})
        if width < 320 or height < 240 or unique_sample < 16:
            raise RuntimeError(f"framebuffer capture is blank/too small ({width}x{height}, sampled RGB colors={unique_sample})")
        required = ["M01|BOOT|PASS", "GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS",
                    "GUI|DESKTOP|READY|PASS", "GUI|INPUT|IRQ|READY|PASS"]
        counts = {marker: text.count(marker) for marker in required}
        if any(count != 1 for count in counts.values()):
            raise RuntimeError(f"native GUI serial marker counts invalid: {counts}")
        width_guest = marker_hex(text, "GUI|DISPLAY|WIDTH|")
        height_guest = marker_hex(text, "GUI|DISPLAY|HEIGHT|")
        stride = marker_hex(text, "GUI|DISPLAY|STRIDE_BYTES|")
        bpp = marker_hex(text, "GUI|DISPLAY|BYTES_PER_PIXEL|")
        if (width_guest, height_guest) != (width, height) or stride < width * bpp or bpp != 3:
            raise RuntimeError("guest framebuffer metadata does not match QEMU screenshot")

        # Settings is the topmost initial window. Drag its title from its center
        # with real PS/2 relative packets, then require the guest's WM marker and
        # a changed framebuffer rather than trusting QMP command acceptance.
        usable_height = height - 40
        title_x = (420 * width // 1024) + (360 * width // 1024) // 2
        title_y = (220 * usable_height // 728) + 10
        for event_group in mouse_move_chunks(title_x - width // 2 - 8, title_y - height // 2):
            buffer = qmp_events(sock, buffer, event_group, 3)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 4)
        for event_group in mouse_move_chunks(48, 36):
            buffer = qmp_events(sock, buffer, event_group, 5)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 6)
        text = wait_serial(serial, "GUI|WINDOW|MOVED|", proc, timeout)
        moved_ppm = evidence / "gui-02-window-moved.ppm"
        buffer = qmp_screendump(sock, buffer, moved_ppm, 7)
        moved_width, moved_height, moved_pixels = parse_ppm(moved_ppm)
        drag_difference = pixel_difference(pixels, moved_pixels)
        if (moved_width, moved_height) != (width, height) or drag_difference < 100:
            raise RuntimeError(f"window drag did not change the expected framebuffer ({drag_difference} pixels)")
        settings_x = 420 * width // 1024
        settings_y = 220 * usable_height // 728
        exposed = pixel_at(moved_pixels, width, settings_x + 50, settings_y + 10)
        expected_exposed = (245, 248, 250)  # Blue theme's Welcome content surface.
        if exposed != expected_exposed:
            raise RuntimeError(f"drag did not repaint the exposed lower window: {exposed} != {expected_exposed}")

        # Tab + Enter activates the focused Settings theme control.
        buffer = qmp_events(sock, buffer, [key_event("tab", True)], 8)
        buffer = qmp_events(sock, buffer, [key_event("tab", False)], 9)
        buffer = qmp_events(sock, buffer, [key_event("ret", True)], 10)
        buffer = qmp_events(sock, buffer, [key_event("ret", False)], 11)
        text = wait_serial(serial, "GUI|THEME|CHANGED|", proc, timeout)
        theme_ppm = evidence / "gui-03-theme-changed.ppm"
        buffer = qmp_screendump(sock, buffer, theme_ppm, 12)
        _, _, theme_pixels = parse_ppm(theme_ppm)
        theme_difference = pixel_difference(moved_pixels, theme_pixels)
        if theme_difference < 100:
            raise RuntimeError(f"theme input did not change the framebuffer ({theme_difference} pixels)")

        # Open the registered Counter application and click its native common
        # widget. The serial value proves model dispatch, not merely QMP input.
        sx, sy = 54, height - 20
        for event_group in mouse_move_chunks(sx - title_x - 48, sy - title_y - 36):
            buffer = qmp_events(sock, buffer, event_group, 13)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 14)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 15)
        text = wait_serial(serial, "GUI|START_MENU|OPEN|PASS", proc, timeout)
        menu_y = height - 40 - 194
        counter_y = menu_y + 6 + 5 * 30 + 14
        for event_group in mouse_move_chunks(54 - sx, counter_y - sy):
            buffer = qmp_events(sock, buffer, event_group, 16)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 17)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 18)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000100", proc, timeout)
        counter_x = 138 + 2 + 10 + 90 + 26
        counter_button_y = 118 + 2 + 34 + 2 + 10 + 152 + 15
        for event_group in mouse_move_chunks(counter_x - 54, counter_button_y - counter_y):
            buffer = qmp_events(sock, buffer, event_group, 19)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 20)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 21)
        text = wait_serial(serial, "GUI|APP|COUNTER|VALUE|0000000000000001", proc, timeout)
        counter_acceptance = {"opened": True, "value": 1,
                              "serial_marker": "GUI|APP|COUNTER|VALUE|0000000000000001",
                              "window_id": "0x100"}

        # A second Counter must get a distinct runtime/window identity and state.
        start2_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(sx - counter_x, sy - counter_button_y):
            buffer = qmp_events(sock, buffer, event_group, 22)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 23)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 24)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", start2_offset, proc, timeout)
        menu_y = height - 40 - 194
        counter_y = menu_y + 6 + 5 * 30 + 14
        for event_group in mouse_move_chunks(54 - sx, counter_y - sy):
            buffer = qmp_events(sock, buffer, event_group, 25)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 26)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 27)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000101", proc, timeout)
        second_counter_x = 162 + 2 + 10 + 90 + 26
        second_counter_y = 142 + 2 + 34 + 2 + 10 + 152 + 15
        second_click_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(second_counter_x - 54, second_counter_y - counter_y):
            buffer = qmp_events(sock, buffer, event_group, 28)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 29)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 30)
        text = wait_serial_after(serial, "GUI|APP|COUNTER|VALUE|0000000000000001",
                                 second_click_offset, proc, timeout)
        signals = app_signals(text)
        expected_initial_signals = [(0x100, 6, 2, 1), (0x101, 6, 2, 1)]
        if signals != expected_initial_signals:
            raise RuntimeError(f"Counter state was not isolated per window: {signals}")

        # Focus the first taskbar entry, increment it, and observe its value 2.
        first_taskbar_x = 112 + 2 * 116 + 56
        taskbar_y = height - 20
        for event_group in mouse_move_chunks(first_taskbar_x - second_counter_x, taskbar_y - second_counter_y):
            buffer = qmp_events(sock, buffer, event_group, 31)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 32)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 33)
        first_counter_x = 138 + 2 + 10 + 90 + 26
        first_counter_y = 118 + 2 + 34 + 2 + 10 + 152 + 15
        first_increment_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(first_counter_x - first_taskbar_x, first_counter_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 34)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 35)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 36)
        text = wait_serial_after(serial, "GUI|APP|COUNTER|VALUE|0000000000000002",
                                 first_increment_offset, proc, timeout)
        signals = app_signals(text)
        expected_signals = [(0x100, 6, 2, 1), (0x101, 6, 2, 1), (0x100, 6, 2, 2)]
        if signals != expected_signals:
            raise RuntimeError(f"focus did not route Counter input to the selected instance: {signals}")

        # Move, minimize and restore the second Counter using guest input.
        second_taskbar_x = 112 + 3 * 116 + 56
        for event_group in mouse_move_chunks(second_taskbar_x - first_counter_x, taskbar_y - first_counter_y):
            buffer = qmp_events(sock, buffer, event_group, 37)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 38)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 39)
        drag_x, drag_y = 210, 153
        for event_group in mouse_move_chunks(drag_x - second_taskbar_x, drag_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 40)
        move_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 41)
        for event_group in mouse_move_chunks(25, 15):
            buffer = qmp_events(sock, buffer, event_group, 42)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 43)
        text = wait_serial_after(serial, "GUI|WINDOW|MOVED|", move_offset, proc, timeout)
        require_window_marker(text, "MOVED", 0x101)
        second_window_x, second_window_y = 187, 157
        second_minimize_x = second_window_x + min(380, width - 32) - 59
        second_minimize_y = second_window_y + 13
        for event_group in mouse_move_chunks(second_minimize_x - (drag_x + 25), second_minimize_y - (drag_y + 15)):
            buffer = qmp_events(sock, buffer, event_group, 44)
        minimize_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 45)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 46)
        text = wait_serial_after(serial, "GUI|WINDOW|MINIMIZED|", minimize_offset, proc, timeout)
        require_window_marker(text, "MINIMIZED", 0x101)
        for event_group in mouse_move_chunks(second_taskbar_x - second_minimize_x, taskbar_y - second_minimize_y):
            buffer = qmp_events(sock, buffer, event_group, 47)
        restore_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 48)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 49)
        text = wait_serial_after(serial, "GUI|WINDOW|RESTORED|", restore_offset, proc, timeout)
        require_window_marker(text, "RESTORED", 0x101)

        # Close only the first Counter, then increment the surviving instance.
        for event_group in mouse_move_chunks(first_taskbar_x - second_taskbar_x, taskbar_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 50)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 51)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 52)
        first_close_x = 138 + min(380, width - 32) - 15
        first_close_y = 118 + 13
        for event_group in mouse_move_chunks(first_close_x - first_taskbar_x, first_close_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 53)
        close_counter_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 54)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 55)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", close_counter_offset, proc, timeout)
        require_window_marker(text, "CLOSED", 0x100)
        surviving_counter_x = second_window_x + 126
        surviving_counter_y = second_window_y + 203
        surviving_increment_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(surviving_counter_x - first_close_x, surviving_counter_y - first_close_y):
            buffer = qmp_events(sock, buffer, event_group, 56)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 57)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 58)
        text = wait_serial_after(serial, "GUI|APP|COUNTER|VALUE|0000000000000002",
                                 surviving_increment_offset, proc, timeout)
        signals = app_signals(text)
        expected_signals.append((0x101, 6, 2, 2))
        if signals != expected_signals:
            raise RuntimeError(f"closing one Counter affected the surviving instance: {signals}")
        counter_acceptance = {"instances": 2, "signals": signals,
                              "closed_window": "0x100", "surviving_window": "0x101",
                              "move_minimize_restore": True, "sibling_continued": True}

        # Open Start then Calculator using a second physical pointer click.
        start3_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(sx - surviving_counter_x, sy - surviving_counter_y):
            buffer = qmp_events(sock, buffer, event_group, 22)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 23)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 24)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", start3_offset, proc, timeout)
        menu_y = height - 40 - 194
        menu_calc_y = menu_y + 6 + 30 + 14
        for event_group in mouse_move_chunks(0, menu_calc_y - sy):
            buffer = qmp_events(sock, buffer, event_group, 25)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 26)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 27)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000102", proc, timeout)
        if not re.search(r"GUI\|APP\|OPENED\|0*102\r?\n", text):
            raise RuntimeError("Start menu did not open the Calculator window")
        if signals != expected_signals:
            raise RuntimeError(f"native Counter instances did not retain independent values: {signals}")
        if "GUI|INPUT|KEYBOARD|PASS" not in text or "GUI|INPUT|MOUSE|PASS" not in text:
            raise RuntimeError("native keyboard and mouse IRQs were not both observed")
        if "GUI|EVENT|DISPATCHED|PASS" not in text:
            raise RuntimeError("native event dispatcher did not process decoded input")

        # Minimize Calculator, restore it from its taskbar button, then close it.
        # These checks prove the taskbar and lifecycle actions change WM state.
        calc_x = 90 + 3 * 24
        calc_window_y = 70 + 3 * 24
        calc_minimize_x = calc_x + min(380, width - 32) - 59
        calc_minimize_y = calc_window_y + 13
        for event_group in mouse_move_chunks(calc_minimize_x - sx, calc_minimize_y - menu_calc_y):
            buffer = qmp_events(sock, buffer, event_group, 20)
        calc_minimize_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 21)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 22)
        text = wait_serial_after(serial, "GUI|WINDOW|MINIMIZED|", calc_minimize_offset, proc, timeout)
        require_window_marker(text, "MINIMIZED", 0x102)
        # The first Counter was closed, so the newly launched Calculator reused
        # its window-manager slot: shell windows occupy 0/1, Calculator slot 2.
        taskbar_x = 112 + 2 * 116 + 56
        taskbar_y = height - 20
        for event_group in mouse_move_chunks(taskbar_x - calc_minimize_x, taskbar_y - calc_minimize_y):
            buffer = qmp_events(sock, buffer, event_group, 23)
        calc_restore_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 24)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 25)
        text = wait_serial_after(serial, "GUI|WINDOW|RESTORED|", calc_restore_offset, proc, timeout)
        require_window_marker(text, "RESTORED", 0x102)

        calc_close_x = calc_x + min(380, width - 32) - 15
        calc_close_y = calc_window_y + 13
        for event_group in mouse_move_chunks(calc_close_x - taskbar_x, calc_close_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 26)
        calc_close_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 27)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 28)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", calc_close_offset, proc, timeout)
        require_window_marker(text, "CLOSED", 0x102)
        text = wait_serial(serial, "GUI|METRIC|FINAL_PIXELS_WRITTEN|", proc, timeout)
        final_paints = {
            "full_screen": marker_hex(text, "GUI|METRIC|FINAL_FULL_SCREEN_REPAINTS|"),
            "damage": marker_hex(text, "GUI|METRIC|FINAL_DAMAGE_REPAINTS|"),
            "idle_compose_calls": marker_hex(text, "GUI|METRIC|FINAL_IDLE_COMPOSE_CALLS|"),
            "pixels_written": marker_hex(text, "GUI|METRIC|FINAL_PIXELS_WRITTEN|"),
        }
        queue_metrics = {
            "high_water": marker_hex(text, "GUI|METRIC|QUEUE_HIGH_WATER|"),
            "dropped": marker_hex(text, "GUI|METRIC|QUEUE_DROPPED|"),
            "events_processed": marker_hex(text, "GUI|METRIC|EVENTS_PROCESSED|"),
        }
        memory_metrics = {
            "desktop_state_bytes": marker_hex(text, "GUI|MEMORY|DESKTOP_STATE_BYTES|"),
            "irq_queue_bytes": marker_hex(text, "GUI|MEMORY|IRQ_QUEUE_BYTES|"),
        }
        if final_paints["full_screen"] != 2 or final_paints["damage"] == 0:
            raise RuntimeError(f"expected initial and theme full paints plus damage paints: {final_paints}")
        if queue_metrics["dropped"] != 0 or queue_metrics["events_processed"] == 0:
            raise RuntimeError(f"native input queue metrics are invalid: {queue_metrics}")

        final_ppm = evidence / "gui-04-calculator-closed.ppm"
        buffer = qmp_screendump(sock, buffer, final_ppm, 29)
        sock.sendall(b'{"execute":"quit","id":3}\r\n')
        sock.close(); sock = None
        try:
            code = proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            proc.kill(); proc.wait()
            raise TimeoutError("QEMU did not exit after QMP quit")
        if code != 0:
            raise RuntimeError(f"QEMU returned {code} after QMP quit")
        initial_ppm_sha256 = sha256(initial_ppm)
        initial_ppm_bytes = initial_ppm.stat().st_size
        screenshot_hashes = {}
        for ppm in (initial_ppm, moved_ppm, theme_ppm, final_ppm):
            png = ppm.with_suffix(".png")
            png_width, png_height, png_pixels = parse_ppm(ppm)
            write_png(png, png_width, png_height, png_pixels)
            screenshot_hashes[png.name] = sha256(png)
            ppm.unlink()
        return {"command": command, "qmp_quit_exit_code": code, "timed_out": False,
                "guest_framebuffer": {"width": width_guest, "height": height_guest,
                                      "stride_bytes": stride, "bytes_per_pixel": bpp},
                "qemu_capture": {"width": width, "height": height,
                                 "ppm_sha256": initial_ppm_sha256, "ppm_bytes": initial_ppm_bytes,
                                 "sampled_unique_rgb_colors": unique_sample},
                "interactions": {"drag_changed_pixels": drag_difference,
                                 "drag_exposed_pixel_rgb": exposed,
                                 "theme_changed_pixels": theme_difference,
                                 "counter": counter_acceptance,
                                 "final_paint_counts": final_paints,
                                 "cooperative_interleaving": cooperative_interleaving,
                                 "input_queue": queue_metrics,
                                 "memory": memory_metrics,
                                 "screenshots": screenshot_hashes,
                                 "closed_screenshot": final_ppm.with_suffix(".png").name},
                "final_screenshot": {"path": final_ppm.with_suffix(".png").name,
                                     "sha256": screenshot_hashes[final_ppm.with_suffix(".png").name]},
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
    gui = qemu_gui(qemu, Path(gui_build["artifact"]), EVIDENCE / "gui.serial.log", EVIDENCE,
                   EVIDENCE / "gui.qemu-stdout.log", EVIDENCE / "gui.qemu-stderr.log", args.timeout)
    screenshot = EVIDENCE / gui["final_screenshot"]["path"]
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
                "qmp_interaction_sequence": [
                    "Wait for GUI|INPUT|IRQ|READY|PASS, then wait for cooperative progress 20%.",
                    "Inject PS/2 mouse motion and require its IRQ/event marker between 20% and 40%, before task completion.",
                    "Move the PS/2 pointer to the initial Settings title bar, press left, drag by (48, 36), release.",
                    "Require GUI|WINDOW|MOVED|2 and compare the exposed Welcome-content pixel plus frame diff.",
                    "Send Tab and Enter key-down/key-up to switch the focused Settings theme.",
                    "Open Start, select Counter, click Increment, and require exactly one GUI|APP|COUNTER|VALUE|1 marker.",
                    "Click Start, select Calculator, and require GUI|APP|OPENED|3.",
                    "Minimize Calculator, restore it from its taskbar button, then close it; require matching guest markers.",
                    "Validate final damage/input/memory counters; quit QEMU through QMP.",
                ],
                "builds": ["python kernel/scripts/build.py --mode baseline",
                           "python kernel/scripts/build.py --mode gui"]}
    (EVIDENCE / "commands.json").write_text(json.dumps(commands, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
