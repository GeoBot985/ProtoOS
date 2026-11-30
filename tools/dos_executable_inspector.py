#!/usr/bin/env python3
"""Read-only, bounded inspection of DOS COM/MZ and chained executable headers.

This tool reports structure and byte signatures only. It never executes input.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
import sys
from pathlib import Path


class FormatError(ValueError):
    """An executable header is truncated, malformed, or internally inconsistent."""


def require(data: bytes, offset: int, size: int, label: str) -> None:
    if offset < 0 or size < 0 or offset > len(data) or size > len(data) - offset:
        raise FormatError(f"{label} outside file (offset=0x{offset:x}, size=0x{size:x})")


def u16(data: bytes, offset: int, label: str) -> int:
    require(data, offset, 2, label)
    return struct.unpack_from("<H", data, offset)[0]


def u32(data: bytes, offset: int, label: str) -> int:
    require(data, offset, 4, label)
    return struct.unpack_from("<I", data, offset)[0]


def inspect(data: bytes, filename: str = "") -> dict:
    if not data:
        raise FormatError("empty input")
    result = {
        "schema": "protoos-dos-executable-inspection-v1",
        "file": {"name": Path(filename).name if filename else None,
                 "size": len(data), "sha256": hashlib.sha256(data).hexdigest()},
        "execution_performed": False,
        "structural_identification": {"format": "unknown", "confidence": "unknown"},
        "signatures": [],
        "heuristics": [],
        "unsupported_or_ambiguous": [],
    }
    for marker, label in ((b"DOS4GW", "DOS4GW string"), (b"DOS/4G", "DOS/4G string"),
                          (b"DOS/32A", "DOS/32A string"), (b"CWSDPMI", "CWSDPMI string")):
        offset = data.find(marker)
        if offset >= 0:
            result["signatures"].append({"kind": label, "offset": offset,
                                         "meaning": "byte-string match only; not proof of dependency"})

    if data[:2] == b"MZ":
        require(data, 0, 0x1c, "MZ fixed header")
        last_page = u16(data, 2, "MZ last-page byte count")
        pages = u16(data, 4, "MZ page count")
        relocation_count = u16(data, 6, "MZ relocation count")
        header_paragraphs = u16(data, 8, "MZ header paragraphs")
        min_alloc = u16(data, 0x0a, "MZ minimum allocation")
        max_alloc = u16(data, 0x0c, "MZ maximum allocation")
        initial_ss = u16(data, 0x0e, "MZ initial SS")
        initial_sp = u16(data, 0x10, "MZ initial SP")
        checksum = u16(data, 0x12, "MZ checksum")
        initial_ip = u16(data, 0x14, "MZ initial IP")
        initial_cs = u16(data, 0x16, "MZ initial CS")
        relocation_offset = u16(data, 0x18, "MZ relocation table offset")
        overlay = u16(data, 0x1a, "MZ overlay number")
        if pages == 0 or last_page > 511:
            raise FormatError("invalid MZ page count/last-page byte count")
        declared_size = (pages - 1) * 512 + (last_page or 512)
        header_size = header_paragraphs * 16
        if declared_size < 0x1c or declared_size > len(data):
            raise FormatError("MZ declared file size is smaller than its header or exceeds input")
        if header_size < 0x1c or header_size > declared_size:
            raise FormatError("MZ header size is outside declared executable")
        relocation_bytes = relocation_count * 4
        require(data, relocation_offset, relocation_bytes, "MZ relocation table")
        if relocation_count and (relocation_offset < 0x1c or relocation_offset + relocation_bytes > header_size):
            raise FormatError("MZ relocation table is not contained in declared header")
        load_start = header_size
        load_end = declared_size
        result["structural_identification"] = {"format": "DOS MZ", "confidence": "confirmed"}
        result["mz"] = {
            "header_size_bytes": header_size,
            "declared_file_size_bytes": declared_size,
            "actual_file_size_bytes": len(data),
            "trailing_bytes_after_declared_image": len(data) - declared_size,
            "relocation_count": relocation_count,
            "relocation_table_file_range": [relocation_offset, relocation_offset + relocation_bytes],
            "initial_cs_ip": {"cs": initial_cs, "ip": initial_ip},
            "initial_ss_sp": {"ss": initial_ss, "sp": initial_sp},
            "minimum_allocation_paragraphs": min_alloc,
            "maximum_allocation_paragraphs": max_alloc,
            "overlay_number": overlay,
            "checksum": checksum,
            "load_image_file_range": [load_start, load_end],
        }
        if overlay:
            result["heuristics"].append("nonzero MZ overlay number; overlay handling may be required")
        if len(data) > declared_size:
            result["heuristics"].append("bytes follow the declared MZ image; these may be overlay/trailing data")

        ext_offset = u32(data, 0x3c, "MZ extended-header offset") if len(data) >= 0x40 else 0
        if ext_offset:
            if ext_offset < header_size or ext_offset >= declared_size:
                raise FormatError("MZ extended-header offset is outside the declared load file")
            require(data, ext_offset, 2, "extended executable signature")
            sig = data[ext_offset:ext_offset + 2]
            names = {b"NE": "NE", b"PE": "PE", b"LE": "LE", b"LX": "LX"}
            if sig in names:
                fmt = names[sig]
                result["structural_identification"]["chained_format"] = fmt
                result["structural_identification"]["chained_format_confidence"] = "confirmed signature at MZ e_lfanew"
                result["extended_header"] = {"format": fmt, "file_offset": ext_offset}
                if fmt in ("LE", "LX"):
                    require(data, ext_offset, 0xC4, f"{fmt} fixed header")
                    if data[ext_offset + 2] != 0 or data[ext_offset + 3] != 0:
                        raise FormatError(f"unsupported {fmt} byte or word order")
                    cpu = u16(data, ext_offset + 8, f"{fmt} CPU type")
                    page_count = u32(data, ext_offset + 0x14, f"{fmt} page count")
                    object_offset = u32(data, ext_offset + 0x40, f"{fmt} object table offset")
                    object_count = u32(data, ext_offset + 0x44, f"{fmt} object count")
                    map_offset = u32(data, ext_offset + 0x48, f"{fmt} page map offset")
                    page_size = u32(data, ext_offset + 0x28, f"{fmt} page size")
                    if object_count > 1_000_000 or page_count > 10_000_000:
                        raise FormatError(f"unreasonable {fmt} table count")
                    if page_size == 0:
                        raise FormatError(f"invalid zero {fmt} page size")
                    if object_count and object_offset < 0xC4:
                        raise FormatError(f"{fmt} object table overlaps its fixed header")
                    if page_count and map_offset < 0xC4:
                        raise FormatError(f"{fmt} page map overlaps its fixed header")
                    if object_count:
                        require(data, ext_offset + object_offset, object_count * 24, f"{fmt} object table")
                    page_map_entry_size = 8 if fmt == "LX" else 4
                    if page_count:
                        require(data, ext_offset + map_offset, page_count * page_map_entry_size,
                                f"{fmt} page map")
                    result["extended_header"].update({"cpu_type": cpu, "page_count": page_count,
                        "object_count": object_count, "page_size": page_size,
                        "page_map_entry_size": page_map_entry_size,
                        "object_table_file_offset": ext_offset + object_offset,
                        "page_map_file_offset": ext_offset + map_offset,
                        "metadata_validation": "fixed header and declared object/page-map extents are in file"})
                    if fmt == "LX":
                        shift = u32(data, ext_offset + 0x2c, "LX page shift")
                        result["extended_header"]["page_shift"] = shift
                        if shift > 31:
                            raise FormatError("LX page shift exceeds supported inspection bounds")
            else:
                result["unsupported_or_ambiguous"].append(
                    {"kind": "MZ e_lfanew target", "offset": ext_offset,
                     "signature_hex": sig.hex(), "reason": "unrecognized extended-header signature"})
        if header_size < declared_size:
            stub_end = min(ext_offset, declared_size) if ext_offset > header_size else declared_size
            result["mz"]["dos_stub_file_range"] = [header_size, stub_end]
            result["mz"]["dos_stub_present"] = stub_end > header_size
        return result

    if len(data) <= 0xFEFF and (filename.lower().endswith(".com") or not data.startswith((b"NE", b"PE", b"LE", b"LX"))):
        result["structural_identification"] = {"format": "raw DOS COM candidate", "confidence": "heuristic"}
        result["heuristics"].append("COM has no identifying header; extension/size cannot confirm executable content")
    else:
        result["unsupported_or_ambiguous"].append({"kind": "input", "reason": "not a recognized MZ image"})
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        data = args.input.read_bytes()
        result = inspect(data, args.input.name)
    except (OSError, FormatError) as exc:
        print(f"REJECT: {exc}", file=sys.stderr)
        return 1
    rendered = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(rendered, encoding="utf-8")
    else:
        sys.stdout.write(rendered)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
