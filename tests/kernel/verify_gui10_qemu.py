#!/usr/bin/env python3
"""Native Windows/QEMU acceptance for the windowed R7 Mode 13h session."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import time

import verify_gui_qemu as gui
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, qemu_path, qemu_version, verify_qemu_version

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
CACHE = Path(os.environ.get("GUI10_CACHE_DIR", Path.home() / ".cache/protoos-gui10"))
EVIDENCE = Path(os.environ.get("GUI10_EVIDENCE_DIR", REPO / "docs/gui/evidence/gui-10/native-qemu"))
TIMEOUT = 60
SCREEN = (1280, 720)
VGA_MENU_ROW = 10


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def frame_hash(x: int, y: int) -> int:
    frame = bytearray(320 * 200)
    for row in range(y, y + 16):
        frame[row * 320 + x:row * 320 + x + 16] = bytes([0x0c]) * 16
    value = 0xcbf29ce484222325
    for byte in frame:
        value = ((value ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return value


def marker(text: str, key: str) -> int:
    matches = re.findall(rf"^{re.escape(key)}([0-9a-fA-F]{{16}})\r?$", text, re.MULTILINE)
    if not matches:
        raise RuntimeError(f"missing serial marker {key}")
    return int(matches[-1], 16)


def wait_marker(path: Path, text: str, proc: subprocess.Popen, timeout: float = TIMEOUT) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        current = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if text in current:
            return current
        if proc.poll() is not None:
            raise RuntimeError(f"QEMU exited before {text!r}: {proc.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {text!r}")


def wait_marker_count(path: Path, marker_text: str, count: int, proc: subprocess.Popen) -> str:
    deadline = time.monotonic() + TIMEOUT
    while time.monotonic() < deadline:
        current = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if current.count(marker_text) >= count:
            return current
        if proc.poll() is not None:
            raise RuntimeError(f"QEMU exited before {count} occurrences of {marker_text!r}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {count} occurrences of {marker_text!r}")


def click(sock: socket.socket, buffer: bytes, origin: tuple[int, int], target: tuple[int, int], request: int) -> bytes:
    return gui.qmp_click_at(sock, buffer, origin, target, request)


def menu_click(sock: socket.socket, buffer: bytes, pointer: tuple[int, int], row: int, request: int):
    start = (54, SCREEN[1] - 20)
    buffer = click(sock, buffer, pointer, start, request)
    target = (54, gui.start_menu_item_center(SCREEN[1], row))
    return click(sock, buffer, start, target, request + 10), target


def send_key(sock: socket.socket, buffer: bytes, key: str, request: int) -> bytes:
    buffer = gui.qmp_events(sock, buffer, [gui.key_event(key, True)], request)
    return gui.qmp_events(sock, buffer, [gui.key_event(key, False)], request + 1)


def screenshot(sock: socket.socket, buffer: bytes, name: str, request: int):
    ppm = EVIDENCE / f"{name}.ppm"
    png = EVIDENCE / f"{name}.png"
    buffer = gui.qmp_screendump(sock, buffer, ppm, request)
    width, height, pixels = gui.parse_ppm(ppm)
    if (width, height) != SCREEN:
        raise RuntimeError(f"unexpected QEMU display size {width}x{height}")
    gui.write_png(png, width, height, pixels)
    ppm.unlink(missing_ok=True)
    return buffer, {"path": png.name, "sha256": sha256(png), "width": width, "height": height}, pixels


def red_bounds(pixels: bytes, bounds: tuple[int, int, int, int]) -> tuple[int, int, int, int]:
    x, y, width, height = bounds
    hits = [(px, py) for py in range(y + 30, y + height - 4) for px in range(x + 3, x + width - 3)
            if gui.pixel_at(pixels, SCREEN[0], px, py) == (255, 85, 85)]
    if len(hits) < 200:
        raise RuntimeError(f"R7 red square is not visibly rendered; matching pixels={len(hits)}")
    return min(p[0] for p in hits), min(p[1] for p in hits), max(p[0] for p in hits), max(p[1] for p in hits)


def main() -> None:
    if not WINDOWS_NATIVE:
        raise SystemExit("GUI-10 acceptance requires native Windows and QEMU 11.1")
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    status = subprocess.check_output(["git", "status", "--porcelain=v1", "--untracked-files=no"], cwd=REPO, text=True)
    if status.strip():
        raise SystemExit("GUI-10 acceptance requires committed tracked source")
    qemu = qemu_path()
    observed_qemu = verify_qemu_version(qemu_version(qemu))
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    CACHE.mkdir(parents=True, exist_ok=True)
    os.environ["PROTOOS_M01_SOURCE_SHA"] = source_sha
    os.environ["M01_CACHE_DIR"] = str(CACHE)
    os.environ["PROTOOS_NATIVE_WINDOWS"] = "1"
    build_log = EVIDENCE / "build.log"
    build_command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui"]
    with build_log.open("wb") as log:
        built = subprocess.run(build_command, cwd=REPO, env=os.environ.copy(), stdout=log, stderr=subprocess.STDOUT)
    if built.returncode:
        raise SystemExit(f"native GUI build failed; inspect {build_log}")
    artifacts = CACHE / "artifacts"
    build = json.loads((artifacts / "build-result.json").read_text(encoding="utf-8"))
    if build.get("source_sha") != source_sha or build.get("mode") != "gui":
        raise RuntimeError("same-source native build provenance check failed")
    serial, stdout, stderr = (EVIDENCE / name for name in ("serial.log", "qemu-stdout.log", "qemu-stderr.log"))
    for path in (serial, stdout, stderr):
        path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    qemu_command, proc = gui.launch_gui(qemu, artifacts / "m01-bios.img", serial, stdout, stderr, port)
    sock = None
    interactions: dict[str, object] = {}
    screenshots: dict[str, dict] = {}
    pointer = (640, 360)
    try:
        gui.wait_serial(serial, "GUI|INPUT|IRQ|READY|PASS", proc, TIMEOUT)
        gui.wait_serial(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", proc, TIMEOUT)
        sock = gui.read_qmp(port)
        greeting, buffer = gui.qmp_read_line(sock, b"")
        if "QMP" not in greeting:
            raise RuntimeError("QMP greeting missing")
        _, buffer = gui.qmp_execute(sock, buffer, "qmp_capabilities", request_id=1)

        offset = gui.serial_offset(serial)
        buffer, pointer = menu_click(sock, buffer, pointer, VGA_MENU_ROW, 10)
        text = gui.wait_serial_after(serial, "GUI|DOS10|WINDOW|", offset, proc, TIMEOUT)
        if marker(text, "GUI|DOS10|WINDOW|") != 0x100:
            raise RuntimeError("DOS VGA window identity is not the first managed app window")
        fixture_bytes = (REPO / "specimens/retro-r7/graphics.com").stat().st_size
        if marker(text, "GUI|DOS10|COM_BYTES|") != fixture_bytes:
            raise RuntimeError("unexpected committed R7 fixture length")

        # Use another native application while bounded VGA clear slices run.
        buffer, pointer = menu_click(sock, buffer, pointer, 5, 30)
        text = gui.wait_serial(serial, "GUI|APP|OPENED|0000000000000101", proc, TIMEOUT)
        counter_bounds = gui.app_bounds_from_serial(text, 0x101)
        button = gui.counter_increment_bounds(counter_bounds)
        target = (button[0] + button[2] // 2, button[1] + button[3] // 2)
        buffer = click(sock, buffer, pointer, target, 50)
        pointer = target
        text = gui.wait_serial(serial, "GUI|APP|COUNTER|VALUE|0000000000000001", proc, TIMEOUT)
        if "GUI|DOS10|STATUS|RUNNING" not in text:
            raise RuntimeError("guest graphics slices were not running during native GUI input")
        interactions["native_counter_during_vga_clear"] = True

        initial_hash = frame_hash(152, 92)
        text = wait_marker(serial, f"GUI|DOS10|FRAME_HASH|{initial_hash:016x}", proc)
        wait_marker(serial, f"GUI|DOS10|FRAME_PRESENTED|{initial_hash:016x}", proc)
        if marker(text, "GUI|DOS10|MODE13_SET_COUNT|") != 1:
            raise RuntimeError("guest did not select Mode 13h exactly once")
        if marker(text, "GUI|DOS10|FRAME_COPIES|") != 1:
            raise RuntimeError("initial VGA frame was not copied once at its input wait boundary")
        if marker(text, "GUI|DOS10|VGA_WRITES|") < 64000:
            raise RuntimeError("guest did not clear the 64,000 visible VGA bytes")
        bounds = gui.app_bounds_from_serial(text, 0x100)
        # The serial boundary is emitted immediately before the compositor
        # finishes that turn's damaged-region repaint.
        time.sleep(0.2)
        buffer, screenshots["initial"], pixels = screenshot(sock, buffer, "gui-10-01-initial", 70)
        initial_red = red_bounds(pixels, bounds)
        interactions["initial_guest_square"] = {"guest_xy": [152, 92], "screen_bbox": initial_red,
                                                "vga_fnv1a64": f"{initial_hash:016x}"}

        # An unfocused key is ignored; only the following focused keys count.
        gui.wait_serial(serial, "GUI|WINDOW|FOCUSED|0000000000000101", proc, TIMEOUT)
        key_marker = "GUI|INPUT|KEY_EVENT|HANDLED|PASS"
        prior_keys = serial.read_text(encoding="utf-8", errors="replace").count(key_marker)
        buffer = send_key(sock, buffer, "d", 80)
        text = wait_marker_count(serial, key_marker, prior_keys + 2, proc)
        if marker(text, "GUI|DOS10|ACCEPTED_INPUT|") != 0:
            raise RuntimeError("an unfocused key reached the DOS VGA input queue")
        title = (bounds[0] + 80, bounds[1] + 12)
        buffer = click(sock, buffer, pointer, title, 90)
        pointer = title
        gui.wait_serial(serial, "GUI|WINDOW|FOCUSED|0000000000000100", proc, TIMEOUT)
        request = 100
        for key in ("d", "d", "d", "d", "s", "s"):
            buffer = send_key(sock, buffer, key, request)
            request += 2
        moved_hash = frame_hash(156, 94)
        text = wait_marker(serial, f"GUI|DOS10|FRAME_HASH|{moved_hash:016x}", proc)
        wait_marker(serial, f"GUI|DOS10|FRAME_PRESENTED|{moved_hash:016x}", proc)
        if marker(text, "GUI|DOS10|ACCEPTED_INPUT|") != 6:
            raise RuntimeError("unfocused keyboard input leaked into the DOS session")
        time.sleep(0.2)
        buffer, screenshots["moved"], pixels = screenshot(sock, buffer, "gui-10-02-moved", request + 1)
        moved_red = red_bounds(pixels, bounds)
        if abs((moved_red[0] - initial_red[0]) - 8) > 2 or abs((moved_red[1] - initial_red[1]) - 5) > 2:
            raise RuntimeError(f"rendered square displacement disagrees with DDDDSS: {initial_red} -> {moved_red}")
        interactions["moved_guest_square"] = {"guest_xy": [156, 94], "screen_bbox": moved_red,
                                               "vga_fnv1a64": f"{moved_hash:016x}"}

        minimize = (bounds[0] + bounds[2] - 59, bounds[1] + 13)
        buffer = click(sock, buffer, pointer, minimize, request + 2)
        pointer = minimize
        wait_marker(serial, "GUI|WINDOW|MINIMIZED|0000000000000100", proc)
        buffer = click(sock, buffer, pointer, (400, SCREEN[1] - 20), request + 12)
        pointer = (400, SCREEN[1] - 20)
        wait_marker(serial, "GUI|WINDOW|RESTORED|0000000000000100", proc)
        time.sleep(0.1)
        buffer, screenshots["restored"], pixels = screenshot(sock, buffer, "gui-10-03-restored", request + 22)
        restored_red = red_bounds(pixels, bounds)
        if restored_red != moved_red:
            raise RuntimeError(f"VGA frame changed across minimize/restore: {moved_red} -> {restored_red}")
        interactions["minimize_restore_preserves_frame"] = True

        buffer = send_key(sock, buffer, "esc", request + 32)
        text = wait_marker(serial, "GUI|DOS10|STATUS|COMPLETED", proc)
        if marker(text, "GUI|DOS10|VIDEO_MODE|") != 3 or marker(text, "GUI|DOS10|AH08_CALLS|") != 7:
            raise RuntimeError("R7 did not restore Mode 03h after seven AH=08h input calls")
        if marker(text, "GUI|DOS10|AH4C_CALLS|") != 1 or marker(text, "GUI|DOS10|EXIT_CODE|") != 0:
            raise RuntimeError("R7 DOS termination path/exit code did not complete")
        interactions["dos_termination"] = {"video_mode": 3, "ah08_calls": 7, "ah4c_calls": 1, "exit_code": 0}

        # Reopening then closing while waiting verifies fresh state and cancellation.
        offset = gui.serial_offset(serial)
        prior_presented = serial.read_text(encoding="utf-8", errors="replace").count(
            f"GUI|DOS10|FRAME_PRESENTED|{initial_hash:016x}"
        )
        buffer, pointer = menu_click(sock, buffer, pointer, VGA_MENU_ROW, request + 10)
        text = gui.wait_serial_after(serial, "GUI|DOS10|WINDOW|", offset, proc, TIMEOUT)
        window = marker(text, "GUI|DOS10|WINDOW|")
        if window != 0x102:
            raise RuntimeError("VGA relaunch did not allocate the next managed window")
        wait_marker_count(serial, f"GUI|DOS10|FRAME_PRESENTED|{initial_hash:016x}", prior_presented + 1, proc)
        wait_marker(serial, "GUI|DOS10|STATUS|WAITING", proc)
        bounds2 = gui.app_bounds_from_serial(text, window)
        close = (bounds2[0] + bounds2[2] - 15, bounds2[1] + 13)
        buffer = click(sock, buffer, pointer, close, request + 30)
        wait_marker(serial, f"GUI|WINDOW|CLOSED|{window:016x}", proc)
        text = wait_marker(serial, "GUI|DOS10|WORKSPACE_ACTIVE_AFTER_CLOSE|0000000000000000", proc)
        interactions["waiting_session_cancelled"] = True

        complete_log = serial.read_text(encoding="utf-8", errors="replace")
        if f"GUI|DOS10|FRAME_HASH|{initial_hash:016x}" not in complete_log or f"GUI|DOS10|FRAME_HASH|{moved_hash:016x}" not in complete_log:
            raise RuntimeError("guest framebuffer hashes were not retained in serial evidence")
        sock.sendall(b'{"execute":"quit","id":500}\r\n')
        sock.close()
        sock = None
        exit_code = proc.wait(timeout=TIMEOUT)
        if exit_code != 0:
            raise RuntimeError(f"QEMU exited with status {exit_code}")
        result = {"schema": "protoos-gui10-native-qemu-v1", "source_sha": source_sha,
                  "qemu_version": observed_qemu, "build": build, "build_log_sha256": sha256(build_log),
                  "qemu_command": qemu_command, "serial_sha256": sha256(serial),
                  "serial_bytes": serial.stat().st_size, "interactions": interactions,
                  "screenshots": screenshots, "verdict": "PASS"}
        (EVIDENCE / "result.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        commands = {"build": build_command, "qemu": qemu_command,
                    "flow": ["boot same-source GUI image", "open DOS VGA Demo at Start row 10",
                             "interact with native Counter while guest VGA clear is sliced",
                             "verify initial guest framebuffer FNV-1a and capture screenshot",
                             "verify unfocused key isolation, then DDDDSS movement and final frame hash",
                             "send Escape and verify Mode 03h, AH=4Ch and exit 0",
                             "relaunch, wait for input, close and verify workspace release"]}
        (EVIDENCE / "commands.json").write_text(json.dumps(commands, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result, indent=2, sort_keys=True))
    finally:
        if sock is not None:
            sock.close()
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


if __name__ == "__main__":
    main()
