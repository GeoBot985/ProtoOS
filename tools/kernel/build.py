#!/usr/bin/env python3
"""Build M-01 into the Linux cache, keeping Cargo outputs outside the source tree."""
from __future__ import annotations

import hashlib
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import shutil
from protoos_native_toolchain import WINDOWS_NATIVE


ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", CACHE / "cargo-target"))
ARTIFACTS = CACHE / "artifacts"
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def selected_features(mode: str, *, gui22_test: bool = False,
                      gui22_test_yield_count: int | None = None) -> list[str]:
    """Return the explicit Cargo feature set selected by this build profile."""
    if gui22_test and mode not in ("gui22", "gui22-desktop"):
        raise ValueError("--gui22-test requires --mode gui22 or gui22-desktop")
    if gui22_test_yield_count is not None and not gui22_test:
        raise ValueError("--gui22-test-yield-count requires explicit --gui22-test")
    if gui22_test_yield_count not in (None, 0, 100):
        raise ValueError("GUI-22 test yields are supported only by the explicit 100-yield profile")
    if mode == "baseline":
        features: list[str] = []
    else:
        feature = "gui22-desktop" if mode == "gui22-desktop" else (mode if mode.startswith(("r8-", "r10-")) else ("r8" if mode == "r8" else ("m04" if mode.startswith("m04") else mode)))
        features = [f"kernel/{feature}"]
        if mode == "gui21":
            features.append("kernel/gui21-test")
    if gui22_test:
        features.append("kernel/gui22-test-yield-100" if gui22_test_yield_count == 100
                        else "kernel/gui22-test")
    return features


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", choices=("baseline", "gui", "gui22-desktop", "m03-standard", "m03-idle", "m03-fault", "m04", "m04-fail-acquisition", "m04-fail-copy", "m04-fail-mapping", "m04-fail-permission", "m04-fail-entry-frame", "m04-fail-registration", "s01-g0", "s01", "s01-mbr", "s01-negative", "s01-mbr-negative", "r2-positive", "r2-fault-read", "r2-fault-write", "r2-invalid-selector", "r2-invalid-entry", "r2-wrong-result", "r3-positive", "r3-fault-read", "r3-fault-write", "r3-wrong-result", "r3-unsupported-import", "r3-fail-acquisition", "r3-fail-copy", "r3-fail-mapping", "r4-positive", "r4-order", "r4-iat-location", "r4-wrong-result", "r4-invalid-origin", "r4-fault-read", "r4-unsupported-import", "r4-fail-acquisition", "r4-fail-copy", "r4-fail-binding", "r4-fail-mapping", "r4-fail-permissions", "r5", "r6", "r6-g0", "r7", "r8-positive", "r8-fault-code-write", "r10", "r10-fail-after-acquire", "r11-positive", "r11-wrong-result", "r11-code-page-write", "r11-kernel-read", "r11-kernel-write", "r11-data-exec", "r11-invalid-relocation", "r11-offset16", "r11-invalid-entry", "r11-fail-after-map", "gui18-positive", "gui18-code-page-write", "gui18-kernel-read", "gui18-kernel-write", "gui18-data-exec", "gui18-selector-privilege", "gui18-invalid-pair", "gui18-invalid-selector", "gui18-invalid-entry", "gui18-fail-after-map", "gui18-wrong-result", "gui20", "gui21", "gui22", "gui22-desktop"), default="baseline")
    parser.add_argument("--gui22-test-yield-count", type=int, choices=(0, 100), default=None,
                        help="select a compiled scheduler-test yield budget independent of application data")
    parser.add_argument("--gui22-test", action="store_true",
                        help="explicitly include GUI-22 diagnostics and controlled test behavior")
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the 40-character Git commit SHA being built")
    repo = ROOT.parent
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo, text=True).strip()
    if SOURCE_SHA != head:
        raise SystemExit("source SHA does not match HEAD")
    if subprocess.run(["git", "diff", "--quiet", "HEAD", "--", "."], cwd=repo).returncode:
        raise SystemExit("tracked production source is modified")
    source_tree = subprocess.check_output(["git", "rev-parse", "HEAD^{tree}"], cwd=repo, text=True).strip()
    CACHE.mkdir(parents=True, exist_ok=True)
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    # Cargo's Windows artifact-dependency cache can reuse a kernel ELF built
    # with a previous feature set. Isolate each native verification mode so
    # the QEMU image always contains the requested test feature. Linux retains
    # the existing shared cache behavior.
    target = TARGET / args.mode if WINDOWS_NATIVE else TARGET
    # The bootloader build script writes its disk image to M01_ARTIFACT_DIR.
    # A shared output path lets a previously cached Cargo mode leave a stale
    # image behind when another mode runs. Keep native artifacts mode-local,
    # then stage only the requested mode into the stable verifier paths below.
    mode_artifacts = ARTIFACTS / args.mode if WINDOWS_NATIVE else ARTIFACTS
    mode_artifacts.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(target)
    env["M01_ARTIFACT_DIR"] = str(mode_artifacts)
    if args.mode in ("gui", "gui22-desktop"):
        env["PROTOOS_GUI"] = "1"
    else:
        env.pop("PROTOOS_GUI", None)
    if not args.mode.startswith("s01") and args.mode not in ("gui", "gui21", "gui22", "gui22-desktop"):
        # Do not inherit a previous S-01 fixture's image into an unrelated boot.
        env.pop("S01_RAMDISK_PATH", None)
    ramdisk = Path(env["S01_RAMDISK_PATH"]).resolve() if env.get("S01_RAMDISK_PATH") else None
    ramdisk_hash = sha256(ramdisk) if ramdisk else None
    rustc = subprocess.check_output(["rustc", "--version", "--verbose"], text=True, cwd=ROOT).strip()
    if not rustc.startswith("rustc 1.102.0-nightly ") or "commit-hash: f5cedb83a788ea9581097abc36a2a8503a7f541c" not in rustc:
        raise SystemExit(f"unexpected Rust compiler; expected pinned nightly-2026-11-08: {rustc.splitlines()[0]}")
    targets = subprocess.check_output(["rustup", "target", "list", "--installed", "--toolchain", "nightly-2026-11-08"], text=True)
    if "x86_64-unknown-none" not in targets.splitlines():
        raise SystemExit("pinned Rust toolchain lacks x86_64-unknown-none target")
    cmd = ["cargo", "-Z", "bindeps", "build", "--manifest-path", str(ROOT / "Cargo.toml"), "--locked", "--release", "-p", "m01-image"]
    try:
        features = selected_features(args.mode, gui22_test=args.gui22_test,
                                     gui22_test_yield_count=args.gui22_test_yield_count)
    except ValueError as error:
        raise SystemExit(str(error)) from error
    if features:
        cmd += ["--features", ",".join(features)]
    fail_at = {
        "m04-fail-acquisition": "frame-acquisition",
        "m04-fail-copy": "image-copy",
        "m04-fail-mapping": "page-mapping",
        "m04-fail-permission": "permission-check",
        "m04-fail-entry-frame": "entry-frame",
        "m04-fail-registration": "task-registration",
    }.get(args.mode)
    if fail_at:
        env["PROTOOS_M04_FAIL_AT"] = fail_at
    else:
        env.pop("PROTOOS_M04_FAIL_AT", None)
    print("COMMAND:", " ".join(cmd), flush=True)
    subprocess.run(cmd, cwd=ROOT, env=env, check=True)
    if subprocess.run(["git", "diff", "--quiet", "HEAD", "--", "."], cwd=repo).returncode or subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo, text=True).strip() != head:
        raise SystemExit("source changed during build")
    if ramdisk and sha256(ramdisk) != ramdisk_hash:
        raise SystemExit("FAT build input changed during build")
    image = mode_artifacts / "m01-bios.img"
    if not image.is_file() or image.stat().st_size == 0:
        raise SystemExit(f"boot artifact missing or empty: {image}")
    kernel_artifacts = list((target / "x86_64-unknown-none/release/build/kernel").glob("*/artifact/bin/kernel"))
    if not kernel_artifacts:
        raise SystemExit("kernel ELF artifact missing from Cargo build output")
    kernel_elf = max(kernel_artifacts, key=lambda path: path.stat().st_mtime_ns)
    mode_kernel_elf = mode_artifacts / "kernel.elf"
    shutil.copy2(kernel_elf, mode_kernel_elf)
    if WINDOWS_NATIVE:
        shutil.copy2(image, ARTIFACTS / "m01-bios.img")
        shutil.copy2(mode_kernel_elf, ARTIFACTS / "kernel.elf")
    image = ARTIFACTS / "m01-bios.img"
    staged_kernel_elf = ARTIFACTS / "kernel.elf"
    if args.mode == "gui22-desktop":
        schema = "protoos-gui22-desktop-build-v1"
    elif args.mode == "gui":
        schema = "protoos-gui-build-v1"
    elif args.mode == "gui22":
        schema = "protoos-gui22-build-v1"
    elif args.mode == "gui21":
        schema = "protoos-gui21-build-v1"
    elif args.mode == "gui20":
        schema = "protoos-gui20-build-v1"
    elif args.mode.startswith("gui18"):
        schema = "protoos-gui18-build-v1"
    elif args.mode.startswith("r11"):
        schema = "protoos-r11-build-v1"
    elif args.mode.startswith("r10"):
        schema = "protoos-r10-build-v1"
    elif args.mode.startswith("r8"):
        schema = "protoos-r8-build-v1"
    elif args.mode == "r7":
        schema = "protoos-r7-build-v1"
    elif args.mode.startswith("r6"):
        schema = "protoos-r6-build-v1"
    elif args.mode == "r5":
        schema = "protoos-r5-build-v1"
    elif args.mode.startswith("r4"):
        schema = "protoos-r4-build-v1"
    elif args.mode.startswith("r3"):
        schema = "protoos-r3-build-v1"
    elif args.mode.startswith("r2"):
        schema = "protoos-r2-build-v1"
    elif args.mode.startswith("s01"):
        schema = "protoos-s01-build-v1"
    elif args.mode.startswith("m04"):
        schema = "protoos-m04-build-v1"
    elif args.mode.startswith("m03"):
        schema = "protoos-m03-build-v1"
    else:
        schema = "protoos-m01-build-v1"
    result = {
        "schema": schema,
        "mode": args.mode,
        "source_sha": SOURCE_SHA,
        "source_tree": source_tree,
        "production_source_clean": True,
        "build_command": cmd,
        "effective_build_features": features,
        "ramdisk_sha256": ramdisk_hash,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "rustc": rustc,
        "cargo": subprocess.check_output(["cargo", "--version"], text=True, cwd=ROOT).strip(),
        "target": "x86_64-unknown-none",
        "artifact": str(image),
        "artifact_bytes": image.stat().st_size,
        "artifact_sha256": sha256(image),
        "kernel_elf": str(staged_kernel_elf),
        "kernel_elf_sha256": sha256(staged_kernel_elf),
        "exit_code": 0,
    }
    print(json.dumps(result, sort_keys=True, indent=2))
    (ARTIFACTS / "build-result.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
