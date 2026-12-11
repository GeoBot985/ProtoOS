#!/usr/bin/env python3
"""Strict, bounded native QEMU acceptance runner for M-04."""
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
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import WINDOWS_NATIVE, verify_qemu_version
import time
from datetime import datetime, timezone

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M04_CACHE_DIR", Path.home() / ".cache/protoos-m04"))
ARTIFACTS = CACHE / "kernel-build/artifacts"
APPS = CACHE / "artifacts/apps"
EVIDENCE = CACHE / "evidence"
IMAGE = ARTIFACTS / "m01-bios.img"
SUCCESS_EXIT = 33
EXPECTED = {"a1": "000000000007a314", "a2": "00059dda7728f218"}

def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()

def exact_once(text: str, marker: str) -> bool:
    return text.count(marker) == 1

def application_lifecycle_order(scenario: str, text: str) -> bool:
    start = text.find("M04|TASK|A|START|CPL3")
    peer = text.find("M04|PEER|B|CONTINUED|PASS")
    preempt = "M04|SCHEDULE|PREEMPT|A_TO_B"
    preempts = [match.start() for match in re.finditer(re.escape(preempt), text)]
    if start < 0 or peer < 0:
        return False
    if scenario in EXPECTED:
        # A timer interrupt can switch to B before A's first user trap writes
        # the START marker. Require A-to-B preemption before B continues, then
        # require both tasks' progress before A returns its accepted result.
        if not any(position < peer for position in preempts):
            return False
        result = text.find(f"M04|APP|RESULT|{EXPECTED[scenario]}")
        exit_status = text.find("M04|APP|EXIT_STATUS|0000000000000000")
        cleanup = text.find("M04|CLEANUP|A|REVOKE_RELEASE|PASS")
        return max(start, peer) < result < exit_status < cleanup
    if scenario == "fault":
        fault = text.find("M04|FAULT|A|VECTOR14|CPL3|SUPERVISOR_READ|PASS")
        terminated = text.find("M04|TASK|A|TERMINATED|FAULT")
        cleanup = text.find("M04|CLEANUP|A|REVOKE_RELEASE|PASS")
        return (
            any(position < peer for position in preempts)
            and max(peer, start) < fault < terminated < cleanup
        )
    return False

