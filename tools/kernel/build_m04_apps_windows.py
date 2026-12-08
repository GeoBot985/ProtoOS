#!/usr/bin/env python3
"""Native Windows adapter for the existing, freestanding M-04 ELF specimens."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import platform
import struct
import subprocess
import sys

from protoos_native_toolchain import WINDOWS_NATIVE, llvm_tool, verify_windows_llvm


ROOT = Path(__file__).resolve().parents[2]
OUT = Path(os.environ.get("M04_ARTIFACT_DIR", Path.home() / ".cache/protoos-m04/artifacts/apps"))
APPS = ("a1", "a2", "fault")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def invoke(command: list[str], log: list[dict[str, object]]) -> str:
    print("COMMAND:", " ".join(command), flush=True)
    result = subprocess.run(command, cwd=ROOT, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, check=False)
    output = result.stdout
    print(output, end="" if output.endswith("\n") else "\n", flush=True)
    log.append({"command": command, "exit_code": result.returncode, "output": output})
    if result.returncode:
        raise SystemExit(f"command exited {result.returncode}: {' '.join(command)}")
    return output


def verify_static_elf(path: Path) -> dict[str, object]:
    data = path.read_bytes()
    if len(data) < 64 or data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
        raise SystemExit(f"{path.name} is not a little-endian ELF64 image")
    elf_type, machine = struct.unpack_from("<HH", data, 16)
    if elf_type != 2 or machine != 62:
        raise SystemExit(f"{path.name} must be ET_EXEC/x86-64 (type={elf_type}, machine={machine})")
    phoff = struct.unpack_from("<Q", data, 32)[0]
    phentsize, phnum = struct.unpack_from("<HH", data, 54)
    if phentsize < 56 or phnum == 0 or phoff + phentsize * phnum > len(data):
        raise SystemExit(f"{path.name} has an invalid ELF program-header table")
    types = [struct.unpack_from("<I", data, phoff + i * phentsize)[0] for i in range(phnum)]
    if 1 not in types or 2 in types or 3 in types:
        raise SystemExit(f"{path.name} must have PT_LOAD and no PT_DYNAMIC/PT_INTERP: {types}")
    return {"elf_type": elf_type, "machine": machine, "program_header_types": types,
            "bytes": len(data), "sha256": sha256(path)}


def main() -> int:
    if not WINDOWS_NATIVE:
        raise SystemExit("this adapter is for explicit native Windows mode only")
    clang = llvm_tool("clang")
    linker = llvm_tool("link")
    clang_version = verify_windows_llvm(clang)
    linker_version = verify_windows_llvm(linker, linker=True)
    readobj = llvm_tool("readobj")
    verify_windows_llvm(readobj)
    OUT.mkdir(parents=True, exist_ok=True)
    commands: list[dict[str, object]] = []
    outputs: dict[str, dict[str, object]] = {}
    for app in APPS:
        obj = OUT / f"{app}.obj"
        elf = OUT / f"{app}.elf"
        invoke([clang, "--target=x86_64-unknown-none-elf", "-std=c11", "-O2", "-ffreestanding",
                "-fno-builtin", "-fno-stack-protector", "-fno-pic", "-fno-pie",
                "-fno-asynchronous-unwind-tables", "-fno-unwind-tables", "-c",
                str(ROOT / "apps" / f"{app}.c"), "-o", str(obj)], commands)
        invoke([linker, "-m", "elf_x86_64", "-static", "-nostdlib", "--build-id=none",
                "-z", "noexecstack", "-T", str(ROOT / "apps/linker.ld"), "-e", "_start",
                str(obj), "-o", str(elf)], commands)
        report = verify_static_elf(elf)
        report["object_sha256"] = sha256(obj)
        report["llvm_readobj"] = invoke([readobj, "--file-headers", "--program-headers", str(elf)], commands)
        outputs[app] = report

    document = {
        "schema": "protoos-m04-windows-app-build-v1",
        "host": platform.platform(),
        "source_sha": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT,
                                              text=True).strip(),
        "execution_environment": "native Windows / LLVM 23.1.5 / QEMU 11.1 experimental acceptance evidence",
        "tools": {"clang": clang, "clang_sha256": sha256(Path(clang)), "clang_version": clang_version,
                  "linker": linker, "linker_sha256": sha256(Path(linker)), "linker_version": linker_version,
                  "readobj": readobj, "readobj_sha256": sha256(Path(readobj))},
        "applications": outputs,
        "commands": commands,
    }
    out = OUT / "windows-build-result.json"
    out.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"M-04 native Windows application build PASS: {len(outputs)}/{len(APPS)} static ELF64 specimens; evidence {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
