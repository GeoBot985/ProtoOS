#!/usr/bin/env python3
"""Build and independently inspect the bounded R4 PE32 import specimen."""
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
from protoos_native_toolchain import WINDOWS_NATIVE, llvm_tool, verify_windows_llvm

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "specimens/retro-r4/minimal.c"
DEF = ROOT / "specimens/retro-r4/kernel32.def"
IMAGE_BASE = 0x40000000
EXPECTED_PACKAGES = "1:18.1.3-1ubuntu1"


def run(args: list[str], log: list[dict[str, object]]) -> str:
    print("COMMAND:", " ".join(args), flush=True)
    result = subprocess.run(args, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    output = result.stdout
    print(output, end="" if output.endswith("\n") else "\n", flush=True)
    log.append({"command": args, "exit_code": result.returncode, "output": output})
    if result.returncode:
        raise SystemExit(f"command failed ({result.returncode}): {' '.join(args)}")
    return output


def u16(b: bytes | bytearray, o: int) -> int: return struct.unpack_from("<H", b, o)[0]
def u32(b: bytes | bytearray, o: int) -> int: return struct.unpack_from("<I", b, o)[0]
def p32(b: bytearray, o: int, v: int) -> None: struct.pack_into("<I", b, o, v)
def sha(path: Path) -> str: return hashlib.sha256(path.read_bytes()).hexdigest()


def sections(data: bytes | bytearray) -> tuple[int, int, list[dict[str, int | str]]]:
    pe = u32(data, 0x3c)
    if data[pe:pe+4] != b"PE\0\0": raise SystemExit("bad PE signature")
    coff = pe + 4
    count, opt_size = u16(data, coff + 2), u16(data, coff + 16)
    opt = coff + 20
    if u16(data, coff) != 0x14c or u16(data, opt) != 0x10b: raise SystemExit("not PE32/I386")
    if u32(data, opt + 28) != IMAGE_BASE or u32(data, opt + 32) != 4096 or u32(data, opt + 36) != 512:
        raise SystemExit("unexpected PE base/alignment")
    table = opt + opt_size
    out = []
    for i in range(count):
        at = table + i * 40
        name = bytes(data[at:at+8]).split(b"\0",1)[0].decode("ascii")
        vs, va, rs, ro, flags = struct.unpack_from("<IIIII", data, at + 8)
        if ro + rs > len(data): raise SystemExit(f"section {name} exceeds file")
        out.append({"name": name, "vs": vs, "va": va, "rs": rs, "ro": ro,
                    "flags": u32(data, at + 36)})
    return pe, opt, out


def rva_offset(rva: int, size: int, sects: list[dict[str, int | str]]) -> int:
    for s in sects:
        va, rs = int(s["va"]), int(s["rs"])
        if va <= rva and rva + size <= va + rs:
            return int(s["ro"]) + rva - va
    raise SystemExit(f"RVA {rva:#x}+{size:#x} is not file-backed")


def parse_imports(data: bytes | bytearray) -> dict[str, object]:
    pe, opt, sects = sections(data)
    imp_rva, imp_size = struct.unpack_from("<II", data, opt + 96 + 8)
    if not imp_rva or imp_size < 40: raise SystemExit("missing import directory")
    desc = rva_offset(imp_rva, 40, sects)
    oft, timestamp, forwarder, name_rva, first = struct.unpack_from("<IIIII", data, desc)
    if timestamp or forwarder or not oft or not first: raise SystemExit("unsupported import descriptor")
    dll_off = rva_offset(name_rva, 1, sects)
    dll = bytes(data[dll_off:data.index(0, dll_off)]).decode("ascii")
    lookup, iat = rva_offset(oft, 12, sects), rva_offset(first, 12, sects)
    imports = []
    for i in range(2):
        lrva, irva = u32(data, lookup + 4*i), u32(data, iat + 4*i)
        if lrva != irva or not lrva or lrva & 0x80000000: raise SystemExit("bad unresolved thunk")
        hint_off = rva_offset(lrva, 2, sects)
        name_off = rva_offset(lrva + 2, 1, sects)
        end = data.index(0, name_off)
        imports.append({"name": bytes(data[name_off:end]).decode("ascii"), "lookup_rva": lrva,
                        "iat_rva": first + 4*i, "iat_va": IMAGE_BASE + first + 4*i,
                        "name_file_offset": name_off, "hint": u16(data, hint_off)})
    if u32(data, lookup + 8) or u32(data, iat + 8): raise SystemExit("missing thunk terminator")
    if data.index(0, desc + 20, desc + 40) != desc + 20: raise SystemExit("missing descriptor terminator")
    return {"pe_offset": pe, "optional_offset": opt, "sections": sects, "import_rva": imp_rva,
            "import_size": imp_size, "dll": dll, "ilt_rva": oft, "iat_rva": first,
            "dll_name_file_offset": dll_off, "iat_file_offset": iat, "imports": imports}


def swap_code_references(data: bytearray, sects: list[dict[str, int | str]], old: list[int], new: list[int]) -> None:
    for section in sects:
        if not int(section["flags"]) & 0x20000000: continue
        start, end = int(section["ro"]), int(section["ro"]) + int(section["rs"])
        code = bytearray(data[start:end])
        # This specimen's import references must be actual absolute-memory CALLs.
        found = [0, 0]
        for pos in range(max(0, len(code) - 5)):
            if code[pos:pos+2] == b"\xff\x15":
                target = u32(code, pos + 2)
                if target in old:
                    idx = old.index(target)
                    p32(code, pos + 2, new[idx])
                    found[idx] += 1
        if found != [1, 1]: raise SystemExit(f"expected one indirect call per IAT slot, saw {found}")
        data[start:end] = code


def mutate(data: bytearray, mode: str) -> dict[str, object]:
    result = parse_imports(data)
    sects = result["sections"]
    imports = result["imports"]
    opt, desc = int(result["optional_offset"]), rva_offset(int(result["import_rva"]), 40, sects)
    old_vas = [int(x["iat_va"]) for x in imports]
    iat_off = int(result["iat_file_offset"])
    if mode == "order":
        a, b = struct.unpack_from("<II", data, iat_off)
        la, lb = struct.unpack_from("<II", data, rva_offset(int(result["ilt_rva"]), 8, sects))
        struct.pack_into("<II", data, iat_off, b, a)
        struct.pack_into("<II", data, rva_offset(int(result["ilt_rva"]), 8, sects), lb, la)
        swap_code_references(data, sects, old_vas, old_vas[::-1])
    elif mode == "iat-location":
        data_section = next((s for s in sects if int(s["flags"]) & 0x80000000), None)
        if data_section is None: raise SystemExit("no writable data section for IAT variation")
        base_rva, raw_size = int(data_section["va"]), int(data_section["rs"])
        base_file = int(data_section["ro"])
        candidates = [off for off in range(0x40, raw_size - 12, 4)
                      if not any(data[base_file+off:base_file+off+12])]
        if not candidates: raise SystemExit("no zero 12-byte file-backed IAT slot in data section")
        delta = candidates[-1]
        new_rva, new_off = base_rva + delta, base_file + delta
        data[new_off:new_off+12] = data[iat_off:iat_off+12]
        p32(data, desc + 16, new_rva)
        p32(data, opt + 96 + 12*8, new_rva)
        p32(data, opt + 96 + 12*8 + 4, 12)
        new_vas = [IMAGE_BASE + new_rva, IMAGE_BASE + new_rva + 4]
        swap_code_references(data, sects, old_vas, new_vas)
    return parse_imports(data)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--output-dir", type=Path, default=Path(os.environ.get("R4_OUTPUT_DIR", Path.home()/".cache/protoos-r4/specimen")))
    ap.add_argument("--mode", choices=("positive", "order", "iat-location", "wrong-result", "fault-read", "invalid-origin"), default="positive")
    args = ap.parse_args()
    tools = {name: llvm_tool(name) for name in ("clang", "linker", "dlltool", "readobj", "objdump")}
    if any(not x for x in tools.values()): raise SystemExit(f"missing pinned LLVM tools: {tools}")
    if WINDOWS_NATIVE:
        versions = "native Windows LLVM 23.1.5"
        tool_versions = {
            "clang": verify_windows_llvm(tools["clang"]),
            "linker": verify_windows_llvm(tools["linker"], linker=True),
            "readobj": verify_windows_llvm(tools["readobj"]),
            "objdump": verify_windows_llvm(tools["objdump"]),
            "dlltool_sha256": sha(Path(tools["dlltool"])),
        }
    else:
        versions = subprocess.check_output(["dpkg-query", "--show", "--showformat=${Package} ${Version}\\n", "clang-18", "lld-18", "llvm-18"], text=True).strip()
        if any(not re.search(rf"^{pkg} {EXPECTED_PACKAGES}$", versions, re.M) for pkg in ("clang-18", "lld-18", "llvm-18")):
            raise SystemExit(f"LLVM package versions differ from pin {EXPECTED_PACKAGES}:\n{versions}")
        tool_versions = {}
    args.output_dir.mkdir(parents=True, exist_ok=True)
    evidence: list[dict[str, object]] = []
    obj, lib = args.output_dir / "minimal.obj", args.output_dir / "kernel32.lib"
    exe = args.output_dir / "minimal-pe32.exe"
    compile_cmd = [tools["clang"], "--target=i686-pc-windows-msvc", "-c", "-O1", "-ffreestanding", "-fno-stack-protector", "-fno-builtin", "-fno-unwind-tables", "-fno-asynchronous-unwind-tables", "-mno-sse", "-mno-mmx", "-msoft-float", "-Wall", "-Wextra", "-Werror"]
    macro = {"wrong-result":"R4_MODE_WRONG_RESULT", "fault-read":"R4_MODE_FAULT_READ", "invalid-origin":"R4_MODE_INVALID_ORIGIN"}.get(args.mode)
    if macro: compile_cmd.append("-D"+macro)
    run(compile_cmd + [str(SOURCE), "-o", str(obj)], evidence)
    # The import library must expose i386 stdcall-decorated linker symbols
    # while retaining the undecorated Win32 names in the PE import table.
    run([tools["dlltool"], "-k", "-m", "i386", "-d", str(DEF), "-l", str(lib)], evidence)
    run([tools["linker"], "/entry:entry", "/subsystem:console", "/nodefaultlib", "/machine:x86", "/safeseh:no", f"/base:0x{IMAGE_BASE:08x}", "/fixed", "/align:4096", "/filealign:512", "/nxcompat", f"/out:{exe}", str(obj), str(lib)], evidence)
    report = parse_imports(bytearray(exe.read_bytes()))
    if report["dll"].upper() != "KERNEL32.DLL" or {x["name"] for x in report["imports"]} != {"GetTickCount", "ExitProcess"}:
        raise SystemExit(f"unexpected linked imports: {report}")
    data = bytearray(exe.read_bytes())
    if args.mode in ("order", "iat-location"): report = mutate(data, args.mode)
    exe.write_bytes(data)
    imports_text = run([tools["readobj"], "--file-headers", "--sections", "--coff-imports", str(exe)], evidence)
    disassembly = run([tools["objdump"], "-d", "--no-show-raw-insn", str(exe)], evidence)
    rust_plan = run(["cargo", "run", "--quiet", "--manifest-path", str(ROOT / "pe32/Cargo.toml"),
                     "--bin", "inspect-pe32", "--", "--r4", str(exe)], evidence)
    if "R4_IMPORT function=GetTickCount" not in rust_plan or "R4_IMPORT function=ExitProcess" not in rust_plan:
        raise SystemExit("Rust R4 parser did not independently accept both specimen imports")
    for imported in report["imports"]:
        if imported["name"] not in imports_text: raise SystemExit(f"LLVM import inspector did not report {imported['name']}")
        va = int(imported["iat_va"])
        if not re.search(rf"call[l]?\s+\*.*{va:08x}|call[l]?\s+\*.*{va:08X}", disassembly, re.I):
            # LLVM's printed syntax varies; the machine bytes are independently enforced above.
            raw = exe.read_bytes()
            text_secs = [s for s in report["sections"] if int(s["flags"]) & 0x20000000]
            if not any(bytes((0xff, 0x15)) + struct.pack("<I", va) in raw[int(s["ro"]):int(s["ro"])+int(s["rs"])] for s in text_secs):
                raise SystemExit(f"no genuine indirect call through IAT VA {va:#010x}")
    output = {"schema":"protoos-r4-specimen-v1", "mode":args.mode, "llvm_packages":versions,
              "tool_paths":tools, "tool_sha256":{name:sha(Path(path)) for name,path in tools.items()},
              "tool_versions":tool_versions,
              "sha256":sha(exe), "bytes":exe.stat().st_size, "entry_rva":f"0x{u32(data, u32(data,0x3c)+24+16):08x}",
              "dll":report["dll"], "import_rva":f"0x{int(report['import_rva']):08x}",
              "import_size":report["import_size"], "imports":report["imports"],
              "dll_name_file_offset":report["dll_name_file_offset"],
              "sections":report["sections"], "commands":evidence}
    (args.output_dir / "specimen-report.json").write_text(json.dumps(output, indent=2, sort_keys=True)+"\n")
    print(json.dumps(output, indent=2, sort_keys=True), flush=True)

if __name__ == "__main__": main()