def validate(scenario: str, text: str, exit_code: int | None, timed_out: bool, payload_hash: str) -> dict:
    common = ["M04|START", "M04|ELF|VALIDATED|BEFORE_ENTRY"]
    outcome: dict = {"scenario": scenario, "exit_code": exit_code, "timed_out": timed_out}
    if scenario == "invalid":
        required = ["M04|START", "M04|REJECT|BEFORE_FRAME_ACQUIRE|PASS", "M04|REJECT|NO_TASK_A_ENTRY|PASS", "M04|REJECT|ELF_VALIDATION|PASS", "M04|SCENARIO|INVALID|PASS", "M04|BOOT|PASS"]
        ok = all((text.count(item) >= 1 if "|SCHEDULE|" in item else exact_once(text, item)) for item in required)
        ok &= "M04|REJECT|ERROR_CODE|0000000000000003" in text
        ok &= "M04|TASK|A|START|CPL3" not in text and "M04|LOAD|ENTRY|" not in text
        ok &= "M04|CLEANUP|A|REVOKE_RELEASE|PASS" not in text
        outcome["required_markers"] = required
    elif scenario == "fault":
        required = common + ["M04|TASK|A|START|CPL3", "M04|SCHEDULE|PREEMPT|A_TO_B", "M04|PEER|B|CONTINUED|PASS", "M04|FAULT|A|VECTOR14|CPL3|SUPERVISOR_READ|PASS", "M04|TASK|A|TERMINATED|FAULT", "M04|CLEANUP|A|REVOKE_RELEASE|PASS", "M04|SCENARIO|FAULT|PASS", "M03|MEMORY|REVOKE_RELEASE_ZERO_REUSE|PASS", "M04|MEMORY|FINAL_ACCOUNTING|PASS", "M04|BOOT|PASS"]
        ok = all((text.count(item) >= 1 if "|SCHEDULE|" in item else exact_once(text, item)) for item in required)
        fault_fields = {key: re.findall(rf"^M03\|FAULT\|{key}\|([0-9a-f]{{16}})$", text, re.M) for key in ("VECTOR", "CPL", "CR2", "ERROR")}
        supervisor = re.findall(r"^M01\|USER\|SUPERVISOR_FRAME\|([0-9a-f]{16})$", text, re.M)
        expected_fault = {"VECTOR": "000000000000000e", "CPL": "0000000000000003", "CR2": supervisor[0] if len(supervisor) == 1 else "", "ERROR": "0000000000000005"}
        ok &= len(supervisor) == 1 and all(values == [expected_fault[key]] for key, values in fault_fields.items())
        ok &= "M04|APP|RESULT|" not in text and "M04|APP|EXIT_STATUS|" not in text
        outcome["fault_fields"] = fault_fields
        outcome["required_markers"] = required
    else:
        result = EXPECTED[scenario]
        required = common + ["M04|TASK|A|FRAME_VALIDATED|PASS", "M04|TASK|A|START|CPL3", "M04|SCHEDULE|PREEMPT|A_TO_B", "M04|PEER|B|CONTINUED|PASS", f"M04|APP|RESULT|{result}", "M04|APP|EXIT_STATUS|0000000000000000", "M04|CLEANUP|A|REVOKE_RELEASE|PASS", f"M04|APP|ACCEPTED_RESULT|{result}", "M04|SCENARIO|APPLICATION|PASS", "M03|MEMORY|REVOKE_RELEASE_ZERO_REUSE|PASS", "M04|MEMORY|FINAL_ACCOUNTING|PASS", "M04|BOOT|PASS"]
        ok = all((text.count(item) >= 1 if "|SCHEDULE|" in item else exact_once(text, item)) for item in required)
        ok &= "M04|FAULT|A|" not in text
        outcome["required_markers"] = required
        page_vas = re.findall(r"^M04\|MAP\|PAGE_VA\|([0-9a-f]{16})$", text, re.M)
        page_flags = re.findall(r"^M04\|MAP\|PAGE_FLAGS\|([0-9a-f]{16})$", text, re.M)
        image_pages = re.findall(r"^M04\|LOAD\|IMAGE_PAGES\|([0-9a-f]{16})$", text, re.M)
        total_pages = re.findall(r"^M04\|LOAD\|TOTAL_PAGES\|([0-9a-f]{16})$", text, re.M)
        entry = re.findall(r"^M04\|LOAD\|ENTRY\|([0-9a-f]{16})$", text, re.M)
        parsed_vas = [int(value, 16) for value in page_vas]
        parsed_flags = [int(value, 16) for value in page_flags]
        stack_va = 0x00000080011FF000
        mappings_ok = (
            len(parsed_vas) == len(parsed_flags) == len(set(parsed_vas))
            and len(image_pages) == len(total_pages) == len(entry) == 1
            and len(parsed_vas) == int(total_pages[0], 16)
            and len(parsed_vas) == int(image_pages[0], 16) + 1
            and all(0x0000008001000000 <= va < 0x0000008001200000 and va % 4096 == 0 for va in parsed_vas)
            and sum(va == stack_va and flags == 6 for va, flags in zip(parsed_vas, parsed_flags)) == 1
            and all(flags in (4, 5, 6) and flags & 3 != 3 for flags in parsed_flags)
            and any(va <= int(entry[0], 16) < va + 4096 and flags & 1 and not flags & 2 for va, flags in zip(parsed_vas, parsed_flags))
            and text.count("M04|MAP|GUARD|UNMAPPED") == 1
        )
        ok &= mappings_ok
        outcome["mapping_validation"] = {
            "page_vas": page_vas,
            "page_flags": page_flags,
            "image_pages": image_pages,
            "total_pages": total_pages,
            "guard_unmapped": text.count("M04|MAP|GUARD|UNMAPPED") == 1,
            "pass": mappings_ok,
        }
    outcome["no_failure_marker"] = "|FAIL|" not in text and "|PANIC|" not in text
    outcome["no_failure_marker"] &= "M01|BOOT|FAIL" not in text
    outcome["payload_sha256"] = payload_hash
    digest_parts = [re.findall(rf"^M04\|PAYLOAD_SHA256\|{i}\|([0-9a-f]{{16}})$", text, re.M) for i in range(4)]
    observed_hash = "".join(values[0] for values in digest_parts if len(values) == 1)
    outcome["guest_payload_sha256"] = observed_hash
    outcome["payload_hash_matches"] = len(observed_hash) == 64 and observed_hash == payload_hash
    outcome["marker_order"] = True
    if scenario != "invalid":
        unordered_events = ["|SCHEDULE|PREEMPT|"]
        if scenario in EXPECTED or scenario == "fault":
            unordered_events.extend(("M04|TASK|A|START|CPL3", "M04|PEER|B|CONTINUED|PASS"))
        ordered_markers = [
            marker for marker in outcome["required_markers"]
            if not any(event in marker for event in unordered_events)
        ]
        positions = [text.find(marker) for marker in ordered_markers]
        outcome["marker_order"] = (
            all(position >= 0 for position in positions)
            and positions == sorted(positions)
            and application_lifecycle_order(scenario, text)
        )
    outcome["pass"] = bool(ok and outcome["no_failure_marker"] and outcome["marker_order"] and outcome["payload_hash_matches"] and not timed_out and exit_code == SUCCESS_EXIT)
    return outcome

