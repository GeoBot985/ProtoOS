"""Focused native Windows/QEMU acceptance for the GUI-11 DOS compatibility lab."""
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
CACHE = Path(os.environ.get("GUI11_CACHE_DIR", Path.home() / ".cache/protoos-gui11"))
EVIDENCE = Path(os.environ.get("GUI11_EVIDENCE_DIR", REPO / "target/evidence/gui-11/native-qemu"))
TIMEOUT = 90
SCREEN = (1280, 720)
LAB_MENU_ROW = 11


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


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


def wait_latest(path: Path, marker_text: str, expected: int, proc: subprocess.Popen) -> str:
    deadline = time.monotonic() + TIMEOUT
    while time.monotonic() < deadline:
        current = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if current.count(marker_text) >= expected:
            return current
        if proc.poll() is not None:
            raise RuntimeError(f"QEMU exited before {marker_text!r}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for marker {marker_text!r}")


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


def app_point(bounds: tuple[int, int, int, int], content_x: int, content_y: int) -> tuple[int, int]:
    # The shared window has a two-pixel frame and a 30-pixel active title bar.
    return bounds[0] + 2 + content_x, bounds[1] + 32 + content_y


def lab_run_point(bounds: tuple[int, int, int, int]) -> tuple[int, int]:
    return app_point(bounds, 250, 15)


def lab_row_point(bounds: tuple[int, int, int, int], index: int) -> tuple[int, int]:
    return app_point(bounds, 100, 43 + index * 34)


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


def count_rgb(pixels: bytes, color: tuple[int, int, int]) -> int:
    triplet = bytes(color)
    return sum(pixels[index:index + 3] == triplet for index in range(0, len(pixels), 3))


