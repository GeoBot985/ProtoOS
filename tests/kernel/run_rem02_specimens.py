#!/usr/bin/env python3
"""Run the independently authored REM-02 applications on exact-source QEMU."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

os.environ.setdefault("PROTOOS_NATIVE_WINDOWS", "1")
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version  # noqa: E402
from verify_gui21_qemu import resolve_nasm  # noqa: E402

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
GENERATOR = ROOT.parent / "tools/kernel/generate_rem02_specimen.py"
FW_NAME = "opt/org.protoos/application"


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def command(qemu: str, image: Path, fixture: Path, serial: Path) -> list[str]:
    return [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single", "-cpu", "qemu64",
            "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none",
            "-serial", f"file:{serial}", "-nic", "none", "-no-reboot", "-snapshot",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-drive", f"format=raw,file={image},if=ide", "-fw_cfg", f"name={FW_NAME},file={fixture}"]


def validate_run(name: str, run: dict[str, object], evidence: Path, *, expect_status: int,
                 require_dpmi: bool = False) -> dict[str, object]:
    serial = evidence / str(run["serial_log"])
    text = serial.read_text(encoding="ascii", errors="strict")
    statuses = re.findall(r"^GUI21\|TERM\|EXIT-STATUS\|([0-9a-f]{16})$", text, re.M)
    checks = {
        "guest_exit": run["qemu_exit"] == 33,
        "pair_result": "R11|RESULT|PASS" in text,
        "alternating_yields": "GUI22|SCHED|YIELD-TRANSITIONS|00000000000000c8" in text,
        "both_contexts_terminated_normally": statuses == [f"{expect_status:016x}"] * 2,
        "two_context_cleanup": text.count("GUI22|RESOURCE|CLEANUP|PASS") == 2,
        "kernel_resources_reclaimed": "R11|CLEANUP|NO-LEAK|PASS" in text,
        "no_specimen_witness_dependency": "GUI22|OBSERVED|APPLICATION-WITNESS|" not in text,
        "fixture_hash": sha(evidence / str(run["fixture"])) == run["fixture_sha256"],
        "serial_hash": sha(serial) == run["serial_sha256"],
    }
    if name == "no-file":
        checks["no_file_service_requested"] = not any(marker in text for marker in (
            "GUI21|SERVICE|3D|", "GUI21|SERVICE|3F|", "GUI21|SERVICE|3D|FS-OPEN"))
    if require_dpmi:
        checks["supported_dpmi_query"] = text.count("GUI22|CALL|AX-OUT|000000000000005a") == 2
    result = {"name": name, "expected_exit_status": expect_status, "observed_exit_statuses": statuses,
              "checks": checks, "result": "PASS" if all(checks.values()) else "FAIL"}
    if not all(checks.values()):
        raise ValueError(f"{name} guest evidence failed: {json.dumps(result, sort_keys=True)}")
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--nasm")
    parser.add_argument("--timeout", type=int, default=60)
    args = parser.parse_args()
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if args.source_sha != head:
        raise SystemExit(f"--source-sha must match HEAD ({head})")
    evidence = args.evidence_dir.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    (evidence / "fixtures").mkdir(exist_ok=True)
    cache = Path(os.environ.get("LOCALAPPDATA", Path.home())) / "ProtoOS/rem-02-cache"
    env = os.environ.copy()
    env.update({"PROTOOS_NATIVE_WINDOWS": "1", "PROTOOS_M01_SOURCE_SHA": head,
                "RUSTUP_TOOLCHAIN": "nightly-2026-11-08", "M01_CACHE_DIR": str(cache)})
    env.pop("S01_RAMDISK_PATH", None)
    nasm = resolve_nasm(args.nasm)
    qemu = qemu_path()
    qemu_ver = verify_qemu_version(qemu_version(qemu))
    build_cmd = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui22", "--gui22-test",
                 "--gui22-test-yield-count", "100"]
    build = subprocess.run(build_cmd, cwd=REPO, env=env, capture_output=True, text=True, timeout=900)
    (evidence / "build.stdout.log").write_text(build.stdout, encoding="utf-8")
    (evidence / "build.stderr.log").write_text(build.stderr, encoding="utf-8")
    if build.returncode:
        raise SystemExit(f"exact-source GUI-22 specimen build failed ({build.returncode})")
    build_result = json.loads((cache / "artifacts/build-result.json").read_text(encoding="utf-8"))
    image = evidence / "m01-bios.img"
    shutil.copy2(build_result["artifact"], image)
    tree = subprocess.check_output(["git", "rev-parse", f"{head}^{{tree}}"], cwd=REPO, text=True).strip()
    if (build_result.get("source_sha"), build_result.get("source_tree"), build_result.get("mode"),
            build_result.get("production_source_clean"), build_result.get("effective_build_features"),
            build_result.get("artifact_sha256")) != (
            head, tree, "gui22", True,
            ["kernel/gui22", "kernel/gui22-test-yield-100"], sha(image)):
        raise SystemExit("REM-02 specimen build provenance mismatch")

    runs: dict[str, dict[str, object]] = {}
    with tempfile.TemporaryDirectory(prefix="protoos-rem02-") as temporary:
        generated = subprocess.run([sys.executable, str(GENERATOR), "--name", "all", "--nasm", nasm,
                                    "--output-dir", str(Path(temporary) / "fixtures")],
                                   cwd=REPO, env=env, capture_output=True, text=True, check=True)
        (evidence / "fixture-generation.log").write_text(generated.stdout + generated.stderr, encoding="utf-8")
        for name in ("no-file", "dpmi"):
            source_fixture = Path(temporary) / "fixtures" / f"{name}.fixture.le"
            fixture = evidence / "fixtures" / f"{name}.fixture.le"
            shutil.copy2(source_fixture, fixture)
            le = int.from_bytes(fixture.read_bytes()[0x3c:0x40], "little")
            payload = int.from_bytes(fixture.read_bytes()[le + 0x80:le + 0x84], "little")
            expected = bytes.fromhex(
                "a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebfc0c1c2c3"
                if name == "no-file" else
                "404346494c4f5255585b5e6164676a6d707376797c7f8285888b8e9194979a9da0a3a6a9")
            if fixture.read_bytes()[payload + 4096 + 160:payload + 4096 + 196] != expected:
                raise SystemExit(f"{name}: generated image does not contain the expected application bytes")
            serial = evidence / f"{name}.serial.log"
            qcmd = command(qemu, image, fixture, serial)
            result = subprocess.run(qcmd, cwd=REPO, env=env, capture_output=True, text=True,
                                    errors="replace", timeout=args.timeout, check=False)
            (evidence / f"{name}.qemu.stdout.log").write_text(result.stdout, encoding="utf-8")
            (evidence / f"{name}.qemu.stderr.log").write_text(result.stderr, encoding="utf-8")
            if result.returncode != 33:
                raise SystemExit(f"{name}: QEMU returned {result.returncode}; see {serial}")
            runs[name] = {"fixture": fixture.relative_to(evidence).as_posix(), "fixture_sha256": sha(fixture),
                          "serial_log": serial.name, "serial_sha256": sha(serial), "qemu_exit": result.returncode,
                          "qemu_command": qcmd, "fixture_expected_data_hex": expected.hex(),
                          "qemu_stdout_sha256": sha(evidence / f"{name}.qemu.stdout.log"),
                          "qemu_stderr_sha256": sha(evidence / f"{name}.qemu.stderr.log")}

        negative = evidence / "fixtures/no-file-data-corrupted.fixture.le"
        data = bytearray((evidence / "fixtures/no-file.fixture.le").read_bytes())
        data[payload + 4096 + 160] ^= 0x01
        negative.write_bytes(data)
        serial = evidence / "negative-data-mutation.serial.log"
        qcmd = command(qemu, image, negative, serial)
        result = subprocess.run(qcmd, cwd=REPO, env=env, capture_output=True, text=True,
                                errors="replace", timeout=args.timeout, check=False)
        (evidence / "negative-data-mutation.qemu.stdout.log").write_text(result.stdout, encoding="utf-8")
        (evidence / "negative-data-mutation.qemu.stderr.log").write_text(result.stderr, encoding="utf-8")
        if result.returncode != 33:
            raise SystemExit(f"negative data mutation: QEMU returned {result.returncode}")
        text = serial.read_text(encoding="ascii", errors="strict")
        statuses = re.findall(r"^GUI21\|TERM\|EXIT-STATUS\|([0-9a-f]{16})$", text, re.M)
        negative_result = {"fixture": negative.relative_to(evidence).as_posix(), "fixture_sha256": sha(negative),
                           "serial_log": serial.name, "serial_sha256": sha(serial), "qemu_exit": result.returncode,
                           "qemu_command": qcmd, "observed_exit_statuses": statuses,
                           "rejected_by_exit_status_mismatch": statuses == ["000000000000007f"] * 2}
        if not negative_result["rejected_by_exit_status_mismatch"]:
            raise SystemExit("negative data mutation was not independently rejected by observed application exits")

    validations = [validate_run(name, run, evidence, expect_status=0, require_dpmi=name == "dpmi")
                   for name, run in runs.items()]
    summary = {"schema": "protoos-rem02-qemu-v1", "result": "PASS", "tested_source_sha": head,
               "source_tree": tree, "build_mode": "gui22-test-yield-100", "build_result": build_result,
               "runner_sha256": sha(Path(__file__)), "generator_sha256": sha(GENERATOR),
               "qemu_version": qemu_ver, "nasm": nasm, "ramdisk": "NOT PROVIDED",
               "runs": runs, "validations": validations, "negative_control": negative_result}
    (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({"result": summary["result"], "tested_source_sha": head,
                      "runs": validations, "negative_control": negative_result}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
