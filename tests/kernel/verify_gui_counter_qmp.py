#!/usr/bin/env python3
"""Focused native QMP test for two genuine Counter button activations."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import socket
import sys
import time

# Select the pinned native Windows tool profile before importing its QEMU adapter.
if os.name == "nt":
    os.environ.setdefault("PROTOOS_NATIVE_WINDOWS", "1")

import verify_gui_qemu as gui
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version


def wait_for_marker(path: Path, marker: str, process, timeout: float) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if marker in text:
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before {marker!r}: {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {marker!r}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--timeout", type=float, default=35)
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    source_sha = gui.git_source_sha()
    verify_qemu_version()
    qemu = qemu_path()
    build = gui.run_build("gui", source_sha)
    image = Path(build["artifact"])
    if build["source_sha"] != source_sha:
        raise RuntimeError("GUI build provenance does not match clean source HEAD")

    serial = evidence / "counter.serial.log"
    stdout = evidence / "counter.qemu-stdout.log"
    stderr = evidence / "counter.qemu-stderr.log"
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    command, process = gui.launch_gui(qemu, image, serial, stdout, stderr, port)
    sock: socket.socket | None = None
    try:
        text = wait_for_marker(serial, "GUI|INPUT|IRQ|READY|PASS", process, args.timeout)
        sock = gui.read_qmp(port)
        buffer = b""
        greeting, buffer = gui.qmp_read_line(sock, buffer)
        if "QMP" not in greeting:
            raise RuntimeError(f"invalid QMP greeting: {greeting}")
        _, buffer = gui.qmp_execute(sock, buffer, "qmp_capabilities", request_id=1)
        wait_for_marker(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", process, args.timeout)

        width = gui.marker_hex(serial.read_text(encoding="utf-8"), "GUI|DISPLAY|WIDTH|")
        height = gui.marker_hex(serial.read_text(encoding="utf-8"), "GUI|DISPLAY|HEIGHT|")
        start = (54, height - 20)
        buffer = gui.qmp_move_pointer(sock, buffer, (width // 2, height // 2), start, 10)
        buffer = gui.qmp_events(sock, buffer, [gui.mouse_button(True)], 20)
        buffer = gui.qmp_events(sock, buffer, [gui.mouse_button(False)], 21)
        wait_for_marker(serial, "GUI|START_MENU|OPEN|PASS", process, args.timeout)

        counter_y = gui.start_menu_item_center(height, 5)
        menu_counter = (start[0], counter_y)
        buffer = gui.qmp_move_pointer(sock, buffer, start, menu_counter, 30)
        buffer = gui.qmp_events(sock, buffer, [gui.mouse_button(True)], 40)
        buffer = gui.qmp_events(sock, buffer, [gui.mouse_button(False)], 41)
        wait_for_marker(serial, "GUI|APP|OPENED|0000000000000100", process, args.timeout)
        window = gui.wait_app_bounds(serial, 0x100, process, args.timeout)
        increment = gui.counter_increment_bounds(window, "blue")
        center = (increment[0] + increment[2] // 2,
                  increment[1] + increment[3] // 2)
        if not (increment[0] <= center[0] < increment[0] + increment[2]
                and increment[1] <= center[1] < increment[1] + increment[3]):
            raise RuntimeError("derived Counter click center falls outside the widget rectangle")

        before_ppm = evidence / "counter-open.ppm"
        buffer = gui.qmp_screendump(sock, buffer, before_ppm, 50)
        before_w, before_h, before_pixels = gui.parse_ppm(before_ppm)
        before_png = evidence / "counter-open.png"
        gui.write_png(before_png, before_w, before_h, before_pixels)

        buffer = gui.qmp_click_at(sock, buffer, menu_counter, center, 60)
        text = wait_for_marker(serial, "GUI|APP|COUNTER|VALUE|0000000000000001", process, args.timeout)
        values = re.findall(r"^GUI\|APP\|COUNTER\|VALUE\|([0-9a-f]{16})$", text, re.MULTILINE)
        if values != ["0000000000000001"]:
            raise RuntimeError(f"first genuine QMP click did not yield exactly one value 1: {values}")
        one_ppm = evidence / "counter-value-1.ppm"
        buffer = gui.qmp_screendump(sock, buffer, one_ppm, 70)
        one_w, one_h, one_pixels = gui.parse_ppm(one_ppm)
        one_png = evidence / "counter-value-1.png"
        gui.write_png(one_png, one_w, one_h, one_pixels)

        buffer = gui.qmp_click_at(sock, buffer, center, center, 80)
        text = wait_for_marker(serial, "GUI|APP|COUNTER|VALUE|0000000000000002", process, args.timeout)
        values = re.findall(r"^GUI\|APP\|COUNTER\|VALUE\|([0-9a-f]{16})$", text, re.MULTILINE)
        if values != ["0000000000000001", "0000000000000002"]:
            raise RuntimeError(f"two QMP clicks did not produce exactly [1, 2]: {values}")
        two_ppm = evidence / "counter-value-2.ppm"
        buffer = gui.qmp_screendump(sock, buffer, two_ppm, 90)
        two_w, two_h, two_pixels = gui.parse_ppm(two_ppm)
        two_png = evidence / "counter-value-2.png"
        gui.write_png(two_png, two_w, two_h, two_pixels)

        sock.sendall(b'{"execute":"quit","id":99}\r\n')
        sock.close()
        sock = None
        exit_code = process.wait(timeout=args.timeout)
        if exit_code != 0:
            raise RuntimeError(f"QEMU returned {exit_code} after clean QMP quit")

        result = {
            "schema": "protoos-gui-counter-qmp-v1",
            "verdict": "PASS",
            "source_sha": source_sha,
            "qemu_version": qemu_version(),
            "qemu_command": command,
            "qemu_exit_code": exit_code,
            "configured_guest_ram_bytes": 256 * 1024 * 1024,
            "build": build,
            "display": {"width": width, "height": height},
            "counter_window_bounds": window,
            "counter_increment_bounds": increment,
            "qmp_click_points": [center, center],
            "expected_pointer_path": {
                "ps2_decoder_initial": [width // 2, height // 2],
                "start_button": list(start),
                "counter_menu_item": list(menu_counter),
                "counter_increment_center": list(center),
                "note": "Coordinates are accumulated from QMP relative events using the guest PS/2 decoder's documented Y inversion and clamp semantics.",
            },
            "counter_values": values,
            "duplicate_activation": False,
            "screenshots": [before_png.name, one_png.name, two_png.name],
            "serial_sha256": gui.sha256(serial),
            "screenshot_sha256": {p.name: gui.sha256(p) for p in (before_png, one_png, two_png)},
        }
        (evidence / "result.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(result, indent=2, sort_keys=True))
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