def main() -> None:
    if not WINDOWS_NATIVE:
        raise SystemExit("GUI-11 acceptance requires native Windows and QEMU 11.1")
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    status = subprocess.check_output(["git", "status", "--porcelain=v1", "--untracked-files=no"], cwd=REPO, text=True)
    if status.strip():
        raise SystemExit("GUI-11 acceptance requires committed tracked source")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    CACHE.mkdir(parents=True, exist_ok=True)
    qemu = qemu_path()
    observed_qemu = verify_qemu_version(qemu_version(qemu))
    os.environ["PROTOOS_NATIVE_WINDOWS"] = "1"
    os.environ["PROTOOS_M01_SOURCE_SHA"] = source_sha
    os.environ["M01_CACHE_DIR"] = str(CACHE)
    build_log = EVIDENCE / "build.log"
    build_command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui"]
    with build_log.open("wb") as log:
        built = subprocess.run(build_command, cwd=REPO, env=os.environ.copy(), stdout=log, stderr=subprocess.STDOUT)
    if built.returncode:
        raise SystemExit(f"native GUI build failed; inspect {build_log}")
    artifacts = CACHE / "artifacts"
    build = json.loads((artifacts / "build-result.json").read_text(encoding="utf-8"))
    if build.get("source_sha") != source_sha or build.get("mode") != "gui":
        raise RuntimeError("same-source GUI build provenance check failed")
    serial, stdout, stderr = (EVIDENCE / name for name in ("serial.log", "qemu-stdout.log", "qemu-stderr.log"))
    for path in (serial, stdout, stderr):
        path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    qemu_command, proc = gui.launch_gui(qemu, artifacts / "m01-bios.img", serial, stdout, stderr, port)
    sock = None
    pointer = (640, 360)
    request = 1
    interactions: dict[str, object] = {}
    screenshots: dict[str, dict] = {}
    try:
        gui.wait_serial(serial, "GUI|INPUT|IRQ|READY|PASS", proc, TIMEOUT)
        gui.wait_serial(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", proc, TIMEOUT)
        sock = gui.read_qmp(port)
        greeting, buffer = gui.qmp_read_line(sock, b"")
        if "QMP" not in greeting:
            raise RuntimeError("QMP greeting missing")
        _, buffer = gui.qmp_execute(sock, buffer, "qmp_capabilities", request_id=request)
        request += 1

        offset = gui.serial_offset(serial)
        buffer, pointer = menu_click(sock, buffer, pointer, LAB_MENU_ROW, request)
        request += 20
        text = gui.wait_serial_after(serial, "GUI|DOS11|WINDOW|", offset, proc, TIMEOUT)
        if marker(text, "GUI|DOS11|CATALOG_COUNT|") != 6:
            raise RuntimeError("DOS Compatibility Lab did not expose all six catalog specimens")
        lab_window = marker(text, "GUI|DOS11|WINDOW|")
        bounds = gui.app_bounds_from_serial(text, lab_window)
        buffer, screenshots["catalog"], _ = screenshot(sock, buffer, "gui-11-01-catalog", request)
        request += 2

        # Hello.COM — output and exit code must come from the guest interpreter.
        buffer = click(sock, buffer, pointer, lab_run_point(bounds), request)
        pointer = lab_run_point(bounds)
        request += 2
        text = wait_marker(serial, "GUI|DOS11|EXIT_CODE|000000000000002a", proc)
        if marker(text, "GUI|DOS11|SPECIMEN|") != 1 or marker(text, "GUI|DOS11|OUTPUT_LENGTH|") != 24:
            raise RuntimeError("Hello.COM guest output/identity evidence mismatch")
        if marker(text, "GUI|DOS11|OUTPUT_HASH|") != 0x373be45d1061ef2c or "GUI|DOS11|EXPECTATION|PASS" not in text:
            raise RuntimeError("Hello.COM output did not match catalog expectation")
        hello_request = request
        for _ in range(20):
            time.sleep(0.1)
            buffer, hello_capture, pixels = screenshot(sock, buffer, "gui-11-02-hello", hello_request)
            hello_request += 2
            if count_rgb(pixels, (185, 255, 190)) >= 30:
                screenshots["hello"] = hello_capture
                break
        else:
            raise RuntimeError("captured Hello window did not render the guest text color")
        request = hello_request + 2
        interactions["hello"] = {"exit_code": 42, "output_length": 24, "output_hash_fnv1a64": "373be45d1061ef2c"}

        # Interactive.COM — suspend at input wait, accept focused input, resume.
        buffer = click(sock, buffer, pointer, lab_row_point(bounds, 1), request)
        pointer = lab_row_point(bounds, 1)
        request += 2
        buffer = click(sock, buffer, pointer, lab_run_point(bounds), request)
        pointer = lab_run_point(bounds)
        request += 2
        text = wait_marker(serial, "GUI|DOS11|STATUS|WAITING", proc)
        # The serial stream writes STATUS before SPECIMEN; wait for the identity
        # record as well so a fast QEMU run cannot observe the previous specimen.
        text = wait_marker(serial, "GUI|DOS11|SPECIMEN|0000000000000002", proc)
        if marker(text, "GUI|DOS11|SPECIMEN|") != 2:
            raise RuntimeError("Interactive.COM was not selected")
        instructions = marker(text, "GUI|DOS11|INSTRUCTIONS|")
        time.sleep(0.25)
        stable = serial.read_text(encoding="utf-8", errors="replace")
        if marker(stable, "GUI|DOS11|INSTRUCTIONS|") != instructions:
            raise RuntimeError("interactive DOS wait spun guest instructions")
        buffer = gui.qmp_events(sock, buffer, [gui.key_event("shift", True)], request)
        buffer = send_key(sock, buffer, "a", request + 2)
        buffer = gui.qmp_events(sock, buffer, [gui.key_event("shift", False)], request + 4)
        request += 6
        text = wait_marker(serial, "GUI|DOS11|EXIT_CODE|0000000000000000", proc)
        if marker(text, "GUI|DOS11|OUTPUT_LENGTH|") != 32 or marker(text, "GUI|DOS11|OUTPUT_HASH|") != 0xf8e059cd7b882db7:
            raise RuntimeError("Interactive.COM output did not match the scripted input expectation")
        if marker(text, "GUI|DOS11|ACCEPTED_INPUT|") != 1 or "GUI|DOS11|EXPECTATION|PASS" not in text:
            raise RuntimeError("interactive keyboard input or expectation check failed")
        interactions["interactive"] = {"input": "A", "exit_code": 0, "waiting_instruction_count": instructions}
        request += 2

        # Graphics.COM — preserve GUI-10 frame behavior and desktop responsiveness.
        buffer = click(sock, buffer, pointer, lab_row_point(bounds, 2), request)
        pointer = lab_row_point(bounds, 2)
        request += 2
        buffer = click(sock, buffer, pointer, lab_run_point(bounds), request)
        pointer = lab_run_point(bounds)
        request += 2
        text = wait_marker(serial, "GUI|DOS11|INITIAL_FRAME_HASH|c1a6e98c90ae2725", proc)
        if marker(text, "GUI|DOS11|SPECIMEN|") != 3 or marker(text, "GUI|DOS11|VIDEO_MODE|") != 19:
            raise RuntimeError("Graphics.COM did not select Mode 13h")
        # Exercise a native app while the guest runs, then restore Lab focus.
        buffer, pointer = menu_click(sock, buffer, pointer, 5, request)
        request += 20
        text = gui.wait_serial(serial, "GUI|APP|OPENED|0000000000000101", proc, TIMEOUT)
        counter_bounds = gui.app_bounds_from_serial(text, 0x101)
        button = gui.counter_increment_bounds(counter_bounds)
        target = (button[0] + button[2] // 2, button[1] + button[3] // 2)
        buffer = click(sock, buffer, pointer, target, request)
        pointer = target
        request += 2
        text = gui.wait_serial(serial, "GUI|APP|COUNTER|VALUE|0000000000000001", proc, TIMEOUT)
        if marker(text, "GUI|DOS11|WORKSPACE_ACTIVE|") != 1:
            raise RuntimeError("desktop Counter interaction did not occur while DOS session owned the workspace")
        interactions["native_counter_during_dos"] = True
        lab_title = (bounds[0] + 80, bounds[1] + 12)
        buffer = click(sock, buffer, pointer, lab_title, request)
        pointer = lab_title
        request += 2
        gui.wait_serial(serial, f"GUI|WINDOW|FOCUSED|{lab_window:016x}", proc, TIMEOUT)

        time.sleep(0.25)
        buffer, screenshots["graphics_initial"], pixels = screenshot(sock, buffer, "gui-11-03-graphics-initial", request)
        red = bytes((255, 85, 85))
        red_count = sum(pixels[index:index+3] == red for index in range(0, len(pixels), 3))
        if red_count < 200:
            raise RuntimeError(f"GUI-10 renderer did not display initial VGA pixels ({red_count} red pixels)")
        for key in ("d", "d", "d", "d", "s", "s"):
            buffer = send_key(sock, buffer, key, request + 2)
            request += 4
        text = wait_marker(serial, "GUI|DOS11|FRAME_HASH|c2fbc264a3ec6725", proc)
        if marker(text, "GUI|DOS11|FRAME_COPIES|") != 7 or marker(text, "GUI|DOS11|ACCEPTED_INPUT|") != 6:
            raise RuntimeError("graphics movement frame/input diagnostics mismatch")
        moved_request = request
        for _ in range(20):
            time.sleep(0.1)
            buffer, moved_capture, pixels = screenshot(sock, buffer, "gui-11-04-graphics-moved", moved_request)
            moved_request += 2
            if count_rgb(pixels, (255, 85, 85)) >= 200:
                screenshots["graphics_moved"] = moved_capture
                break
        else:
            raise RuntimeError("moved VGA square was not visible")
        request = moved_request + 2
        interactions["graphics"] = {"initial_frame_fnv1a64": "c1a6e98c90ae2725", "moved_frame_fnv1a64": "c2fbc264a3ec6725", "frame_copies": 7}
        completed_zero_count = serial.read_text(encoding="utf-8", errors="replace").count("GUI|DOS11|EXIT_CODE|0000000000000000")
        buffer = send_key(sock, buffer, "esc", request + 2)
        request += 4
        text = wait_latest(serial, "GUI|DOS11|EXIT_CODE|0000000000000000", completed_zero_count + 1, proc)
        if marker(text, "GUI|DOS11|SPECIMEN|") != 3 or marker(text, "GUI|DOS11|VIDEO_MODE|") != 3:
            raise RuntimeError("Graphics.COM did not restore text mode and terminate")
        if marker(text, "GUI|DOS11|AH08_CALLS|") != 7 or marker(text, "GUI|DOS11|AH4C_CALLS|") != 1:
            raise RuntimeError("graphics DOS service counters mismatch")
        if marker(text, "GUI|DOS11|WORKSPACE_ACTIVE|") != 0 or "GUI|DOS11|EXPECTATION|PASS" not in text:
            raise RuntimeError("graphics session did not complete and release the workspace")

        # Unsupported opcode — exact guest fault location, classified expected failure.
        buffer = click(sock, buffer, pointer, lab_row_point(bounds, 3), request)
        pointer = lab_row_point(bounds, 3)
        request += 2
        buffer = click(sock, buffer, pointer, lab_run_point(bounds), request)
        pointer = lab_run_point(bounds)
        request += 2
        text = wait_marker(serial, "GUI|DOS11|OBSERVED|UNSUPPORTED_OPCODE", proc)
        if marker(text, "GUI|DOS11|SPECIMEN|") != 4 or marker(text, "GUI|DOS11|FAULT_OPCODE|") != 0x0f:
            raise RuntimeError("unsupported opcode diagnostic did not identify 0Fh")
        if marker(text, "GUI|DOS11|FAULT_CS|") != 0x1000 or marker(text, "GUI|DOS11|FAULT_IP|") != 0x100:
            raise RuntimeError("unsupported opcode fault location is not the guest instruction start")
        if "GUI|DOS11|EXPECTATION|EXPECTED_FAILURE" not in text or marker(text, "GUI|DOS11|WORKSPACE_ACTIVE|") != 0:
            raise RuntimeError("negative opcode case was misclassified or leaked workspace ownership")
        time.sleep(0.1)
        buffer, screenshots["unsupported_opcode"], _ = screenshot(sock, buffer, "gui-11-05-unsupported-opcode", request)
        interactions["unsupported_opcode"] = {"opcode": "0f", "cs_ip": "1000:0100", "expectation": "EXPECTED_FAILURE"}

        # A fresh positive run after the fault proves the adapter was reset.
        buffer = click(sock, buffer, pointer, lab_row_point(bounds, 0), request + 2)
        pointer = lab_row_point(bounds, 0)
        request += 4
        hello_exit_count = serial.read_text(encoding="utf-8", errors="replace").count("GUI|DOS11|EXIT_CODE|000000000000002a")
        buffer = click(sock, buffer, pointer, lab_run_point(bounds), request)
        pointer = lab_run_point(bounds)
        request += 2
        text = wait_latest(serial, "GUI|DOS11|EXIT_CODE|000000000000002a", hello_exit_count + 1, proc)
        if marker(text, "GUI|DOS11|SPECIMEN|") != 1 or marker(text, "GUI|DOS11|INSTRUCTIONS|") != 9 or marker(text, "GUI|DOS11|ACCEPTED_INPUT|") != 0:
            raise RuntimeError("positive relaunch retained prior specimen/session state")
        if marker(text, "GUI|DOS11|WORKSPACE_ACTIVE|") != 0 or "GUI|DOS11|EXPECTATION|PASS" not in text:
            raise RuntimeError("positive relaunch did not finish with a released workspace")
        time.sleep(0.1)
        buffer, screenshots["fresh_hello"], _ = screenshot(sock, buffer, "gui-11-06-fresh-hello", request)
        interactions["fresh_relaunch"] = {"exit_code": 42, "instructions": 9, "workspace_released": True}

        full_serial = serial.read_text(encoding="utf-8", errors="replace")
        sock.sendall(b'{"execute":"quit","id":500}\r\n')
        sock.close()
        sock = None
        exit_code = proc.wait(timeout=TIMEOUT)
        if exit_code != 0:
            raise RuntimeError(f"QEMU exited with status {exit_code}")
        result = {
            "schema": "protoos-gui11-native-qemu-v1", "source_sha": source_sha,
            "qemu_version": observed_qemu, "build": build, "build_log_sha256": sha256(build_log),
            "serial_sha256": sha256(serial), "serial_bytes": serial.stat().st_size,
            "qemu_command": qemu_command, "interactions": interactions, "screenshots": screenshots,
            "verdict": "PASS",
        }
        (EVIDENCE / "result.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        commands = {"build": build_command, "qemu": qemu_command, "source_sha": source_sha,
                    "sequence": ["boot GUI", "open DOS Compatibility Lab and verify six catalog entries",
                                 "run Hello.COM and inspect actual output and exit 42",
                                 "run Interactive.COM, verify input wait, send A and verify echo/exit 0",
                                 "run Graphics.COM, verify initial/moved frame hashes and Mode 13h",
                                 "use native Counter while DOS runs", "verify precise unsupported-opcode fault",
                                 "verify workspace release and fresh Hello.COM relaunch"]}
        (EVIDENCE / "commands.json").write_text(json.dumps(commands, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        (EVIDENCE / "serial.log").write_text(full_serial, encoding="utf-8")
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
