#!/usr/bin/env python3
"""Focused native QEMU acceptance for GUI-08 windowed DOS execution."""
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
CACHE = Path(os.environ.get("GUI08_CACHE_DIR", Path.home() / ".cache/protoos-gui08"))
EVIDENCE = Path(os.environ.get("GUI08_EVIDENCE_DIR", REPO / "docs/gui/evidence/gui-08/native-qemu"))
TIMEOUT = 45
SCREEN = (1280, 720)
DOS_MENU_ROW = 8


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def require_execution_record(text: str, occurrence: int, window_id: int) -> dict[str, int]:
    """Require actual fixture/load/INT/output/exit proof, not AppOpened alone."""
    def values(prefix: str) -> list[int]:
        return [int(value, 16) for value in re.findall(
            rf"^{re.escape(prefix)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE
        )]

    expected = {
        "GUI|DOS|COM_BYTES|": 53,
        "GUI|DOS|FIXTURE_LOADED|": 1,
        "GUI|DOS|INSTRUCTIONS|": 9,
        "GUI|DOS|AH09_CALLS|": 1,
        "GUI|DOS|AH4C_CALLS|": 1,
        "GUI|DOS|OUTPUT_BYTES|": 24,
        "GUI|DOS|EXIT_CODE|": 42,
        "GUI|DOS|WORKSPACES_ACTIVE|": 0,
        "GUI|DOS|INPUT_DROPS_DURING_RUN|": 0,
    }
    record: dict[str, int] = {}
    for prefix, value in expected.items():
        observed = values(prefix)
        if len(observed) < occurrence or observed[occurrence - 1] != value:
            raise RuntimeError(f"DOS execution evidence {prefix!r} occurrence {occurrence} was {observed}")
        record[prefix.removeprefix("GUI|DOS|").strip("|").lower()] = observed[occurrence - 1]
    timings = values("GUI|DOS|EVENT_ELAPSED_TSC_TICKS|")
    if len(timings) < occurrence:
        raise RuntimeError("DOS event execution timing marker is missing")
    record["event_elapsed_tsc_ticks"] = timings[occurrence - 1]
    lines = text.splitlines()
    execution_indexes = [index for index, line in enumerate(lines) if line == "GUI|DOS|EXECUTION|PASS"]
    if len(execution_indexes) < occurrence:
        raise RuntimeError(f"missing actual DOS execution pass marker {occurrence}")
    execution_index = execution_indexes[occurrence - 1]
    opens = [re.fullmatch(r"GUI\|APP\|OPENED\|([0-9a-f]{16})", line)
             for line in lines[:execution_index]]
    opens = [match.group(1) for match in opens if match]
    if not opens or int(opens[-1], 16) != window_id:
        raise RuntimeError(f"DOS window-open evidence occurrence {occurrence} does not match {window_id:#x}")
    return record


def save_screenshot(sock: socket.socket, buffer: bytes, name: str, request_id: int) -> tuple[bytes, dict, bytes]:
    ppm = EVIDENCE / f"{name}.ppm"
    png = EVIDENCE / f"{name}.png"
    buffer = gui.qmp_screendump(sock, buffer, ppm, request_id)
    width, height, pixels = gui.parse_ppm(ppm)
    if (width, height) != SCREEN:
        raise RuntimeError(f"unexpected guest display size: {width}x{height}")
    gui.write_png(png, width, height, pixels)
    ppm.unlink()
    return buffer, {"path": png.name, "sha256": sha256(png), "width": width, "height": height}, pixels


def require_visible_dos_text(
    pixels: bytes, width: int, bounds: tuple[int, int, int, int], text: str, line_offset: int
) -> int:
    """Require captured fixed-font foreground pixels at the DOS text position."""
    x0 = bounds[0] + 2 + 12
    y0 = bounds[1] + 34 + 2 + line_offset
    foreground = bytes((20, 43, 57))  # Initial ProtoOS Blue theme text color.
    matches = 0
    for y in range(y0, y0 + 7):
        for x in range(x0, x0 + len(text) * 6):
            offset = (y * width + x) * 3
            if pixels[offset:offset + 3] == foreground:
                matches += 1
    if matches < max(8, len(text) * 2):
        raise RuntimeError(f"DOS text is not visibly rendered in its window: {text!r} ({matches} foreground pixels)")
    return matches