def qemu_command(app: Path, serial: Path) -> list[str]:
    return ["qemu-system-x86_64", "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single", "-cpu", "qemu64", "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none", "-serial", f"file:{serial}", "-nic", "none", "-no-reboot", "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-drive", f"format=raw,file={IMAGE},if=ide", "-fw_cfg", f"name=opt/org.protoos/application,file={app}"]

def run_one(name: str, app: Path, index: int, timeout: float) -> dict:
    serial = EVIDENCE / f"{name}-{index}.serial.log"
    stdout_file = EVIDENCE / f"{name}-{index}.qemu-stdout.log"
    stderr_file = EVIDENCE / f"{name}-{index}.qemu-stderr.log"
    for path in (serial, stdout_file, stderr_file): path.unlink(missing_ok=True)
    command = qemu_command(app, serial)
    started = time.perf_counter_ns()
    timed_out = False
    try:
        proc = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
        exit_code, out, err = proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired as exc:
        timed_out, exit_code = True, None
        out = exc.stdout if isinstance(exc.stdout, bytes) else b""
        err = exc.stderr if isinstance(exc.stderr, bytes) else b""
    stdout_file.write_bytes(out); stderr_file.write_bytes(err)
    text = serial.read_text(errors="replace") if serial.exists() else ""
    record = validate(name, text, exit_code, timed_out, sha256(app))
    record.update({"run": index, "command": command, "elapsed_ns": time.perf_counter_ns()-started,
        "serial_file": serial.name, "qemu_stdout_file": stdout_file.name, "qemu_stderr_file": stderr_file.name,
        "kernel_sha256": sha256(ARTIFACTS / "kernel.elf"), "boot_image_sha256": sha256(IMAGE),
        "serial_sha256": sha256(serial) if serial.exists() else None,
        "stdout_sha256": sha256(stdout_file), "stderr_sha256": sha256(stderr_file), "serial_output": text})
    if not record["pass"]:
        raise RuntimeError(json.dumps(record, sort_keys=True))
    return record

