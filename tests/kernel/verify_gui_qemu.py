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

sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import (
    WINDOWS_NATIVE, qemu_path, qemu_path_arg, qemu_version, verify_qemu_version,
)
import run_qemu

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-gui"))
ARTIFACTS = CACHE / "artifacts"
EVIDENCE = Path(os.environ.get("GUI_EVIDENCE_DIR", ROOT / "target/evidence/gui-03"))
TIMEOUT = 35
SUCCESS_EXIT = run_qemu.SUCCESS_EXIT
START_MENU_APPLICATION_COUNT = 12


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
    command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", mode]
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
        if serial_marker_line_ready(text, marker, offset):
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before new marker {marker!r} with status {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for new serial marker {marker!r}")


def serial_marker_line_ready(text: str, marker: str, offset: int) -> bool:
    """Wait for a complete serial line so a partial marker prefix cannot race validation."""
    tail = text[offset:]
    marker_start = tail.find(marker)
    if marker_start < 0:
        return False
    return "\n" in tail[marker_start + len(marker):]


def serial_marker_count_ready(text: str, marker: str, offset: int) -> int:
    tail = text[offset:]
    return sum(
        1
        for match in re.finditer(re.escape(marker), tail)
        if "\n" in tail[match.end():]
    )


def exact_marker_counts(text: str, required: list[str]) -> dict[str, int]:
    counts = {marker: text.count(marker) for marker in required}
    invalid = {marker: count for marker, count in counts.items() if count != 1}
    if invalid:
        raise RuntimeError(f"native GUI serial marker counts invalid: {counts}")
    return counts


def wait_marker_count_after(path: Path, marker: str, offset: int, count: int,
                            process: subprocess.Popen, timeout: float) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if serial_marker_count_ready(text, marker, offset) >= count:
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before {count} new {marker!r} markers with status {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {count} new {marker!r} markers")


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


def qmp_move_pointer(sock: socket.socket, buffer: bytes, origin: tuple[int, int],
                     target: tuple[int, int], request_id: int) -> bytes:
    dx, dy = target[0] - origin[0], target[1] - origin[1]
    for event_group in mouse_move_chunks(dx, dy):
        buffer = qmp_events(sock, buffer, event_group, request_id)
        request_id += 1
    return buffer


def qmp_click_at(sock: socket.socket, buffer: bytes, origin: tuple[int, int],
                 target: tuple[int, int], request_id: int, button: str = "left") -> bytes:
    buffer = qmp_move_pointer(sock, buffer, origin, target, request_id)
    request_id += len(mouse_move_chunks(target[0] - origin[0], target[1] - origin[1]))
    buffer = qmp_events(sock, buffer, [mouse_button(True, button)], request_id)
    return qmp_events(sock, buffer, [mouse_button(False, button)], request_id + 1)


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


def mouse_button(down: bool, button: str = "left") -> dict:
    if button not in {"left", "right", "middle"}:
        raise ValueError(f"unsupported QMP mouse button: {button}")
    return {"type": "btn", "data": {"button": button, "down": down}}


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


def pixel_region_difference(left: bytes, right: bytes, width: int,
                            region: tuple[int, int, int, int]) -> int:
    x, y, region_width, region_height = region
    changed = 0
    for row in range(y, y + region_height):
        start = (row * width + x) * 3
        end = (row * width + x + region_width) * 3
        changed += sum(a != b for a, b in zip(left[start:end], right[start:end]))
    return changed // 3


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


def last_marker_hex(text: str, name: str) -> int:
    matches = re.findall(rf"^{re.escape(name)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE)
    if not matches:
        raise RuntimeError(f"expected at least one {name} marker, found none")
    return int(matches[-1], 16)


def app_bounds_from_serial(text: str, window_id: int) -> tuple[int, int, int, int]:
    opened = re.search(rf"GUI\|APP\|OPENED\|0*{window_id:x}\r?\n", text, re.IGNORECASE)
    if not opened:
        raise RuntimeError(f"application-open marker for {window_id:#x} is missing")
    match = re.search(r"GUI\|APP\|BOUNDS\|([0-9a-fA-F]{16})\r?\n", text[opened.end():])
    if not match:
        raise RuntimeError(f"application bounds marker for {window_id:#x} is missing")
    packed = int(match.group(1), 16)
    return ((packed >> 48) & 0xffff, (packed >> 32) & 0xffff,
            (packed >> 16) & 0xffff, packed & 0xffff)


def start_menu_top(screen_height: int) -> int:
    return screen_height - 40 - (14 + START_MENU_APPLICATION_COUNT * 30)


def start_menu_item_center(screen_height: int, index: int) -> int:
    if not 0 <= index < START_MENU_APPLICATION_COUNT:
        raise ValueError(f"start menu item index out of range: {index}")
    return start_menu_top(screen_height) + 6 + index * 30 + 14


def calculator_control_point(window: tuple[int, int, int, int], code: int,
                              theme: str = "classic") -> tuple[int, int]:
    """Center point for a native Calculator control in the selected theme."""
    x, y, width, _ = window
    title_height = 30 if theme == "classic" else 34
    border = 2
    cell = min((width - border * 2 - 20) // 4, 70)
    left = x + border + (width - border * 2 - cell * 4) // 2
    layout = {
        7: (0, 0), 8: (0, 1), 9: (0, 2), 13: (0, 3),
        4: (1, 0), 5: (1, 1), 6: (1, 2), 12: (1, 3),
        1: (2, 0), 2: (2, 1), 3: (2, 2), 11: (2, 3),
        16: (3, 0), 0: (3, 1), 15: (3, 2), 10: (3, 3),
    }
    if code == 14:
        row, column, center_x_offset = 4, 0, (cell * 4 - 4) // 2
    else:
        row, column = layout[code]
        center_x_offset = column * (cell + 4) + (cell - 4) // 2
    top = y + title_height + border + 64
    return left + center_x_offset, top + row * 29 + 12


def counter_increment_bounds(window: tuple[int, int, int, int],
                             theme: str = "classic") -> tuple[int, int, int, int]:
    """Mirror CounterApplication::button_bounds for the selected GUI theme.

    Window geometry comes from the guest's AppOpened marker. The constants and
    grid placement match Theme::CLASSIC, CounterApplication::new, and
    Application::widget_bounds; a GUI host regression checks the same result.
    """
    x, y, width, height = window
    if theme == "classic":
        title_height, theme_spacing = 30, 8
    elif theme == "blue":
        title_height, theme_spacing = 34, 10
    else:
        raise ValueError(f"unsupported Counter theme: {theme}")
    border = 2
    content_x, content_y = x + border, y + title_height + border
    content_width, content_height = width - border * 2, height - title_height - border
    grid_x, grid_y = content_x + theme_spacing, content_y + theme_spacing
    grid_width = content_width - theme_spacing * 2
    grid_height = content_height - theme_spacing * 2
    columns, rows, grid_spacing = 4, 3, 4
    cell_width = (grid_width - grid_spacing * (columns - 1)) // columns
    cell_height = (grid_height - grid_spacing * (rows - 1)) // rows
    column, row = 1, 2
    return (grid_x + column * (cell_width + grid_spacing),
            grid_y + row * (cell_height + grid_spacing),
            min(52, cell_width), min(30, cell_height))


def wait_app_bounds(path: Path, window_id: int, process: subprocess.Popen,
                    timeout: float) -> tuple[int, int, int, int]:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        try:
            return app_bounds_from_serial(text, window_id)
        except RuntimeError:
            if process.poll() is not None:
                raise RuntimeError(f"QEMU exited before app bounds for {window_id:#x}")
            time.sleep(0.02)
    raise TimeoutError(f"timed out waiting for app bounds for {window_id:#x}")


def app_signals(text: str) -> list[tuple[int, int, int, int]]:
    pattern = (r"GUI\|APP\|SIGNAL\|WINDOW\|([0-9a-f]{16})\r?\n"
               r"GUI\|APP\|SIGNAL\|APPLICATION\|([0-9a-f]{16})\r?\n"
               r"GUI\|APP\|SIGNAL\|CODE\|([0-9a-f]{16})\r?\n"
               r"GUI\|APP\|SIGNAL\|VALUE\|([0-9a-f]{16})\r?\n")
    return [tuple(int(value, 16) for value in match) for match in re.findall(pattern, text)]


def wait_app_signal_count(path: Path, count: int, process: subprocess.Popen,
                          timeout: float) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if len(app_signals(text)) >= count:
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before {count} application signals with status {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {count} application signals")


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
                  evidence / "gui-07-final-desktop.ppm",
                  evidence / "gui-05-calculator-result.ppm",
                  evidence / "gui-06-editor-text.ppm",
                  evidence / "gui-08-editor-sibling.ppm",
                  evidence / "gui-09-final-desktop.ppm",
                  evidence / "gui-06-icons-selected.ppm",
                  evidence / "gui-06-icons-cleared.ppm",
                  evidence / "gui-06-confirmation.ppm",
                  evidence / "gui-06-about-dialog.ppm",
                  evidence / "gui-06-display-dialog.ppm"):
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
        additional_ppms: list[Path] = []
        buffer = qmp_screendump(sock, buffer, initial_ppm, 2)
        width, height, pixels = parse_ppm(initial_ppm)
        sample_step = max(1, (width * height) // 65536)
        unique_sample = len({tuple(pixels[index * 3:index * 3 + 3])
                             for index in range(0, width * height, sample_step)})
        if width < 320 or height < 240 or unique_sample < 16:
            raise RuntimeError(f"framebuffer capture is blank/too small ({width}x{height}, sampled RGB colors={unique_sample})")
        required = ["M01|BOOT|PASS", "M01|BOOT|SERIAL_OK",
                    "GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS",
                    "GUI|DESKTOP|READY|PASS", "GUI|INPUT|IRQ|READY|PASS"]
        counts = exact_marker_counts(text, required)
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
        expected_exposed = (250, 252, 255)  # Blue theme's Welcome content surface.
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
        start_menu_ppm = evidence / "gui-02-start-menu.ppm"
        buffer = qmp_screendump(sock, buffer, start_menu_ppm, 151)
        additional_ppms.append(start_menu_ppm)
        counter_y = start_menu_item_center(height, 5)
        for event_group in mouse_move_chunks(54 - sx, counter_y - sy):
            buffer = qmp_events(sock, buffer, event_group, 16)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 17)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 18)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000100", proc, timeout)
        counter1_bounds = wait_app_bounds(serial, 0x100, proc, timeout)
        counter_button = counter_increment_bounds(counter1_bounds)
        counter_x = counter_button[0] + counter_button[2] // 2
        counter_button_y = counter_button[1] + counter_button[3] // 2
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
        counter_y = start_menu_item_center(height, 5)
        for event_group in mouse_move_chunks(54 - sx, counter_y - sy):
            buffer = qmp_events(sock, buffer, event_group, 25)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 26)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 27)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000101", proc, timeout)
        counter2_bounds = wait_app_bounds(serial, 0x101, proc, timeout)
        second_counter_button = counter_increment_bounds(counter2_bounds)
        second_counter_x = second_counter_button[0] + second_counter_button[2] // 2
        second_counter_y = second_counter_button[1] + second_counter_button[3] // 2
        second_click_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(second_counter_x - 54, second_counter_y - counter_y):
            buffer = qmp_events(sock, buffer, event_group, 28)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 29)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 30)
        text = wait_app_signal_count(serial, 2, proc, timeout)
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
        first_counter_button = counter_increment_bounds(counter1_bounds, "classic")
        first_counter_x = first_counter_button[0] + first_counter_button[2] // 2
        first_counter_y = first_counter_button[1] + first_counter_button[3] // 2
        first_increment_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(first_counter_x - first_taskbar_x, first_counter_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 34)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 35)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 36)
        text = wait_app_signal_count(serial, 3, proc, timeout)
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
        drag_x, drag_y = counter2_bounds[0] + 80, counter2_bounds[1] + 12
        for event_group in mouse_move_chunks(drag_x - second_taskbar_x, drag_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 40)
        move_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 41)
        for event_group in mouse_move_chunks(25, 15):
            buffer = qmp_events(sock, buffer, event_group, 42)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 43)
        text = wait_serial_after(serial, "GUI|WINDOW|MOVED|", move_offset, proc, timeout)
        require_window_marker(text, "MOVED", 0x101)
        second_window_x, second_window_y = counter2_bounds[0] + 25, counter2_bounds[1] + 15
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
        first_close_x = counter1_bounds[0] + counter1_bounds[2] - 15
        first_close_y = counter1_bounds[1] + 13
        for event_group in mouse_move_chunks(first_close_x - first_taskbar_x, first_close_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 53)
        close_counter_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 54)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 55)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", close_counter_offset, proc, timeout)
        require_window_marker(text, "CLOSED", 0x100)
        surviving_button = counter_increment_bounds(counter2_bounds, "classic")
        surviving_counter_x = surviving_button[0] + surviving_button[2] // 2
        surviving_counter_y = surviving_button[1] + surviving_button[3] // 2
        surviving_increment_offset = serial_offset(serial)
        for event_group in mouse_move_chunks(surviving_counter_x - first_close_x, surviving_counter_y - first_close_y):
            buffer = qmp_events(sock, buffer, event_group, 56)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 57)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 58)
        text = wait_app_signal_count(serial, 4, proc, timeout)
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
        menu_calc_y = start_menu_item_center(height, 1)
        for event_group in mouse_move_chunks(0, menu_calc_y - sy):
            buffer = qmp_events(sock, buffer, event_group, 25)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 26)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 27)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000102", proc, timeout)
        if not re.search(r"GUI\|APP\|OPENED\|0*102\r?\n", text):
            raise RuntimeError("Start menu did not open the Calculator window")
        if signals != expected_signals:
            raise RuntimeError(f"native Counter instances did not retain independent values: {signals}")

        # Launch an independent second Calculator, edit its state, then focus
        # the first instance and exercise 5 + 7 = 12 with guest mouse input.
        start4_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (54, menu_calc_y), (sx, sy), 100)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", start4_offset, proc, timeout)
        calculator_menu_y = start_menu_item_center(height, 1)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, calculator_menu_y), 110)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000103", proc, timeout)
        calculator2_bounds = wait_app_bounds(serial, 0x103, proc, timeout)
        second_calc_first_digit = calculator_control_point(calculator2_bounds, 1)
        signal_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (54, calculator_menu_y), second_calc_first_digit, 120)
        text = wait_app_signal_count(serial, len(expected_signals) + 1, proc, timeout)
        signals = app_signals(text)
        if signals != expected_signals + [(0x103, 3, 1, 1)]:
            raise RuntimeError(f"second Calculator did not start with independent state: {signals}")

        calculator1_bounds = wait_app_bounds(serial, 0x102, proc, timeout)
        calc1_taskbar = (112 + 2 * 116 + 56, height - 20)
        calc1_digit5 = calculator_control_point(calculator1_bounds, 5)
        buffer = qmp_click_at(sock, buffer, second_calc_first_digit, calc1_taskbar, 130)
        signal_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, calc1_taskbar, calc1_digit5, 140)
        calc1_add = calculator_control_point(calculator1_bounds, 10)
        buffer = qmp_click_at(sock, buffer, calc1_digit5, calc1_add, 150)
        calc1_digit7 = calculator_control_point(calculator1_bounds, 7)
        buffer = qmp_click_at(sock, buffer, calc1_add, calc1_digit7, 160)
        calc1_equals = calculator_control_point(calculator1_bounds, 14)
        buffer = qmp_click_at(sock, buffer, calc1_digit7, calc1_equals, 170)
        text = wait_app_signal_count(serial, 9, proc, timeout)
        signals = app_signals(text)
        calculator_expected = [
            (0x103, 3, 1, 1), (0x102, 3, 5, 5), (0x102, 3, 10, 5),
            (0x102, 3, 7, 7), (0x102, 3, 14, 12),
        ]
        if signals != expected_signals + calculator_expected:
            raise RuntimeError(f"Calculator arithmetic/focus isolation failed: {signals}")
        calculator_ppm = evidence / "gui-05-calculator-result.ppm"
        buffer = qmp_screendump(sock, buffer, calculator_ppm, 180)
        _, _, calculator_pixels = parse_ppm(calculator_ppm)
        calculator_visual_difference = pixel_difference(theme_pixels, calculator_pixels)
        if calculator_visual_difference < 100:
            raise RuntimeError("Calculator result did not change the rendered framebuffer")
        additional_ppms.append(calculator_ppm)

        # Leave a pending 8 + operation in Calculator 1. Its later close
        # must destroy that instance without damaging Calculator 2.
        calc1_digit8 = calculator_control_point(calculator1_bounds, 8)
        buffer = qmp_click_at(sock, buffer, calc1_equals, calc1_digit8, 190)
        buffer = qmp_click_at(sock, buffer, calc1_digit8, calc1_add, 200)
        text = wait_app_signal_count(serial, 11, proc, timeout)
        signals = app_signals(text)
        if signals[-2:] != [(0x102, 3, 8, 8), (0x102, 3, 10, 8)]:
            raise RuntimeError(f"Calculator pending operation was not established before close: {signals[-2:]}")
        calculator_expected.extend([(0x102, 3, 8, 8), (0x102, 3, 10, 8)])
        if "GUI|INPUT|KEYBOARD|PASS" not in text or "GUI|INPUT|MOUSE|PASS" not in text:
            raise RuntimeError("native keyboard and mouse IRQs were not both observed")
        if "GUI|EVENT|DISPATCHED|PASS" not in text:
            raise RuntimeError("native event dispatcher did not process decoded input")

        # Minimize Calculator, restore it from its taskbar button, then close it.
        # These checks prove the taskbar and lifecycle actions change WM state.
        calc_x, calc_window_y, calc_width, _ = calculator1_bounds
        calc_minimize_x = calc_x + calc_width - 59
        calc_minimize_y = calc_window_y + 13
        for event_group in mouse_move_chunks(calc_minimize_x - calc1_add[0], calc_minimize_y - calc1_add[1]):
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

        calc_close_x = calc_x + calc_width - 15
        calc_close_y = calc_window_y + 13
        for event_group in mouse_move_chunks(calc_close_x - taskbar_x, calc_close_y - taskbar_y):
            buffer = qmp_events(sock, buffer, event_group, 26)
        calc_close_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 27)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 28)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", calc_close_offset, proc, timeout)
        require_window_marker(text, "CLOSED", 0x102)

        # The surviving Calculator retained value 1 after its sibling was
        # closed with a pending 8 + operation. Appending 2 must therefore
        # yield 12, not inherit or complete the closed instance's arithmetic.
        calc2_taskbar = (112 + 4 * 116 + 56, taskbar_y)
        calc2_digit2 = calculator_control_point(calculator2_bounds, 2)
        buffer = qmp_click_at(sock, buffer, (calc_close_x, calc_close_y), calc2_taskbar, 300)
        calculator_continuation_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, calc2_taskbar, calc2_digit2, 310)
        text = wait_app_signal_count(serial, 12, proc, timeout)
        signals = app_signals(text)
        calculator_expected.append((0x103, 3, 2, 12))
        if signals != expected_signals + calculator_expected:
            raise RuntimeError(f"closing pending Calculator affected its sibling: {signals}")
        calculator_acceptance = {
            "independent_instances": True,
            "first_expression": "5 + 7 = 12",
            "closed_pending_expression": "8 +",
            "surviving_value_after_append_2": 12,
            "signals": calculator_expected,
            "visual_difference_pixels": calculator_visual_difference,
        }

        # Open two independent Editors. Verify ASCII input, backspace, focus
        # routing, and that a Calculator receives but ignores editor text.
        start5_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, calc2_digit2, (sx, sy), 320)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", start5_offset, proc, timeout)
        editor_menu_y = start_menu_item_center(height, 2)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, editor_menu_y), 330)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000104", proc, timeout)
        editor1_bounds = wait_app_bounds(serial, 0x104, proc, timeout)
        editor1_field = (editor1_bounds[0] + 20, editor1_bounds[1] + 70)
        editor_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (54, editor_menu_y), editor1_field, 340)
        wait_serial_after(serial, "GUI|INPUT|POINTER_EVENT|HANDLED|PASS",
                          editor_offset, proc, timeout)
        for index, key in enumerate(("a", "b")):
            buffer = qmp_events(sock, buffer, [key_event(key, True)], 350 + index * 2)
            buffer = qmp_events(sock, buffer, [key_event(key, False)], 351 + index * 2)
        buffer = qmp_events(sock, buffer, [key_event("backspace", True)], 354)
        buffer = qmp_events(sock, buffer, [key_event("backspace", False)], 355)
        text = wait_app_signal_count(serial, 15, proc, timeout)
        editor_expected = [(0x104, 4, 1, 1), (0x104, 4, 1, 2), (0x104, 4, 2, 1)]
        signals = app_signals(text)
        if signals != expected_signals + calculator_expected + editor_expected:
            raise RuntimeError(f"Editor text/backspace behavior failed: {signals}")

        start6_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor1_field, (sx, sy), 360)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", start6_offset, proc, timeout)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, editor_menu_y), 370)
        text = wait_serial(serial, "GUI|APP|OPENED|0000000000000105", proc, timeout)
        editor2_bounds = wait_app_bounds(serial, 0x105, proc, timeout)
        editor2_field = (editor2_bounds[0] + 20, editor2_bounds[1] + 70)
        editor1_title = (editor1_bounds[0] + 100, editor1_bounds[1] + 13)
        editor2_title = (editor2_bounds[0] + 100, editor2_bounds[1] + 13)
        editor_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (54, editor_menu_y), editor2_field, 380)
        wait_serial_after(serial, "GUI|INPUT|POINTER_EVENT|HANDLED|PASS",
                          editor_offset, proc, timeout)
        buffer = qmp_events(sock, buffer, [key_event("x", True)], 390)
        buffer = qmp_events(sock, buffer, [key_event("x", False)], 391)
        text = wait_app_signal_count(serial, 16, proc, timeout)
        editor_expected.append((0x105, 4, 1, 1))
        signals = app_signals(text)
        if signals != expected_signals + calculator_expected + editor_expected:
            raise RuntimeError(f"second Editor state was not independent: {signals}")

        editor_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor2_field, editor1_title, 400)
        text = wait_serial_after(serial, "GUI|WINDOW|FOCUSED|0000000000000104", editor_offset, proc, timeout)
        # Switching away from an application sends InputReset, which clears
        # the editor's internal text-field focus. Restoring its window does
        # not implicitly focus that field, so make the real QMP click explicit.
        editor_input_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor1_title, editor1_field, 405)
        wait_serial_after(serial, "GUI|INPUT|POINTER_EVENT|HANDLED|PASS",
                          editor_input_offset, proc, timeout)
        buffer = qmp_events(sock, buffer, [key_event("c", True)], 410)
        buffer = qmp_events(sock, buffer, [key_event("c", False)], 411)
        text = wait_app_signal_count(serial, 17, proc, timeout)
        editor_expected.append((0x104, 4, 1, 2))
        signals = app_signals(text)
        if signals != expected_signals + calculator_expected + editor_expected:
            raise RuntimeError(f"Editor focus did not route input to selected instance: {signals}")

        editor_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor1_field, editor2_title, 420)
        text = wait_serial_after(serial, "GUI|WINDOW|FOCUSED|0000000000000105", editor_offset, proc, timeout)
        editor_input_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor2_title, editor2_field, 425)
        wait_serial_after(serial, "GUI|INPUT|POINTER_EVENT|HANDLED|PASS",
                          editor_input_offset, proc, timeout)
        buffer = qmp_events(sock, buffer, [key_event("y", True)], 430)
        buffer = qmp_events(sock, buffer, [key_event("y", False)], 431)
        text = wait_app_signal_count(serial, 18, proc, timeout)
        editor_expected.append((0x105, 4, 1, 2))
        signals = app_signals(text)
        if signals != expected_signals + calculator_expected + editor_expected:
            raise RuntimeError(f"second Editor input changed unexpected state: {signals}")

        # Type while Calculator 2 has focus, then backspace in Editor 1. Its
        # length must remain 2 until that explicit backspace reduces it to 1.
        calculator2_title = (calculator2_bounds[0] + 100, calculator2_bounds[1] + 13)
        buffer = qmp_click_at(sock, buffer, editor2_field, calculator2_title, 440)
        buffer = qmp_events(sock, buffer, [key_event("9", True)], 450)
        buffer = qmp_events(sock, buffer, [key_event("9", False)], 451)
        editor_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, calculator2_title, editor1_title, 460)
        text = wait_serial_after(serial, "GUI|WINDOW|FOCUSED|0000000000000104", editor_offset, proc, timeout)
        editor_input_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor1_title, editor1_field, 465)
        wait_serial_after(serial, "GUI|INPUT|POINTER_EVENT|HANDLED|PASS",
                          editor_input_offset, proc, timeout)
        buffer = qmp_events(sock, buffer, [key_event("end", True)], 468)
        buffer = qmp_events(sock, buffer, [key_event("end", False)], 469)
        buffer = qmp_events(sock, buffer, [key_event("backspace", True)], 470)
        buffer = qmp_events(sock, buffer, [key_event("backspace", False)], 471)
        text = wait_app_signal_count(serial, 19, proc, timeout)
        editor_expected.append((0x104, 4, 2, 1))
        signals = app_signals(text)
        if signals != expected_signals + calculator_expected + editor_expected:
            raise RuntimeError(f"keyboard focus leaked into an unfocused Editor: {signals}")

        editor_ppm = evidence / "gui-06-editor-text.ppm"
        buffer = qmp_screendump(sock, buffer, editor_ppm, 480)
        _, _, editor_pixels = parse_ppm(editor_ppm)
        editor_visual_difference = pixel_difference(calculator_pixels, editor_pixels)
        if editor_visual_difference < 100:
            raise RuntimeError("Editor text did not change the rendered framebuffer")
        additional_ppms.append(editor_ppm)
        editor_acceptance = {
            "independent_instances": True,
            "typed_sequences": {"first": "a, b, backspace, c, backspace",
                                "second": "x, y"},
            "backspace": True,
            "calculator_focus_rejected_editor_input": True,
            "signals": editor_expected,
            "visual_difference_pixels": editor_visual_difference,
        }

        # Close Editor 2, then prove Editor 1 still accepts input. Close Editor
        # 1 last so the guest's final metrics include the complete interaction.
        editor2_close = (editor2_bounds[0] + editor2_bounds[2] - 15, editor2_bounds[1] + 13)
        editor2_close_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor1_field, editor2_close, 500)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", editor2_close_offset, proc, timeout)
        require_window_marker(text, "CLOSED", 0x105)

        editor1_field = (editor1_bounds[0] + 20, editor1_bounds[1] + 70)
        editor1_close = (editor1_bounds[0] + editor1_bounds[2] - 15, editor1_bounds[1] + 13)
        editor1_sibling_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor2_close, editor1_field, 520)
        buffer = qmp_events(sock, buffer, [key_event("z", True)], 530)
        buffer = qmp_events(sock, buffer, [key_event("z", False)], 531)
        text = wait_app_signal_count(serial, 20, proc, timeout)
        editor_expected.append((0x104, 4, 1, 2))
        signals = app_signals(text)
        if signals != expected_signals + calculator_expected + editor_expected:
            raise RuntimeError(f"closing one Editor affected its sibling: {signals}")
        editor_sibling_ppm = evidence / "gui-08-editor-sibling.ppm"
        buffer = qmp_screendump(sock, buffer, editor_sibling_ppm, 540)
        _, _, editor_sibling_pixels = parse_ppm(editor_sibling_ppm)
        editor_sibling_visual_difference = pixel_difference(editor_pixels, editor_sibling_pixels)
        if editor_sibling_visual_difference < 100:
            raise RuntimeError("surviving Editor did not render its post-close text update")
        additional_ppms.append(editor_sibling_ppm)
        editor_acceptance["surviving_editor_after_sibling_close"] = True
        editor_acceptance["final_text_lengths"] = {"first": 2, "second": 2}
        editor_acceptance["post_close_visual_difference_pixels"] = editor_sibling_visual_difference

        editor1_close_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor1_field, editor1_close, 560)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", editor1_close_offset, proc, timeout)
        require_window_marker(text, "CLOSED", 0x104)

        # The fourth application is discovered through the same registry and
        # menu path. Exercise mouse selection, keyboard navigation, content
        # scrolling, visual repaint, and two separately closable instances.
        notes_start_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, editor1_close, (sx, sy), 570)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", notes_start_offset, proc, timeout)
        notes_menu_y = start_menu_item_center(height, 6)
        notes_open_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, notes_menu_y), 580)
        text = wait_serial_after(serial, "GUI|APP|OPENED|0000000000000106", notes_open_offset, proc, timeout)
        notes_first_bounds = wait_app_bounds(serial, 0x106, proc, timeout)
        notes_first = {"window_id": "0x106", "opened_from_registry": True}

        notes_list_first = (notes_first_bounds[0] + 32, notes_first_bounds[1] + 73)
        notes_signal_count = len(app_signals(serial.read_text(encoding="utf-8", errors="replace")))
        buffer = qmp_click_at(sock, buffer, (54, notes_menu_y), notes_list_first, 590)
        text = wait_app_signal_count(serial, notes_signal_count + 1, proc, timeout)
        current_notes_signals = app_signals(text)
        if not current_notes_signals or current_notes_signals[-1] != (0x106, 7, 10, 1):
            raise RuntimeError(f"mouse note selection was not delivered by Notes Viewer: {current_notes_signals[-3:]}")
        notes_signal_count += 1
        for key_id in ("down", "down"):
            buffer = qmp_events(sock, buffer, [key_event(key_id, True)], 600)
            buffer = qmp_events(sock, buffer, [key_event(key_id, False)], 601)
        text = wait_app_signal_count(serial, notes_signal_count + 2, proc, timeout)
        current_notes_signals = app_signals(text)
        if current_notes_signals[-2:] != [(0x106, 7, 10, 2), (0x106, 7, 10, 3)]:
            raise RuntimeError(f"keyboard note navigation selected the wrong notes: {current_notes_signals[-3:]}")
        notes_signal_count += 2

        # Select the long Architecture note, move focus to its viewport, and
        # verify scrolling emits a new state signal and changes the framebuffer.
        notes_resize_corner = (notes_first_bounds[0] + notes_first_bounds[2] - 12,
                               notes_first_bounds[1] + notes_first_bounds[3] - 12)
        notes_before_resize = evidence / "gui-10-notes-before-resize.ppm"
        buffer = qmp_screendump(sock, buffer, notes_before_resize, 615)
        _, _, notes_before_resize_pixels = parse_ppm(notes_before_resize)
        notes_resize_offset = serial_offset(serial)
        buffer = qmp_move_pointer(sock, buffer, notes_list_first, notes_resize_corner, 620)
        buffer = qmp_events(sock, buffer, [mouse_button(True)], 630)
        for event_group in mouse_move_chunks(0, -184):
            buffer = qmp_events(sock, buffer, event_group, 631)
        buffer = qmp_events(sock, buffer, [mouse_button(False)], 632)
        resize_marker = "GUI|WINDOW|RESIZED|0000000000000106"
        text = wait_marker_count_after(serial, resize_marker, notes_resize_offset, 3, proc, timeout)
        notes_resize_marker_count = serial_marker_count_ready(text, resize_marker, notes_resize_offset)
        notes_resized_width = last_marker_hex(text, "GUI|WINDOW|RESIZE_WIDTH|")
        notes_resized_height = last_marker_hex(text, "GUI|WINDOW|RESIZE_HEIGHT|")
        if notes_resized_width >= 380 or notes_resized_height >= 280:
            raise RuntimeError(f"Notes Viewer geometry did not shrink after resize: {notes_resized_width}x{notes_resized_height}")
        notes_after_resize = evidence / "gui-11-notes-after-resize.ppm"
        buffer = qmp_screendump(sock, buffer, notes_after_resize, 633)
        _, _, notes_after_resize_pixels = parse_ppm(notes_after_resize)
        notes_resize_difference = pixel_difference(notes_before_resize_pixels, notes_after_resize_pixels)
        if notes_resize_difference < 100:
            raise RuntimeError(f"Notes Viewer resize did not change the framebuffer ({notes_resize_difference} pixels)")
        notes_scroll_before = evidence / "gui-10-notes-before-scroll.ppm"
        buffer = qmp_screendump(sock, buffer, notes_scroll_before, 634)
        _, _, notes_before_pixels = parse_ppm(notes_scroll_before)
        notes_scroll_offset = serial_offset(serial)
        # Focus the content pane with a native click after resize; the list
        # remains the default keyboard target until this click.
        notes_text_pane = (notes_first_bounds[0] + 260, notes_first_bounds[1] + 84)
        notes_after_resize_pointer = (notes_resize_corner[0], notes_resize_corner[1] - 184)
        buffer = qmp_click_at(sock, buffer, notes_after_resize_pointer, notes_text_pane, 640)
        buffer = qmp_events(sock, buffer, [key_event("down", True)], 650)
        buffer = qmp_events(sock, buffer, [key_event("down", False)], 651)
        text = wait_app_signal_count(serial, notes_signal_count + 1, proc, timeout)
        notes_signals = app_signals(text)
        if notes_signals[-1][0:3] != (0x106, 7, 11) or notes_signals[-1][3] == 0:
            raise RuntimeError(f"Notes Viewer content did not scroll: {notes_signals[-3:]}")
        notes_scroll_after = evidence / "gui-11-notes-after-scroll.ppm"
        buffer = qmp_screendump(sock, buffer, notes_scroll_after, 660)
        _, _, notes_after_pixels = parse_ppm(notes_scroll_after)
        notes_scroll_difference = pixel_difference(notes_before_pixels, notes_after_pixels)
        if notes_scroll_difference < 100:
            raise RuntimeError(f"Notes Viewer scrolling did not change the framebuffer ({notes_scroll_difference} pixels)")
        additional_ppms.extend((notes_before_resize, notes_after_resize, notes_scroll_before, notes_scroll_after))

        # Launch a second Notes Viewer from the registry and close each one
        # independently. The first must remain available after the second closes.
        notes_second_start = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, notes_text_pane, (sx, sy), 670)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", notes_second_start, proc, timeout)
        notes_second_menu_y = notes_menu_y
        notes_second_open = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, notes_second_menu_y), 680)
        text = wait_serial_after(serial, "GUI|APP|OPENED|0000000000000107", notes_second_open, proc, timeout)
        notes_second_bounds = wait_app_bounds(serial, 0x107, proc, timeout)
        notes_second_close = (notes_second_bounds[0] + notes_second_bounds[2] - 15,
                             notes_second_bounds[1] + 13)
        # The resize drag's fixed x-coordinate leaves this first window 12 px
        # narrower than its initial 380 px width.
        notes_first_close = (notes_first_bounds[0] + notes_resized_width - 15,
                            notes_first_bounds[1] + 13)

        notes_second_taskbar = (112 + 5 * 116 + 56, height - 20)
        notes_minimize = (notes_second_bounds[0] + notes_second_bounds[2] - 59,
                          notes_second_bounds[1] + 13)
        notes_minimize_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (54, notes_second_menu_y), notes_minimize, 681)
        text = wait_serial_after(
            serial, "GUI|WINDOW|MINIMIZED|0000000000000107", notes_minimize_offset, proc, timeout
        )
        require_window_marker(text, "MINIMIZED", 0x107)
        notes_minimized_ppm = evidence / "gui-14-notes-minimized.ppm"
        buffer = qmp_screendump(sock, buffer, notes_minimized_ppm, 682)
        notes_restore_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, notes_minimize, notes_second_taskbar, 683)
        text = wait_serial_after(
            serial, "GUI|WINDOW|RESTORED|0000000000000107", notes_restore_offset, proc, timeout
        )
        require_window_marker(text, "RESTORED", 0x107)
        notes_restored_ppm = evidence / "gui-15-notes-restored.ppm"
        buffer = qmp_screendump(sock, buffer, notes_restored_ppm, 684)
        additional_ppms.extend((notes_minimized_ppm, notes_restored_ppm))

        # Switch the shared shell theme while both Notes instances are open,
        # then focus the second instance and compare its real framebuffer.
        notes_theme_before = evidence / "gui-12-notes-theme-before.ppm"
        buffer = qmp_screendump(sock, buffer, notes_theme_before, 681)
        _, _, notes_theme_before_pixels = parse_ppm(notes_theme_before)
        notes_theme_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, notes_second_taskbar, (sx, sy), 682)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", notes_theme_offset, proc, timeout)
        appearance_y = start_menu_item_center(height, 3)
        appearance_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, appearance_y), 683)
        text = wait_serial_after(serial, "GUI|APP|OPENED|0000000000000002", appearance_offset, proc, timeout)
        theme_change_offset = serial_offset(serial)
        for key_id, request_id in (("tab", 684), ("ret", 686)):
            buffer = qmp_events(sock, buffer, [key_event(key_id, True)], request_id)
            buffer = qmp_events(sock, buffer, [key_event(key_id, False)], request_id + 1)
        text = wait_serial_after(serial, "GUI|THEME|CHANGED|", theme_change_offset, proc, timeout)
        notes_theme_id = last_marker_hex(text, "GUI|THEME|CHANGED|")
        if notes_theme_id != 1:
            raise RuntimeError(f"Notes Viewer alternate-theme check expected Blue (1), got {notes_theme_id}")
        notes_focus_offset = serial_offset(serial)
        notes_title = (notes_second_bounds[0] + 100, notes_second_bounds[1] + 13)
        buffer = qmp_click_at(sock, buffer, (54, appearance_y), notes_title, 688)
        text = wait_serial_after(serial, "GUI|WINDOW|FOCUSED|0000000000000107", notes_focus_offset, proc, timeout)
        require_window_marker(text, "FOCUSED", 0x107)
        notes_theme_after = evidence / "gui-13-notes-theme-after.ppm"
        buffer = qmp_screendump(sock, buffer, notes_theme_after, 689)
        _, _, notes_theme_after_pixels = parse_ppm(notes_theme_after)
        notes_theme_difference = pixel_difference(notes_theme_before_pixels, notes_theme_after_pixels)
        if notes_theme_difference < 100:
            raise RuntimeError(f"Notes Viewer theme change did not alter its framebuffer ({notes_theme_difference} pixels)")
        additional_ppms.extend((notes_theme_before, notes_theme_after))

        notes_close_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, notes_title, notes_second_close, 690)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", notes_close_offset, proc, timeout)
        notes_first_close_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, notes_second_close, notes_first_close, 700)
        text = wait_serial_after(serial, "GUI|WINDOW|CLOSED|", notes_first_close_offset, proc, timeout)
        if "GUI|APP|LAUNCH|FAILED|" in text:
            raise RuntimeError("Notes Viewer launch unexpectedly failed")
        notes_acceptance = {
            "first_and_second_instances": True,
            "mouse_selection": {"index": 1, "signal": "application 7, code 10"},
            "keyboard_navigation": True,
            "resize_framebuffer_difference_pixels": notes_resize_difference,
            "resized_bounds": {"width": notes_resized_width, "height": notes_resized_height},
            "resize_markers": notes_resize_marker_count,
            "theme_id": notes_theme_id,
            "theme_framebuffer_difference_pixels": notes_theme_difference,
            "scroll_signal": notes_signals[-1][3],
            "scroll_framebuffer_difference_pixels": notes_scroll_difference,
            "both_instances_closed_independently": True,
            "minimize_restore": True,
            "menu_registry_launch": True,
        }

        text = wait_serial_after(serial, "GUI|METRIC|FINAL_PIXELS_WRITTEN|", editor1_close_offset,
                                 proc, timeout)
        final_paints = {
            "full_screen": last_marker_hex(text, "GUI|METRIC|FINAL_FULL_SCREEN_REPAINTS|"),
            "damage": last_marker_hex(text, "GUI|METRIC|FINAL_DAMAGE_REPAINTS|"),
            "idle_compose_calls": last_marker_hex(text, "GUI|METRIC|FINAL_IDLE_COMPOSE_CALLS|"),
            "pixels_written": last_marker_hex(text, "GUI|METRIC|FINAL_PIXELS_WRITTEN|"),
        }
        queue_metrics = {
            "high_water": last_marker_hex(text, "GUI|METRIC|QUEUE_HIGH_WATER|"),
            "dropped": last_marker_hex(text, "GUI|METRIC|QUEUE_DROPPED|"),
            "events_processed": last_marker_hex(text, "GUI|METRIC|EVENTS_PROCESSED|"),
        }
        memory_metrics = {
            "desktop_state_bytes": last_marker_hex(text, "GUI|MEMORY|DESKTOP_STATE_BYTES|"),
            "irq_queue_bytes": last_marker_hex(text, "GUI|MEMORY|IRQ_QUEUE_BYTES|"),
        }
        if final_paints["full_screen"] != 3 or final_paints["damage"] == 0:
            raise RuntimeError(
                f"expected initial desktop and both theme full paints plus damage paints: {final_paints}"
            )
        if queue_metrics["dropped"] != 0 or queue_metrics["events_processed"] == 0:
            raise RuntimeError(f"native input queue metrics are invalid: {queue_metrics}")

        # Leave a reviewable multi-application desktop after the acceptance
        # lifecycle checks: Calculator 0x103 is still open; add an Editor and
        # Notes Viewer, then capture both built-in themes with Notes focused.
        demo_start_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, notes_first_close, (sx, sy), 710)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", demo_start_offset, proc, timeout)
        demo_editor_menu_y = start_menu_item_center(height, 2)
        demo_editor_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, demo_editor_menu_y), 720)
        text = wait_serial_after(serial, "GUI|APP|OPENED|0000000000000108", demo_editor_offset, proc, timeout)
        demo_editor_bounds = wait_app_bounds(serial, 0x108, proc, timeout)

        demo_notes_start_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (54, demo_editor_menu_y), (sx, sy), 730)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", demo_notes_start_offset, proc, timeout)
        demo_notes_menu_y = start_menu_item_center(height, 6)
        demo_notes_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, demo_notes_menu_y), 740)
        text = wait_serial_after(serial, "GUI|APP|OPENED|0000000000000109", demo_notes_offset, proc, timeout)
        demo_notes_bounds = wait_app_bounds(serial, 0x109, proc, timeout)
        demo_notes_title = (demo_notes_bounds[0] + 100, demo_notes_bounds[1] + 13)

        # Minimize the Welcome, Settings and leftover Counter demo windows so
        # the sample frames keep their attention on the three target apps.
        demo_pointer = (54, demo_notes_menu_y)
        demo_taskbar_y = height - 20
        for taskbar_x in (516, 168, 284):
            target = (taskbar_x, demo_taskbar_y)
            buffer = qmp_click_at(sock, buffer, demo_pointer, target, 750 + taskbar_x)
            buffer = qmp_click_at(sock, buffer, target, target, 751 + taskbar_x)
            demo_pointer = target
        # Ensure the Editor is visible in the sample even if an earlier
        # taskbar action minimized it; this single click restores or focuses.
        demo_editor_taskbar = (400, demo_taskbar_y)
        buffer = qmp_click_at(sock, buffer, demo_pointer, demo_editor_taskbar, 770)
        demo_pointer = demo_editor_taskbar
        demo_focus_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, demo_pointer, demo_notes_title, 780)
        text = wait_serial_after(serial, "GUI|WINDOW|FOCUSED|0000000000000109", demo_focus_offset, proc, timeout)
        demo_clear_pointer = (1100, 100)
        buffer = qmp_move_pointer(sock, buffer, demo_notes_title, demo_clear_pointer, 785)

        demo_blue_ppm = evidence / "gui-05-desktop-blue.ppm"
        buffer = qmp_screendump(sock, buffer, demo_blue_ppm, 750)
        additional_ppms.append(demo_blue_ppm)

        demo_theme_start_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, demo_clear_pointer, (sx, sy), 760)
        text = wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", demo_theme_start_offset, proc, timeout)
        demo_appearance_y = start_menu_item_center(height, 3)
        demo_settings_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (sx, sy), (54, demo_appearance_y), 770)
        text = wait_serial_after(serial, "GUI|APP|OPENED|0000000000000002", demo_settings_offset, proc, timeout)
        demo_theme_offset = serial_offset(serial)
        for key_id, request_id in (("tab", 780), ("ret", 782)):
            buffer = qmp_events(sock, buffer, [key_event(key_id, True)], request_id)
            buffer = qmp_events(sock, buffer, [key_event(key_id, False)], request_id + 1)
        text = wait_serial_after(serial, "GUI|THEME|CHANGED|", demo_theme_offset, proc, timeout)
        demo_alternate_theme_id = last_marker_hex(text, "GUI|THEME|CHANGED|")
        if demo_alternate_theme_id != 0:
            raise RuntimeError(f"GUI-05 alternate-theme sample expected Classic (0), got {demo_alternate_theme_id}")
        demo_settings_taskbar = (284, height - 20)
        buffer = qmp_click_at(sock, buffer, (54, demo_appearance_y), demo_settings_taskbar, 790)
        demo_focus_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, demo_settings_taskbar, demo_notes_title, 792)
        text = wait_serial_after(serial, "GUI|WINDOW|FOCUSED|0000000000000109", demo_focus_offset, proc, timeout)
        buffer = qmp_move_pointer(sock, buffer, demo_notes_title, demo_clear_pointer, 795)
        demo_classic_ppm = evidence / "gui-05-desktop-classic.ppm"
        buffer = qmp_screendump(sock, buffer, demo_classic_ppm, 800)
        additional_ppms.append(demo_classic_ppm)
        demo_acceptance = {
            "open_windows": ["Calculator 0x103", "Text Editor 0x108", "Notes Viewer 0x109"],
            "bounds": {"editor": demo_editor_bounds, "notes": demo_notes_bounds},
            "focused_window": "0x109",
            "blue_theme_id": notes_theme_id,
            "alternate_theme_id": demo_alternate_theme_id,
            "screenshots": [demo_blue_ppm.with_suffix(".png").name,
                             demo_classic_ppm.with_suffix(".png").name],
        }

        # GUI-06: exercise desktop shortcuts, the PS/2 secondary-button
        # context menu, and bounded modal dialogs in the actual guest.
        icon = (width - 57, 47)  # Center of the right-edge Counter shortcut.
        icon_select_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, demo_clear_pointer, icon, 810)
        text = wait_serial_after(serial, "GUI|DESKTOP|ICON|SELECTED|0000000000000000",
                                 icon_select_offset, proc, timeout)
        icons_selected_ppm = evidence / "gui-06-icons-selected.ppm"
        buffer = qmp_move_pointer(sock, buffer, icon, (1000, 600), 811)
        buffer = qmp_screendump(sock, buffer, icons_selected_ppm, 8111)
        additional_ppms.append(icons_selected_ppm)

        icon_clear_offset = serial_offset(serial)
        # Use an unobstructed desktop point so this step clears the shortcut
        # selection instead of delivering the click to a window at (1000, 600).
        buffer = qmp_click_at(sock, buffer, icon, (100, 600), 812)
        wait_serial_after(serial, "GUI|INPUT|POINTER_EVENT|HANDLED|PASS",
                          icon_clear_offset, proc, timeout)
        icons_cleared_ppm = evidence / "gui-06-icons-cleared.ppm"
        buffer = qmp_screendump(sock, buffer, icons_cleared_ppm, 813)
        additional_ppms.append(icons_cleared_ppm)
        _, _, selected_pixels = parse_ppm(icons_selected_ppm)
        _, _, cleared_pixels = parse_ppm(icons_cleared_ppm)
        icon_selection_difference = pixel_region_difference(
            selected_pixels, cleared_pixels, width, (width - 110, 12, 106, 70))
        if icon_selection_difference < 40:
            raise RuntimeError(f"icon selection/deselection did not visibly change the guest framebuffer ({icon_selection_difference} pixels)")

        # Activate the selected desktop shortcut with Enter. The bounded host
        # desktop test separately checks its timer-based double-click behavior.
        second_icon_select_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, (100, 600), icon, 814)
        wait_serial_after(serial, "GUI|DESKTOP|ICON|SELECTED|0000000000000000",
                          second_icon_select_offset, proc, timeout)
        icon_launch_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [key_event("ret", True)], 816)
        buffer = qmp_events(sock, buffer, [key_event("ret", False)], 817)
        text = wait_serial_after(serial, "GUI|APP|OPENED|000000000000010a",
                                 icon_launch_offset, proc, timeout)
        icon_counter_bounds = wait_app_bounds(serial, 0x10a, proc, timeout)

        # Right-click an empty desktop region; keyboard navigation opens a
        # confirmation dialog. Input aimed at the focused Counter while modal
        # must be discarded, then that same window must still accept it after
        # the dialog closes.
        context_origin = icon
        # The earlier GUI-05 sample scene intentionally leaves three windows
        # open across the lower half of the desktop. Use an actually uncovered
        # point above them, rather than a coordinate that may target an app.
        context = (850, 300)
        context_refresh_item = (context[0] + 15, context[1] + 21)
        icon_counter_widget = counter_increment_bounds(icon_counter_bounds, "blue")
        counter_button = (icon_counter_widget[0] + icon_counter_widget[2] // 2,
                          icon_counter_widget[1] + icon_counter_widget[3] // 2)
        context_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, context_origin, context, 820, button="right")
        text = wait_serial_after(serial, "GUI|MENU|OPEN|PASS", context_offset, proc, timeout)
        # The outside click dismisses the context menu and must not activate
        # the Counter control underneath. A second independent click must.
        counter_signals_before_dismissal = len(app_signals(text))
        buffer = qmp_click_at(sock, buffer, context, counter_button, 821)
        time.sleep(0.15)
        text = serial.read_text(encoding="utf-8", errors="replace")
        if len(app_signals(text)) != counter_signals_before_dismissal:
            raise RuntimeError("outside menu dismissal leaked a click into the Counter control")
        counter_signal_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, counter_button, counter_button, 822)
        text = wait_serial_after(serial, "GUI|APP|COUNTER|VALUE|", counter_signal_offset, proc, timeout)
        if last_marker_hex(text, "GUI|APP|COUNTER|VALUE|") != 1:
            raise RuntimeError("Counter did not receive the independent click after menu dismissal")

        context_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, counter_button, context, 823, button="right")
        text = wait_serial_after(serial, "GUI|MENU|OPEN|PASS", context_offset, proc, timeout)
        menu_refresh_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, context, context_refresh_item, 824)
        text = wait_serial_after(serial, "GUI|DESKTOP|REFRESHED|PASS",
                                 menu_refresh_offset, proc, timeout)
        context_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, context_refresh_item, context, 825, button="right")
        text = wait_serial_after(serial, "GUI|MENU|OPEN|PASS", context_offset, proc, timeout)
        for index in range(4):
            request = 826 + index * 2
            buffer = qmp_events(sock, buffer, [key_event("down", True)], request)
            buffer = qmp_events(sock, buffer, [key_event("down", False)], request + 1)
        confirmation_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [key_event("ret", True)], 830)
        buffer = qmp_events(sock, buffer, [key_event("ret", False)], 831)
        text = wait_serial_after(serial, "GUI|DIALOG|CONFIRMATION|PASS",
                                 confirmation_offset, proc, timeout)
        confirmation_ppm = evidence / "gui-06-confirmation.ppm"
        buffer = qmp_screendump(sock, buffer, confirmation_ppm, 832)
        additional_ppms.append(confirmation_ppm)
        signals_before_modal_input = len(app_signals(text))
        buffer = qmp_click_at(sock, buffer, context, counter_button, 833)
        time.sleep(0.15)
        text = serial.read_text(encoding="utf-8", errors="replace")
        signals_after_modal_input = len(app_signals(text))
        modal_input_blocked = signals_after_modal_input == signals_before_modal_input
        if not modal_input_blocked:
            raise RuntimeError("modal confirmation leaked pointer input to its focused Counter owner")
        for key_id, request in (("tab", 836), ("ret", 838)):
            buffer = qmp_events(sock, buffer, [key_event(key_id, True)], request)
            buffer = qmp_events(sock, buffer, [key_event(key_id, False)], request + 1)
        text = wait_serial_after(serial, "GUI|DIALOG|CLOSED|0000000000000001",
                                 confirmation_offset, proc, timeout)
        counter_signal_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, counter_button, counter_button, 840)
        text = wait_serial_after(serial, "GUI|APP|COUNTER|VALUE|", counter_signal_offset, proc, timeout)
        if last_marker_hex(text, "GUI|APP|COUNTER|VALUE|") != 2:
            raise RuntimeError("Counter did not resume after modal dismissal")

        # About and Display Information use the same reusable context menu and
        # modal layer. Capture actual guest output for the review package.
        about_menu_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, counter_button, context, 850, button="right")
        wait_serial_after(serial, "GUI|MENU|OPEN|PASS", about_menu_offset, proc, timeout)
        for index in range(2):
            request = 852 + index * 2
            buffer = qmp_events(sock, buffer, [key_event("down", True)], request)
            buffer = qmp_events(sock, buffer, [key_event("down", False)], request + 1)
        about_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [key_event("ret", True)], 858)
        buffer = qmp_events(sock, buffer, [key_event("ret", False)], 859)
        text = wait_serial_after(serial, "GUI|DIALOG|ABOUT|PASS", about_offset, proc, timeout)
        about_ppm = evidence / "gui-06-about-dialog.ppm"
        buffer = qmp_screendump(sock, buffer, about_ppm, 860)
        additional_ppms.append(about_ppm)
        buffer = qmp_events(sock, buffer, [key_event("ret", True)], 861)
        buffer = qmp_events(sock, buffer, [key_event("ret", False)], 862)
        wait_serial_after(serial, "GUI|DIALOG|CLOSED|0000000000000000", about_offset, proc, timeout)

        display_menu_offset = serial_offset(serial)
        buffer = qmp_click_at(sock, buffer, context, context, 870, button="right")
        wait_serial_after(serial, "GUI|MENU|OPEN|PASS", display_menu_offset, proc, timeout)
        for index in range(3):
            request = 872 + index * 2
            buffer = qmp_events(sock, buffer, [key_event("down", True)], request)
            buffer = qmp_events(sock, buffer, [key_event("down", False)], request + 1)
        display_info_offset = serial_offset(serial)
        buffer = qmp_events(sock, buffer, [key_event("ret", True)], 880)
        buffer = qmp_events(sock, buffer, [key_event("ret", False)], 881)
        text = wait_serial_after(serial, "GUI|DIALOG|DISPLAY_INFO|PASS",
                                 display_info_offset, proc, timeout)
        display_dialog_ppm = evidence / "gui-06-display-dialog.ppm"
        buffer = qmp_screendump(sock, buffer, display_dialog_ppm, 882)
        additional_ppms.append(display_dialog_ppm)
        _, _, display_dialog_pixels = parse_ppm(display_dialog_ppm)
        if pixel_difference(cleared_pixels, display_dialog_pixels) < 100:
            raise RuntimeError("Display Information dialog did not visibly render on the guest framebuffer")
        buffer = qmp_events(sock, buffer, [key_event("esc", True)], 883)
        buffer = qmp_events(sock, buffer, [key_event("esc", False)], 884)
        wait_serial_after(serial, "GUI|DIALOG|CLOSED|0000000000000001",
                          display_info_offset, proc, timeout)
        gui06_acceptance = {
            "desktop_icon_selection_and_deselection": True,
            "icon_selection_framebuffer_difference_pixels": icon_selection_difference,
            "keyboard_launch_from_selected_shortcut": "Counter 0x10a",
            "secondary_button_context_menu": True,
            "outside_menu_click_dismissed_without_activating_counter": True,
            "independent_click_after_menu_dismissal_activated_counter": True,
            "context_menu_keyboard_navigation": True,
            "confirmation_dialog_keyboard_response": "Tab then Enter (No)",
            "modal_owner_pointer_input_blocked": modal_input_blocked,
            "owner_application_resumed_after_dismissal": True,
            "about_dialog_screenshot": about_ppm.with_suffix(".png").name,
            "display_information_dialog_screenshot": display_dialog_ppm.with_suffix(".png").name,
            "display_information_visible_pixels": pixel_difference(cleared_pixels, display_dialog_pixels),
        }

        final_ppm = evidence / "gui-09-final-desktop.ppm"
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
        for ppm in (initial_ppm, moved_ppm, theme_ppm, *additional_ppms, final_ppm):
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
                                 "calculator": calculator_acceptance,
                                 "editor": editor_acceptance,
                                 "notes_viewer": notes_acceptance,
                                 "final_paint_counts": final_paints,
                                 "cooperative_interleaving": cooperative_interleaving,
                                 "input_queue": queue_metrics,
                                 "memory": memory_metrics,
                                 "gui05_sample_scene": demo_acceptance,
                                 "gui06_desktop_interactions": gui06_acceptance,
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
                    "Open Calculator, Text Editor and Notes Viewer together; capture Blue and Classic scenes with Notes focused.",
                    "Select a desktop icon, press Enter, and require the Counter application-open marker.",
                    "Right-click empty desktop space, navigate the context menu by keyboard, and verify confirmation-modal input blocking and focus restoration.",
                    "Open About and Display Information dialogs, capture actual guest screenshots, and require resolution metadata rendering.",
                    "Validate final damage/input/memory counters; quit QEMU through QMP.",
                ],
                "builds": ["python tools/kernel/build.py --mode baseline",
                           "python tools/kernel/build.py --mode gui"]}
    (EVIDENCE / "commands.json").write_text(json.dumps(commands, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