def click(sock: socket.socket, buffer: bytes, origin: tuple[int, int], target: tuple[int, int], request: int) -> bytes:
    return gui.qmp_click_at(sock, buffer, origin, target, request)


def main() -> None:
    if not WINDOWS_NATIVE:
        raise SystemExit("GUI-08 acceptance requires native Windows and QEMU 11.1")
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    # Ignore pre-existing untracked cache artifacts while requiring every
    # tracked source and the index to match the committed build revision.
    tracked = subprocess.check_output(
        ["git", "status", "--porcelain=v1", "--untracked-files=no"], cwd=REPO, text=True
    ).strip()
    if tracked:
        raise SystemExit("GUI-08 verification requires all tracked source changes committed")
    qemu = qemu_path()
    observed_qemu = verify_qemu_version(qemu_version(qemu))
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    CACHE.mkdir(parents=True, exist_ok=True)
    os.environ["PROTOOS_M01_SOURCE_SHA"] = source_sha
    os.environ["M01_CACHE_DIR"] = str(CACHE)
    os.environ["PROTOOS_NATIVE_WINDOWS"] = "1"
    build_log = EVIDENCE / "build.log"
    command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui"]
    with build_log.open("wb") as log:
        built = subprocess.run(command, cwd=REPO, env=os.environ.copy(), stdout=log, stderr=subprocess.STDOUT)
    if built.returncode:
        raise SystemExit(f"GUI-08 native build failed; see {build_log}")
    artifact_dir = CACHE / "artifacts"
    build = json.loads((artifact_dir / "build-result.json").read_text(encoding="utf-8"))
    if build.get("source_sha") != source_sha or build.get("mode") != "gui":
        raise RuntimeError("native build provenance does not match the committed GUI-08 source")

    serial, stdout, stderr = (EVIDENCE / name for name in ("serial.log", "qemu-stdout.log", "qemu-stderr.log"))
    for path in (serial, stdout, stderr):
        path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    qemu_command, process = gui.launch_gui(qemu, artifact_dir / "m01-bios.img", serial, stdout, stderr, port)
    sock: socket.socket | None = None
    screenshots: dict[str, dict] = {}
    interactions: dict[str, object] = {}
    pointer = (640, 360)
    try:
        text = gui.wait_serial(serial, "GUI|INPUT|IRQ|READY|PASS", process, TIMEOUT)
        text = gui.wait_serial(serial, "GUI|DESKTOP|READY|PASS", process, TIMEOUT)
        text = gui.wait_serial(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", process, TIMEOUT)
        sock = gui.read_qmp(port)
        buffer = b""
        greeting, buffer = gui.qmp_read_line(sock, buffer)
        if "QMP" not in greeting:
            raise RuntimeError("QMP greeting was not received")
        _, buffer = gui.qmp_execute(sock, buffer, "qmp_capabilities", request_id=1)
        buffer, screenshots["desktop"], desktop_pixels = save_screenshot(sock, buffer, "gui-08-01-desktop", 2)

        start = (54, SCREEN[1] - 20)
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, start, 10)
        pointer = start
        text = gui.wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", offset, process, TIMEOUT)
        dos_item = (54, gui.start_menu_item_center(SCREEN[1], DOS_MENU_ROW))
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, dos_item, 20)
        pointer = dos_item
        text = gui.wait_serial_after(serial, "GUI|DOS|EXECUTION|PASS", offset, process, TIMEOUT)
        dos_window = 0x100
        dos_bounds = gui.app_bounds_from_serial(text, dos_window)
        first_record = require_execution_record(text, 1, 0x100)
        offset = gui.serial_offset(serial)
        buffer = gui.qmp_events(sock, buffer, [gui.key_event("tab", True)], 29)
        buffer = gui.qmp_events(sock, buffer, [gui.key_event("tab", False)], 30)
        gui.wait_serial_after(serial, "GUI|INPUT|KEY_EVENT|HANDLED|PASS", offset, process, TIMEOUT)
        buffer, screenshots["dos_hello"], dos_pixels = save_screenshot(sock, buffer, "gui-08-02-dos-hello", 31)
        visible_output = require_visible_dos_text(dos_pixels, SCREEN[0], dos_bounds, "HELLO FROM PROTOOS DOS", 40)
        visible_exit = require_visible_dos_text(dos_pixels, SCREEN[0], dos_bounds, "EXIT CODE: 0X2A (42)", 68)
        interactions["visible_text_pixels"] = {"output": visible_output, "exit": visible_exit}
        interactions["first_execution"] = first_record

        # Change the shared shell theme while the DOS window remains open.
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, start, 40)
        pointer = start
        gui.wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", offset, process, TIMEOUT)
        appearance = (54, gui.start_menu_item_center(SCREEN[1], 3))
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, appearance, 50)
        pointer = appearance
        gui.wait_serial_after(serial, "GUI|APP|OPENED|0000000000000002", offset, process, TIMEOUT)
        for key_name, request in (("tab", 55), ("ret", 57)):
            buffer = gui.qmp_events(sock, buffer, [gui.key_event(key_name, True)], request)
            buffer = gui.qmp_events(sock, buffer, [gui.key_event(key_name, False)], request + 1)
        text = gui.wait_serial_after(serial, "GUI|THEME|CHANGED|", offset, process, TIMEOUT)
        interactions["theme_change"] = gui.last_marker_hex(text, "GUI|THEME|CHANGED|")
        buffer, screenshots["dos_hello_theme_changed"], _ = save_screenshot(sock, buffer, "gui-08-03-theme", 60)

        # Drag and minimize/restore the DOS application through normal chrome.
        title = (dos_bounds[0] + 100, dos_bounds[1] + 12)
        buffer = gui.qmp_move_pointer(sock, buffer, pointer, title, 70)
        buffer = gui.qmp_events(sock, buffer, [gui.mouse_button(True)], 71)
        moved_title = (title[0] + 36, title[1] + 24)
        buffer = gui.qmp_move_pointer(sock, buffer, title, moved_title, 72)
        buffer = gui.qmp_events(sock, buffer, [gui.mouse_button(False)], 73)
        pointer = moved_title
        text = gui.wait_serial(serial, f"GUI|WINDOW|MOVED|{dos_window:016x}", process, TIMEOUT)
        interactions["moved"] = True
        moved_bounds = (
            dos_bounds[0] + 36,
            dos_bounds[1] + 24,
            dos_bounds[2],
            dos_bounds[3],
        )
        minimize = (moved_bounds[0] + moved_bounds[2] - 59, moved_bounds[1] + 13)
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, minimize, 80)
        pointer = minimize
        gui.wait_serial_after(serial, f"GUI|WINDOW|MINIMIZED|{dos_window:016x}", offset, process, TIMEOUT)
        taskbar = (112 + 2 * 116 + 56, SCREEN[1] - 20)
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, taskbar, 90)
        pointer = taskbar
        text = gui.wait_serial_after(serial, f"GUI|WINDOW|RESTORED|{dos_window:016x}", offset, process, TIMEOUT)
        interactions["minimize_restore"] = True
        buffer, screenshots["dos_hello_restored"], _ = save_screenshot(sock, buffer, "gui-08-04-restored", 100)

        # Close DOS, use a native Counter, then relaunch DOS into a fresh session.
        close = (moved_bounds[0] + moved_bounds[2] - 15, moved_bounds[1] + 13)
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, close, 110)
        pointer = close
        text = gui.wait_serial_after(serial, f"GUI|WINDOW|CLOSED|{dos_window:016x}", offset, process, TIMEOUT)
        interactions["closed"] = True

        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, start, 120)
        pointer = start
        gui.wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", offset, process, TIMEOUT)
        counter = (54, gui.start_menu_item_center(SCREEN[1], 5))
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, counter, 130)
        pointer = counter
        text = gui.wait_serial_after(serial, "GUI|APP|OPENED|0000000000000101", offset, process, TIMEOUT)
        counter_bounds = gui.app_bounds_from_serial(text, 0x101)
        counter_theme = "classic" if interactions["theme_change"] == 0 else "blue"
        button = gui.counter_increment_bounds(counter_bounds, counter_theme)
        button_center = (button[0] + button[2] // 2, button[1] + button[3] // 2)
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, button_center, 140)
        pointer = button_center
        text = gui.wait_serial_after(serial, "GUI|APP|COUNTER|VALUE|0000000000000001", offset, process, TIMEOUT)
        interactions["native_counter"] = 1

        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, start, 150)
        pointer = start
        gui.wait_serial_after(serial, "GUI|START_MENU|OPEN|PASS", offset, process, TIMEOUT)
        dos_item = (54, gui.start_menu_item_center(SCREEN[1], DOS_MENU_ROW))
        offset = gui.serial_offset(serial)
        buffer = click(sock, buffer, pointer, dos_item, 160)
        pointer = dos_item
        text = gui.wait_serial_after(serial, "GUI|DOS|EXECUTION|PASS", offset, process, TIMEOUT)
        second = require_execution_record(text, 2, 0x102)
        first_functional = {key: value for key, value in first_record.items() if key != "event_elapsed_tsc_ticks"}
        second_functional = {key: value for key, value in second.items() if key != "event_elapsed_tsc_ticks"}
        if second_functional != first_functional:
            raise RuntimeError(f"relaunch result was not fresh and identical: {second} != {first_record}")
        if gui.marker_hex(text, "GUI|MEMORY|DESKTOP_STATE_BYTES|") == 0:
            raise RuntimeError("desktop state metric missing")
        interactions["second_execution"] = second
        interactions["input_queue_dropped"] = gui.last_marker_hex(text, "GUI|METRIC|QUEUE_DROPPED|")
        interactions["final_desktop_usable"] = True
        buffer, screenshots["dos_hello_relaunch"], _ = save_screenshot(sock, buffer, "gui-08-05-relaunch", 170)

        serial_text = serial.read_text(encoding="utf-8", errors="replace")
        if serial_text.count("GUI|DOS|EXECUTION|PASS") != 2:
            raise RuntimeError("expected exactly two actual DOS execution markers")
        if serial_text.count("GUI|DOS|EXECUTION|FAIL"):
            raise RuntimeError("guest reported a DOS execution failure")
        # The final serial log is complete before the result file is recorded.
        sock.sendall(b'{"execute":"quit","id":500}\r\n')
        sock.close()
        sock = None
        exit_code = process.wait(timeout=TIMEOUT)
        if exit_code != 0:
            raise RuntimeError(f"QEMU exited with {exit_code} after QMP quit")
        result = {
            "schema": "protoos-gui08-native-qemu-v1",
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
        (EVIDENCE / "commands.json").write_text(
            json.dumps({"build": command, "qemu": qemu_command,
                        "flow": ["boot GUI", "open DOS Hello from Start", "require loaded-fixture/instruction/INT/output/exit markers",
                                 "capture output and exit status", "open Appearance and change theme with Tab+Enter",
                                 "move, minimize, restore and close DOS window",
                                 "increment native Counter", "relaunch DOS Hello and require a second fresh execution"]},
                       sort_keys=True, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result, sort_keys=True, indent=2))
    finally:
        if sock:
            sock.close()
        if process.poll() is None:
            process.kill()
            process.wait()
        for stream in getattr(process, "_gui_log_streams", ()):
            stream.close()


if __name__ == "__main__":
    main()
