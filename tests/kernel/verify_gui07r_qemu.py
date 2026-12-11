#!/usr/bin/env python3
"""Run the two bounded GUI-07R native-QEMU acceptance scenarios."""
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

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
FIXTURES = Path(os.environ.get("GUI07R_FIXTURE_DIR", Path.home() / ".cache/protoos-gui07r/fixtures"))
EVIDENCE = Path(os.environ.get("GUI07R_EVIDENCE_DIR", REPO / "target/evidence/gui-07r"))
CACHE = Path(os.environ.get("GUI07R_BUILD_CACHE", Path.home() / ".cache/protoos-gui07r/build"))
os.environ["GUI07_FIXTURE_DIR"] = str(FIXTURES)
os.environ["GUI07_EVIDENCE_DIR"] = str(EVIDENCE)
os.environ["GUI07_LARGE_EVIDENCE_DIR"] = str(EVIDENCE)
os.environ["GUI07_LARGE_DOCUMENT_SOURCE"] = str(FIXTURES / "payloads/LARGE.TXT")

import verify_gui_qemu as gui  # noqa: E402
import verify_gui07_large_document as legacy  # noqa: E402
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, verify_qemu_version  # noqa: E402

TIMEOUT = 45
FNV_OFFSET = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validated_boot_image(build: dict) -> Path:
    """Return the bootable BIOS image, not the separate FAT16 source fixture."""
    image = Path(build["artifact"])
    if not image.is_file():
        raise RuntimeError(f"build artifact is missing: {image}")
    actual_sha = sha(image)
    if actual_sha != build.get("artifact_sha256"):
        raise RuntimeError(
            f"boot image hash mismatch: expected {build.get('artifact_sha256')}, got {actual_sha}"
        )
    return image


def fnv(data: bytes) -> int:
    value = FNV_OFFSET
    for byte in data:
        value = ((value ^ byte) * FNV_PRIME) & 0xFFFFFFFFFFFFFFFF
    return value


def source_sha() -> str:
    value = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if subprocess.check_output(["git", "status", "--porcelain=v1"], cwd=REPO, text=True).strip():
        raise SystemExit("GUI-07R QEMU verification requires a clean committed source tree")
    return value


def generate_document(path: Path) -> bytes:
    # Region tags make each portion distinguishable. Most lines are short,
    # with one deliberate long line. The CRLF and UTF-8 scalar straddle
    # independent 4096-byte boundaries.
    data = bytearray()
    line = 0
    while len(data) < 20_200:
        data.extend(f"REGION-{len(data) // 4096:02d} LINE-{line:04d} | ".encode("ascii"))
        data.extend((b"L" * 4700 if line == 90 else b"source-derived FAT document bytes "))
        data.extend(b"\r\n")
        line += 1
    data = data[:20_200]
    data[4095:4097] = b"\r\n"
    data[8190:8193] = "€".encode("utf-8")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return bytes(data)


def wait_serial(path: Path, marker: str, process: subprocess.Popen, after: int = 0) -> str:
    return gui.wait_serial_after(path, marker, after, process, TIMEOUT)


def wait_serial_count(path: Path, marker: str, process: subprocess.Popen, count: int) -> str:
    deadline = time.monotonic() + TIMEOUT
    while time.monotonic() < deadline:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if count_line(text, marker) >= count:
            return text
        if process.poll() is not None:
            raise RuntimeError(f"QEMU exited before {count} copies of {marker!r}: {process.returncode}")
        time.sleep(0.05)
    raise TimeoutError(f"timed out waiting for {count} serial lines {marker!r}")


