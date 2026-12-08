#!/usr/bin/env python3
"""Build and independently inspect the R3 entry-at-page-boundary PE32 case."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
from protoos_native_toolchain import WINDOWS_NATIVE, llvm_tool, verify_windows_llvm

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
EXPECTED_PACKAGES = "1:18.1.3-1ubuntu1"
IMAGE_BASE = 0x40000000
ENTRY_RVA = 0x1FFE
TEXT_FILE_OFFSET = 0x200
TEXT_RAW_SIZE = 0x1000
RUN_RVA = 0x3000
RUN_FILE_OFFSET = 0x1200
COMPLETION_RVA = RUN_RVA + 5
EXPECTED_RESULT = 0x07F9AFD5


def put16(image: bytearray, offset: int, value: int) -> None:
    struct.pack_into("<H", image, offset, value)


def put32(image: bytearray, offset: int, value: int) -> None:
    struct.pack_into("<I", image, offset, value)


def section(image: bytearray, offset: int, name: bytes, virtual_size: int,
            virtual_address: int, raw_size: int, raw_offset: int) -> None:
    image[offset:offset + len(name)] = name
    put32(image, offset + 8, virtual_size)
    put32(image, offset + 12, virtual_address)
    put32(image, offset + 16, raw_size)
    put32(image, offset + 20, raw_offset)
    put32(image, offset + 36, 0x60000020)  # initialized code, RX


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command: list[str], output_path: Path | None = None) -> str:
    print("COMMAND:", " ".join(command), flush=True)
    result = subprocess.run(command, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, check=False)
    if result.returncode != 0:
        print(result.stdout[-12000:], flush=True)
        raise SystemExit(f"command exited {result.returncode}: {' '.join(command)}")
    if output_path is not None:
        output_path.write_text(result.stdout, encoding="utf-8")
        print(f"RAW OUTPUT: {output_path} ({output_path.stat().st_size} bytes)", flush=True)
    else:
        print(result.stdout, end="" if result.stdout.endswith("\n") else "\n", flush=True)
    return result.stdout


def build() -> bytearray:
    image = bytearray(0x1400)
    image[0:2] = b"MZ"
    put32(image, 0x3C, 0x80)
    image[0x80:0x84] = b"PE\0\0"
    coff = 0x84
    put16(image, coff, 0x014C)
    put16(image, coff + 2, 2)
    put16(image, coff + 16, 224)
    put16(image, coff + 18, 0x0102)  # executable, 32-bit, relocations stripped
    optional = coff + 20
    put16(image, optional, 0x010B)
    put32(image, optional + 16, ENTRY_RVA)
    put32(image, optional + 28, IMAGE_BASE)
    put32(image, optional + 32, 4096)
    put32(image, optional + 36, 512)
    put32(image, optional + 56, 0x4000)
    put32(image, optional + 60, 512)
    put16(image, optional + 68, 3)  # Windows console subsystem
    put16(image, optional + 70, 0x0100)  # NX compatible
    put32(image, optional + 92, 16)
    table = optional + 224
    section(image, table, b".text", 0x1000, 0x1000, TEXT_RAW_SIZE, TEXT_FILE_OFFSET)
    section(image, table + 40, b".entry", 0x200, RUN_RVA, 0x200, RUN_FILE_OFFSET)

    # The final two file-backed text bytes jump backward to a near jump. That
    # trampoline reaches the completion routine at RVA 0x3000. RVA 0x2000 is
    # intentionally absent from the section plan and remains unmapped.
    text_start = TEXT_FILE_OFFSET
    image[text_start:text_start + TEXT_RAW_SIZE] = b"\x90" * TEXT_RAW_SIZE
    trampoline = text_start + 0x1FF0 - 0x1000
    image[trampoline] = 0xE9
    displacement = RUN_RVA - (0x1FF0 + 5)
    struct.pack_into("<i", image, trampoline + 1, displacement)
    entry_offset = text_start + ENTRY_RVA - 0x1000
    image[entry_offset:entry_offset + 2] = b"\xEB\xF0"

    routine = RUN_FILE_OFFSET
    routine_bytes = b"\xB8" + struct.pack("<I", EXPECTED_RESULT) + b"\xCD\x84\xEB\xFE"
    image[routine:routine + len(routine_bytes)] = routine_bytes
    if IMAGE_BASE + ENTRY_RVA != 0x40001FFE or COMPLETION_RVA != 0x3005:
        raise AssertionError("boundary specimen constants are inconsistent")
    return image


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", type=Path, default=Path(os.environ.get(
        "R3_BOUNDARY_OUTPUT_DIR", Path.home() / ".cache/protoos-r3/entry-boundary")))
    args = parser.parse_args()
    if WINDOWS_NATIVE:
        readobj = llvm_tool("readobj")
        objdump = llvm_tool("objdump")
        verify_windows_llvm(readobj)
        verify_windows_llvm(objdump)
        versions = {"environment": "native Windows LLVM 23.1.5", "readobj": readobj, "objdump": objdump}
    else:
        package_output = subprocess.check_output(
            ["dpkg-query", "--show", "--showformat=${Package} ${Version}\\n",
             "clang-18", "lld-18", "llvm-18"], text=True).strip()
        package_map = {line.split()[0]: line.split()[1] for line in package_output.splitlines()}
        if any(package_map.get(name) != EXPECTED_PACKAGES for name in ("clang-18", "lld-18", "llvm-18")):
            raise SystemExit(f"pinned LLVM packages required: {package_map}")
        readobj = shutil.which("llvm-readobj-18")
        objdump = shutil.which("llvm-objdump-18")
        if not readobj or not objdump:
            raise SystemExit("pinned llvm-readobj-18 and llvm-objdump-18 are required")
        versions = package_map

    args.output_dir.mkdir(parents=True, exist_ok=True)
    pe = args.output_dir / "entry-page-boundary.exe"
    pe.write_bytes(build())
    data = pe.read_bytes()
    entry_file = TEXT_FILE_OFFSET + ENTRY_RVA - 0x1000
    if data[entry_file:entry_file + 2] != b"\xEB\xF0":
        raise SystemExit("boundary entry bytes differ from the intended short jump")
    if entry_file + 8 <= TEXT_FILE_OFFSET + TEXT_RAW_SIZE:
        raise SystemExit("fixture does not cross the .text file-backed boundary")
    if entry_file + 8 > len(data):
        raise SystemExit("fixture lacks the eight contiguous source bytes needed to reproduce the unsafe read")
    if ENTRY_RVA + 2 != 0x2000 or RUN_RVA != 0x3000:
        raise SystemExit("fixture does not leave RVA 0x2000 unmapped after the entry page")

    readobj_path = args.output_dir / "llvm-readobj.txt"
    objdump_path = args.output_dir / "llvm-objdump.txt"
    readobj_report = run([readobj, "--file-headers", "--sections", "--coff-imports", str(pe)], readobj_path)
    if "IMAGE_FILE_MACHINE_I386" not in readobj_report or "AddressOfEntryPoint: 0x1FFE" not in readobj_report:
        raise SystemExit("LLVM did not independently identify the expected PE32/I386 entry")
    if "Import {" in readobj_report:
        raise SystemExit("boundary specimen unexpectedly contains imports")
    disassembly = run([objdump, "--disassemble", "--section=.text", str(pe)], objdump_path)
    if "jmp" not in disassembly.lower():
        raise SystemExit("LLVM disassembly did not identify executable jump instructions")

    metadata = {
        "schema": "protoos-r3-entry-boundary-fixture-v1",
        "fixture": pe.name,
        "fixture_bytes": len(data),
        "fixture_sha256": sha256(pe),
        "toolchain": versions,
        "machine": "PE32/I386",
        "entry_rva": f"0x{ENTRY_RVA:08x}",
        "entry_va": f"0x{IMAGE_BASE + ENTRY_RVA:08x}",
        "entry_file_offset": f"0x{entry_file:x}",
        "entry_source_bytes": data[entry_file:entry_file + 2].hex(),
        "entry_file_backed_bytes_remaining": 2,
        "mapped_image_page_rvas": ["0x0000", "0x1000", "0x3000"],
        "unmapped_page_rva": "0x2000",
        "trampoline_rva": "0x1ff0",
        "completion_trap_rva": f"0x{COMPLETION_RVA:04x}",
        "expected_result": f"0x{EXPECTED_RESULT:08x}",
        "llvm_readobj_file": readobj_path.name,
        "llvm_readobj_sha256": sha256(readobj_path),
        "llvm_objdump_file": objdump_path.name,
        "llvm_objdump_sha256": sha256(objdump_path),
        "disassembly_has_jump": "jmp" in disassembly.lower(),
        "compiler_packages": versions,
        "tool_paths": {"readobj": readobj, "objdump": objdump},
    }
    metadata_path = args.output_dir / "entry-page-boundary.json"
    metadata_path.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(metadata, indent=2, sort_keys=True), flush=True)
    print(f"R3 ENTRY BOUNDARY FIXTURE PASS: {pe}", flush=True)


if __name__ == "__main__":
    main()
