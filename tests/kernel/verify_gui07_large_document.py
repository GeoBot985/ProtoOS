#!/usr/bin/env python3
"""Native QEMU check that the GUI viewer reads beyond one fixed-size chunk."""
from __future__ import annotations
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import time

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
FIXTURES = Path(os.environ.get("GUI07_FIXTURE_DIR", Path.home() / ".cache/protoos-gui07/fixtures"))
EVIDENCE = Path(os.environ.get("GUI07_LARGE_EVIDENCE_DIR", Path.home() / ".cache/protoos-gui07/large-evidence"))
os.environ["GUI07_EVIDENCE_DIR"] = str(EVIDENCE)
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-gui07"))
TIMEOUT = 45

import verify_gui07_qemu as acceptance
import verify_gui_qemu as gui
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, verify_qemu_version


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> None:
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if subprocess.check_output(["git", "status", "--porcelain=v1"], cwd=REPO, text=True).strip():
        raise SystemExit("GUI-07 large-document verification requires a clean committed source tree")
    manifest = json.loads((FIXTURES / "manifest.json").read_text(encoding="utf-8"))
    image = FIXTURES / manifest["image"]
    payload = FIXTURES / "payloads/LARGE.TXT"
    content = payload.read_bytes()
    if len(content) != manifest["large_document_bytes"] or hashlib.sha256(content).hexdigest() != manifest["large_document_sha256"]:
        raise SystemExit("large-document payload does not match fixture manifest")
    if sha256(image) != manifest["image_sha256"]:
        raise SystemExit("FAT fixture image does not match fixture manifest")
    if len(content) <= 4096:
        raise SystemExit("large-document specimen must exceed the fixed 4096-byte viewer chunk")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    artifacts = CACHE / "artifacts"
    artifacts.mkdir(parents=True, exist_ok=True)
    os.environ["PROTOOS_M01_SOURCE_SHA"] = source_sha
    os.environ["M01_CACHE_DIR"] = str(CACHE)
    os.environ["S01_RAMDISK_PATH"] = str(image)
    os.environ["PROTOOS_NATIVE_WINDOWS"] = os.environ.get("PROTOOS_NATIVE_WINDOWS", "1")
    build_log = EVIDENCE / "build.log"
    build = subprocess.run([sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui"], cwd=REPO, env=os.environ.copy(), stdout=build_log.open("wb"), stderr=subprocess.STDOUT)
    if build.returncode:
        raise SystemExit(f"GUI build failed; see {build_log}")
    build_result = json.loads((artifacts / "build-result.json").read_text(encoding="utf-8"))
    if build_result.get("source_sha") != source_sha or build_result.get("mode") != "gui":
        raise SystemExit("GUI build provenance does not match the committed source")
    qemu_ver = verify_qemu_version()
    serial, stdout, stderr = (EVIDENCE / name for name in ("serial.log", "qemu-stdout.log", "qemu-stderr.log"))
    for path in (serial, stdout, stderr):
        path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    command, process = gui.launch_gui(qemu_path(), artifacts / "m01-bios.img", serial, stdout, stderr, port)
    qmp = None
    screenshots = {}
    try:
        gui.wait_serial(serial, "GUI|INPUT|IRQ|READY|PASS", process, TIMEOUT)
        gui.wait_serial(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", process, TIMEOUT)
        qmp = gui.read_qmp(port)
        greeting, buffer = gui.qmp_read_line(qmp, b"")
        if "QMP" not in greeting:
            raise RuntimeError(f"invalid QMP greeting: {greeting}")
        _, buffer = gui.qmp_execute(qmp, buffer, "qmp_capabilities", request_id=1)
        buffer, screenshots["desktop"] = acceptance.screenshot(qmp, buffer, "desktop", 2)
        height = screenshots["desktop"]["height"]
        pointer = (640, 360)
        request_id = 10
        def click(target: tuple[int, int]) -> None:
            nonlocal buffer, pointer, request_id
            buffer = gui.qmp_click_at(qmp, buffer, pointer, target, request_id)
            pointer = target
            request_id += 16
        def press(qcode: str) -> None:
            nonlocal buffer, request_id
            buffer = acceptance.key(qmp, buffer, qcode, request_id)
            request_id += 4
        menu_y = height - 40 - (14 + 12 * 30)
        explorer_y = menu_y + 6 + 7 * 30 + 14
        click((54, height - 20))
        gui.wait_serial(serial, "GUI|START_MENU|OPEN|PASS", process, TIMEOUT)
        open_offset = gui.serial_offset(serial)
        click((54, explorer_y))
        gui.wait_serial_after(serial, "GUI|APP|OPENED|0000000000000100", open_offset, process, TIMEOUT)
        gui.wait_serial_after(serial, "GUI|FILESYSTEM|RENDERED|0000000000000100", open_offset, process, TIMEOUT)
        root_offset = gui.serial_offset(serial)
        press("down")
        press("down")
        press("ret")
        gui.wait_serial_after(serial, "GUI|FILESYSTEM|PATH|EXAMPLES", root_offset, process, TIMEOUT)
        gui.wait_serial_after(serial, "GUI|FILESYSTEM|RENDERED|0000000000000100", root_offset, process, TIMEOUT)
        select_offset = gui.serial_offset(serial)
        press("down")
        press("down")
        press("ret")
        gui.wait_serial_after(serial, "GUI|FILESYSTEM|DOCUMENT|UNSUPPORTED_TYPE", select_offset, process, TIMEOUT)
        large_offset = gui.serial_offset(serial)
        press("down")
        press("ret")
        opened = gui.wait_serial_after(serial, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", large_offset, process, TIMEOUT)
        gui.wait_serial_after(serial, "GUI|FILESYSTEM|RENDERED|0000000000000100", large_offset, process, TIMEOUT)
        first_bytes = gui.last_marker_hex(opened, "GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|")
        first_hash = gui.last_marker_hex(opened, "GUI|FILESYSTEM|DOCUMENT|FNV64|")
        expected_first = int.from_bytes(hashlib.sha256(content[:first_bytes]).digest()[:8], "big")
        # The guest uses FNV-1a, so calculate that independently over fixture bytes.
        expected_first = 0xcbf29ce484222325
        for byte in content[:first_bytes]:
            expected_first = ((expected_first ^ byte) * 0x100000001b3) & 0xffffffffffffffff
        file_len = gui.last_marker_hex(opened, "GUI|FILESYSTEM|DOCUMENT|BYTES|")
        if file_len != len(content) or first_bytes != 4096 or first_hash != expected_first:
            raise RuntimeError(f"first FAT chunk mismatch: file={file_len}, chunk={first_bytes}, hash={first_hash:016x}")
        _, screenshots["large-document-first-chunk"] = acceptance.screenshot(qmp, buffer, "large-document-first-chunk", request_id)
        request_id += 4
        before_chunk = gui.serial_offset(serial)
        # This specimen has short fixed-width lines; 48 Down presses reach the
        # bottom of the 4 KiB viewport while remaining inside the bounded queue.
        for _ in range(24):
            press("down")
        gui.wait_serial_after(serial, "GUI|FILESYSTEM|DOCUMENT|CHUNK|PASS", before_chunk, process, TIMEOUT)
        chunk_text = gui.wait_serial_after(serial, "GUI|FILESYSTEM|DOCUMENT|CHUNK_FNV64|", before_chunk, process, TIMEOUT)
        time.sleep(0.2)
        chunk_offset = gui.last_marker_hex(chunk_text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|")
        chunk_bytes = gui.last_marker_hex(chunk_text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|")
        chunk_hash = gui.last_marker_hex(chunk_text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_FNV64|")
        expected_offset = chunk_offset
        expected_hash = 0xcbf29ce484222325
        for byte in content[expected_offset:expected_offset + chunk_bytes]:
            expected_hash = ((expected_hash ^ byte) * 0x100000001b3) & 0xffffffffffffffff
        if chunk_offset != first_bytes or chunk_bytes == 0 or chunk_hash != expected_hash:
            raise RuntimeError("second bounded FAT read did not match its source-file slice")
        _, screenshots["large-document-next-chunk"] = acceptance.screenshot(qmp, buffer, "large-document-next-chunk", request_id + 1)
        if screenshots["large-document-first-chunk"]["sha256"] == screenshots["large-document-next-chunk"]["sha256"]:
            raise RuntimeError("viewer framebuffer did not change after loading the next document chunk")
        result = {
            "schema": "protoos-gui07-large-document-v1",
            "source_sha": source_sha,
            "qemu_version": qemu_ver,
            "qemu_command": command,
            "build": build_result,
            "fixture": {"path": str(image), "sha256": manifest["image_sha256"], "bytes": image.stat().st_size},
            "document": {"path": manifest["large_document"], "bytes": len(content), "sha256": manifest["large_document_sha256"], "first_chunk_bytes": first_bytes, "next_chunk_offset": chunk_offset, "next_chunk_bytes": chunk_bytes, "next_chunk_fnv64": f"{chunk_hash:016x}"},
            "screenshots": screenshots,
            "serial_sha256": sha256(serial),
            "qemu_stdout_sha256": sha256(stdout),
            "qemu_stderr_sha256": sha256(stderr),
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
        for path in EVIDENCE.glob("*.ppm"):
            path.unlink(missing_ok=True)

if __name__ == "__main__":
    main()
