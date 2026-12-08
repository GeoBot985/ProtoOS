#!/usr/bin/env python3
"""Build and validate source-attributed M-03 QEMU scenarios."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import time
from datetime import datetime, timezone
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, verify_qemu_version


ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m03"))
ARTIFACTS = CACHE / "artifacts"
EVIDENCE = Path(os.environ.get("M03_EVIDENCE_DIR", CACHE / "m03-evidence"))
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")
MODES = ("standard", "idle", "fault")
SUCCESS_EXIT = 33
HEX_METRICS = (
    "M03|SCHED|TICKS|", "M03|SCHED|DISPATCHES_A|", "M03|SCHED|DISPATCHES_B|",
    "M03|SCHED|PREEMPTIONS|", "M03|SCHED|PREEMPTIONS_A|", "M03|SCHED|PREEMPTIONS_B|",
    "M03|SCHED|SERVICE_A|", "M03|SCHED|SERVICE_B|", "M03|SCHED|WAIT_A|", "M03|SCHED|WAIT_B|",
    "M03|SCHED|MAX_WAIT_A|", "M03|SCHED|MAX_WAIT_B|", "M03|SCHED|YIELDS|",
    "M03|SCHED|CONTEXT_SWITCHES|", "M03|EVENT|BLOCKS|", "M03|EVENT|WAKES|",
    "M03|TIMER|IRQ_COUNT|", "M03|TIMER|EOI_COUNT|", "M03|TIMER|SPURIOUS_COUNT|", "M03|TIMER|ARM_COUNT|",
    "M03|TIMER|DIVISOR|", "M03|TIMER|NOMINAL_HZ|", "M03|TIMER|TSC_DELTA_MIN|",
    "M03|TIMER|TSC_DELTA_MAX|", "M03|IDLE|ENTRIES|", "M03|IDLE|EXITS|",
    "M03|MEMORY|PEAK_LEASES|", "M03|RESOURCE|TASK_RECORD_BYTES|",
    "M03|RESOURCE|KERNEL_STACK_BYTES|", "M03|RESOURCE|XSTATE_BYTES|",
    "M03|RESOURCE|TRAP_FRAME_BYTES|", "M03|RESOURCE|TASK_COUNT|",
)
UNIQUE_MARKERS = (
    "M02|BOOT|PASS", "M03|START", "M03|STACK|GUARDS|PASS",
    "M03|MEMORY|STALE_LEASE_REJECTED|PASS", "M03|MEMORY|REVOKE_RELEASE_ZERO_REUSE|PASS", "M03|BOOT|PASS",
    "M01|BOOT|PASS",
)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def repository_head() -> str:
    try:
        return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT.parent, text=True,
                                       stderr=subprocess.DEVNULL).strip()
    except (OSError, subprocess.CalledProcessError):
        # A Windows-linked worktree stores an absolute Windows .git pointer;
        # Linux Git cannot follow it, but git.exe can resolve it by Windows path.
        git_exe = shutil.which("git.exe")
        if not git_exe or sys.platform == "win32":
            raise
        windows_root = subprocess.check_output(["wslpath", "-w", str(ROOT.parent)], text=True).strip()
        return subprocess.check_output([git_exe, "-C", windows_root, "rev-parse", "HEAD"], text=True).strip()


def metric(text: str, prefix: str) -> int:
    matches = re.findall(rf"^{re.escape(prefix)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE)
    if len(matches) != 1:
        raise ValueError(f"metric must occur exactly once: {prefix} (found {len(matches)})")
    return int(matches[0], 16)


def marker(text: str, value: str) -> int:
    positions = [m.start() for m in re.finditer(rf"^{re.escape(value)}\r?$", text, re.MULTILINE)]
    if len(positions) != 1:
        raise ValueError(f"marker must occur exactly once: {value} (found {len(positions)})")
    return positions[0]


def marker_positions(text: str, value: str) -> list[int]:
    return [m.start() for m in re.finditer(rf"^{re.escape(value)}\r?$", text, re.MULTILINE)]


def has_marker_between(text: str, value: str, start: int, end: int) -> bool:
    return any(start < position < end for position in marker_positions(text, value))


def event_task_marker(text: str, name: str, expected_task: int) -> int:
    matches = list(re.finditer(rf"^M03\|EVENT\|{re.escape(name)}\|([0-9a-f]{{16}})\r?$", text, re.MULTILINE))
    if len(matches) != 1:
        raise ValueError(f"event marker must occur exactly once: {name} (found {len(matches)})")
    if int(matches[0].group(1), 16) != expected_task:
        raise ValueError(f"wrong event task identity: {name}")
    return matches[0].start()


def validate(serial: str, mode: str, exit_code: int | None, timed_out: bool,
             source_sha: str, expected_sha: str, actual_sha: str) -> dict:
    reasons: list[str] = []
    if mode not in MODES:
        reasons.append("invalid-mode")
    if not re.fullmatch(r"[0-9a-f]{40}", source_sha):
        reasons.append("invalid-source-sha")
    elif source_sha != SOURCE_SHA:
        reasons.append("source-sha-mismatch")
    if expected_sha != actual_sha:
        reasons.append("image-sha-mismatch")
    if timed_out:
        reasons.append("qemu-timeout")
    if exit_code != SUCCESS_EXIT:
        reasons.append(f"wrong-qemu-exit:{exit_code}")
    for value in UNIQUE_MARKERS:
        try:
            marker(serial, value)
        except ValueError as error:
            reasons.append(str(error))
    for who in ("A", "B"):
        terminals = [m.start() for m in re.finditer(rf"^M03\|TASK\|{who}\|(FINISH\|PASS|TERMINATED\|FAULT)\r?$", serial, re.MULTILINE)]
        if len(terminals) != 1:
            reasons.append(f"task-terminal-count:{who}")
        elif any(m.start() > terminals[0] for m in re.finditer(rf"^M03\|RESUME\|{who}\r?$", serial, re.MULTILINE)):
            reasons.append(f"terminated-task-resumed:{who}")
    for prefix in HEX_METRICS:
        try:
            metric(serial, prefix)
        except ValueError as error:
            reasons.append(str(error))
    if "|FAIL|" in serial or "|PANIC|" in serial or "M01|EXCEPTION|FAIL|" in serial:
        reasons.append("guest-reported-failure")
    expected_mode = f"M03|MODE|{mode.upper()}"
    if serial.count(expected_mode) != 1:
        reasons.append("wrong-or-duplicate-mode")
    for other in set(MODES) - {mode}:
        if f"M03|MODE|{other.upper()}" in serial:
            reasons.append("multiple-mode-markers")
    try:
        irq_count = metric(serial, "M03|TIMER|IRQ_COUNT|")
        eoi_count = metric(serial, "M03|TIMER|EOI_COUNT|")
        if irq_count < 1 or irq_count != eoi_count:
            reasons.append("timer-eoi-accounting")
        if metric(serial, "M03|TIMER|SPURIOUS_COUNT|") != 0:
            reasons.append("unexpected-spurious-timer")
        if serial.count("M03|TIMER|EOI|MASTER_PIC|PASS") != irq_count:
            reasons.append("timer-eoi-marker-count")
        if metric(serial, "M03|TIMER|ARM_COUNT|") < irq_count:
            reasons.append("timer-arm-count")
        if metric(serial, "M03|TIMER|DIVISOR|") != 11931 or metric(serial, "M03|TIMER|NOMINAL_HZ|") != 100:
            reasons.append("timer-programming-mismatch")
        schedule_ticks = metric(serial, "M03|SCHED|TICKS|")
        idle_exits = metric(serial, "M03|IDLE|EXITS|")
        if (schedule_ticks + idle_exits if mode == "idle" else schedule_ticks) != irq_count:
            reasons.append("tick-irq-mismatch")
        if metric(serial, "M03|MEMORY|PEAK_LEASES|") != 2:
            reasons.append("unexpected-peak-test-leases")
        if metric(serial, "M03|RESOURCE|TASK_COUNT|") != 2:
            reasons.append("unexpected-task-count")
        roots = [metric(serial, f"M03|TASK|{who}|CR3|") for who in ("A", "B")]
        stacks = [metric(serial, f"M03|TASK|{who}|KERNEL_STACK|") for who in ("A", "B")]
        if len(set(roots)) != 2 or len(set(stacks)) != 2:
            reasons.append("task-address-space-or-stack-alias")
        released = re.findall(r"^M03\|CLEANUP\|[AB]\|RELEASED_PFN\|[0-9a-f]{16}\r?$", serial, re.MULTILINE)
        if len(released) != 2:
            reasons.append("task-cleanup-count")
    except ValueError as error:
        reasons.append(str(error))

    if mode == "standard":
        required = (
            "M03|TASK|A|START", "M03|TASK|B|START", "M03|CPU|A|NONCOOP_DONE",
            "M03|CPU|B|NONCOOP_DONE",
            "M03|EVENT|BLOCKED_ZERO_SERVICE|PASS", "M03|STATE|A|GPR|PASS",
            "M03|STATE|B|GPR|PASS", "M03|STATE|A|GPR_X87_XMM_MXCSR|PASS",
            "M03|STATE|B|GPR_X87_XMM_MXCSR|PASS", "M03|TASK|A|FINISH|PASS",
            "M03|TASK|B|FINISH|PASS", "M03|SCENARIO|STANDARD|PASS",
        )
        for value in required:
            if serial.count(value) != 1:
                reasons.append(f"missing-or-duplicate:{value}")
        for value in ("M03|PREEMPT|A_TO_B", "M03|PREEMPT|B_TO_A"):
            if serial.count(value) < 1:
                reasons.append(f"missing:{value}")
        try:
            a_start = marker(serial, "M03|TASK|A|START")
            b_start = marker(serial, "M03|TASK|B|START")
            b_done = marker(serial, "M03|CPU|B|NONCOOP_DONE")
            a_done = marker(serial, "M03|CPU|A|NONCOOP_DONE")
            blocked_zero = marker(serial, "M03|EVENT|BLOCKED_ZERO_SERVICE|PASS")
            b_finish = marker(serial, "M03|TASK|B|FINISH|PASS")
            a_finish = marker(serial, "M03|TASK|A|FINISH|PASS")
            # IRQ0 may preempt the first CPL3 task before its first test-trap
            # emits TASK|A|START. That marker means the guest reached its test
            # trap, not that CPL3 execution began. Require each task to be
            # preempted after its own start and before completion instead of
            # ordering the first preemption against these later debug markers.
            if not has_marker_between(serial, "M03|PREEMPT|A_TO_B", a_start, a_done):
                reasons.append("task-a-not-preempted-after-start")
            if not has_marker_between(serial, "M03|PREEMPT|B_TO_A", b_start, b_done):
                reasons.append("task-b-not-preempted-after-start")
            block_task = event_task_marker(serial, "BLOCK_TASK", 1)
            wake_task = event_task_marker(serial, "WAKE_TASK", 1)
            signal_generation = marker(serial, "M03|EVENT|SIGNAL_GENERATION|0000000000000001")
            order = [b_done, block_task, a_done, signal_generation, blocked_zero, wake_task, b_finish, a_finish]
            if order != sorted(order):
                reasons.append("noncooperative-or-event-order")
            if serial.count("M03|PREEMPT|A_TO_B") < 1 or serial.count("M03|PREEMPT|B_TO_A") < 1:
                reasons.append("timer-preemption-directions-missing")
            if metric(serial, "M03|SCHED|PREEMPTIONS_A|") < 1 or metric(serial, "M03|SCHED|PREEMPTIONS_B|") < 1:
                reasons.append("task-not-individually-preempted")
            if metric(serial, "M03|EVENT|BLOCKS|") != 1 or metric(serial, "M03|EVENT|WAKES|") != 1:
                reasons.append("event-block-wake-count")
            if max(metric(serial, "M03|SCHED|MAX_WAIT_A|"), metric(serial, "M03|SCHED|MAX_WAIT_B|")) > 1:
                reasons.append("runnable-wait-bound-exceeded")
        except ValueError as error:
            reasons.append(str(error))
    elif mode == "idle":
        required = ("M03|IDLE|DEADLINE|PENDING", "M03|IDLE|ENTRY|NO_READY_TASK",
                    "M03|TIMER|IRQ0|IDLE_WAKE", "M03|IDLE|EXIT|IRQ0|PASS", "M03|EVENT|B|READY|IDLE_WAKE",
                    "M03|EVENT|BLOCKED_ZERO_SERVICE|PASS", "M03|TASK|B|FINISH|PASS",
                    "M03|IDLE|SEPARATE_SCENARIO|PASS")
        for value in required:
            if serial.count(value) != 1:
                reasons.append(f"missing-or-duplicate:{value}")
        try:
            order = [marker(serial, value) for value in (
                "M03|IDLE|ENTRY|NO_READY_TASK", "M03|TIMER|IRQ0|IDLE_WAKE",
                "M03|IDLE|EXIT|IRQ0|PASS", "M03|EVENT|B|READY|IDLE_WAKE",
                "M03|TASK|B|FINISH|PASS")]
            if order != sorted(order):
                reasons.append("idle-wakeup-order")
            if metric(serial, "M03|IDLE|ENTRIES|") != 1 or metric(serial, "M03|IDLE|EXITS|") != 1:
                reasons.append("idle-entry-exit-count")
            if metric(serial, "M03|EVENT|BLOCKS|") != 1 or metric(serial, "M03|EVENT|WAKES|") != 1:
                reasons.append("idle-event-count")
        except ValueError as error:
            reasons.append(str(error))
    elif mode == "fault":
        required = ("M03|FAULT|ARMED|B", "M03|FAULT|B|CONTAINED|PASS",
                    "M03|TASK|B|TERMINATED|FAULT", "M03|FAULT|PEER_A_CONTINUED|PASS",
                    "M03|TASK|A|FINISH|PASS", "M03|SCENARIO|FAULT|PASS")
        for value in required:
            if serial.count(value) != 1:
                reasons.append(f"missing-or-duplicate:{value}")
        try:
            vector = metric(serial, "M03|FAULT|VECTOR|")
            cpl = metric(serial, "M03|FAULT|CPL|")
            address = metric(serial, "M03|FAULT|CR2|")
            error = metric(serial, "M03|FAULT|ERROR|")
            supervisor = metric(serial, "M01|USER|SUPERVISOR_FRAME|")
            if (vector, cpl, address, error) != (14, 3, supervisor, 7):
                reasons.append("fault-provenance")
            order = [marker(serial, value) for value in (
                "M03|FAULT|B|CONTAINED|PASS", "M03|TASK|B|TERMINATED|FAULT",
                "M03|TASK|A|FINISH|PASS", "M03|FAULT|PEER_A_CONTINUED|PASS")]
            if order != sorted(order):
                reasons.append("fault-peer-continuation-order")
        except ValueError as error:
            reasons.append(str(error))
    return {"pass": not reasons, "reasons": reasons}


def qemu_command(image: Path, serial_path: Path) -> list[str]:
    return ["qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single",
            "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none",
            "-monitor", "none", "-serial", f"file:{serial_path}", "-nic", "none", "-no-reboot",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive", f"format=raw,file={image},if=ide"]


def negative_controls(serial: str, mode: str, image_sha: str) -> list[dict]:
    controls = []
    cases = [("missing-completion", serial.replace("M03|BOOT|PASS", "M03|BOOT|MISSING", 1)),
             ("wrong-exit-status", serial), ("mismatched-image", serial)]
    for name, candidate in cases:
        result = validate(candidate, mode, 0 if name == "wrong-exit-status" else SUCCESS_EXIT,
                          False, SOURCE_SHA, image_sha if name != "mismatched-image" else "0" * 64,
                          image_sha)
        if result["pass"]:
            raise RuntimeError(f"negative control was accepted: {name}")
        controls.append({"case": name, "rejected": True, "reasons": result["reasons"]})
    result = validate(serial, mode, SUCCESS_EXIT, False, "0" * 40, image_sha, image_sha)
    if result["pass"]:
        raise RuntimeError("incorrect source revision was accepted")
    controls.append({"case": "wrong-source-revision", "rejected": True, "reasons": result["reasons"]})
    if mode == "standard":
        candidate = serial.replace("M03|TIMER|EOI|MASTER_PIC|PASS", "M03|TIMER|EOI|MASTER_PIC|MISSING", 1)
        result = validate(candidate, mode, SUCCESS_EXIT, False, SOURCE_SHA, image_sha, image_sha)
        if result["pass"]:
            raise RuntimeError("missing timer EOI marker was accepted")
        controls.append({"case": "missing-timer-eoi", "rejected": True, "reasons": result["reasons"]})
        def replace_after_start(value: str, start: str, target: str) -> str:
            lines = value.splitlines(keepends=True)
            started = False
            for index, line in enumerate(lines):
                if line.rstrip("\r\n") == start:
                    started = True
                elif started and line.rstrip("\r\n") == target:
                    lines[index] = line.replace(target, "M03|PREEMPT|MISSING")
            return "".join(lines)

        mutations = [
            ("missing-post-start-a-preemption", replace_after_start(
                serial, "M03|TASK|A|START", "M03|PREEMPT|A_TO_B")),
            ("missing-post-start-b-preemption", replace_after_start(
                serial, "M03|TASK|B|START", "M03|PREEMPT|B_TO_A")),
            ("unfair-runnable-wait", re.sub(r"^M03\|SCHED\|MAX_WAIT_A\|[0-9a-f]{16}$",
                                               "M03|SCHED|MAX_WAIT_A|0000000000000002", serial, count=1,
                                               flags=re.MULTILINE)),
            ("missing-zero-blocked-service", serial.replace(
                "M03|EVENT|BLOCKED_ZERO_SERVICE|PASS", "M03|EVENT|BLOCKED_ZERO_SERVICE|MISSING", 1)),
            ("missing-event-block", re.sub(r"^M03\|EVENT\|BLOCK_TASK\|[0-9a-f]{16}\r?\n?", "", serial,
                                            count=1, flags=re.MULTILINE)),
            ("missing-event-wakeup", re.sub(r"^M03\|EVENT\|WAKE_TASK\|[0-9a-f]{16}\r?\n?", "", serial,
                                             count=1, flags=re.MULTILINE)),
            ("missing-task-termination", serial.replace("M03|TASK|B|FINISH|PASS", "M03|TASK|B|FINISH|MISSING", 1)),
        ]
        for name, candidate in mutations:
            result = validate(candidate, mode, SUCCESS_EXIT, False, SOURCE_SHA, image_sha, image_sha)
            if result["pass"]:
                raise RuntimeError(f"negative control was accepted: {name}")
            controls.append({"case": name, "rejected": True, "reasons": result["reasons"]})
    return controls


def write_evidence(output: Path, result: str, records: list[dict], qemu_version: str,
                   runs_per_mode: int, timeout_seconds: float) -> None:
    document = {
        "schema": "protoos-m03-qemu-evidence-v1",
        "source_sha": SOURCE_SHA,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "environment": platform.platform(),
        "rustc": subprocess.check_output(["rustc", "--version", "--verbose"], text=True),
        "cargo": subprocess.check_output(["cargo", "--version"], text=True).strip(),
        "qemu_version": qemu_version,
        "execution_environment": "native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "guest": {"machine": "pc-i440fx-8.2", "cpu": "qemu64", "acceleration": "tcg,thread=single",
                  "cpus": 1, "memory": "256M", "timeout_seconds": timeout_seconds},
        "runs_per_mode": runs_per_mode,
        "result": result,
        "complete": result == "PASS",
        "runs": records,
    }
    output.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs-per-mode", type=int, default=3)
    parser.add_argument("--timeout", type=float, default=20.0)
    args = parser.parse_args()
    if args.runs_per_mode != 3:
        raise SystemExit("M-03 acceptance requires exactly three cold boots per mode")
    if args.timeout <= 0 or args.timeout > 60:
        raise SystemExit("QEMU timeout must be greater than 0 and no more than 60 seconds")
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the exact 40-character source commit SHA")
    actual_head = repository_head()
    if actual_head != SOURCE_SHA:
        raise SystemExit(f"source SHA mismatch: git HEAD={actual_head}, configured={SOURCE_SHA}")
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    qemu_version = verify_qemu_version()
    records = []
    output = EVIDENCE / "m03-qemu-evidence.json"
    for mode in MODES:
        build_log = EVIDENCE / f"{mode}-build.log"
        env = os.environ.copy()
        env["M01_CACHE_DIR"] = str(CACHE)
        command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", f"m03-{mode}"]
        build = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        build_log.write_bytes(build.stdout)
        if build.returncode != 0:
            raise RuntimeError(f"build failed for {mode}; see {build_log}\n{build.stdout.decode(errors='replace')[-4000:]}")
        image = ARTIFACTS / "m01-bios.img"
        if not image.is_file() or image.stat().st_size == 0:
            raise RuntimeError(f"missing or empty image for {mode}")
        image_sha = sha256(image)
        metadata_path = ARTIFACTS / "build-result.json"
        metadata = json.loads(metadata_path.read_text(encoding="utf-8"))
        if (metadata.get("schema") != "protoos-m03-build-v1"
                or metadata.get("mode") != f"m03-{mode}"
                or metadata.get("source_sha") != SOURCE_SHA
                or metadata.get("artifact_sha256") != image_sha
                or metadata.get("artifact_bytes") != image.stat().st_size):
            raise RuntimeError(f"build metadata does not match {mode} image or source")
        for index in range(1, args.runs_per_mode + 1):
            stem = f"{mode}-run-{index}"
            serial_path = EVIDENCE / f"{stem}.serial.log"
            stdout_path = EVIDENCE / f"{stem}.qemu-stdout.log"
            stderr_path = EVIDENCE / f"{stem}.qemu-stderr.log"
            serial_path.unlink(missing_ok=True)
            command = qemu_command(image, serial_path)
            started = time.perf_counter_ns()
            timed_out = False
            try:
                proc = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                      timeout=args.timeout)
                exit_code = proc.returncode
                stdout, stderr = proc.stdout, proc.stderr
            except subprocess.TimeoutExpired as error:
                timed_out, exit_code = True, None
                stdout = error.stdout if isinstance(error.stdout, bytes) else b""
                stderr = error.stderr if isinstance(error.stderr, bytes) else b""
            stdout_path.write_bytes(stdout)
            stderr_path.write_bytes(stderr)
            serial = serial_path.read_text(errors="replace") if serial_path.exists() else ""
            result = validate(serial, mode, exit_code, timed_out, SOURCE_SHA, image_sha, sha256(image))
            controls = negative_controls(serial, mode, image_sha) if index == 1 and result["pass"] else []
            records.append({"run": stem, "mode": mode, "source_sha": SOURCE_SHA,
                            "image_sha256": image_sha, "image_bytes": image.stat().st_size,
                            "qemu_version": qemu_version, "command": command, "exit_code": exit_code,
                            "expected_exit_code": SUCCESS_EXIT, "timed_out": timed_out,
                            "serial_file": serial_path.name, "serial_sha256": sha256(serial_path),
                            "stdout_file": stdout_path.name, "stdout_sha256": sha256(stdout_path),
                            "stderr_file": stderr_path.name, "stderr_sha256": sha256(stderr_path),
                            "elapsed_ns": time.perf_counter_ns() - started,
                            "validation": result, "negative_controls": controls})
            write_evidence(output, "FAIL" if not result["pass"] else "IN_PROGRESS", records,
                           qemu_version, args.runs_per_mode, args.timeout)
            if not result["pass"]:
                raise RuntimeError(f"{stem} failed: {json.dumps(result, sort_keys=True)}")
            print(f"PASS {stem} image={image_sha} elapsed_ns={records[-1]['elapsed_ns']}", flush=True)
    write_evidence(output, "PASS", records, qemu_version, args.runs_per_mode, args.timeout)
    print(f"PASS all 9 native M-03 boots; evidence={output}")


if __name__ == "__main__":
    main()
