#!/usr/bin/env python3
"""Focused native QEMU acceptance for GUI-09 interactive DOS sessions."""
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
CACHE = Path(os.environ.get("GUI09_CACHE_DIR", Path.home() / ".cache/protoos-gui09"))
EVIDENCE = Path(os.environ.get("GUI09_EVIDENCE_DIR", REPO / "docs/gui/evidence/gui-09/native-qemu"))
TIMEOUT = 50
SCREEN = (1280, 720)
DOS_MENU_ROW = 9


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def marker_values(text: str, prefix: str) -> list[int]:
    return [int(value, 16) for value in re.findall(
        rf"^{re.escape(prefix)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE
    )]


def require_waiting_stable(text: str, minimum_ticks: int = 3) -> dict[str, int]:
    ticks = text.count("GUI|DOS09|WAIT_TICK")
    if ticks < minimum_ticks:
        raise RuntimeError(f"only {ticks} DOS waiting timer ticks were observed")
    instructions = marker_values(text, "GUI|DOS09|INSTRUCTIONS|")
    ah01 = marker_values(text, "GUI|DOS09|AH01_CALLS|")
    accepted = marker_values(text, "GUI|DOS09|ACCEPTED_INPUT|")
    if min(len(instructions), len(ah01), len(accepted)) < minimum_ticks:
        raise RuntimeError("waiting-state snapshots were incomplete")
    window = minimum_ticks
    if len(set(instructions[-window:])) != 1 or len(set(ah01[-window:])) != 1:
        raise RuntimeError("DOS guest counters advanced while waiting for input")
    if accepted[-1] != 0:
        raise RuntimeError("keyboard input leaked to the unfocused DOS window")
    return {"ticks": ticks, "instructions": instructions[-1], "accepted_input": accepted[-1]}


def wait_marker_count(path: Path, marker: str, count: int, process: subprocess.Popen,
                      timeout: float = TIMEOUT) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited early with {process.returncode}; waiting for {marker!r}")
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if text.count(marker) >= count:
            return text
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {count} occurrences of {marker!r}")


def save_screenshot(sock: socket.socket, buffer: bytes, name: str, request: int):
    ppm = EVIDENCE / f"{name}.ppm"
    png = EVIDENCE / f"{name}.png"
    buffer = gui.qmp_screendump(sock, buffer, ppm, request)
    width, height, pixels = gui.parse_ppm(ppm)
    if (width, height) != SCREEN:
        raise RuntimeError(f"unexpected guest display size: {width}x{height}")
    gui.write_png(png, width, height, pixels)
    ppm.unlink()
    return buffer, {"path": png.name, "sha256": sha256(png), "width": width, "height": height}, pixels


def require_visible_console_text(pixels: bytes, width: int, bounds: tuple[int, int, int, int],
                                 text: str, line: int = 0) -> int:
    x0 = bounds[0] + 14
    y0 = bounds[1] + 70 + line * 18
    foreground = bytes((185, 255, 185))
    matches = 0
    for y in range(y0, y0 + 8):
        for x in range(x0, x0 + len(text) * 6):
            offset = (y * width + x) * 3
            if pixels[offset:offset + 3] == foreground:
                matches += 1
    if matches < max(6, len(text)):
        raise RuntimeError(f"console text is not visible in the captured window: {text!r} ({matches} pixels)")
    return matches


def click(sock: socket.socket, buffer: bytes, origin: tuple[int, int],
          target: tuple[int, int], request: int) -> bytes:
    return gui.qmp_click_at(sock, buffer, origin, target, request)


def menu_click(sock: socket.socket, buffer: bytes, pointer: tuple[int, int],
               row: int, request: int) -> tuple[bytes, tuple[int, int]]:
    start = (54, SCREEN[1] - 20)
    buffer = click(sock, buffer, pointer, start, request)
    target = (54, gui.start_menu_item_center(SCREEN[1], row))
    buffer = click(sock, buffer, start, target, request + 10)
    return buffer, target


def send_key(sock: socket.socket, buffer: bytes, qcode: str, request: int) -> bytes:
    buffer = gui.qmp_events(sock, buffer, [gui.key_event(qcode, True)], request)
    return gui.qmp_events(sock, buffer, [gui.key_event(qcode, False)], request + 1)


