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

        # DOCUMENTS is the first deterministic root entry; use real guest keys.
        documents_offset = gui.serial_offset(serial)
        buffer = key(qmp, buffer, "down", 40)
        buffer = key(qmp, buffer, "ret", 42)
        text = wait_path(serial, "GUI|FILESYSTEM|PATH|DOCUMENTS", process)
        text = wait_filesystem_render(serial, 0x100, documents_offset, process)
        buffer, screenshots["documents"] = screenshot(qmp, buffer, "explorer-documents", 50)
        projects_offset = gui.serial_offset(serial)
        buffer = key(qmp, buffer, "down", 60)
        buffer = key(qmp, buffer, "ret", 62)
        text = wait_path(serial, "GUI|FILESYSTEM|PATH|DOCUMENTS/PROJECTS", process)
        text = wait_filesystem_render(serial, 0x100, projects_offset, process)
        buffer, screenshots["projects"] = screenshot(qmp, buffer, "explorer-projects", 70)
        document_offset = gui.serial_offset(serial)
        buffer = key(qmp, buffer, "down", 80)
        buffer = key(qmp, buffer, "ret", 82)
        text = wait_path(serial, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", process)
        text = wait_filesystem_render(serial, 0x100, document_offset, process)
        expected_fnv = 0xcbf29ce484222325
        for byte in (FIXTURES / "payloads/PROTOOS.TXT").read_bytes():
            expected_fnv = ((expected_fnv ^ byte) * 0x100000001b3) & 0xffffffffffffffff
        actual_fnv = gui.last_marker_hex(text, "GUI|FILESYSTEM|DOCUMENT|FNV64|")
        if actual_fnv != expected_fnv:
            raise RuntimeError(f"document bytes differ from fixture: {actual_fnv:016x} != {expected_fnv:016x}")
        buffer, screenshots["document-top"] = screenshot(qmp, buffer, "document-top", 90)
        for index in range(10):
            buffer = key(qmp, buffer, "down", 100 + index * 2)
        buffer, screenshots["document-scrolled"] = screenshot(qmp, buffer, "document-scrolled", 130)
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
        buffer = key(qmp, buffer, "esc", 150)
        text = wait_path(serial, "GUI|WINDOW|CLOSED|0000000000000101", process)
        # Escape closes the read-only viewer; Explorer remains an independent
        # runtime instance and can navigate upward without a stale file handle.
        buffer = key(qmp, buffer, "backspace", 160)
        text = wait_path(serial, "GUI|FILESYSTEM|PATH|DOCUMENTS", process)
        captures.append({"scenario": "FAT-to-GUI directory navigation and document scroll", "pass": True})
        final_text = serial.read_text(encoding="utf-8", errors="replace")
        require_exact_line_counts(
            final_text,
            {
                "GUI|FILESYSTEM|PATH|DOCUMENTS": 2,
                "GUI|FILESYSTEM|PATH|DOCUMENTS/PROJECTS": 1,
                "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS": 1,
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
