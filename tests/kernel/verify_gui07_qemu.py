#!/usr/bin/env python3
"""Bounded native QEMU acceptance for GUI-07 filesystem-to-desktop flow."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import time

import verify_gui_qemu as gui
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-gui07"))
FIXTURES = Path(os.environ.get("GUI07_FIXTURE_DIR", Path.home() / ".cache/protoos-gui07/fixtures"))
EVIDENCE = Path(os.environ.get("GUI07_EVIDENCE_DIR", REPO / "target/evidence/gui-07/native-qemu"))
TIMEOUT = 45


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def require_exact_line_counts(
    text: str, expected: dict[str, int]
) -> None:
    """Require exact complete-line counts independent of CRLF/LF."""
    lines = text.splitlines()
    for marker, expected_count in expected.items():
        count = lines.count(marker)
        if count != expected_count:
            raise RuntimeError(
                f"expected {expected_count} serial lines {marker!r}, found {count}"
            )


def wait_path(path: Path, expected: str, process: subprocess.Popen, timeout: float = TIMEOUT) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if expected in text:
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before {expected!r}: {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {expected!r}")


def wait_filesystem_render(
    serial: Path, window_id: int, offset: int, process: subprocess.Popen
) -> str:
    return gui.wait_serial_after(
        serial, f"GUI|FILESYSTEM|RENDERED|{window_id:016x}", offset, process, TIMEOUT
    )


def screenshot(
    sock: socket.socket, buffer: bytes, name: str, request_id: int, keep_ppm: bool = False
) -> tuple[bytes, dict]:
    ppm = EVIDENCE / f"{name}.ppm"
    png = EVIDENCE / f"{name}.png"
    buffer = gui.qmp_screendump(sock, buffer, ppm, request_id)
    width, height, pixels = gui.parse_ppm(ppm)
    gui.write_png(png, width, height, pixels)
    if not keep_ppm:
        ppm.unlink()
    return buffer, {"path": png.name, "sha256": sha256(png), "width": width, "height": height}


def key(sock: socket.socket, buffer: bytes, qcode: str, request_id: int) -> bytes:
    buffer = gui.qmp_events(sock, buffer, [gui.key_event(qcode, True)], request_id)
    return gui.qmp_events(sock, buffer, [gui.key_event(qcode, False)], request_id + 1)


def main() -> None:
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if subprocess.check_output(["git", "status", "--porcelain=v1"], cwd=REPO, text=True).strip():
        raise SystemExit("GUI-07 native verification requires a clean, committed source tree")
    manifest = json.loads((FIXTURES / "manifest.json").read_text(encoding="utf-8"))
    disk = FIXTURES / manifest["image"]
    if sha256(disk) != manifest["image_sha256"]:
        raise SystemExit("GUI-07 fixture hash does not match its manifest")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    CACHE.mkdir(parents=True, exist_ok=True)
    ARTIFACTS = CACHE / "artifacts"
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    os.environ["PROTOOS_M01_SOURCE_SHA"] = source_sha
    os.environ["M01_CACHE_DIR"] = str(CACHE)
    os.environ["S01_RAMDISK_PATH"] = str(disk)
    os.environ["PROTOOS_NATIVE_WINDOWS"] = os.environ.get("PROTOOS_NATIVE_WINDOWS", "1")
    os.environ["GUI_EVIDENCE_DIR"] = str(EVIDENCE)
    build_command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui"]
    build_log = EVIDENCE / "build.log"
    with build_log.open("wb") as output:
        build = subprocess.run(build_command, cwd=REPO, env=os.environ.copy(), stdout=output, stderr=subprocess.STDOUT)
    if build.returncode:
        raise SystemExit(f"GUI-07 build failed; see {build_log}")
    build_result = json.loads((ARTIFACTS / "build-result.json").read_text(encoding="utf-8"))
    if build_result.get("source_sha") != source_sha or build_result.get("mode") != "gui":
        raise SystemExit("build provenance does not match current committed source")
    qemu_ver = verify_qemu_version()
    serial, stdout, stderr = (EVIDENCE / name for name in ("serial.log", "qemu-stdout.log", "qemu-stderr.log"))
    for path in (serial, stdout, stderr):
        path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    command, process = gui.launch_gui(qemu_path(), ARTIFACTS / "m01-bios.img", serial, stdout, stderr, port)
    captures: list[dict] = []
    latency_starts: dict[int, int] = {}
    operation_latencies: list[dict[str, int | str]] = []

    def mark() -> int:
        offset = gui.serial_offset(serial)
        latency_starts[offset] = time.perf_counter_ns()
        return offset

    screenshots: dict[str, dict] = {}
    qmp: socket.socket | None = None
    try:
        text = wait_path(serial, "GUI|INPUT|IRQ|READY|PASS", process)
        text = wait_path(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", process)
        qmp = gui.read_qmp(port)
        buffer = b""
        greeting, buffer = gui.qmp_read_line(qmp, buffer)
        if "QMP" not in greeting:
            raise RuntimeError(f"invalid QMP greeting: {greeting}")
        _, buffer = gui.qmp_execute(qmp, buffer, "qmp_capabilities", request_id=1)
        buffer, screenshots["desktop"] = screenshot(qmp, buffer, "desktop", 2)
        required_boot = [
            "S01|G0|POST_CR3_BOUNDARY_READS|PASS",
            "S01|G0|ALLOCATOR|NO_ALLOCATE_OR_RELEASE|PASS",
            "GUI|FILESYSTEM|MOUNTED",
            "GUI|FILESYSTEM|ROOT_COUNT|",
            "GUI|FILESYSTEM|S01_PARSER|PASS",
            "GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS",
            "GUI|INPUT|IRQ|READY|PASS",
        ]
        if any(marker not in text for marker in required_boot):
            raise RuntimeError("combined GUI/FAT boot markers are incomplete")

        # Open File Explorer from the actual Start menu and load its root page.
        height = screenshots["desktop"]["height"]
        buffer = gui.qmp_click_at(qmp, buffer, (640, 360), (54, height - 20), 10)
        text = wait_path(serial, "GUI|START_MENU|OPEN|PASS", process)
        menu_y = height - 40 - (14 + 12 * 30)
        explorer_y = menu_y + 6 + 7 * 30 + 14
        buffer = gui.qmp_click_at(qmp, buffer, (54, height - 20), (54, explorer_y), 20)
        text = wait_path(serial, "GUI|APP|OPENED|0000000000000100", process)
        text = wait_path(serial, "GUI|FILESYSTEM|DIRECTORY|PASS", process)
        text = wait_filesystem_render(serial, 0x100, 0, process)
        root_bounds = gui.app_bounds_from_serial(text, 0x100)
        if "GUI|FILESYSTEM|PATH|/\r\n" not in text and "GUI|FILESYSTEM|PATH|/\n" not in text:
            raise RuntimeError("Explorer did not enumerate the FAT root")
        buffer, screenshots["explorer-root"] = screenshot(qmp, buffer, "explorer-root", 30)

        pointer = (54, explorer_y)
        request_id = 200

        def click(target: tuple[int, int], button: str = "left") -> None:
            nonlocal buffer, pointer, request_id
            buffer = gui.qmp_click_at(qmp, buffer, pointer, target, request_id, button=button)
            pointer = target
            request_id += 64

        def drag(origin: tuple[int, int], target: tuple[int, int]) -> None:
            nonlocal buffer, pointer, request_id
            buffer = gui.qmp_move_pointer(qmp, buffer, pointer, origin, request_id)
            request_id += 16
            buffer = gui.qmp_events(qmp, buffer, [gui.mouse_button(True)], request_id)
            request_id += 1
            buffer = gui.qmp_move_pointer(qmp, buffer, origin, target, request_id)
            request_id += 16
            buffer = gui.qmp_events(qmp, buffer, [gui.mouse_button(False)], request_id)
            request_id += 1
            pointer = target

        def press(qcode: str) -> None:
            nonlocal buffer, request_id
            buffer = key(qmp, buffer, qcode, request_id)
            request_id += 4

        def wait_after(marker: str, offset: int) -> str:
            text = gui.wait_serial_after(serial, marker, offset, process, TIMEOUT)
            started = latency_starts.get(offset)
            if started is not None:
                operation_latencies.append({
                    "marker": marker,
                    "elapsed_ns": time.perf_counter_ns() - started,
                })
            return text

        def wait_fs(window_id: int, offset: int) -> str:
            text = wait_filesystem_render(serial, window_id, offset, process)
            started = latency_starts.get(offset)
            if started is not None:
                operation_latencies.append({
                    "marker": f"GUI|FILESYSTEM|RENDERED|{window_id:016x}",
                    "elapsed_ns": time.perf_counter_ns() - started,
                })
            return text

        def take(name: str, keep_ppm: bool = False) -> dict:
            nonlocal buffer, request_id
            buffer, record = screenshot(qmp, buffer, name, request_id, keep_ppm=keep_ppm)
            request_id += 4
            screenshots[name] = record
            return record

        # DOCUMENTS is the first deterministic root entry; use real guest keys.
        documents_offset = mark()
        press("down")
        time.sleep(0.1)
        take("explorer-root-selection")
        if screenshots["explorer-root-selection"]["sha256"] == screenshots["explorer-root"]["sha256"]:
            raise RuntimeError("Explorer selection did not alter visible framebuffer pixels")
        # Confirm the native pointer double-click path as well as keyboard
        # selection. Two complete clicks must enter the first selected row.
        documents_row = (root_bounds[0] + 24, root_bounds[1] + 124)
        click(documents_row)
        click(documents_row)
        text = wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", documents_offset)
        text = wait_filesystem_render(serial, 0x100, documents_offset, process)
        take("explorer-documents")
        projects_offset = mark()
        press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS/PROJECTS", projects_offset)
        text = wait_filesystem_render(serial, 0x100, projects_offset, process)
        take("explorer-projects")
        document_offset = mark()
        press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", document_offset)
        text = wait_filesystem_render(serial, 0x100, document_offset, process)
        expected_fnv = 0xcbf29ce484222325
        for byte in (FIXTURES / "payloads/PROTOOS.TXT").read_bytes():
            expected_fnv = ((expected_fnv ^ byte) * 0x100000001b3) & 0xffffffffffffffff
        actual_fnv = gui.last_marker_hex(text, "GUI|FILESYSTEM|DOCUMENT|FNV64|")
        if actual_fnv != expected_fnv:
            raise RuntimeError(f"document bytes differ from fixture: {actual_fnv:016x} != {expected_fnv:016x}")
        take("document-top")
        for index in range(10):
            press("down")
        time.sleep(0.1)
        take("document-scrolled")
        # PNG captures are retained; hash inequality plus the serial file hash
        # proves scroll changed the rendered region while the content checksum
        # proves the visible text came from the FAT file.
        if screenshots["document-top"]["sha256"] == screenshots["document-scrolled"]["sha256"]:
            raise RuntimeError("document scroll did not change the captured framebuffer")
        content_open = {
            "path": "DOCUMENTS/PROJECTS/PROTOOS.TXT",
            "bytes": len((FIXTURES / "payloads/PROTOOS.TXT").read_bytes()),
            "sha256": manifest["document_sha256"],
            "guest_fnv64": f"{actual_fnv:016x}",
        }
        close_first_viewer = mark()
        press("esc")
        text = wait_after("GUI|WINDOW|CLOSED|0000000000000101", close_first_viewer)
        # Escape closes the read-only viewer; Explorer remains an independent
        # runtime instance and can navigate upward without a stale file handle.
        parent_projects = mark()
        press("backspace")
        text = wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", parent_projects)
        text = wait_fs(0x100, parent_projects)

        # Open a second, distinct FAT document in a second viewer instance.
        # DOCUMENTS contains PROJECTS followed by ABOUT.TXT in this image.
        about_offset = mark()
        press("down")
        press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", about_offset)
        text = wait_fs(0x100, about_offset)
        about = (FIXTURES / "payloads/ABOUT.TXT").read_bytes()
        about_fnv = 0xcbf29ce484222325
        for byte in about:
            about_fnv = ((about_fnv ^ byte) * 0x100000001b3) & 0xffffffffffffffff
        if gui.last_marker_hex(text, "GUI|FILESYSTEM|DOCUMENT|FNV64|") != about_fnv:
            raise RuntimeError("ABOUT.TXT viewer content does not match the FAT fixture")
        take("document-about")
        close_second_viewer = mark()
        press("esc")
        wait_after("GUI|WINDOW|CLOSED|0000000000000102", close_second_viewer)

        # Back at root, exercise a real unsupported binary and a directory
        # larger than one page using the same mounted FAT volume.
        back_documents = mark()
        press("backspace")
        wait_after("GUI|FILESYSTEM|PATH|/", back_documents)
        wait_fs(0x100, back_documents)
        examples_offset = mark()
        press("down")
        press("down")
        press("ret")
        wait_after("GUI|FILESYSTEM|PATH|EXAMPLES", examples_offset)
        wait_fs(0x100, examples_offset)
        binary_offset = mark()
        press("down")
        press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|DOCUMENT|UNSUPPORTED_TYPE", binary_offset)
        text = wait_fs(0x100, binary_offset)
        take("unsupported-binary")
        back_examples = mark()
        press("backspace")
        wait_after("GUI|FILESYSTEM|PATH|/", back_examples)
        wait_fs(0x100, back_examples)
        many_offset = mark()
        for _ in range(4):
            press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|PATH|MANYFILES", many_offset)
        text = wait_fs(0x100, many_offset)
        take("many-files-page-1")
        next_page = mark()
        press("right")
        text = wait_after("GUI|FILESYSTEM|PATH|MANYFILES", next_page)
        text = wait_fs(0x100, next_page)
        take("many-files-page-2")
        if screenshots["many-files-page-1"]["sha256"] == screenshots["many-files-page-2"]["sha256"]:
            raise RuntimeError("directory page 2 did not change the rendered file list")
        previous_page = mark()
        press("left")
        wait_after("GUI|FILESYSTEM|PATH|MANYFILES", previous_page)
        wait_fs(0x100, previous_page)
        back_many = mark()
        press("backspace")
        wait_after("GUI|FILESYSTEM|PATH|/", back_many)
        wait_fs(0x100, back_many)

        # A second Explorer gets its own location. Return to the first window,
        # navigate it elsewhere, close it, and prove the second survives.
        second_explorer_start = mark()
        click((54, height - 20))
        wait_after("GUI|START_MENU|OPEN|PASS", second_explorer_start)
        second_explorer_open = mark()
        click((54, explorer_y))
        text = wait_after("GUI|APP|OPENED|0000000000000103", second_explorer_open)
        second_bounds = gui.app_bounds_from_serial(text, 0x103)
        wait_fs(0x103, second_explorer_open)
        second_documents = mark()
        press("down")
        press("ret")
        wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", second_documents)
        wait_fs(0x103, second_documents)

        first_bounds = gui.app_bounds_from_serial(serial.read_text(encoding="utf-8", errors="replace"), 0x100)
        first_taskbar = (112 + 2 * 116 + 56, height - 20)
        first_focus = mark()
        # The second Explorer may overlap the first exactly. Use the taskbar
        # restore/focus path instead of clicking an obscured title bar.
        click(first_taskbar)
        wait_after("GUI|WINDOW|RESTORED|0000000000000100", first_focus)
        first_examples = mark()
        press("down")
        press("down")
        press("ret")
        wait_after("GUI|FILESYSTEM|PATH|EXAMPLES", first_examples)
        wait_fs(0x100, first_examples)

        close_first_explorer = mark()
        first_close = (first_bounds[0] + first_bounds[2] - 14, first_bounds[1] + 12)
        click(first_close)
        wait_after("GUI|WINDOW|CLOSED|0000000000000100", close_first_explorer)
        second_refresh = mark()
        click((second_bounds[0] + 92, second_bounds[1] + 50))
        wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", second_refresh)
        wait_fs(0x103, second_refresh)
        take("second-explorer-after-first-close")

        # Exercise the surviving Explorer through normal window-manager paths.
        before_move = take("explorer-before-move", keep_ppm=True)
        move_origin = (second_bounds[0] + 150, second_bounds[1] + 12)
        move_target = (move_origin[0] + 48, move_origin[1] + 30)
        move_offset = mark()
        drag(move_origin, move_target)
        wait_after("GUI|WINDOW|MOVED|0000000000000103", move_offset)
        after_move = take("explorer-after-move", keep_ppm=True)
        _, _, before_move_pixels = gui.parse_ppm(EVIDENCE / "explorer-before-move.ppm")
        _, _, after_move_pixels = gui.parse_ppm(EVIDENCE / "explorer-after-move.ppm")
        move_pixels = gui.pixel_difference(before_move_pixels, after_move_pixels)
        if move_pixels < 100:
            raise RuntimeError("Explorer move did not visibly change the framebuffer")

        moved_bounds = (second_bounds[0] + 48, second_bounds[1] + 30, second_bounds[2], second_bounds[3])
        resize_origin = (moved_bounds[0] + moved_bounds[2] - 3, moved_bounds[1] + moved_bounds[3] - 3)
        resize_target = (resize_origin[0] - 100, resize_origin[1] - 80)
        resize_offset = mark()
        drag(resize_origin, resize_target)
        resize_text = wait_after("GUI|WINDOW|RESIZED|0000000000000103", resize_offset)
        resized_width = gui.last_marker_hex(resize_text, "GUI|WINDOW|RESIZE_WIDTH|")
        resized_height = gui.last_marker_hex(resize_text, "GUI|WINDOW|RESIZE_HEIGHT|")
        if not (0 < resized_width < second_bounds[2] and 0 < resized_height < second_bounds[3]):
            raise RuntimeError(f"Explorer resize bounds were invalid: {resized_width}x{resized_height}")
        take("explorer-after-resize")

        explorer_taskbar = (112 + 2 * 116 + 56, height - 20)
        click(explorer_taskbar)
        minimize_bounds = (moved_bounds[0], moved_bounds[1], resized_width, resized_height)
        # Resizing can leave this window behind the Welcome surface. A click
        # in its exposed client area brings its own controls to the foreground.
        click((minimize_bounds[0] + minimize_bounds[2] - 80, minimize_bounds[1] + minimize_bounds[3] - 70))
        minimize_point = (minimize_bounds[0] + minimize_bounds[2] - 59, minimize_bounds[1] + 13)
        minimize_offset = mark()
        click(minimize_point)
        wait_after("GUI|WINDOW|MINIMIZED|0000000000000103", minimize_offset)
        restore_offset = mark()
        click(explorer_taskbar)
        wait_after("GUI|WINDOW|RESTORED|0000000000000103", restore_offset)
        take("explorer-restored")

        # Switch to the other built-in theme and verify visible rendering.
        settings_taskbar = (112 + 1 * 116 + 56, height - 20)
        click(settings_taskbar)
        before_theme = take("before-theme-switch", keep_ppm=True)
        press("tab")
        theme_offset = mark()
        press("ret")
        theme_text = wait_after("GUI|THEME|CHANGED|", theme_offset)
        theme_id = gui.last_marker_hex(theme_text, "GUI|THEME|CHANGED|")
        if theme_id not in (0, 1):
            raise RuntimeError(f"unexpected theme identifier {theme_id}")
        after_theme = take("after-theme-switch", keep_ppm=True)
        _, _, before_theme_pixels = gui.parse_ppm(EVIDENCE / "before-theme-switch.ppm")
        _, _, after_theme_pixels = gui.parse_ppm(EVIDENCE / "after-theme-switch.ppm")
        theme_pixels = gui.pixel_difference(before_theme_pixels, after_theme_pixels)
        if theme_pixels < 100:
            raise RuntimeError("theme switch did not visibly change the framebuffer")

        # Closing and reopening creates a fresh root state and a new runtime
        # instance; the second window above remains independent until closed.
        close_second = mark()
        click((minimize_bounds[0] + minimize_bounds[2] - 80, minimize_bounds[1] + minimize_bounds[3] - 70))
        press("esc")
        wait_after("GUI|WINDOW|CLOSED|0000000000000103", close_second)
        reopen_start = mark()
        click((54, height - 20))
        wait_after("GUI|START_MENU|OPEN|PASS", reopen_start)
        reopen_open = mark()
        click((54, explorer_y))
        reopened_text = wait_after("GUI|APP|OPENED|0000000000000104", reopen_open)
        reopened_bounds = gui.app_bounds_from_serial(reopened_text, 0x104)
        wait_fs(0x104, reopen_open)
        take("explorer-reopened-root")
        reopened_close = mark()
        click((reopened_bounds[0] + reopened_bounds[2] - 14, reopened_bounds[1] + 12))
        wait_after("GUI|WINDOW|CLOSED|0000000000000104", reopened_close)

        # A calculator operation proves unrelated registered applications
        # continue receiving input after filesystem activity and theme changes.
        calculator_start = mark()
        click((54, height - 20))
        wait_after("GUI|START_MENU|OPEN|PASS", calculator_start)
        menu_y = height - 40 - (14 + 12 * 30)
        click((54, menu_y + 6 + 1 * 30 + 14))
        calculator_text = wait_after("GUI|APP|OPENED|0000000000000105", calculator_start)
        calculator_bounds = gui.app_bounds_from_serial(calculator_text, 0x105)
        # The native calculator now uses a four-column, five-row control grid
        # in its larger 360x360 window. These points target 2, 3, + and =.
        calc_digit2 = (calculator_bounds[0] + 147, calculator_bounds[1] + 159)
        calc_digit3 = (calculator_bounds[0] + 217, calculator_bounds[1] + 159)
        calc_add = (calculator_bounds[0] + 295, calculator_bounds[1] + 188)
        calc_equals = (calculator_bounds[0] + 178, calculator_bounds[1] + 217)
        prior_signal_count = len(gui.app_signals(serial.read_text(encoding="utf-8", errors="replace")))
        click(calc_digit2)
        click(calc_add)
        click(calc_digit3)
        click(calc_equals)
        calculator_text = gui.wait_app_signal_count(
            serial, prior_signal_count + 4, process, TIMEOUT
        )
        calculator_signals = gui.app_signals(calculator_text)
        if (0x105, 3, 10, 2) not in calculator_signals or (0x105, 3, 14, 5) not in calculator_signals:
            raise RuntimeError(f"Calculator did not produce 2 + 3 = 5: {calculator_signals}")
        take("calculator-result")
        calc_close = (calculator_bounds[0] + calculator_bounds[2] - 14, calculator_bounds[1] + 12)
        calc_close_offset = mark()
        click(calc_close)
        wait_after("GUI|WINDOW|CLOSED|0000000000000105", calc_close_offset)

        # Exercise the upgraded native editor's multiline cursor operations
        # and capture its visible caret/content from the guest framebuffer.
        editor_start = mark()
        click((54, height - 20))
        wait_after("GUI|START_MENU|OPEN|PASS", editor_start)
        editor_menu = (54, menu_y + 6 + 2 * 30 + 14)
        editor_open = mark()
        click(editor_menu)
        editor_text = wait_after("GUI|APP|OPENED|0000000000000106", editor_open)
        editor_bounds = gui.app_bounds_from_serial(editor_text, 0x106)
        signal_base = len(gui.app_signals(serial.read_text(encoding="utf-8", errors="replace")))
        for qcode in ("a", "b", "left", "x", "ret", "c", "home", "delete"):
            press(qcode)
        editor_text = gui.wait_app_signal_count(serial, signal_base + 6, process, TIMEOUT)
        editor_signals = gui.app_signals(editor_text)[signal_base:]
        expected_editor_signals = [
            (0x106, 4, 1, 1),
            (0x106, 4, 1, 2),
            (0x106, 4, 1, 3),
            (0x106, 4, 3, 4),
            (0x106, 4, 1, 5),
            (0x106, 4, 4, 4),
        ]
        if editor_signals != expected_editor_signals:
            raise RuntimeError(f"Editor cursor/newline/Delete sequence failed: {editor_signals}")
        take("editor-after-edit")
        editor_close = (editor_bounds[0] + editor_bounds[2] - 14, editor_bounds[1] + 12)
        editor_close_offset = mark()
        click(editor_close)
        wait_after("GUI|WINDOW|CLOSED|0000000000000106", editor_close_offset)

        idle_before = take("idle-before", keep_ppm=True)
        time.sleep(0.2)
        idle_after = take("idle-after", keep_ppm=True)
        _, _, idle_before_pixels = gui.parse_ppm(EVIDENCE / "idle-before.ppm")
        _, _, idle_after_pixels = gui.parse_ppm(EVIDENCE / "idle-after.ppm")
        idle_difference = gui.pixel_difference(idle_before_pixels, idle_after_pixels)
        if idle_difference != 0:
            raise RuntimeError(f"idle desktop changed without input ({idle_difference} pixels)")

        captures.extend([
            {"scenario": "FAT navigation, two independent documents and document scrolling", "pass": True},
            {"scenario": "unsupported binary rejection and 20-entry pagination", "pass": True},
            {"scenario": "two native Explorer instances retain independent paths and lifecycles", "pass": True},
            {"scenario": "Explorer move, resize, minimize, restore, close and reopen", "pass": True},
            {"scenario": "theme switch and Calculator 2 + 3 = 5", "pass": True},
            {"scenario": "native Explorer double-click and multiline Editor cursor/Delete", "pass": True},
            {"scenario": "idle framebuffer remains unchanged without input", "pass": True},
        ])
        final_text = serial.read_text(encoding="utf-8", errors="replace")
        if not operation_latencies:
            raise RuntimeError("no QMP-to-guest operation latency samples were collected")
        max_latency = max(item["elapsed_ns"] for item in operation_latencies)
        for marker in (
            "GUI|WINDOW|MOVED|0000000000000103",
            "GUI|WINDOW|RESIZED|0000000000000103",
            "GUI|WINDOW|MINIMIZED|0000000000000103",
            "GUI|WINDOW|RESTORED|0000000000000103",
            "GUI|THEME|CHANGED|",
        ):
            if marker not in final_text:
                raise RuntimeError(f"required desktop interaction marker missing: {marker}")
        require_exact_line_counts(
            final_text,
            {
                "GUI|FILESYSTEM|PATH|DOCUMENTS": 4,
                "GUI|FILESYSTEM|PATH|DOCUMENTS/PROJECTS": 1,
                "GUI|FILESYSTEM|PATH|EXAMPLES": 2,
                "GUI|FILESYSTEM|PATH|MANYFILES": 3,
                "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS": 2,
                "GUI|FILESYSTEM|DOCUMENT|UNSUPPORTED_TYPE": 1,
                "GUI|WINDOW|CLOSED|0000000000000100": 1,
                "GUI|WINDOW|CLOSED|0000000000000101": 1,
                "GUI|WINDOW|CLOSED|0000000000000102": 1,
                "GUI|WINDOW|CLOSED|0000000000000103": 1,
                "GUI|WINDOW|CLOSED|0000000000000104": 1,
                "GUI|WINDOW|CLOSED|0000000000000105": 1,
                "GUI|WINDOW|CLOSED|0000000000000106": 1,
            },
        )
        result = {
            "schema": "protoos-gui07-native-v1",
            "source_sha": source_sha,
            "qemu_version": qemu_ver,
            "qemu_command": command,
            "timed_out": False,
            "process_exit": "terminated_after_interaction_loop",
            "fixture": {"path": str(disk), "sha256": manifest["image_sha256"], "bytes": disk.stat().st_size},
            "build": build_result,
            "boot_requirements": {marker: marker in final_text for marker in required_boot},
            "document": content_open,
            "editor": {
                "final_text": "aX\\nb",
                "signals": editor_signals,
                "screenshot": screenshots["editor-after-edit"],
            },
            "filesystem_io": {
                "read_operations": gui.last_marker_hex(final_text, "GUI|FILESYSTEM|READ_OPERATIONS|"),
                "bytes_read": gui.last_marker_hex(final_text, "GUI|FILESYSTEM|READ_BYTES|"),
                "latency": "measured with host time.perf_counter_ns from QMP input issue to guest serial marker; includes host QEMU TCG and GUI work",
            },
            "operation_latency": {
                "clock": "Python time.perf_counter_ns on native Windows host",
                "sample_count": len(operation_latencies),
                "maximum_ns": max_latency,
                "maximum_ms": max_latency / 1_000_000,
                "samples": operation_latencies,
            },
            "desktop_interactions": {
                "explorer_move_pixel_difference": move_pixels,
                "explorer_resized_width": resized_width,
                "explorer_resized_height": resized_height,
                "theme_id": theme_id,
                "theme_pixel_difference": theme_pixels,
                "calculator_result": 5,
                "idle_pixel_difference": idle_difference,
            },
            "screenshots": screenshots,
            "serial_sha256": sha256(serial),
            "qemu_stdout_sha256": sha256(stdout),
            "qemu_stderr_sha256": sha256(stderr),
            "scenarios": captures,
            "pass": True,
        }
        (EVIDENCE / "result.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(result, indent=2, sort_keys=True))
    finally:
        if qmp:
            qmp.close()
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
        # Clean temporary raw PPM captures regardless of result.
        for path in EVIDENCE.glob("*.ppm"):
            path.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
