#!/usr/bin/env python3
"""Exercise optional-filesystem failure handling in native GUI boots."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys

import verify_gui_qemu as gui
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, verify_qemu_version

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
EVIDENCE = Path(os.environ.get("GUI07_NEGATIVE_EVIDENCE_DIR", Path.home() / ".cache/protoos-gui07/negative-evidence"))
BUILD_CACHE = Path(os.environ.get("GUI07_NEGATIVE_BUILD_CACHE", Path.home() / ".cache/protoos-gui07/negative-build-cache"))
TIMEOUT = 45


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build_case(source_sha: str, cache: Path, ramdisk: Path | None, build_log: Path) -> dict:
    env = os.environ.copy()
    env["PROTOOS_M01_SOURCE_SHA"] = source_sha
    env["M01_CACHE_DIR"] = str(cache)
    env["PROTOOS_NATIVE_WINDOWS"] = env.get("PROTOOS_NATIVE_WINDOWS", "1")
    if ramdisk is None:
        env.pop("S01_RAMDISK_PATH", None)
    else:
        env["S01_RAMDISK_PATH"] = str(ramdisk)
    with build_log.open("wb") as output:
        result = subprocess.run(
            [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui"],
            cwd=REPO,
            env=env,
            stdout=output,
            stderr=subprocess.STDOUT,
        )
    if result.returncode:
        raise RuntimeError(f"GUI build failed; see {build_log}")
    build = json.loads((cache / "artifacts/build-result.json").read_text(encoding="utf-8"))
    if build.get("source_sha") != source_sha or build.get("mode") != "gui":
        raise RuntimeError("negative-case image provenance does not match the current source")
    return build


def run_case(name: str, expected_marker: str, expected_error: str | None, ramdisk: Path | None, source_sha: str, qemu_ver: str) -> dict:
    directory = EVIDENCE / name
    directory.mkdir(parents=True, exist_ok=True)
    build = build_case(source_sha, BUILD_CACHE, ramdisk, directory / "build.log")
    image = BUILD_CACHE / "artifacts/m01-bios.img"
    serial, stdout, stderr = (directory / filename for filename in ("serial.log", "qemu-stdout.log", "qemu-stderr.log"))
    for path in (serial, stdout, stderr):
        path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    command, process = gui.launch_gui(qemu_path(), image, serial, stdout, stderr, port)
    qmp = None
    screenshot = directory / "explorer-error.png"
    try:
        text = gui.wait_serial(serial, "GUI|INPUT|IRQ|READY|PASS", process, TIMEOUT)
        gui.wait_serial(serial, "GUI|WORK|COOPERATIVE|COMPLETE|PASS", process, TIMEOUT)
        if expected_marker not in text and expected_marker not in serial.read_text(encoding="utf-8", errors="replace"):
            raise RuntimeError(f"expected filesystem failure marker is missing: {expected_marker}")
        if "S01|FS|FAIL" in text or "EXCEPTION|UNHANDLED" in text or "DOUBLE_FAULT" in text:
            raise RuntimeError("optional filesystem failure caused a kernel fault")
        qmp = gui.read_qmp(port)
        buffer = b""
        greeting, buffer = gui.qmp_read_line(qmp, buffer)
        if "QMP" not in greeting:
            raise RuntimeError(f"invalid QMP greeting: {greeting}")
        _, buffer = gui.qmp_execute(qmp, buffer, "qmp_capabilities", request_id=1)
        buffer = gui.qmp_click_at(qmp, buffer, (640, 360), (54, 700), 10)
        gui.wait_serial(serial, "GUI|START_MENU|OPEN|PASS", process, TIMEOUT)
        menu_y = 720 - 40 - (14 + 12 * 30)
        explorer_y = menu_y + 6 + 7 * 30 + 14
        opened_at = gui.serial_offset(serial)
        buffer = gui.qmp_click_at(qmp, buffer, (54, 700), (54, explorer_y), 20)
        gui.wait_serial_after(serial, "GUI|APP|OPENED|0000000000000100", opened_at, process, TIMEOUT)
        gui.wait_serial_after(serial, "GUI|FILESYSTEM|RENDERED|0000000000000100", opened_at, process, TIMEOUT)
        text = serial.read_text(encoding="utf-8", errors="replace")
        if expected_error and expected_error not in text:
            raise RuntimeError(f"expected filesystem diagnostic not found: {expected_error}")
        if name == "no-ramdisk" and "GUI|FILESYSTEM|EXPLORER|UNAVAILABLE" not in text:
            raise RuntimeError("Explorer did not retain its visible unavailable state")
        gui.qmp_screendump(qmp, buffer, screenshot.with_suffix(".ppm"), 30)
        width, height, pixels = gui.parse_ppm(screenshot.with_suffix(".ppm"))
        gui.write_png(screenshot, width, height, pixels)
        result = {
            "schema": "protoos-gui07-unavailable-v1",
            "case": name,
            "source_sha": source_sha,
            "qemu_version": qemu_ver,
            "qemu_command": command,
            "expected_marker": expected_marker,
            "expected_error": expected_error,
            "build": build,
            "guest_continued_to_desktop": True,
            "explorer_opened": True,
            "screenshot": {"path": screenshot.name, "sha256": sha256(screenshot), "width": width, "height": height},
            "serial_sha256": sha256(serial),
            "qemu_stdout_sha256": sha256(stdout),
            "qemu_stderr_sha256": sha256(stderr),
            "pass": True,
        }
        return result
    finally:
        if qmp:
            qmp.close()
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
        screenshot.with_suffix(".ppm").unlink(missing_ok=True)


def main() -> None:
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if subprocess.check_output(["git", "status", "--porcelain=v1"], cwd=REPO, text=True).strip():
        raise SystemExit("GUI-07 negative verification requires a clean committed source tree")
    qemu_ver = verify_qemu_version()
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    invalid = EVIDENCE / "invalid-fat.img"
    invalid.write_bytes(bytes(8 * 1024 * 1024))
    results = [
        run_case("no-ramdisk", "GUI|FILESYSTEM|UNAVAILABLE|NO_RAMDISK", None, None, source_sha, qemu_ver),
        run_case("invalid-fat", "GUI|FILESYSTEM|UNAVAILABLE|MOUNT_REJECTED", "INVALID_BOOT_SECTOR", invalid, source_sha, qemu_ver),
    ]
    (EVIDENCE / "result.json").write_text(json.dumps({"source_sha": source_sha, "qemu_version": qemu_ver, "cases": results, "pass": all(row["pass"] for row in results)}, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({"source_sha": source_sha, "qemu_version": qemu_ver, "cases": results, "pass": all(row["pass"] for row in results)}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
