#!/usr/bin/env python3
"""Rebuild and execute the bounded GUI-22 CPL3 specimens on native Windows/QEMU."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

os.environ.setdefault("PROTOOS_NATIVE_WINDOWS", "1")
sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/kernel"))
from protoos_native_toolchain import qemu_path, qemu_version, verify_qemu_version
from verify_gui22_qemu import sha256, validate
from verify_gui21_qemu import resolve_nasm

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
EVIDENCE_DEFAULT = REPO / "docs/gui/evidence/gui-22/acceptance/gui22r"
VOLUME_GENERATOR = REPO / "tools/retro/generate_gui21_fat.py"
FIXTURE_GENERATOR = REPO / "tools/retro/generate_gui22_fixture.py"
FW_NAME = "opt/org.protoos/application"
CASES = (("combined", 0), ("segment-limit", 1), ("released-page", 2), ("stale-selector", 3), ("fault-with-open-file", 4))


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run(command: list[str], *, env: dict[str, str], timeout: int = 900) -> subprocess.CompletedProcess[str]:
    return subprocess.run(command, cwd=REPO, env=env, capture_output=True, text=True,
                          errors="replace", timeout=timeout, check=False)


def qemu_command(qemu: str, image: Path, app: Path, serial: Path,
                 accelerator: str = "tcg,thread=single") -> list[str]:
    return [qemu, "-machine", "pc-i440fx-8.2", "-accel", accelerator, "-cpu", "qemu64",
            "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none",
            "-serial", f"file:{serial}", "-nic", "none", "-no-reboot", "-snapshot",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-drive", f"format=raw,file={image},if=ide", "-fw_cfg", f"name={FW_NAME},file={app}"]


def raw_outputs(evidence: Path, name: str) -> dict:
    return {path.name: sha(path) for path in (
        evidence / f"{name}.qemu.stdout.log", evidence / f"{name}.qemu.stderr.log")}


def check_build(build, image, head, tree, mode):
    if (build.get("source_sha"), build.get("source_tree"), build.get("mode"),
            build.get("production_source_clean"), build.get("artifact_sha256")) != (
            head, tree, mode, True, sha(image)):
        raise SystemExit(f"{mode} build provenance mismatch")


def main() -> int:
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--evidence-dir", type=Path, default=EVIDENCE_DEFAULT)
    parser.add_argument("--nasm")
    parser.add_argument("--timeout", type=int, default=30)
    parser.add_argument("--with-preemption", action="store_true",
                        help="also run GUI-22L-E timer termination and fault-containment specimens")
    args = parser.parse_args()
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    if args.source_sha != head or len(head) != 40:
        raise SystemExit(f"--source-sha must match checked out HEAD ({head})")
    evidence = args.evidence_dir.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    (evidence / "fixtures").mkdir(exist_ok=True)
    qemu = qemu_path()
    qemu_ver = verify_qemu_version(qemu_version(qemu))
    nasm = resolve_nasm(args.nasm)
    env = os.environ.copy()
    env.update({"PROTOOS_NATIVE_WINDOWS": "1", "PROTOOS_M01_SOURCE_SHA": head,
                "RUSTUP_TOOLCHAIN": "nightly-2026-11-08"})
    with tempfile.TemporaryDirectory(prefix="protoos-gui22r-") as temporary:
        temp = Path(temporary)
        volume, manifest = temp / "gui21-fat16.img", temp / "gui21-fat16.json"
        generated_volume = run([sys.executable, str(VOLUME_GENERATOR), "--output", str(volume),
                                "--manifest", str(manifest)], env=env)
        if generated_volume.returncode:
            raise SystemExit("FAT fixture regeneration failed: " + generated_volume.stderr)
        (evidence / "fat-volume-generation.log").write_text(generated_volume.stdout + generated_volume.stderr, encoding="utf-8")
        volume_manifest = json.loads(manifest.read_text(encoding="utf-8"))
        (evidence / "fat-volume-manifest.json").write_text(json.dumps(volume_manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        shutil.copy2(volume, evidence / "fat-volume.img")
        env["S01_RAMDISK_PATH"] = str(volume)
        build = run([sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "gui22",
                     "--gui22-test"], env=env)
        (evidence / "build.stdout.log").write_text(build.stdout, encoding="utf-8")
        (evidence / "build.stderr.log").write_text(build.stderr, encoding="utf-8")
        if build.returncode:
            raise SystemExit(f"GUI-22 build failed ({build.returncode}); see {evidence}")
        cache = Path(env.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
        build_result = json.loads((cache / "artifacts/build-result.json").read_text(encoding="utf-8"))
        image = evidence / "m01-bios.img"
        shutil.copy2(build_result["artifact"], image)
        tree = subprocess.check_output(["git", "rev-parse", "HEAD^{tree}"], cwd=REPO, text=True).strip()
        check_build(build_result, image, head, tree, "gui22")
        if build_result.get("effective_build_features") != ["kernel/gui22", "kernel/gui22-test"]:
            raise SystemExit("GUI-22 acceptance requires explicit, attributable gui22-test features")
        gui22_image_sha = sha(image)
        gui22_image_bytes = image.stat().st_size
        baseline_build = run([sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "baseline"], env=env)
        (evidence / "main-baseline-build.stdout.log").write_text(baseline_build.stdout, encoding="utf-8")
        (evidence / "main-baseline-build.stderr.log").write_text(baseline_build.stderr, encoding="utf-8")
        if baseline_build.returncode:
            raise SystemExit(f"main baseline build failed ({baseline_build.returncode})")
        baseline_result = json.loads((cache / "artifacts/build-result.json").read_text(encoding="utf-8"))
        baseline_image = evidence / "main-baseline-bios.img"
        shutil.copy2(baseline_result["artifact"], baseline_image)
        check_build(baseline_result, baseline_image, head, tree, "baseline")
        baseline_serial = evidence / "main-baseline.serial.log"
        baseline_command = [qemu, "-machine", "pc-i440fx-8.2", "-accel", "tcg,thread=single", "-cpu", "qemu64",
                           "-smp", "1,maxcpus=1", "-m", "256M", "-display", "none", "-monitor", "none",
                           "-serial", f"file:{baseline_serial}", "-nic", "none", "-no-reboot", "-snapshot",
                           "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
                           "-drive", f"format=raw,file={baseline_image},if=ide"]
        baseline_guest = subprocess.run(baseline_command, cwd=REPO, env=env, capture_output=True, text=True,
                                         errors="replace", timeout=args.timeout, check=False)
        (evidence / "main-baseline.qemu.stdout.log").write_text(baseline_guest.stdout, encoding="utf-8")
        (evidence / "main-baseline.qemu.stderr.log").write_text(baseline_guest.stderr, encoding="utf-8")
        main_baseline = {"boot_image": baseline_image.name, "boot_image_sha256": sha(baseline_image),
                         "qemu_exit": baseline_guest.returncode, "serial_log": baseline_serial.name,
                         "serial_sha256": sha(baseline_serial), "qemu_command": baseline_command,
                         "build_result": baseline_result}
        main_baseline["raw_outputs"] = raw_outputs(evidence, "main-baseline")
        rows = {}
        cases = [(name, negative_mode, 0) for name, negative_mode in CASES]
        if args.with_preemption:
            cases.extend((
                ("preempt-kernel-termination", 0, 1),
                ("preempt-fault-containment", 0, 2),
            ))
        for name, negative_mode, preemption_kind in cases:
            fixture = evidence / "fixtures" / f"{name}.fixture.le"
            yield_count = 100 if name == "combined" else 0
            generated = run([sys.executable, str(FIXTURE_GENERATOR), "--output", str(fixture),
                             "--nasm", nasm, "--negative-mode", str(negative_mode),
                             "--yield-count", str(yield_count), "--preemption-kind", str(preemption_kind)], env=env)
            (evidence / "fixtures" / f"{name}.generation.log").write_text(generated.stdout + generated.stderr, encoding="utf-8")
            if generated.returncode:
                raise SystemExit(f"{name} fixture generation failed: {generated.stderr}")
            serial = evidence / f"{name}.serial.log"
            command = qemu_command(qemu, image, fixture, serial)
            try:
                guest = subprocess.run(command, cwd=REPO, env=env, capture_output=True, text=True,
                                       errors="replace", timeout=args.timeout, check=False)
                timed_out = False
            except subprocess.TimeoutExpired as exc:
                guest = None
                timed_out = True
                (evidence / f"{name}.qemu.stdout.log").write_text(str(exc.stdout or ""), encoding="utf-8")
                (evidence / f"{name}.qemu.stderr.log").write_text(str(exc.stderr or ""), encoding="utf-8")
            else:
                (evidence / f"{name}.qemu.stdout.log").write_text(guest.stdout, encoding="utf-8")
                (evidence / f"{name}.qemu.stderr.log").write_text(guest.stderr, encoding="utf-8")
            tcg_result = None
            tcg_command = command
            if name == "segment-limit" and serial.exists() and "GUI22|TERMINAL|FAULT-VECTOR|000000000000000d" not in serial.read_text(encoding="ascii", errors="replace"):
                # QEMU TCG on this host reports the access as if the segment
                # bound were ignored. Retain that diagnostic, then use QEMU's
                # Windows Hypervisor Platform accelerator for the actual CPU
                # exception check; both runs use the identical guest image and
                # fixture, whose second-page PTE and flat-access witness are
                # independently validated by the acceptance checker.
                tcg_serial = evidence / "segment-limit.tcg.serial.log"
                shutil.copy2(serial, tcg_serial)
                tcg_result = {"accelerator": "tcg,thread=single", "qemu_exit": guest.returncode if guest else None,
                              "serial_log": tcg_serial.name, "serial_sha256": sha(tcg_serial),
                              "qemu_command": tcg_command}
                command = qemu_command(qemu, image, fixture, serial, "whpx")
                guest = subprocess.run(command, cwd=REPO, env=env, capture_output=True, text=True,
                                       errors="replace", timeout=args.timeout, check=False)
                timed_out = False
                (evidence / "segment-limit.qemu.stdout.log").write_text(guest.stdout, encoding="utf-8")
                (evidence / "segment-limit.qemu.stderr.log").write_text(guest.stderr, encoding="utf-8")
            rows[name] = {"fixture": str(fixture.relative_to(evidence)).replace("\\", "/"),
                          "fixture_sha256": sha(fixture), "serial_log": serial.name,
                          "serial_sha256": sha(serial) if serial.exists() else None,
                          "qemu_exit": guest.returncode if guest else None,
                          "timed_out": timed_out, "qemu_command": command, "tcg_diagnostic": tcg_result,
                          "raw_outputs": raw_outputs(evidence, name)}
        summary = {"schema": "protoos-gui22r-acceptance-v2", "tested_source_sha": head,
                   "acceptance_slice": "GUI-22L-E" if args.with_preemption else "GUI-22L-D regression",
                   "result": "PENDING_VALIDATION", "build_command": "python tools/kernel/build.py --mode gui22",
                   "build_result": build_result, "qemu_version": qemu_ver,
                   "fixture_volume": {"image": {"path": "fat-volume.img", "sha256": sha(volume), "bytes": volume.stat().st_size},
                                      "manifest": {"path": "fat-volume-manifest.json", "sha256": sha(evidence / "fat-volume-manifest.json"), "bytes": (evidence / "fat-volume-manifest.json").stat().st_size}},
                   "boot_image": {"path": image.name, "sha256": gui22_image_sha, "bytes": gui22_image_bytes},
                   "validator_sha256": sha256(Path(__file__).with_name("verify_gui22_qemu.py")),
                   "main_baseline": main_baseline, "runs": rows, "validation": None}
        (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        try:
            result = validate(evidence, head, "preemption" if args.with_preemption else "direct")
        except (OSError, ValueError, KeyError, TypeError) as exc:
            summary["result"] = "SPECIMEN_VALIDATION_FAILED"
            summary["validation"] = str(exc)
            (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            raise SystemExit(f"GUI-22 specimen validation failed: {exc}")
        summary["result"] = result["result"]
        summary["validation"] = result
        (evidence / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2))
    return 0 if result["result"] == "SPECIMENS_PASS_MILESTONE_PARTIAL" else 1


if __name__ == "__main__":
    raise SystemExit(main())
