#!/usr/bin/env python3
"""Bounded, serial-observed QMP driver for GUI-22 desktop lifecycle acceptance."""
from __future__ import annotations

import json
import argparse
import ctypes
import hashlib
import os
import re
import socket
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_path_arg
from verify_gui_qemu import mouse_button, qmp_execute, qmp_read_line

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "target/evidence/gui-22/acceptance/gui22l-h-final"
SOURCE_IMAGE = ROOT / "target/gui22l-h-final-build/artifacts/m01-bios.img"


def file_record(path: Path) -> dict:
    if not path.is_file():
        return {"path": str(path), "status": "NOT RUN"}
    data = path.read_bytes()
    return {"path": str(path), "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def execution_manifest(build: dict, image: Path, fixture: Path, command: list,
                       outputs: dict, validator: Path, exit_code: int | None) -> dict:
    return {"schema": "protoos-gui22-execution-provenance-v1",
            "build": build, "image": file_record(image), "fixture": file_record(fixture),
            "qemu_command": command, "qemu_exit_code": exit_code,
            "outputs": {name: file_record(path) for name, path in outputs.items()},
            "validator": file_record(validator)}


def has_gui22_test_feature(build: dict) -> bool:
    """Whether attributable build metadata shows the explicit GUI-22 test opt-in."""
    features = build.get("effective_build_features")
    return isinstance(features, list) and bool(
        {"kernel/gui22-test", "kernel/gui22-test-yield-100"}.intersection(features))


def validate_execution_manifest(manifest: dict, expected_sha: str, expected_tree: str,
                                expected_mode: str = "gui22-desktop", *, base: Path = Path(".")) -> None:
    if manifest.get("schema") != "protoos-gui22-execution-provenance-v1":
        raise ValueError("invalid manifest schema")
    build = manifest["build"]
    if (build.get("source_sha") != expected_sha or build.get("source_tree") != expected_tree
            or build.get("mode") != expected_mode or build.get("production_source_clean") is not True):
        raise ValueError("source or build mode mismatch")
    records = [manifest["image"], manifest["fixture"], manifest["validator"]]
    records.extend(item for item in manifest["outputs"].values() if item.get("status") != "NOT RUN")
    for record in records:
        actual = file_record(base / record["path"])
        if actual.get("sha256") != record.get("sha256") or actual.get("bytes") != record.get("bytes") or not actual.get("sha256"):
            raise ValueError("artifact missing or modified")
    if manifest["image"]["sha256"] != build.get("artifact_sha256"):
        raise ValueError("stale image")
    if not manifest.get("qemu_command") or manifest.get("qemu_exit_code") is None:
        raise ValueError("execution not recorded")


