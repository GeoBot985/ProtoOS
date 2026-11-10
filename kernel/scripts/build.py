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


ROOT = Path(__file__).resolve().parents[1]
CACHE = Path(os.environ.get("M01_CACHE_DIR", Path.home() / ".cache/protoos-m01"))
TARGET = CACHE / "cargo-target"
ARTIFACTS = CACHE / "artifacts"
SOURCE_SHA = os.environ.get("PROTOOS_M01_SOURCE_SHA", "")


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", choices=("baseline", "m03-standard", "m03-idle", "m03-fault"), default="baseline")
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", SOURCE_SHA):
        raise SystemExit("set PROTOOS_M01_SOURCE_SHA to the 40-character Git commit SHA being built")
    CACHE.mkdir(parents=True, exist_ok=True)
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(TARGET)
    env["M01_ARTIFACT_DIR"] = str(ARTIFACTS)
    rustc = subprocess.check_output(["rustc", "--version", "--verbose"], text=True, cwd=ROOT).strip()
    if not rustc.startswith("rustc 1.102.0-nightly ") or "commit-hash: f5cedb83a788ea9581097abc36a2a8503a7f541c" not in rustc:
        raise SystemExit(f"unexpected Rust compiler; expected pinned nightly-2026-11-08: {rustc.splitlines()[0]}")
    targets = subprocess.check_output(["rustup", "target", "list", "--installed", "--toolchain", "nightly-2026-11-08"], text=True)
    if "x86_64-unknown-none" not in targets.splitlines():
        raise SystemExit("pinned Rust toolchain lacks x86_64-unknown-none target")
    cmd = ["cargo", "-Z", "bindeps", "build", "--manifest-path", str(ROOT / "Cargo.toml"), "--locked", "--release", "-p", "m01-image"]
    if args.mode != "baseline":
        cmd += ["--features", f"kernel/{args.mode}"]
    print("COMMAND:", " ".join(cmd), flush=True)
    subprocess.run(cmd, cwd=ROOT, env=env, check=True)
    image = ARTIFACTS / "m01-bios.img"
    if not image.is_file() or image.stat().st_size == 0:
        raise SystemExit(f"boot artifact missing or empty: {image}")
    result = {
        "schema": "protoos-m03-build-v1" if args.mode != "baseline" else "protoos-m01-build-v1",
        "mode": args.mode,
        "source_sha": SOURCE_SHA,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "rustc": rustc,
        "cargo": subprocess.check_output(["cargo", "--version"], text=True, cwd=ROOT).strip(),
        "target": "x86_64-unknown-none",
        "artifact": str(image),
        "artifact_bytes": image.stat().st_size,
        "artifact_sha256": sha256(image),
        "exit_code": 0,
    }
    print(json.dumps(result, sort_keys=True, indent=2))
    (ARTIFACTS / "build-result.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