def main() -> None:
    ap=argparse.ArgumentParser(); ap.add_argument("--runs",type=int,default=3); ap.add_argument("--timeout",type=float,default=20.0); args=ap.parse_args()
    if args.runs != 3 or not 0 < args.timeout <= 60: raise SystemExit("M-04 performs exactly three cold boots per mode, timeout must be <=60s")
    if not IMAGE.is_file(): raise SystemExit(f"missing BIOS image: {IMAGE}; build once with scripts/build.py --mode m04")
    for path in (APPS/"a1.elf", APPS/"a2.elf", APPS/"fault.elf"):
        if not path.is_file(): raise SystemExit(f"missing external application: {path}; run tools/m04/build_apps.sh")
    EVIDENCE.mkdir(parents=True,exist_ok=True)
    invalid=APPS/"invalid.elf"
    data=bytearray((APPS/"a1.elf").read_bytes()); data[18:20]=(3).to_bytes(2,"little"); invalid.write_bytes(data)
    kernel=ARTIFACTS/"kernel.elf"
    if not kernel.is_file(): raise SystemExit("kernel ELF was not located in external build artifacts; rerun scripts/build.py --mode m04")
    boot_hash=sha256(IMAGE); kernel_hash=sha256(kernel)
    build_result_path=ARTIFACTS/"build-result.json"
    if not build_result_path.is_file(): raise SystemExit("missing build-result.json; rerun scripts/build.py --mode m04")
    build_result=json.loads(build_result_path.read_text(encoding="utf-8"))
    source_sha=subprocess.check_output(["git","rev-parse","HEAD"],cwd=ROOT,text=True).strip()
    if (build_result.get("mode") != "m04" or build_result.get("source_sha") != source_sha
        or build_result.get("artifact_sha256") != boot_hash or build_result.get("kernel_elf_sha256") != kernel_hash):
        raise SystemExit("M-04 kernel/boot identity or source revision disagrees with its build record")
    qemu_version=verify_qemu_version()
    records=[]
    for mode, app in (("a1",APPS/"a1.elf"),("a2",APPS/"a2.elf"),("invalid",invalid),("fault",APPS/"fault.elf")):
        for i in range(1,4): records.append(run_one(mode,app,i,args.timeout))
    dirty=bool(subprocess.check_output(["git","status","--porcelain"],cwd=ROOT,text=True).strip())
    if sha256(IMAGE) != boot_hash or sha256(kernel) != kernel_hash:
        raise SystemExit("kernel or boot image changed during the native acceptance matrix")
    if any(r["kernel_sha256"] != kernel_hash or r["boot_image_sha256"] != boot_hash for r in records):
        raise SystemExit("one or more boot records used a different kernel or boot image")
    result={"schema":"protoos-m04-native-evidence-v1","source_sha":source_sha,"worktree_dirty_during_run":dirty,
        "timestamp_utc":datetime.now(timezone.utc).isoformat(),"host":platform.platform(),"qemu_version":qemu_version,
        "execution_environment":"native Windows / QEMU 11.1 experimental acceptance evidence" if WINDOWS_NATIVE else "Ubuntu / pinned QEMU 8.2.2",
        "machine":"pc-i440fx-8.2","cpu":"qemu64","acceleration":"tcg,thread=single","cpus":1,"ram":"256M",
        "kernel_elf":str(kernel),"kernel_sha256":kernel_hash,"boot_image":str(IMAGE),"boot_image_sha256":boot_hash,
        "applications":{name:{"path":str(APPS/f"{name}.elf"),"sha256":sha256(APPS/f"{name}.elf")} for name in ("a1","a2","fault")},
        "invalid_sha256":sha256(invalid),"three_cold_boots_per_mode":True,"result":"PASS","runs":records}
    out=EVIDENCE/"m04-native-runs.json"; out.write_text(json.dumps(result,sort_keys=True,indent=2)+"\n",encoding="utf-8")
    print(f"M04 native acceptance PASS: 12/12 boots; kernel {kernel_hash}; BIOS {boot_hash}; evidence {out}")

if __name__=="__main__": main()
