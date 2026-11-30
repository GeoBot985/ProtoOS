#!/usr/bin/env python3
"""Compile and independently inspect the bounded, freestanding PE32 specimen."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile
from protoos_native_toolchain import WINDOWS_NATIVE, llvm_tool, verify_windows_llvm

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "specimens/retro-r3/minimal.c"
ZERO_SOURCE = ROOT / "specimens/retro-r3/zero-fill.S"
EXPECTED_DEBIAN_VERSION = "1:18.1.3-1ubuntu1"
IMAGE_BASE = 0x40000000


def run(args: list[str]) -> str:
    print("COMMAND:", " ".join(args), flush=True)
    result = subprocess.run(args, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.stdout:
        print(result.stdout, end="" if result.stdout.endswith("\n") else "\n", flush=True)
    if result.returncode:
        raise SystemExit(f"command failed with exit {result.returncode}: {' '.join(args)}")
    return result.stdout


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def u16(data: bytes, offset: int) -> int:
    return struct.unpack_from("<H", data, offset)[0]


def u32(data: bytes, offset: int) -> int:
    return struct.unpack_from("<I", data, offset)[0]


def inspect_pe(path: Path, allow_import_directory: bool = False) -> dict[str, object]:
    data = path.read_bytes()
    if not data or len(data) > 65536:
        raise SystemExit(f"PE file size outside 1..65536: {len(data)}")
    if data[:2] != b"MZ" or len(data) < 64:
        raise SystemExit("missing DOS MZ header")
    pe = u32(data, 0x3C)
    if pe + 24 > len(data) or data[pe : pe + 4] != b"PE\0\0":
        raise SystemExit("invalid PE signature or truncated COFF header")
    coff = pe + 4
    machine, section_count = u16(data, coff), u16(data, coff + 2)
    optional_size, characteristics = u16(data, coff + 16), u16(data, coff + 18)
    optional = coff + 20
    if optional_size < 224 or optional + optional_size > len(data):
        raise SystemExit("invalid/truncated PE32 optional header")
    if machine != 0x14C or u16(data, optional) != 0x10B:
        raise SystemExit("specimen is not PE32/I386")
    if (characteristics & 0x2002) != 0x0002:
        raise SystemExit("image is not an executable image or is marked as a DLL")
    entry_rva, image_base = u32(data, optional + 16), u32(data, optional + 28)
    section_alignment, file_alignment = u32(data, optional + 32), u32(data, optional + 36)
    image_size, headers_size = u32(data, optional + 56), u32(data, optional + 60)
    directory_count = min(u32(data, optional + 92), (optional_size - 96) // 8)
    dirs: dict[int, tuple[int, int]] = {}
    for index in range(directory_count):
        dirs[index] = struct.unpack_from("<II", data, optional + 96 + index * 8)
    for index in (1, 5, 9, 11, 12, 13, 14):
        if index == 1 and allow_import_directory:
            continue
        if dirs.get(index, (0, 0)) != (0, 0):
            raise SystemExit(f"unsupported PE data directory {index}: {dirs[index]}")
    sections = []
    table = optional + optional_size
    if section_count == 0 or section_count > 4 or table + section_count * 40 > len(data):
        raise SystemExit("invalid PE section table")
    for index in range(section_count):
        at = table + index * 40
        name = data[at : at + 8].split(b"\0", 1)[0].decode("ascii", "replace")
        virtual_size, rva, raw_size, raw_offset = struct.unpack_from("<IIII", data, at + 8)
        flags = u32(data, at + 36)
        if raw_size and raw_offset + raw_size > len(data):
            raise SystemExit(f"section {name} raw bytes outside file")
        sections.append({"name": name, "rva": rva, "virtual_size": virtual_size,
                         "raw_offset": raw_offset, "raw_size": raw_size, "flags": flags})
    if image_base != IMAGE_BASE or section_alignment != 4096 or file_alignment != 512:
        raise SystemExit("specimen image base/alignment differs from R3 fixed layout")
    if image_size > 65536 or image_size == 0 or headers_size > len(data):
        raise SystemExit("specimen image/header size outside R3 limits")
    entry = next((s for s in sections if s["rva"] <= entry_rva < s["rva"] + s["raw_size"]
                  and s["flags"] & 0x20000000), None)
    if entry is None:
        raise SystemExit("PE entry is not in file-backed executable bytes")
    entry_file_offset = int(entry["raw_offset"]) + entry_rva - int(entry["rva"])
    code = data[int(entry["raw_offset"]):int(entry["raw_offset"]) + int(entry["raw_size"])]
    completion_offset = code.find(b"\xcd\x84")
    if completion_offset < 0:
        raise SystemExit("specimen does not contain the private int 0x84 completion trap")
    if any(name in {".reloc", ".tls", ".idata", ".didat"} and size
           for name, size in ((str(s["name"]), int(s["raw_size"])) for s in sections)):
        raise SystemExit("specimen has a runtime-dependent section")
    if not any(s["name"] == ".r3bss" and int(s["virtual_size"]) > 0 and int(s["raw_size"]) == 0
               for s in sections):
        raise SystemExit("specimen lacks a nonempty virtual-only .r3bss section")
    return {"file_bytes": len(data), "machine": f"0x{machine:04x}",
            "optional_magic": f"0x{u16(data, optional):04x}", "entry_rva": f"0x{entry_rva:08x}",
            "entry_va": f"0x{image_base + entry_rva:08x}", "image_base": f"0x{image_base:08x}",
            "image_size": image_size, "headers_size": headers_size,
            "entry_file_offset": entry_file_offset,
            "entry_bytes": data[entry_file_offset:entry_file_offset + 16].hex(),
            "completion_trap_file_offset": int(entry["raw_offset"]) + completion_offset,
            "completion_trap_bytes": "cd84",
            "section_alignment": section_alignment, "file_alignment": file_alignment,
            "zero_fill_bytes": sum(int(s["virtual_size"]) for s in sections
                                    if s["name"] == ".r3bss" and int(s["raw_size"]) == 0),
            "sections": sections, "directories": dirs, "sha256": hashlib.sha256(data).hexdigest()}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", type=Path, default=Path(os.environ.get(
        "R3_OUTPUT_DIR", Path.home() / ".cache/protoos-r3/specimen")))
    parser.add_argument("--variant", choices=("positive", "fault-read", "fault-write", "wrong-result", "unsupported-import", "malformed-wx"), default="positive")
    args = parser.parse_args()
    clang = llvm_tool("clang")
    linker = llvm_tool("linker")
    readobj = llvm_tool("readobj")
    objdump = llvm_tool("objdump")
    if not clang or not linker or not readobj or not objdump:
        raise SystemExit("pinned clang-18, lld-link-18, llvm-readobj-18, and llvm-objdump-18 are required")
    if WINDOWS_NATIVE:
        versions = {"environment": "native Windows LLVM 23.1.5",
                    "clang": verify_windows_llvm(clang), "linker": verify_windows_llvm(linker, linker=True),
                    "readobj": verify_windows_llvm(readobj), "objdump": verify_windows_llvm(objdump)}
    else:
        package_versions = subprocess.check_output(
            ["dpkg-query", "--show", "--showformat=${Package} ${Version}\\n", "clang-18", "lld-18", "llvm-18"],
            text=True).strip()
        versions = {line.split()[0]: line.split()[1] for line in package_versions.splitlines()}
        if any(versions.get(package) != EXPECTED_DEBIAN_VERSION for package in ("clang-18", "lld-18", "llvm-18")):
            raise SystemExit(f"compiler packages are not pinned to {EXPECTED_DEBIAN_VERSION}: {versions}")
    args.output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="protoos-r3-pe32-") as temp:
        obj = Path(temp) / "minimal.obj"
        zero_obj = Path(temp) / "zero-fill.obj"
        image = args.output_dir / "minimal-pe32.exe"
        define = {"positive": None, "fault-read": "R3_MODE_FAULT_READ", "fault-write": "R3_MODE_FAULT_WRITE",
                  "wrong-result": "R3_MODE_WRONG_RESULT", "unsupported-import": None, "malformed-wx": None}[args.variant]
        compile_args = [clang, "--target=i686-pc-windows-msvc", "-c", "-O1", "-fdata-sections", "-ffreestanding",
             "-fno-stack-protector", "-fno-builtin", "-fno-unwind-tables", "-fno-asynchronous-unwind-tables",
             "-mno-sse", "-mno-mmx", "-msoft-float", "-Wall", "-Wextra", "-Werror"]
        if define:
            compile_args.append(f"-D{define}")
        compile_args += [str(SOURCE), "-o", str(obj)]
        run(compile_args)
        run([clang, "--target=i686-pc-windows-msvc", "-c", "-x", "assembler", str(ZERO_SOURCE), "-o", str(zero_obj)])
        object_copy = args.output_dir / "minimal.obj"
        shutil.copy2(obj, object_copy)
        zero_object_copy = args.output_dir / "zero-fill.obj"
        shutil.copy2(zero_obj, zero_object_copy)
        object_sections = run([readobj, "--sections", str(obj), str(zero_obj)])
        (args.output_dir / "object-sections.txt").write_text(object_sections, encoding="utf-8")
        print(object_sections, flush=True)
        run([linker, "/entry:entry", "/subsystem:console", "/nodefaultlib", "/machine:x86", "/safeseh:no",
             f"/base:0x{IMAGE_BASE:08x}", "/fixed", "/align:4096", "/filealign:512",
             "/nxcompat", f"/out:{image}", str(obj), str(zero_obj)])
    if args.variant == "unsupported-import":
        data = bytearray(image.read_bytes())
        pe_offset = u32(data, 0x3C)
        optional = pe_offset + 24
        coff = pe_offset + 4
        optional_size = u16(data, coff + 16)
        section_table = coff + 20 + optional_size
        data_section = None
        for index in range(u16(data, coff + 2)):
            at = section_table + index * 40
            name = data[at:at + 8].split(b"\0", 1)[0]
            if name == b".data":
                data_section = (u32(data, at + 12), u32(data, at + 20), u32(data, at + 16))
                break
        if data_section is None:
            raise SystemExit("PE specimen lacks a .data section for the import test mutation")
        data_rva, raw_offset, raw_size = data_section
        if raw_size < 0x70:
            raise SystemExit("PE .data section is too small for a valid import descriptor")
        for index in range(u16(data, coff + 2)):
            at = section_table + index * 40
            if data[at:at + 8].split(b"\0", 1)[0] == b".data":
                virtual_size = u32(data, at + 8)
                data[at + 8:at + 12] = struct.pack("<I", max(virtual_size, 0x70))
                break
        offset = raw_offset
        data[offset:offset + 40] = bytes(40)
        data[offset:offset + 20] = struct.pack("<IIIII", data_rva + 0x40, 0, 0,
                                               data_rva + 0x30, data_rva + 0x48)
        data[offset + 0x30:offset + 0x40] = b"p.dll\0" + bytes(10)
        data[offset + 0x40:offset + 0x48] = struct.pack("<II", data_rva + 0x50, 0)
        data[offset + 0x48:offset + 0x50] = struct.pack("<II", data_rva + 0x50, 0)
        hint_name = struct.pack("<H", 0) + b"UnsupportedProbe\0"
        data[offset + 0x50:offset + 0x70] = hint_name.ljust(0x20, b"\0")
        data[optional + 96 + 8:optional + 96 + 16] = struct.pack("<II", data_rva, 40)
        image.write_bytes(data)
    elif args.variant == "malformed-wx":
        data = bytearray(image.read_bytes())
        pe_offset = u32(data, 0x3C)
        coff = pe_offset + 4
        optional_size = u16(data, coff + 16)
        section_table = coff + 20 + optional_size
        flags_offset = section_table + 36
        flags = u32(data, flags_offset) | 0x80000000
        data[flags_offset:flags_offset + 4] = struct.pack("<I", flags)
        image.write_bytes(data)
    report = inspect_pe(image, allow_import_directory=args.variant == "unsupported-import")
    expected_a = 0x13579BDF
    expected_b = 0x2468ACE0
    initialized_after = (expected_a + 7) & 0xFFFF_FFFF
    zero_after = ((expected_a ^ expected_b) + initialized_after) & 0xFFFF_FFFF
    expected_result = ((zero_after + initialized_after) & 0xFFFF_FFFF) ^ 0x5A17C0DE
    inspect_cmd = ["cargo", "run", "--quiet", "--manifest-path", str(ROOT / "pe32/Cargo.toml"),
                   "--bin", "inspect-pe32", "--", str(image)]
    if args.variant in {"unsupported-import", "malformed-wx"}:
        rejected = subprocess.run(inspect_cmd, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        print(rejected.stdout, end="", flush=True)
        expected_error = "Unsupported" if args.variant == "unsupported-import" else "Permissions"
        if rejected.returncode == 0 or expected_error not in rejected.stdout:
            raise SystemExit(f"Rust parser did not reject the injected {args.variant} mutation as {expected_error}")
        rust_plan = f"EXPECTED_REJECTION: {args.variant}\n" + rejected.stdout
    else:
        rust_plan = run(inspect_cmd)
    readobj_report = run([readobj, "--file-headers", "--sections", "--coff-imports", str(image)])
    if args.variant != "unsupported-import" and re.search(r"(?m)^\s*Import\s*\{", readobj_report):
        raise SystemExit("LLVM reports imported symbols for the freestanding specimen")
    disassembly = run([objdump, "--disassemble", "--section=.text", str(image)])
    if not re.search(r"\bint\s+\$?(?:132|0x84)\b", disassembly, re.IGNORECASE):
        raise SystemExit("LLVM disassembly did not find the expected private interrupt instruction")
    metadata = {"compiler_packages": versions, "tool_paths": {"clang": clang, "linker": linker,
                "readobj": readobj, "objdump": objdump},
                "clang": run([clang, "--version"]).splitlines()[0],
                "linker": run([linker, "--version"]).splitlines()[0],
                "llvm_readobj": run([readobj, "--version"]).splitlines()[0],
                "llvm_objdump": run([objdump, "--version"]).splitlines()[0],
                "object_sha256": sha256(object_copy), "zero_object_sha256": sha256(zero_object_copy),
                "llvm_object_sections": object_sections,
                "source": str(SOURCE.relative_to(ROOT)), "source_sha256": sha256(SOURCE),
                "zero_fill_source": str(ZERO_SOURCE.relative_to(ROOT)), "zero_fill_source_sha256": sha256(ZERO_SOURCE),
                "variant": args.variant,
                "expected_result": f"0x{(expected_result ^ (1 if args.variant == 'wrong-result' else 0)):08x}", "rust_parser_load_plan": rust_plan,
                "pe": report, "pe_sha256": sha256(image), "llvm_objdump_disassembly": disassembly,
                "llvm_readobj_report": readobj_report}
    metadata_path = args.output_dir / "specimen-inspection.json"
    metadata_path.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(metadata, indent=2, sort_keys=True))
    print(f"PE32 SPECIMEN PASS: {image}")
    print(f"INSPECTION: {metadata_path}")


if __name__ == "__main__":
    main()
