#!/usr/bin/env python3
"""Measure fixed GUI-07 model sizes in a temporary native host program."""
from __future__ import annotations

import json
import os
from pathlib import Path
import argparse
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]
GUI = ROOT / "gui"
TOOLCHAIN = "nightly-2026-11-08"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    parser.add_argument("--gui-path", type=Path, default=GUI)
    parser.add_argument("--desktop-only", action="store_true", help="measure the GUI-06 desktop without GUI-07 models")
    args = parser.parse_args()
    gui_path = args.gui_path.resolve()
    with tempfile.TemporaryDirectory(prefix="protoos-gui07-size-") as temporary:
        project = Path(temporary)
        (project / "src").mkdir()
        gui_path_text = gui_path.as_posix().replace('"', '\\"')
        (project / "Cargo.toml").write_text(
            "[package]\nname = \"protoos-gui07-size\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"
            f"[dependencies]\nprotoos-gui = {{ path = \"{gui_path_text}\", default-features = false }}\n",
            encoding="utf-8",
        )
        measurements = (
            "    use protoos_gui::desktop::InteractiveDesktop;\n"
            "    println!(\"InteractiveDesktop={}\", size_of::<InteractiveDesktop>());\n"
            if args.desktop_only
            else "    use protoos_gui::{desktop::InteractiveDesktop, file_explorer::{DocumentViewer, Entry, Explorer, FsRequest, Page}};\n"
            "    use protoos_gui::{applications::NativeApplication, runtime::ApplicationRuntime};\n"
            "    println!(\"InteractiveDesktop={}\", size_of::<InteractiveDesktop>());\n"
            "    println!(\"NativeApplication={}\", size_of::<NativeApplication>());\n"
            "    println!(\"ApplicationRuntime={}\", size_of::<ApplicationRuntime<NativeApplication, 6, 21, 8>>());\n"
            "    println!(\"Explorer={}\", size_of::<Explorer>());\n"
            "    println!(\"DocumentViewer={}\", size_of::<DocumentViewer>());\n"
            "    println!(\"Entry={}\", size_of::<Entry>());\n"
            "    println!(\"Page={}\", size_of::<Page>());\n"
            "    println!(\"FsRequest={}\", size_of::<FsRequest>());\n"
        )
        (project / "src" / "main.rs").write_text(
            "fn main() {\n    use std::mem::size_of;\n" + measurements + "}\n",
            encoding="utf-8",
        )
        environment = os.environ.copy()
        environment["CARGO_TARGET_DIR"] = str(project / "target")
        build = subprocess.run(
            ["rustup", "run", TOOLCHAIN, "cargo", "run", "--release", "--offline", "--manifest-path", str(project / "Cargo.toml")],
            cwd=ROOT,
            env=environment,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            check=False,
        )
        if build.returncode:
            raise SystemExit(build.stderr + build.stdout)
    measured = {}
    for line in build.stdout.splitlines():
        if "=" in line and line.split("=", 1)[1].isdigit():
            key, value = line.split("=", 1)
            measured[key] = int(value)
    expected = {"InteractiveDesktop"} if args.desktop_only else {
        "InteractiveDesktop", "NativeApplication", "ApplicationRuntime", "Explorer", "DocumentViewer", "Entry", "Page", "FsRequest"
    }
    if set(measured) != expected:
        raise SystemExit(f"missing size measurements: expected={sorted(expected)}, got={sorted(measured)}")
    result = {
        "schema": "protoos-gui07-state-sizes-v1",
        "gui_source_path": str(gui_path),
        "gui_source_sha": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=gui_path, text=True).strip(),
        "rustc": subprocess.check_output(["rustup", "run", TOOLCHAIN, "rustc", "--version", "--verbose"], cwd=ROOT, text=True).strip(),
        "cargo": subprocess.check_output(["rustup", "run", TOOLCHAIN, "cargo", "--version"], cwd=ROOT, text=True).strip(),
        "sizes_bytes": measured,
        "limitations": "Rust host type layout; excludes allocator, kernel stacks, framebuffer and external ramdisk pages.",
    }
    encoded = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(encoded, encoding="utf-8")
    print(encoded, end="")


if __name__ == "__main__":
    main()