def marker_values(text: str, name: str) -> list[int]:
    return [int(value, 16) for value in re.findall(rf"^{re.escape(name)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE)]


def count_line(text: str, line: str) -> int:
    return text.splitlines().count(line)


class Session:
    def __init__(self, label: str, image: Path):
        self.dir = EVIDENCE / label
        self.dir.mkdir(parents=True, exist_ok=True)
        self.serial = self.dir / "serial.log"
        self.stdout = self.dir / "qemu-stdout.log"
        self.stderr = self.dir / "qemu-stderr.log"
        for path in (self.serial, self.stdout, self.stderr):
            path.unlink(missing_ok=True)
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        self.command, self.process = gui.launch_gui(qemu_path(), image, self.serial, self.stdout, self.stderr, port)
        self.qmp = None
        self.buffer = b""
        self.request_id = 10
        self.pointer = (640, 360)
        try:
            gui.wait_serial(self.serial, "GUI|INPUT|IRQ|READY|PASS", self.process, TIMEOUT)
            gui.wait_serial(self.serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", self.process, TIMEOUT)
            self.qmp = gui.read_qmp(port)
            greeting, self.buffer = gui.qmp_read_line(self.qmp, self.buffer)
            if "QMP" not in greeting:
                raise RuntimeError("invalid QMP greeting")
            _, self.buffer = gui.qmp_execute(self.qmp, self.buffer, "qmp_capabilities", request_id=1)
        except Exception as error:
            failure = {"stage": "guest-boot-before-interaction", "error": repr(error),
                       "qemu_version": verify_qemu_version(), **self.stop()}
            (self.dir / "boot-failure.json").write_text(json.dumps(failure, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            raise

    def click(self, point: tuple[int, int], *, wait: bool = True) -> None:
        marker = "GUI|INPUT|POINTER_EVENT|HANDLED|PASS"
        before = count_line(self.serial.read_text(encoding="utf-8", errors="replace"), marker)
        self.buffer = gui.qmp_click_at(self.qmp, self.buffer, self.pointer, point, self.request_id)
        self.pointer = point
        self.request_id += 64
        if wait:
            wait_serial_count(self.serial, marker, self.process, before + 2)

    def press(self, key: str) -> None:
        marker = "GUI|INPUT|KEY_EVENT|HANDLED|PASS"
        before = count_line(self.serial.read_text(encoding="utf-8", errors="replace"), marker)
        self.buffer = gui.qmp_events(
            self.qmp, self.buffer, [gui.key_event(key, True)], self.request_id
        )
        wait_serial_count(self.serial, marker, self.process, before + 1)
        self.buffer = gui.qmp_events(
            self.qmp, self.buffer, [gui.key_event(key, False)], self.request_id + 1
        )
        self.request_id += 4
        wait_serial_count(self.serial, marker, self.process, before + 2)

    def screenshot(self, name: str) -> dict:
        self.buffer, info = legacy.acceptance.screenshot(self.qmp, self.buffer, name, self.request_id)
        self.request_id += 4
        return info

    def open_explorer(self) -> str:
        self.click((54, 700))
        wait_serial(self.serial, "GUI|START_MENU|OPEN|PASS", self.process)
        menu_y = 720 - 40 - (14 + 12 * 30)
        explorer_y = menu_y + 6 + 7 * 30 + 14
        self.click((54, explorer_y))
        wait_serial(self.serial, "GUI|FILESYSTEM|RENDERED|0000000000000100", self.process)
        return wait_serial(self.serial, "GUI|APP|OPENED|0000000000000100", self.process)

    def navigate_examples(self) -> str:
        start = len(self.serial.read_text(encoding="utf-8", errors="replace"))
        self.press("down")
        self.press("down")
        self.press("ret")
        wait_serial(self.serial, "GUI|FILESYSTEM|PATH|EXAMPLES", self.process, start)
        return wait_serial(self.serial, "GUI|FILESYSTEM|RENDERED|0000000000000100", self.process, start)

    def stop(self) -> dict:
        if self.qmp:
            self.qmp.close()
        self.process.terminate()
        try:
            code = self.process.wait(timeout=5)
            timed_out = False
        except subprocess.TimeoutExpired:
            self.process.kill()
            code = self.process.wait()
            timed_out = True
        for stream in getattr(self.process, "_gui_log_streams", ()):
            stream.close()
        return {
            "qemu_command": self.command,
            "harness_terminated_interactive_guest": True,
            "qemu_process_exit_code": code,
            "termination_timeout": timed_out,
            "serial_sha256": sha(self.serial),
            "stdout_sha256": sha(self.stdout),
            "stderr_sha256": sha(self.stderr),
        }


def prepare() -> tuple[str, dict, bytes, Path, dict]:
    src = source_sha()
    FIXTURES.mkdir(parents=True, exist_ok=True)
    payload = FIXTURES / "payloads/LARGE.TXT"
    content = generate_document(payload)
    env = os.environ.copy()
    env["GUI07_FIXTURE_DIR"] = str(FIXTURES)
    env["GUI07_LARGE_DOCUMENT_SOURCE"] = str(payload)
    generated = subprocess.run([sys.executable, str(ROOT.parent / "tools/kernel/generate_gui07_fixture.py")], cwd=REPO, env=env, capture_output=True, text=True)
    (EVIDENCE / "fixture-generation.log").parent.mkdir(parents=True, exist_ok=True)
    (EVIDENCE / "fixture-generation.log").write_text(generated.stdout + generated.stderr, encoding="utf-8")
    if generated.returncode:
        raise RuntimeError(f"fixture generation failed ({generated.returncode})")
    manifest = json.loads((FIXTURES / "manifest.json").read_text(encoding="utf-8"))
    disk = FIXTURES / manifest["image"]
    if len(content) <= 3 * 4096 or sha(payload) != manifest["large_document_sha256"] or sha(disk) != manifest["image_sha256"]:
        raise RuntimeError("fixture/image provenance or required size failed")
    CACHE.mkdir(parents=True, exist_ok=True)
    (CACHE / "artifacts").mkdir(parents=True, exist_ok=True)
    os.environ["PROTOOS_M01_SOURCE_SHA"] = src
    os.environ["M01_CACHE_DIR"] = str(CACHE)
    os.environ["S01_RAMDISK_PATH"] = str(disk)
    os.environ["PROTOOS_NATIVE_WINDOWS"] = "1"
    build_log = EVIDENCE / "build.log"
    with build_log.open("wb") as log:
        built = subprocess.run([sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui"], cwd=REPO, env=os.environ.copy(), stdout=log, stderr=subprocess.STDOUT)
    if built.returncode:
        raise RuntimeError(f"GUI kernel build failed ({built.returncode}); see {build_log}")
    build = json.loads((CACHE / "artifacts/build-result.json").read_text(encoding="utf-8"))
    if build.get("source_sha") != src or build.get("mode") != "gui":
        raise RuntimeError("build provenance does not match committed source")
    return src, manifest, content, disk, build


def scenario_a(image: Path) -> dict:
    session = Session("scenario-a-double-click", image)
    screenshots: dict[str, dict] = {}
    try:
        session.open_explorer()
        session.navigate_examples()
        text = session.serial.read_text(encoding="utf-8", errors="replace")
        x, y, _, _ = gui.app_bounds_from_serial(text, 0x100)
        # Window content begins after the fixed title bar and row header;
        # LARGE.TXT is the third entry in the deterministic EXAMPLES volume.
        row = (x + 70, y + 32 + 70 + 2 * 24 + 8)
        first_offset = len(text)
        session.click(row)
        wait_serial(session.serial, "GUI|FILESYSTEM|EXPLORER|ITEM_SELECTED|0000000000000002", session.process, first_offset)
        screenshots["first-click-selected"] = session.screenshot("scenario-a-first-click-selected")
        time.sleep(0.8)
        after_first = session.serial.read_text(encoding="utf-8", errors="replace")
        if "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS" in after_first:
            raise RuntimeError("single click unexpectedly opened a document")
        late_offset = len(after_first)
        session.click(row)
        wait_serial(session.serial, "GUI|FILESYSTEM|EXPLORER|ITEM_SELECTED|0000000000000002", session.process, late_offset)
        time.sleep(0.2)
        after_late = session.serial.read_text(encoding="utf-8", errors="replace")
        if "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS" in after_late:
            raise RuntimeError("second click after timeout activated the selected file")
        screenshots["late-second-click-still-selected"] = session.screenshot("scenario-a-late-second-click")

        pointer_marker = "GUI|INPUT|POINTER_EVENT|HANDLED|PASS"
        pointer_count = count_line(session.serial.read_text(encoding="utf-8", errors="replace"), pointer_marker)
        session.click(row, wait=False)
        session.click(row, wait=False)
        wait_serial_count(session.serial, pointer_marker, session.process, pointer_count + 4)
        opened = wait_serial(session.serial, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", session.process, len(after_late))
        if count_line(opened, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS") != 1:
            raise RuntimeError("valid double-click did not open exactly one document")
        screenshots["valid-double-click-opened"] = session.screenshot("scenario-a-double-click-opened")
        session.press("esc")
        wait_serial(session.serial, "GUI|WINDOW|CLOSED|0000000000000101", session.process)
        key_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        keyboard = wait_serial(session.serial, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", session.process, key_offset)
        if count_line(keyboard[key_offset:], "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS") != 1:
            raise RuntimeError("keyboard Enter did not immediately open exactly one selected item")
        screenshots["keyboard-enter-opened"] = session.screenshot("scenario-a-keyboard-enter-opened")
        text = session.serial.read_text(encoding="utf-8", errors="replace")
        if count_line(text, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS") != 2:
            raise RuntimeError("scenario must contain exactly one mouse and one keyboard document open")
        raw = session.stop()
        return {"scenario": "double-click timing and immediate keyboard activation", "pass": True,
                "document_open_marker_count": 2, "selection_marker_count": count_line(text, "GUI|FILESYSTEM|EXPLORER|ITEM_SELECTED|0000000000000002"),
                "screenshots": screenshots, **raw}
    finally:
        if session.process.poll() is None:
            session.stop()


def advance_until_chunk(session: Session, direction: str, serial_before: str, window_id: int) -> tuple[str, dict]:
    before_count = count_line(serial_before, "GUI|FILESYSTEM|DOCUMENT|CHUNK|PASS")
    key = "down" if direction == "FORWARD" else "up"
    for _ in range(160):
        session.press(key)
        text = session.serial.read_text(encoding="utf-8", errors="replace")
        if count_line(text, "GUI|FILESYSTEM|DOCUMENT|CHUNK|PASS") > before_count:
            lines = text.splitlines()
            directions = [line for line in lines if line.startswith("GUI|FILESYSTEM|DOCUMENT|CHUNK_DIRECTION|")]
            offsets = marker_values(text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|")
            lengths = marker_values(text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|")
            hashes = marker_values(text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_FNV64|")
            windows = marker_values(text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_WINDOW|")
            if not directions or directions[-1] != f"GUI|FILESYSTEM|DOCUMENT|CHUNK_DIRECTION|{direction}":
                continue
            if not offsets or not lengths or not hashes or not windows or windows[-1] != window_id:
                continue
            return text, {"direction": direction, "offset": offsets[-1], "bytes": lengths[-1],
                          "fnv64": f"{hashes[-1]:016x}", "window_id": f"{window_id:016x}"}
    raise TimeoutError(f"no {direction.lower()} chunk response after bounded key input")


def scenario_b(image: Path, content: bytes) -> dict:
    session = Session("scenario-b-bidirectional-streaming", image)
    screenshots: dict[str, dict] = {}
    checks: list[dict] = []
    try:
        session.open_explorer()
        session.navigate_examples()
        for _ in range(3):
            session.press("down")
        open_at = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        opened = wait_serial(session.serial, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", session.process, open_at)
        initial_offset = gui.last_marker_hex(opened, "GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|")
        initial_hash = gui.last_marker_hex(opened, "GUI|FILESYSTEM|DOCUMENT|FNV64|")
        expected_initial = fnv(content[:initial_offset])
        if initial_offset != 4096 or initial_hash != expected_initial:
            raise RuntimeError("initial document chunk does not match the FAT source bytes")
        window_id = gui.last_marker_hex(opened, "GUI|FILESYSTEM|DOCUMENT|WINDOW|")
        screenshots["chunk-1"] = session.screenshot("scenario-b-chunk-1")
        active_range = (0, initial_offset)
        ranges = [active_range]

        for name, direction, screenshot_name in (
            ("chunk-2", "FORWARD", "scenario-b-chunk-2"),
            ("chunk-3", "FORWARD", "scenario-b-chunk-3"),
            ("back-to-chunk-2", "BACKWARD", "scenario-b-back-to-chunk-2"),
            ("back-to-chunk-1", "BACKWARD", "scenario-b-back-to-chunk-1"),
            ("forward-again", "FORWARD", "scenario-b-forward-again"),
        ):
            before = session.serial.read_text(encoding="utf-8", errors="replace")
            text, record = advance_until_chunk(session, direction, before, window_id)
            offset, length = record["offset"], record["bytes"]
            if length == 0 or offset + length > len(content):
                raise RuntimeError(f"{name}: invalid source range {offset}+{length}")
            if int(record["fnv64"], 16) != fnv(content[offset:offset + length]):
                raise RuntimeError(f"{name}: guest chunk hash does not match source bytes")
            if direction == "FORWARD":
                previous_end = active_range[0] + active_range[1]
                if offset != previous_end:
                    raise RuntimeError(f"{name}: forward bytes are not contiguous ({offset} != {previous_end})")
                active_range = (offset, length)
                ranges.append(active_range)
            else:
                if offset + length != active_range[0]:
                    raise RuntimeError(f"{name}: backward bytes do not end at the current chunk boundary")
                active_range = (offset, length)
            record["source_sha256"] = hashlib.sha256(content[offset:offset + length]).hexdigest()
            record["screen"] = screenshot_name
            checks.append(record)
            screenshots[name] = session.screenshot(screenshot_name)

        # A concurrent second Explorer/viewer exercises per-instance path and
        # offset state while the large viewer remains live on its later chunk.
        session.click((54, 700))
        wait_serial(session.serial, "GUI|START_MENU|OPEN|PASS", session.process)
        menu_y = 720 - 40 - (14 + 12 * 30)
        explorer_y = menu_y + 6 + 7 * 30 + 14
        second_explorer_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.click((54, explorer_y))
        wait_serial(session.serial, "GUI|FILESYSTEM|RENDERED|0000000000000102", session.process, second_explorer_offset)
        second_explorer = wait_serial(session.serial, "GUI|APP|OPENED|0000000000000102", session.process, second_explorer_offset)
        # The first Down selects row zero from the initial no-selection state;
        # six Down presses select README.TXT after the five root directories.
        for _ in range(6):
            session.press("down")
        second_open_at = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        second_opened = wait_serial(session.serial, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", session.process, second_open_at)
        second_window = gui.last_marker_hex(second_opened, "GUI|FILESYSTEM|DOCUMENT|WINDOW|")
        readme = (FIXTURES / "payloads/SMALL.TXT").read_bytes()
        if second_window == window_id or gui.last_marker_hex(second_opened, "GUI|FILESYSTEM|DOCUMENT|FNV64|") != fnv(readme):
            raise RuntimeError("second document did not retain independent path/window state")
        all_text = session.serial.read_text(encoding="utf-8", errors="replace")
        if f"GUI|WINDOW|CLOSED|{window_id:016x}" in all_text:
            raise RuntimeError("opening the second viewer closed the first viewer")
        screenshots["second-viewer-independent"] = session.screenshot("scenario-b-second-viewer-independent")
        raw = session.stop()
        return {"scenario": "bidirectional FAT document streaming", "pass": True,
                "large_viewer_window": f"{window_id:016x}", "second_viewer_window": f"{second_window:016x}",
                "initial_chunk": {"offset": 0, "bytes": initial_offset, "fnv64": f"{initial_hash:016x}"},
                "transitions": checks, "visited_ranges": ranges,
                "second_viewer_readme_sha256": manifest_sha_readme(), "screenshots": screenshots, **raw}
    finally:
        if session.process.poll() is None:
            session.stop()


def manifest_sha_readme() -> str:
    return sha(FIXTURES / "payloads/SMALL.TXT")


def main() -> None:
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    source, manifest, content, disk, build = prepare()
    boot_image = validated_boot_image(build)
    qemu_version = verify_qemu_version()
    results = []
    for name, run in (
        ("double-click timing and immediate keyboard activation", lambda: scenario_a(boot_image)),
        ("bidirectional FAT document streaming", lambda: scenario_b(boot_image, content)),
    ):
        try:
            results.append(run())
        except Exception as error:
            failure_files = sorted(str(path.relative_to(EVIDENCE)) for path in EVIDENCE.rglob("boot-failure.json"))
            results.append({"scenario": name, "pass": False, "stage": "QEMU boot or scenario execution", "error": repr(error),
                            "failure_records": failure_files})
    summary = {
        "schema": "protoos-gui07r-qemu-v1", "result": "PASS" if all(item["pass"] for item in results) else "FAIL",
        "source_sha": source, "qemu_version": qemu_version, "build": build,
        "boot_image": {"path": str(boot_image), "sha256": sha(boot_image), "bytes": boot_image.stat().st_size},
        "fixture": {"image": str(disk), "image_sha256": manifest["image_sha256"], "image_bytes": disk.stat().st_size,
                    "document": str(FIXTURES / "payloads/LARGE.TXT"), "document_sha256": manifest["large_document_sha256"],
                    "document_bytes": len(content)},
        "scenarios": results,
    }
    (EVIDENCE / "result.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2, sort_keys=True))
    if summary["result"] != "PASS":
        raise SystemExit(1)


if __name__ == "__main__":
    main()