class Run:
    def __init__(self, fixture: Path | None = None, label: str = "lifecycle") -> None:
        # Every attempt is immutable evidence. Never unlink a prior run when
        # restarting QEMU; a failed run is often the evidence needed to debug
        # timing or input-loss behavior.
        EVIDENCE.mkdir(parents=True, exist_ok=True)
        if any((EVIDENCE / f"{label}{suffix}").exists() for suffix in
               (".serial.log", ".steps.jsonl", ".qemu-command.json", ".validation.json", ".provenance.json", ".validator.py",
                ".qemu.stdout.log", ".qemu.stderr.log", "-concurrent.ppm", ".m01-bios.img")) \
                or (EVIDENCE / "fixtures" / f"{label}.fixture.le").exists():
            raise FileExistsError(f"refusing to overwrite prior immutable evidence for {label}")
        self.serial = EVIDENCE / f"{label}.serial.log"
        self.events = EVIDENCE / f"{label}.steps.jsonl"
        self.image = EVIDENCE / f"{label}.m01-bios.img"
        source_fixture = fixture or ROOT / "tests/fixtures/gui22-profiles/fixtures/gui22h-final-cycle20-r7.fixture.le"
        self.fixture = EVIDENCE / "fixtures" / f"{label}.fixture.le"
        self.label = label
        head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        tree = subprocess.check_output(["git", "rev-parse", "HEAD^{tree}"], cwd=ROOT, text=True).strip()
        if subprocess.run(["git", "diff", "--quiet", "HEAD", "--", "."], cwd=ROOT).returncode:
            raise RuntimeError("tracked production source is modified")
        build = json.loads((SOURCE_IMAGE.parent / "build-result.json").read_text(encoding="utf-8"))
        if (build.get("source_sha") != head or build.get("source_tree") != tree
                or build.get("mode") != "gui22-desktop" or build.get("production_source_clean") is not True):
            raise RuntimeError("desktop image build provenance mismatch")
        if not has_gui22_test_feature(build):
            raise RuntimeError("desktop acceptance requires an explicit --gui22-test build")
        if not SOURCE_IMAGE.is_file():
            raise FileNotFoundError(f"exact-source desktop image is missing: {SOURCE_IMAGE}")
        if hashlib.sha256(SOURCE_IMAGE.read_bytes()).hexdigest() != build.get("artifact_sha256"):
            raise RuntimeError("desktop image hash differs from build result")
        if not self.image.exists():
            shutil.copy2(SOURCE_IMAGE, self.image)
        elif hashlib.sha256(self.image.read_bytes()).digest() != hashlib.sha256(SOURCE_IMAGE.read_bytes()).digest():
            raise RuntimeError("evidence boot image already exists with a different hash")
        self.fixture.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source_fixture, self.fixture)
        self.image_sha256 = hashlib.sha256(self.image.read_bytes()).hexdigest()
        self.fixture_sha256 = hashlib.sha256(self.fixture.read_bytes()).hexdigest()
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            self.port = listener.getsockname()[1]
        command = [qemu_path(), "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
                   "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
                   "-vga", "std", "-monitor", "none", "-qmp",
                   f"tcp:127.0.0.1:{self.port},server=on,wait=off", "-serial",
                   f"file:{qemu_path_arg(self.serial)}", "-nic", "none", "-no-reboot", "-snapshot",
                   "-drive", f"format=raw,file={qemu_path_arg(self.image)},if=ide", "-fw_cfg",
                   f"name=opt/org.protoos/application,file={qemu_path_arg(self.fixture)}"]
        self.build_metadata = build
        self.command = command
        (EVIDENCE / f"{label}.qemu-command.json").write_text(json.dumps(command, indent=2) + "\n")
        self.out = (EVIDENCE / f"{label}.qemu.stdout.log").open("wb")
        self.err = (EVIDENCE / f"{label}.qemu.stderr.log").open("wb")
        self.proc = subprocess.Popen(command, cwd=ROOT, stdout=self.out, stderr=self.err)
        self.sock: socket.socket | None = None
        self.buffer = b""
        self.request = 1
        self.step = 0
        self.pointer = [640, 360]
        self.pointer_absolute = False
        self.serial_offset = 0
        self.serial_text = ""
        self.memory_peak = {"peak_working_set_bytes": 0, "maximum_sampled_private_bytes": 0}

    def log(self, name: str, status: str, detail: object = None) -> None:
        self.step += 1
        row = {"step": self.step, "name": name, "status": status, "time_monotonic": time.monotonic(),
               "serial_bytes": self.serial.stat().st_size if self.serial.exists() else 0}
        if detail is not None:
            row["detail"] = detail
        with self.events.open("a", encoding="utf-8") as stream:
            stream.write(json.dumps(row, sort_keys=True) + "\n")
        print(json.dumps(row, sort_keys=True), flush=True)

    def text(self) -> str:
        if not self.serial.exists():
            return self.serial_text
        size = self.serial.stat().st_size
        if size < self.serial_offset:
            self.serial_offset = 0
            self.serial_text = ""
        if size > self.serial_offset:
            with self.serial.open("rb") as stream:
                stream.seek(self.serial_offset)
                added = stream.read()
            self.serial_offset += len(added)
            self.serial_text += added.decode("utf-8", errors="replace")
        return self.serial_text

    def wait(self, name: str, predicate, timeout: float = 5.0) -> str:
        start = time.monotonic()
        deadline = start + timeout
        while time.monotonic() < deadline:
            content = self.text()
            if predicate(content):
                self.log(name, "PASS", {"elapsed_seconds": round(time.monotonic() - start, 3)})
                return content
            if self.proc.poll() is not None:
                raise RuntimeError(f"QEMU exited ({self.proc.returncode}) waiting for {name}; tail={content[-1600:]}")
            time.sleep(0.05)
        self.log(name, "TIMEOUT", {"timeout_seconds": timeout, "serial_tail": self.text()[-1200:]})
        raise TimeoutError(f"timed out waiting for {name}")

    def qmp(self, command: str, args: dict | None = None, timeout: float = 5.0) -> dict:
        assert self.sock is not None
        self.sock.settimeout(timeout)
        self.request += 1
        response, self.buffer = qmp_execute(self.sock, self.buffer, command, args, self.request)
        return response

    def sample_host_memory(self) -> dict[str, int]:
        """Sample the QEMU process working set/private commit on native Windows."""
        class Counters(ctypes.Structure):
            _fields_ = [("cb", ctypes.c_ulong), ("PageFaultCount", ctypes.c_ulong),
                        ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
                        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
                        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                        ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t),
                        ("PrivateUsage", ctypes.c_size_t)]
        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        psapi = ctypes.WinDLL("psapi", use_last_error=True)
        kernel32.OpenProcess.argtypes = [ctypes.c_ulong, ctypes.c_int, ctypes.c_ulong]
        kernel32.OpenProcess.restype = ctypes.c_void_p
        kernel32.CloseHandle.argtypes = [ctypes.c_void_p]
        kernel32.CloseHandle.restype = ctypes.c_int
        psapi.GetProcessMemoryInfo.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_ulong]
        psapi.GetProcessMemoryInfo.restype = ctypes.c_int
        handle = kernel32.OpenProcess(0x1000, False, self.proc.pid)
        if not handle:
            raise OSError(ctypes.get_last_error(), "OpenProcess failed for QEMU")
        try:
            values = Counters()
            values.cb = ctypes.sizeof(values)
            if not psapi.GetProcessMemoryInfo(handle, ctypes.byref(values), values.cb):
                raise OSError(ctypes.get_last_error(), "GetProcessMemoryInfo failed for QEMU")
            sample = {"working_set_bytes": int(values.WorkingSetSize),
                      "peak_working_set_bytes": int(values.PeakWorkingSetSize),
                      "private_bytes": int(values.PrivateUsage)}
            self.memory_peak["peak_working_set_bytes"] = max(
                self.memory_peak["peak_working_set_bytes"], sample["peak_working_set_bytes"])
            self.memory_peak["maximum_sampled_private_bytes"] = max(
                self.memory_peak["maximum_sampled_private_bytes"], sample["private_bytes"])
            self.log("qemu_host_memory_sample", "PASS", sample)
            return sample
        finally:
            kernel32.CloseHandle(handle)

    def send_key(self, qcode: str, label: str) -> str:
        before = self.text().count("GUI|INPUT|KEY_EVENT|HANDLED|PASS")
        self.qmp("human-monitor-command", {"command-line": f"sendkey {qcode}"})
        self.log(label + "_sent", "PASS", {"qcode": qcode})
        return self.wait(label + "_guest_routed", lambda t, n=before:
                         t.count("GUI|INPUT|KEY_EVENT|HANDLED|PASS") > n, 5)

    def connect(self) -> None:
        self.wait("desktop_ready", lambda t: "GUI22|DESKTOP|DYNAMIC-LAUNCH|WAITING-FOR-USER|PASS" in t, 45)
        deadline = time.monotonic() + 10
        while True:
            try:
                self.sock = socket.create_connection(("127.0.0.1", self.port), timeout=1)
                break
            except OSError:
                if time.monotonic() >= deadline:
                    raise
                time.sleep(0.05)
        self.sock.settimeout(3)
        greeting, self.buffer = qmp_read_line(self.sock, self.buffer)
        if "QMP" not in greeting:
            raise RuntimeError(f"invalid QMP greeting {greeting!r}")
        self.qmp("qmp_capabilities")
        self.log("qmp_connected", "PASS")
        mice = self.qmp("query-mice").get("return", [])
        self.log("qmp_active_mice", "PASS", mice)
        self.pointer_absolute = any(mouse.get("current") and mouse.get("absolute") for mouse in mice)

    def move(self, x: int, y: int, timeout: float = 8.0) -> None:
        # HMP mouse_move accepts relative deltas and lets QEMU translate them
        # to the active mouse device. Keep each delta bounded and wait for the
        # guest's pointer-state marker before sending the next one.
        display = self.text()
        width = int(re.findall(r"GUI\|DISPLAY\|WIDTH\|([0-9a-f]+)", display)[-1], 16)
        height = int(re.findall(r"GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)", display)[-1], 16)
        retries = 0
        while abs(self.pointer[0] - x) > 3 or abs(self.pointer[1] - y) > 3:
            dx = max(-80, min(80, x - self.pointer[0]))
            dy = max(-80, min(80, y - self.pointer[1]))
            if dx and not dy:
                dy = 1 if self.pointer[1] < height - 1 else -1
            elif dy and not dx:
                dx = 1 if self.pointer[0] < width - 1 else -1
            previous_x = re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|X\|([0-9a-f]+)", self.text())
            previous_y = re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|Y\|([0-9a-f]+)", self.text())
            old = (int(previous_x[-1], 16), int(previous_y[-1], 16)) if previous_x and previous_y else tuple(self.pointer)
            before = self.text().count("GUI22|DESKTOP|POINTER-STATE|X|")
            self.qmp("human-monitor-command", {"command-line": f"mouse_move {dx} {dy}"})
            try:
                content = self.wait("pointer_hmp_packet", lambda t, n=before, p=old:
                                    t.count("GUI22|DESKTOP|POINTER-STATE|X|") > n
                                    and tuple([int(re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|X\|([0-9a-f]+)", t)[-1], 16),
                                               int(re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|Y\|([0-9a-f]+)", t)[-1], 16)]) != p,
                                    min(timeout, 3.0))
                xs = re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|X\|([0-9a-f]+)", content)
                ys = re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|Y\|([0-9a-f]+)", content)
                self.pointer[:] = [int(xs[-1], 16), int(ys[-1], 16)]
            except TimeoutError:
                content = self.text()
                xs = re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|X\|([0-9a-f]+)", content)
                ys = re.findall(r"GUI22\|DESKTOP\|POINTER-STATE\|Y\|([0-9a-f]+)", content)
                observed = [int(xs[-1], 16), int(ys[-1], 16)] if xs and ys else self.pointer[:]
                self.log("pointer_position_reconciled", "RETRY", {
                    "delta": [dx, dy], "target": [x, y], "observed": observed, "retry": retries + 1})
                retries += 1
                if retries >= 5:
                    raise TimeoutError(f"HMP pointer failed toward {x,y}; guest reports {observed}")
                self.pointer[:] = observed
                continue
            retries = 0
        self.log("pointer_target_reached", "PASS", {"target": [x, y], "observed": self.pointer[:]})

    def click(self, x: int, y: int, label: str) -> str:
        self.move(x, y, timeout=15.0)
        before = self.text().count("GUI|INPUT|POINTER_EVENT|HANDLED|PASS")
        self.qmp("input-send-event", {"events": [mouse_button(True)]})
        self.log(label + "_press_sent", "PASS", {"x": x, "y": y})
        self.wait(label + "_press_dispatched", lambda t, n=before:
                  t.count("GUI|INPUT|POINTER_EVENT|HANDLED|PASS") > n, 8)
        time.sleep(0.18)
        # A release must be observed as a second decoded pointer-button event.
        # Do not let a quiet fixed delay stand in for guest acknowledgement.
        before_release = self.text().count("GUI|INPUT|POINTER_EVENT|HANDLED|PASS")
        self.qmp("input-send-event", {"events": [mouse_button(False)]})
        self.log(label + "_release_sent", "PASS", {"x": x, "y": y})
        self.wait(label + "_release_dispatched", lambda t, n=before_release:
                  t.count("GUI|INPUT|POINTER_EVENT|HANDLED|PASS") > n, 5)
        return self.text()

    def open_dos(self, index: int, label: str) -> str:
        content = self.text()
        height = int(re.findall(r"GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)", content)[-1], 16)
        menu_count = content.count("GUI|START_MENU|OPEN|PASS")
        content = self.click(54, height - 20, label + "_start")
        self.wait(label + "_menu", lambda t: t.count("GUI|START_MENU|OPEN|PASS") > menu_count, 5)
        opened = content.count("GUI|APP|OPENED|")
        menu_y = height - 40 - (12 * 30 + 14)
        content = self.click(112, menu_y + 26 + index * 30, label + "_item")
        return self.wait(label + "_window", lambda t: t.count("GUI|APP|OPENED|") > opened, 5)

    def window_bounds(self) -> dict[int, tuple[int, int, int, int]]:
        result: dict[int, tuple[int, int, int, int]] = {}
        current: int | None = None
        for line in self.text().splitlines():
            match = re.fullmatch(r"GUI\|APP\|IDENTITY\|WINDOW\|([0-9a-f]{16})", line)
            if match:
                current = int(match.group(1), 16)
                continue
            match = re.fullmatch(r"GUI\|APP\|BOUNDS\|([0-9a-f]{16})", line)
            if match and current is not None:
                packed = int(match.group(1), 16)
                result[current] = ((packed >> 48) & 0xFFFF, (packed >> 32) & 0xFFFF,
                                   (packed >> 16) & 0xFFFF, packed & 0xFFFF)
                current = None
        return result

    def context_windows(self) -> dict[int, int]:
        launches = re.findall(
            r"GUI22\|DESKTOP\|DYNAMIC-LAUNCH\|CONTEXT\|([0-9a-f]+)\r?\n"
            r"GUI22\|DESKTOP\|DYNAMIC-LAUNCH\|WINDOW\|([0-9a-f]+)", self.text())
        return {int(context, 16): int(window, 16) for context, window in launches}

    def close_context(self, context: int, label: str) -> str:
        window = self.context_windows().get(context)
        if window is None:
            raise RuntimeError(f"no desktop window is bound to protected context {context}")
        bounds = self.window_bounds().get(window)
        if bounds is None:
            raise RuntimeError(f"no reported bounds for context {context} window {window:#x}")
        x, y, width, _height = bounds
        terminations = self.text().count(f"GUI22|CONTEXT|KERNEL-TERMINATED|{context:016x}")
        content = self.click(x + width - 17, y + 15, label + "_close")
        content = self.wait(
            label + "_owner_close",
            lambda t: f"GUI22|DESKTOP|OWNER-CLOSE|WINDOW|{window:016x}" in t,
            5,
        )
        return self.wait(
            label + "_kernel_termination",
            lambda t: t.count(f"GUI22|CONTEXT|KERNEL-TERMINATED|{context:016x}") > terminations,
            10,
        )

    def finish(self) -> None:
        if self.sock:
            try:
                self.qmp("quit")
            except Exception:
                pass
            self.sock.close()
        try:
            self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.proc.terminate()
            self.proc.wait(timeout=5)
        self.out.close()
        self.err.close()
        outputs = {"serial": self.serial, "steps": self.events,
                   "stdout": EVIDENCE / f"{self.label}.qemu.stdout.log",
                   "stderr": EVIDENCE / f"{self.label}.qemu.stderr.log",
                   "validation": EVIDENCE / f"{self.label}.validation.json"}
        manifest = execution_manifest(self.build_metadata, self.image, self.fixture,
                                      self.command, outputs, Path(__file__), self.proc.returncode)
        for record in (manifest["image"], manifest["fixture"], *manifest["outputs"].values()):
            record["path"] = Path(record["path"]).relative_to(EVIDENCE).as_posix()
        validator = EVIDENCE / f"{self.label}.validator.py"
        shutil.copy2(Path(__file__), validator)
        manifest["validator"] = file_record(validator)
        manifest["validator"]["path"] = validator.name
        (EVIDENCE / f"{self.label}.provenance.json").write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def main() -> int:
    global EVIDENCE, SOURCE_IMAGE
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("lifecycle", "fault-relaunch", "budget-relaunch", "state-test"), default="lifecycle")
    parser.add_argument("--fixture", type=Path)
    parser.add_argument("--label", help="unique evidence label; existing run artifacts are never overwritten")
    parser.add_argument("--evidence-dir", type=Path, default=EVIDENCE)
    parser.add_argument("--build-image", type=Path, default=SOURCE_IMAGE)
    args = parser.parse_args()
    EVIDENCE, SOURCE_IMAGE = args.evidence_dir.resolve(), args.build_image.resolve()
    label = args.label or f"gui22h-{args.phase}"
    run = Run(args.fixture, label)
    try:
        run.connect()
        run.open_dos(11, "first_dos_launch")
        run.open_dos(11, "second_dos_launch")
        if args.phase in ("fault-relaunch", "budget-relaunch"):
            fault_marker = ("GUI22|PREEMPT|FAULT-OBSERVED|CONTEXT-1"
                            if args.phase == "fault-relaunch"
                            else "GUI22|BUDGET|EXHAUSTED|CONTAINED")
            cleanup_marker = ("GUI22|RESOURCE|CLEANUP|PASS"
                              if args.phase == "fault-relaunch"
                              else "GUI22|CONTEXT|UNEXPECTED-TERMINAL-CLEANUP|PASS")
            run.wait("contained_context1_terminal", lambda t: (
                fault_marker in t
                and "GUI22|CONTEXT|TERMINATED|0000000000000001" in t
                and cleanup_marker in t
            ), 30)
            if args.phase == "budget-relaunch" and "GUI22|BUDGET|CALLS|0000000000000081" not in run.text():
                raise RuntimeError("DPMI service budget did not terminate on request 129")
            fault_window = run.context_windows().get(1)
            if fault_window is None or fault_window not in run.window_bounds():
                raise RuntimeError("the faulted protected task lost its desktop owner window")
            old_launches = run.text().count("GUI22|DESKTOP|DYNAMIC-LAUNCH|CONTEXT|0000000000000001")
            menu_count = run.text().count("GUI|START_MENU|OPEN|PASS")
            content = run.click(54, 700, "faulted_context_start")
            height = int(re.findall(r"GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)", content)[-1], 16)
            content = run.wait("faulted_context_menu", lambda t: t.count("GUI|START_MENU|OPEN|PASS") > menu_count, 5)
            opened = run.text().count("GUI|APP|OPENED|")
            menu_y = height - 40 - (12 * 30 + 14)
            # The budget specimen makes 129 calls immediately after it enters
            # CPL3. Capture the baseline before dispatching relaunch so a fast
            # terminal event cannot arrive before the observer is armed.
            prior_budget = run.text().count("GUI22|BUDGET|EXHAUSTED|CONTAINED")
            prior_terminated = run.text().count("GUI22|CONTEXT|TERMINATED|0000000000000001")
            run.click(112, menu_y + 26 + 11 * 30, "fault_relaunch_item")
            run.wait("post_fault_relaunch", lambda t: (
                t.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|CONTEXT|0000000000000001") > old_launches
                and t.count("GUI|APP|OPENED|") > opened
            ), 10)
            if args.phase == "budget-relaunch":
                run.wait("budget_context_terminated_after_relaunch", lambda t: (
                    t.count("GUI22|BUDGET|EXHAUSTED|CONTAINED") > prior_budget
                    and t.count("GUI22|CONTEXT|TERMINATED|0000000000000001") > prior_terminated
                    and "GUI22|CONTEXT|UNEXPECTED-TERMINAL-CLEANUP|PASS" in t
                ), 20)
                progress0 = [int(value, 16) for value in re.findall(
                    r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-0\|([0-9a-f]+)", run.text())]
                before_peer = max(progress0, default=0)
                text = run.wait("surviving_peer_progress_after_budget", lambda t: max((
                    int(value, 16) for value in re.findall(
                        r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-0\|([0-9a-f]+)", t)),
                    default=0) > before_peer, 20)
                progress1_value = max((int(value, 16) for value in re.findall(
                    r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-0\|([0-9a-f]+)", text)), default=0)
            else:
                progress_count = run.text().count("GUI22|DESKTOP|PROGRESS|CONTEXT-1|")
                text = run.wait("post_fault_context_progress", lambda t: (
                    len(re.findall(r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|[0-9a-f]+", t)) > progress_count
                    and int(re.findall(r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|([0-9a-f]+)", t)[-1], 16) > 0
                ), 20)
                progress1_value = int(re.findall(
                    r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|([0-9a-f]+)", text)[-1], 16)
            result = {"result": "PASS",
                      "terminal_injection": ("GUI22 kind-2 timer specimen" if args.phase == "fault-relaunch"
                                             else "129th DPMI request"),
                      "terminal_cleanup": "kernel resource cleanup marker observed",
                      "post_fault_context1_relaunch": True,
                      "progress_after_relaunch": progress1_value,
                      "serial_sha256": hashlib.sha256(run.serial.read_bytes()).hexdigest()}
            (EVIDENCE / f"{label}.validation.json").write_text(json.dumps(result, indent=2) + "\n")
            run.log("post_fault_relaunch_acceptance", "PASS", result)
            return 0
        run.log("waiting_for_concurrent_progress", "STARTED", {"timeout_seconds": 45})
        text = run.wait(
            "concurrent_progress",
            lambda t: max((int(v, 16) for v in re.findall(
                r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|([0-9a-f]+)", t)), default=0) > 0
            and max((int(v, 16) for v in re.findall(
                r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-0\|([0-9a-f]+)", t)), default=0) > 0
            and max((int(v, 16) for v in re.findall(
                r"GUI22\|DESKTOP\|INVOLUNTARY-SWITCHES\|([0-9a-f]+)", t)), default=0) >= 40,
            45,
        )
        screenshot = EVIDENCE / f"{label}-concurrent.ppm"
        run.qmp("human-monitor-command", {"command-line": f"screendump {qemu_path_arg(screenshot)}"})
        run.log("concurrent_framebuffer", "PASS", {"path": screenshot.name, "bytes": screenshot.stat().st_size})
        launches = re.findall(r"GUI22\|DESKTOP\|DYNAMIC-LAUNCH\|CONTEXT\|([0-9a-f]+)", text)
        progress = [int(v, 16) for v in re.findall(r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|([0-9a-f]+)", text)]
        result = {"dynamic_launch_contexts": launches,
                  "context1_progress_max": max(progress, default=0),
                  "serial_sha256": __import__("hashlib").sha256(run.serial.read_bytes()).hexdigest()}
        run.log("two_context_launch_observation", "PASS" if len(launches) >= 2 and result["context1_progress_max"] > 0 else "FAIL", result)
        (EVIDENCE / f"{label}.smoke.validation.json").write_text(json.dumps(result, indent=2) + "\n")
        if len(launches) < 2 or not result["context1_progress_max"]:
            return 1

        run.sample_host_memory()
        # Open the Text Editor while both protected DOS contexts are active,
        # focus its client area, and require the guest keyboard IRQ and routed
        # key event to reach the expected application before continuing.
        desktop_text = run.text()
        height = int(re.findall(r"GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)", desktop_text)[-1], 16)
        menu_count = desktop_text.count("GUI|START_MENU|OPEN|PASS")
        run.click(54, height - 20, "keyboard_editor_start")
        menu = run.wait("keyboard_editor_menu", lambda t: t.count("GUI|START_MENU|OPEN|PASS") > menu_count, 5)
        opened_before_editor = menu.count("GUI|APP|OPENED|")
        menu_y = height - 40 - (12 * 30 + 14)
        run.click(112, menu_y + 26 + 2 * 30, "keyboard_editor_item")
        editor_text = run.wait("keyboard_editor_open", lambda t: t.count("GUI|APP|OPENED|") > opened_before_editor, 5)
        editor_window = None
        current_window = None
        current_app = None
        for line in editor_text.splitlines():
            m = re.fullmatch(r"GUI\|APP\|IDENTITY\|WINDOW\|([0-9a-f]{16})", line)
            if m: current_window = int(m.group(1), 16)
            m = re.fullmatch(r"GUI\|APP\|IDENTITY\|APPLICATION\|([0-9a-f]+)", line)
            if m:
                current_app = int(m.group(1), 16)
                if current_app == 4: editor_window = current_window
        if editor_window is None:
            raise RuntimeError("keyboard acceptance could not identify the Text Editor window")
        bounds = run.window_bounds().get(editor_window)
        if bounds is None: raise RuntimeError("keyboard acceptance could not read Text Editor bounds")
        ex, ey, ew, _ = bounds
        run.click(ex + min(70, ew // 3), ey + 80, "keyboard_editor_focus")
        key_count = run.text().count("GUI22|DESKTOP|KEYBOARD-ROUTE|APPLICATION|")
        run.send_key("a", "keyboard_editor_key_a")
        routed = re.findall(r"GUI22\|DESKTOP\|KEYBOARD-ROUTE\|APPLICATION\|([0-9a-f]+)", run.text())
        if len(routed) <= key_count or int(routed[-1], 16) != 4:
            raise RuntimeError(f"keyboard key did not route to focused Text Editor (routes={routed[-3:]})")
        if "GUI|IRQ|KEYBOARD|DELIVERED|PASS" not in run.text():
            raise RuntimeError("keyboard input was decoded without a guest-observed hardware keyboard IRQ")
        editor_bounds = run.window_bounds()[editor_window]
        ex, ey, ew, _ = editor_bounds
        run.click(ex + ew - 17, ey + 15, "keyboard_editor_close")
        run.wait("keyboard_editor_closed", lambda t: t.count("GUI|WINDOW|CLOSED|") > 0, 5)
        keyboard = {
            "keyboard_irq_delivered": "GUI|IRQ|KEYBOARD|DELIVERED|PASS" in run.text(),
            "keyboard_event_decoded": "GUI|INPUT|KEY_EVENT|HANDLED|PASS" in run.text(),
            "focused_application_id": int(routed[-1], 16), "editor_window": editor_window}
        run.log("keyboard_responsive_during_protected_execution", "PASS", keyboard)

        text = run.text()
        menu_count = text.count("GUI|START_MENU|OPEN|PASS")
        run.click(54, int(re.findall(r"GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)", text)[-1], 16) - 20,
                  "third_context_start")
        menu = run.wait("third_context_menu", lambda t: t.count("GUI|START_MENU|OPEN|PASS") > menu_count, 5)
        height = int(re.findall(r"GUI\|DISPLAY\|HEIGHT\|([0-9a-f]+)", menu)[-1], 16)
        opened = menu.count("GUI|APP|OPENED|")
        rejected = menu.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|THIRD-CONTEXT-REJECTED|PASS")
        menu_y = height - 40 - (12 * 30 + 14)
        run.click(112, menu_y + 26 + 11 * 30, "third_context_item")
        run.wait("third_context_rejected", lambda t:
                 t.count("GUI|APP|OPENED|") > opened
                 and t.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|THIRD-CONTEXT-REJECTED|PASS") > rejected, 8)

        values0 = [int(v, 16) for v in re.findall(
            r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-0\|([0-9a-f]+)", run.text())]
        before0 = max(values0, default=0)
        count0 = len(values0)
        for cycle in range(1, 21):
            text = run.close_context(1, f"context1_cycle_{cycle:02d}")
            run.log(f"cycle_{cycle:02d}_cleanup", "PASS", {
                "owner_zero_count": text.count("GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|0000000000000000"),
                "context1_terminated": text.count("GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000001"),
            })
            run.sample_host_memory()
            if cycle == 1:
                run.wait("context0_survives_context1_termination", lambda t:
                         len(re.findall(r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-0\|[0-9a-f]+", t)) > count0
                         and max((int(v, 16) for v in re.findall(
                             r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-0\|([0-9a-f]+)", t)), default=0) > before0, 10)
            if cycle == 20:
                break
            before_launch = text.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS")
            run.open_dos(11, f"context1_cycle_{cycle + 1:02d}_relaunch")
            run.wait(f"context1_cycle_{cycle + 1:02d}_slot_reused", lambda t, n=before_launch:
                     t.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS") > n, 10)
            progress_count = run.text().count("GUI22|DESKTOP|PROGRESS|CONTEXT-1|")
            run.wait(f"context1_cycle_{cycle + 1:02d}_progress", lambda t, n=progress_count:
                     len(re.findall(r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|[0-9a-f]+", t)) > n
                     and int(re.findall(r"GUI22\|DESKTOP\|PROGRESS\|CONTEXT-1\|([0-9a-f]+)", t)[-1], 16) > 0, 20)

        text = run.text()
        if text.count("GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000001") != 20:
            raise RuntimeError("expected exactly twenty protected context-1 terminations")
        if text.count("GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|0000000000000000") < 20:
            raise RuntimeError("context-1 owner frame count did not return to zero twenty times")
        if text.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS") != 19:
            raise RuntimeError("expected nineteen clean fixed-slot reuse launches")
        context0_terminations = text.count("GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000000")
        run.close_context(0, "surviving_context0")
        text = run.wait("desktop_runtime_quiescent", lambda t:
                        "GUI22|DESKTOP|RUNTIME-QUIESCENT|PASS" in t, 10)
        irq_values = [int(v, 16) for v in re.findall(r"GUI22\|DESKTOP\|TIMER-IRQ-COUNT\|([0-9a-f]+)", text)]
        timer_before = max(irq_values, default=0)
        time.sleep(0.5)
        final_text = run.text()
        final_irq_values = [int(v, 16) for v in re.findall(r"GUI22\|DESKTOP\|TIMER-IRQ-COUNT\|([0-9a-f]+)", final_text)]
        if max(final_irq_values, default=0) != timer_before:
            raise RuntimeError("GUI-22 timer continued after the last protected desktop context terminated")
        hw_status = re.findall(r"GUI22\|TIMER\|PIT-STATUS\|([0-9a-f]+)", final_text)
        hw_count = re.findall(r"GUI22\|TIMER\|PIT-COUNT\|([0-9a-f]+)", final_text)
        irq0_masks = re.findall(r"GUI22\|TIMER\|PIC-IMR\|MASTER\|([0-9a-f]+)", final_text)
        irq0_isr = re.findall(r"GUI22\|TIMER\|PIC-ISR\|MASTER\|([0-9a-f]+)", final_text)
        if not hw_status or not hw_count or not irq0_masks or not irq0_isr:
            raise RuntimeError("missing independent PIT/PIC hardware quiescence diagnostics")
        pit_status, pit_count = int(hw_status[-1], 16), int(hw_count[-1], 16)
        if pit_status & 0x80 == 0 or pit_status & 0x40 != 0 or ((pit_status >> 1) & 7) != 0:
            raise RuntimeError(f"PIT channel 0 did not reach terminal mode-0 output: status={pit_status:#x}, count={pit_count:#x}")
        imr, isr = int(irq0_masks[-1], 16), int(irq0_isr[-1], 16)
        if imr & 1 == 0 or isr & 1:
            raise RuntimeError(f"IRQ0 not masked/idle after protected runtime: IMR={imr:#x}, ISR={isr:#x}")
        pic = run.qmp("human-monitor-command", {"command-line": "info pic"})
        pic_text = str(pic.get("return", ""))
        pic_master = re.search(r"pic0:\s+irr=([0-9a-f]+)\s+imr=([0-9a-f]+)\s+isr=([0-9a-f]+)", pic_text, re.IGNORECASE)
        if pic_master is None or not re.search(r"pic0:.*irq_base=(?:0x)?50", pic_text, re.IGNORECASE) \
                or not re.search(r"pic1:.*irq_base=(?:0x)?58", pic_text, re.IGNORECASE):
            raise RuntimeError(f"QEMU info pic did not retain 0x50/0x58 PIC routes and expose PIC state: {pic_text!r}")
        qmp_irr, qmp_imr, qmp_isr = (int(value, 16) for value in pic_master.groups())
        serial_irr = re.findall(r"GUI22\|TIMER\|PIC-IRR\|MASTER\|([0-9a-f]+)", final_text)
        if not serial_irr or qmp_irr != int(serial_irr[-1], 16) or qmp_imr != imr or qmp_isr != isr:
            raise RuntimeError("PIC IRR/IMR/ISR changed across quiet interval or disagreed with guest sample")
        run.log("hardware_timer_quiescence_verified", "PASS", {
            "quiet_interval_seconds": 0.5, "pit_status": pit_status, "pit_count": pit_count,
            "pic_master_irr": qmp_irr, "pic_master_imr": qmp_imr,
            "pic_master_isr": qmp_isr, "qemu_info_pic": pic})
        windows_opened = final_text.count("GUI|APP|OPENED|")
        windows_closed = final_text.count("GUI|WINDOW|CLOSED|")
        if windows_opened != windows_closed:
            raise RuntimeError(f"desktop window lifecycle did not return to baseline: opened={windows_opened}, closed={windows_closed}")
        mouse_pointer_events = final_text.count("GUI|INPUT|POINTER_EVENT|HANDLED|PASS")
        if mouse_pointer_events < 20 or "GUI|INPUT|MOUSE|PASS" not in final_text:
            raise RuntimeError(f"mouse IRQ/decoder responsiveness evidence incomplete: events={mouse_pointer_events}")
        report = {"result": "PASS", "profile": "desktop", "tested_source_sha": run.build_metadata["source_sha"],
                  "concurrent_progress": result["context1_progress_max"] > 0,
                  "context1_terminations": final_text.count("GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000001"),
                  "context1_slot_reuse_launches": final_text.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS"),
                  "owner_frame_zero_observations": final_text.count("GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|0000000000000000"),
                  "windows_opened": windows_opened, "windows_closed": windows_closed,
                  "keyboard": keyboard,
                  "mouse": {"input_marker": "GUI|INPUT|MOUSE|PASS" in final_text,
                            "pointer_events_handled": mouse_pointer_events,
                            "irq_bytes": max([int(v, 16) for v in re.findall(
                                r"GUI22\|DESKTOP\|MOUSE-IRQ-BYTES\|([0-9a-f]+)", final_text)] or [0]),
                            "queue_dropped": max([int(v, 16) for v in re.findall(
                                r"GUI22\|DESKTOP\|INPUT-QUEUE-DROPPED\|([0-9a-f]+)", final_text)] or [0])},
                  "runtime_quiescent": True, "serial_timer_count_unchanged_after_quiescence": True,
                  "boot_image": {"path": run.image.name, "sha256": run.image_sha256,
                                 "bytes": run.image.stat().st_size},
                  "fixture": {"path": run.fixture.name, "sha256": run.fixture_sha256,
                              "bytes": run.fixture.stat().st_size},
                  "hardware_timer_quiescence": {"pit_status": pit_status, "pit_count": pit_count,
                                                 "pic_master_irr": qmp_irr, "pic_master_imr": imr,
                                                 "pic_master_isr": isr,
                                                 "quiet_interval_seconds": 0.5},
                  "qemu_host_memory": run.memory_peak,
                  "guest_static_memory_bytes": {
                      label: int(value, 16) for label, value in re.findall(
                          r"GUI(?:22)?\|(?:MEMORY|DOS)\|([A-Z0-9_]+)\|([0-9a-f]+)", final_text)},
                  "serial_sha256": hashlib.sha256(run.serial.read_bytes()).hexdigest()}
        if args.phase == "state-test":
            from gui22_state_observations import validate_state_test_observations
            state_report = validate_state_test_observations(final_text)
            report["cpu_state_observations"] = state_report
        (EVIDENCE / f"{label}.validation.json").write_text(json.dumps(report, indent=2) + "\n")
        run.log("twenty_cycle_desktop_acceptance", "PASS", report)
        return 0
    except Exception as error:
        run.log("run_failure", "FAIL", {"error": repr(error), "serial_tail": run.text()[-2000:]})
        raise
    finally:
        run.finish()


if __name__ == "__main__":
    raise SystemExit(main())