def main() -> None:
    if not WINDOWS_NATIVE:
        raise SystemExit("GUI-09 acceptance requires native Windows and QEMU 11.1")
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    tracked = subprocess.check_output(
        ["git", "status", "--porcelain=v1", "--untracked-files=no"], cwd=REPO, text=True
    ).strip()
    if tracked:
        raise SystemExit("GUI-09 verification requires all tracked source changes committed")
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
        built = subprocess.run(build_command, cwd=REPO, env=os.environ.copy(), stdout=log,
                               stderr=subprocess.STDOUT)
    if built.returncode:
        raise SystemExit(f"GUI-09 native build failed; see {build_log}")
    artifacts = CACHE / "artifacts"
    build = json.loads((artifacts / "build-result.json").read_text(encoding="utf-8"))
    if build.get("source_sha") != source_sha or build.get("mode") != "gui":
        raise RuntimeError("native build provenance does not match the committed GUI-09 source")

    serial, stdout, stderr = (EVIDENCE / name for name in ("serial.log", "qemu-stdout.log", "qemu-stderr.log"))
    for path in (serial, stdout, stderr):
        path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    qemu_command, process = gui.launch_gui(qemu, artifacts / "m01-bios.img", serial, stdout, stderr, port)
    sock = None
    screenshots: dict[str, dict] = {}
    interactions: dict[str, object] = {}
    pointer = (640, 360)
    try:
        gui.wait_serial(serial, "GUI|INPUT|IRQ|READY|PASS", process, TIMEOUT)
        gui.wait_serial(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", process, TIMEOUT)
        sock = gui.read_qmp(port)
        greeting, buffer = gui.qmp_read_line(sock, b"")
        if "QMP" not in greeting:
            raise RuntimeError("QMP greeting was not received")
        _, buffer = gui.qmp_execute(sock, buffer, "qmp_capabilities", request_id=1)

        offset = gui.serial_offset(serial)
        buffer, pointer = menu_click(sock, buffer, pointer, DOS_MENU_ROW, 10)
        text = gui.wait_serial_after(serial, "GUI|APP|OPENED|0000000000000100", offset, process, TIMEOUT)
        if "GUI|DOS09|STATUS|WAITING" not in text:
            gui.wait_serial_after(serial, "GUI|DOS09|STATUS|WAITING", offset, process, TIMEOUT)
        console_window = 0x100
        bounds = gui.app_bounds_from_serial(text, console_window)
        if gui.last_marker_hex(text, "GUI|DOS09|PROMPT_MATCH|") != 1:
            raise RuntimeError("DOS console did not reach the prompt with matching fixture output")
        buffer, screenshots["console_waiting"], pixels = save_screenshot(sock, buffer, "gui-09-01-waiting", 20)
        prompt_pixels = require_visible_console_text(pixels, SCREEN[0], bounds, "Press a key:")

        # A separately focused Calculator receives this key; the waiting DOS
        # session must keep its input FIFO empty and instruction state stable.
        buffer, pointer = menu_click(sock, buffer, pointer, 5, 30)
        text = gui.wait_serial(serial, "GUI|APP|OPENED|0000000000000101", process, TIMEOUT)
        buffer = send_key(sock, buffer, "a", 50)
        # One Counter icon click activates the existing 10 Hz double-click timer.
        icon = (1223, 47)
        buffer = click(sock, buffer, pointer, icon, 60)
        pointer = icon
        text = wait_marker_count(serial, "GUI|DOS09|WAIT_TICK", 3, process)
        waiting = require_waiting_stable(text)
        interactions["waiting_scheduler"] = waiting

        # Close the waiting session and prove the workspace lease is returned.
        close = (bounds[0] + bounds[2] - 15, bounds[1] + 13)
        buffer = click(sock, buffer, pointer, close, 80)
        pointer = close
        text = gui.wait_serial(serial, f"GUI|WINDOW|CLOSED|{console_window:016x}", process, TIMEOUT)
        text = gui.wait_serial(serial, "GUI|DOS09|WORKSPACE_ACTIVE_AFTER_CLOSE|0000000000000000", process, TIMEOUT)
        interactions["cancelled_waiting_session"] = True

        # Reopen and submit A to the focused console; all work is still sliced.
        offset = gui.serial_offset(serial)
        buffer, pointer = menu_click(sock, buffer, pointer, DOS_MENU_ROW, 90)
        text = gui.wait_serial_after(serial, "GUI|APP|OPENED|0000000000000102", offset, process, TIMEOUT)
        if "GUI|DOS09|STATUS|WAITING" not in text[offset:]:
            gui.wait_serial_after(serial, "GUI|DOS09|STATUS|WAITING", offset, process, TIMEOUT)
        second_window = 0x102
        second_bounds = gui.app_bounds_from_serial(text, second_window)
        buffer, screenshots["console_relaunched"], pixels = save_screenshot(sock, buffer, "gui-09-02-relaunched", 115)
        require_visible_console_text(pixels, SCREEN[0], second_bounds, "Press a key:")
        title = (second_bounds[0] + 46, second_bounds[1] + 12)
        buffer = click(sock, buffer, pointer, title, 110)
        pointer = title
        buffer = gui.qmp_events(sock, buffer, [gui.key_event("shift", True)], 120)
        buffer = send_key(sock, buffer, "a", 122)
        buffer = gui.qmp_events(sock, buffer, [gui.key_event("shift", False)], 124)
        text = gui.wait_serial(serial, "GUI|DOS09|OUTPUT_MATCH|0000000000000001", process, TIMEOUT)
        if "GUI|DOS09|STATUS|COMPLETED" not in text:
            raise RuntimeError("interactive DOS session did not report completion")
        if gui.last_marker_hex(text, "GUI|DOS09|EXIT_CODE|") != 0:
            raise RuntimeError("interactive DOS fixture did not exit with code zero")
        if gui.last_marker_hex(text, "GUI|DOS09|AH01_CALLS|") != 1:
            raise RuntimeError("interactive DOS fixture did not service AH=01 exactly once")
        if gui.last_marker_hex(text, "GUI|DOS09|ACCEPTED_INPUT|") != 1:
            raise RuntimeError("focused ASCII input was not accepted exactly once")
        time.sleep(0.2)
        buffer, screenshots["console_completed"], pixels = save_screenshot(sock, buffer, "gui-09-03-completed", 130)
        output_pixels = require_visible_console_text(pixels, SCREEN[0], second_bounds, "You pressed: A", 1)
        interactions["completed_exit_code"] = 0
        interactions["accepted_input"] = 1
        interactions["visible_text_pixels"] = {"prompt": prompt_pixels, "echo": output_pixels}

        complete_log = serial.read_text(encoding="utf-8", errors="replace")
        if "GUI|DOS09|OUTPUT_MATCH|0000000000000001" not in complete_log:
            raise RuntimeError("completed output was not recorded in the guest transcript")
        sock.sendall(b'{"execute":"quit","id":500}\r\n')
        sock.close()
        sock = None
        exit_code = process.wait(timeout=TIMEOUT)
        if exit_code != 0:
            raise RuntimeError(f"QEMU exited with {exit_code} after QMP quit")
        result = {
            "schema": "protoos-gui09-native-qemu-v1",
            "source_sha": source_sha,
            "qemu_version": observed_qemu,
            "build": build,
            "build_log_sha256": sha256(build_log),
            "qemu_command": qemu_command,
            "serial_sha256": sha256(serial),
            "serial_bytes": serial.stat().st_size,
            "interactions": interactions,
            "screenshots": screenshots,
            "verdict": "PASS",
        }
        (EVIDENCE / "result.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        (EVIDENCE / "commands.json").write_text(json.dumps({"build": build_command, "qemu": qemu_command,
            "flow": ["boot GUI", "open DOS Console from Start row 9", "verify waiting prompt and capture",
                     "open Calculator and verify unfocused input is not queued", "observe stable guest counters over PIT ticks",
                     "close waiting console and verify lease cleanup", "relaunch, send focused A, verify output and exit 0",
                     "capture completed transcript"]}, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result, indent=2, sort_keys=True))
    finally:
        if sock is not None:
            sock.close()
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()


if __name__ == "__main__":
    main()
