"""Small cross-platform tool discovery for the existing pinned Retro scripts.

Linux keeps its existing package pins. The opt-in Windows path records and
checks the explicitly authorized native tool versions instead of pretending
they are the Linux pins.
"""
from __future__ import annotations

import os
from pathlib import Path
import shutil
import subprocess
import sys


WINDOWS_NATIVE = os.name == "nt" and os.environ.get("PROTOOS_NATIVE_WINDOWS") == "1"
WINDOWS_QEMU_PREFIX = "QEMU emulator version 11.1.0"
WINDOWS_LLVM_VERSION = "23.1.5"

LLVM_NAMES = {
    "clang": ("clang-18", "clang.exe"),
    "linker": ("lld-link-18", "lld-link.exe"),
    "dlltool": ("llvm-dlltool-18", "llvm-dlltool.exe"),
    "readobj": ("llvm-readobj-18", "llvm-readobj.exe"),
    "objdump": ("llvm-objdump-18", "llvm-objdump.exe"),
    "link": ("ld.lld-18", "ld.lld.exe"),
}


def python_command() -> str:
    """Return this interpreter so nested scripts work on Windows and Linux."""
    return sys.executable


def qemu_path() -> str:
    configured = os.environ.get("PROTOOS_QEMU")
    path = configured or shutil.which("qemu-system-x86_64")
    if not path:
        raise SystemExit("qemu-system-x86_64 is missing from PATH")
    return path


def qemu_version(path: str | None = None) -> str:
    executable = path or qemu_path()
    return subprocess.check_output([executable, "--version"], text=True).splitlines()[0]


def verify_qemu_version(version: str | None = None) -> str:
    observed = version or qemu_version()
    expected = WINDOWS_QEMU_PREFIX if WINDOWS_NATIVE else "QEMU emulator version 8.2.2"
    if not observed.startswith(expected):
        raise SystemExit(f"expected {'native Windows ' if WINDOWS_NATIVE else 'pinned '}QEMU {expected}, got: {observed}")
    return observed


def llvm_tool(logical_name: str) -> str:
    if logical_name not in LLVM_NAMES:
        raise ValueError(f"unknown LLVM tool: {logical_name}")
    linux_name, windows_name = LLVM_NAMES[logical_name]
    env_name = "PROTOOS_LLVM_" + logical_name.upper().replace("-", "_")
    configured = os.environ.get(env_name)
    candidate = configured or shutil.which(windows_name if WINDOWS_NATIVE else linux_name)
    if not candidate:
        wanted = windows_name if WINDOWS_NATIVE else linux_name
        raise SystemExit(f"required LLVM tool {wanted} is missing from PATH")
    return candidate


def llvm_version(path: str) -> str:
    return subprocess.check_output([path, "--version"], text=True).strip()


def verify_windows_llvm(path: str, *, linker: bool = False) -> str:
    observed = llvm_version(path)
    if not WINDOWS_NATIVE:
        return observed.splitlines()[0]
    if linker:
        matches = observed.startswith("LLD " + WINDOWS_LLVM_VERSION)
    elif Path(path).name.lower().startswith("clang"):
        matches = observed.startswith("clang version " + WINDOWS_LLVM_VERSION)
    else:
        matches = f"LLVM version {WINDOWS_LLVM_VERSION}" in observed
    if not matches:
        raise SystemExit(f"expected native Windows LLVM {WINDOWS_LLVM_VERSION}, got: {observed.splitlines()[0]}")
    return observed


def qemu_path_arg(path: Path) -> str:
    """QEMU's Windows option parser accepts forward-slash drive paths."""
    value = str(path.resolve())
    return value.replace("\\", "/") if WINDOWS_NATIVE else value
