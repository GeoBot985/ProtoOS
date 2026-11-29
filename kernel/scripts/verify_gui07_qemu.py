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
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT.parent
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-gui07"))
FIXTURES = Path(os.environ.get("GUI07_FIXTURE_DIR", Path.home() / ".cache/protoos-gui07/fixtures"))
EVIDENCE = Path(os.environ.get("GUI07_EVIDENCE_DIR", REPO / "docs/gui/evidence/gui-07/native-qemu"))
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


def screenshot(sock: socket.socket, buffer: bytes, name: str, request_id: int) -> tuple[bytes, dict]:
    ppm = EVIDENCE / f"{name}.ppm"
    png = EVIDENCE / f"{name}.png"
    buffer = gui.qmp_screendump(sock, buffer, ppm, request_id)
    width, height, pixels = gui.parse_ppm(ppm)
    gui.write_png(png, width, height, pixels)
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
    build_command = [sys.executable, str(ROOT / "scripts/build.py"), "--mode", "gui"]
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
        menu_y = height - 40 - (14 + 8 * 30)
        explorer_y = menu_y + 6 + 7 * 30 + 14
        buffer = gui.qmp_click_at(qmp, buffer, (54, height - 20), (54, explorer_y), 20)
        text = wait_path(serial, "GUI|APP|OPENED|0000000000000100", process)
        text = wait_path(serial, "GUI|FILESYSTEM|DIRECTORY|PASS", process)
        text = wait_filesystem_render(serial, 0x100, 0, process)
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

        def press(qcode: str) -> None:
            nonlocal buffer, request_id
            buffer = key(qmp, buffer, qcode, request_id)
            request_id += 4

        def wait_after(marker: str, offset: int) -> str:
            return gui.wait_serial_after(serial, marker, offset, process, TIMEOUT)

        def wait_fs(window_id: int, offset: int) -> str:
            return wait_filesystem_render(serial, window_id, offset, process)

        def take(name: str) -> dict:
            nonlocal buffer, request_id
            buffer, record = screenshot(qmp, buffer, name, request_id)
            request_id += 4
            screenshots[name] = record
            return record

        # DOCUMENTS is the first deterministic root entry; use real guest keys.
        documents_offset = gui.serial_offset(serial)
        press("down")
        time.sleep(0.1)
        take("explorer-root-selection")
        if screenshots["explorer-root-selection"]["sha256"] == screenshots["explorer-root"]["sha256"]:
            raise RuntimeError("Explorer selection did not alter visible framebuffer pixels")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", documents_offset)
        text = wait_filesystem_render(serial, 0x100, documents_offset, process)
        take("explorer-documents")
        projects_offset = gui.serial_offset(serial)
        press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS/PROJECTS", projects_offset)
        text = wait_filesystem_render(serial, 0x100, projects_offset, process)
        take("explorer-projects")
        document_offset = gui.serial_offset(serial)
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
        close_first_viewer = gui.serial_offset(serial)
        press("esc")
        text = wait_after("GUI|WINDOW|CLOSED|0000000000000101", close_first_viewer)
        # Escape closes the read-only viewer; Explorer remains an independent
        # runtime instance and can navigate upward without a stale file handle.
        parent_projects = gui.serial_offset(serial)
        press("backspace")
        text = wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", parent_projects)
        text = wait_fs(0x100, parent_projects)

        # Open a second, distinct FAT document in a second viewer instance.
        # DOCUMENTS contains PROJECTS followed by ABOUT.TXT in this image.
        about_offset = gui.serial_offset(serial)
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
        close_second_viewer = gui.serial_offset(serial)
        press("esc")
        wait_after("GUI|WINDOW|CLOSED|0000000000000102", close_second_viewer)

        # Back at root, exercise a real unsupported binary and a directory
        # larger than one page using the same mounted FAT volume.
        back_documents = gui.serial_offset(serial)
        press("backspace")
        wait_after("GUI|FILESYSTEM|PATH|/", back_documents)
        wait_fs(0x100, back_documents)
        examples_offset = gui.serial_offset(serial)
        press("down")
        press("down")
        press("ret")
        wait_after("GUI|FILESYSTEM|PATH|EXAMPLES", examples_offset)
        wait_fs(0x100, examples_offset)
        binary_offset = gui.serial_offset(serial)
        press("down")
        press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|DOCUMENT|UNSUPPORTED_TYPE", binary_offset)
        text = wait_fs(0x100, binary_offset)
        take("unsupported-binary")
        back_examples = gui.serial_offset(serial)
        press("backspace")
        wait_after("GUI|FILESYSTEM|PATH|/", back_examples)
        wait_fs(0x100, back_examples)
        many_offset = gui.serial_offset(serial)
        for _ in range(4):
            press("down")
        press("ret")
        text = wait_after("GUI|FILESYSTEM|PATH|MANYFILES", many_offset)
        text = wait_fs(0x100, many_offset)
        take("many-files-page-1")
        next_page = gui.serial_offset(serial)
        press("right")
        text = wait_after("GUI|FILESYSTEM|PATH|MANYFILES", next_page)
        text = wait_fs(0x100, next_page)
        take("many-files-page-2")
        if screenshots["many-files-page-1"]["sha256"] == screenshots["many-files-page-2"]["sha256"]:
            raise RuntimeError("directory page 2 did not change the rendered file list")
        previous_page = gui.serial_offset(serial)
        press("left")
        wait_after("GUI|FILESYSTEM|PATH|MANYFILES", previous_page)
        wait_fs(0x100, previous_page)
        back_many = gui.serial_offset(serial)
        press("backspace")
        wait_after("GUI|FILESYSTEM|PATH|/", back_many)
        wait_fs(0x100, back_many)

        # A second Explorer gets its own location. Return to the first window,
        # navigate it elsewhere, close it, and prove the second survives.
        second_explorer_start = gui.serial_offset(serial)
        click((54, height - 20))
        wait_after("GUI|START_MENU|OPEN|PASS", second_explorer_start)
        second_explorer_open = gui.serial_offset(serial)
        click((54, explorer_y))
        text = wait_after("GUI|APP|OPENED|0000000000000103", second_explorer_open)
        second_bounds = gui.app_bounds_from_serial(text, 0x103)
        wait_fs(0x103, second_explorer_open)
        second_documents = gui.serial_offset(serial)
        press("down")
        press("ret")
        wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", second_documents)
        wait_fs(0x103, second_documents)

        first_bounds = gui.app_bounds_from_serial(serial.read_text(encoding="utf-8", errors="replace"), 0x100)
        first_taskbar = (112 + 2 * 116 + 56, height - 20)
        first_focus = gui.serial_offset(serial)
        # The second Explorer may overlap the first exactly. Use the taskbar
        # restore/focus path instead of clicking an obscured title bar.
        click(first_taskbar)
        wait_after("GUI|WINDOW|FOCUSED|0000000000000100", first_focus)
        first_examples = gui.serial_offset(serial)
        press("down")
        press("down")
        press("ret")
        wait_after("GUI|FILESYSTEM|PATH|EXAMPLES", first_examples)
        wait_fs(0x100, first_examples)

        close_first_explorer = gui.serial_offset(serial)
        first_close = (first_bounds[0] + first_bounds[2] - 14, first_bounds[1] + 12)
        click(first_close)
        wait_after("GUI|WINDOW|CLOSED|0000000000000100", close_first_explorer)
        second_taskbar = (112 + 2 * 116 + 56, height - 20)
        second_focus = gui.serial_offset(serial)
        click(second_taskbar)
        wait_after("GUI|WINDOW|FOCUSED|0000000000000103", second_focus)
        second_refresh = gui.serial_offset(serial)
        click((second_bounds[0] + 92, second_bounds[1] + 50))
        wait_after("GUI|FILESYSTEM|PATH|DOCUMENTS", second_refresh)
        wait_fs(0x103, second_refresh)
        take("second-explorer-after-first-close")

        captures.extend([
            {"scenario": "FAT navigation, two independent documents and document scrolling", "pass": True},
            {"scenario": "unsupported binary rejection and 20-entry pagination", "pass": True},
            {"scenario": "two native Explorer instances retain independent paths and lifecycles", "pass": True},
        ])
        final_text = serial.read_text(encoding="utf-8", errors="replace")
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
            "filesystem_io": {
                "read_operations": gui.last_marker_hex(final_text, "GUI|FILESYSTEM|READ_OPERATIONS|"),
                "bytes_read": gui.last_marker_hex(final_text, "GUI|FILESYSTEM|READ_BYTES|"),
                "latency": "not measured: native QEMU TSC frequency is not calibrated",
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
