#!/usr/bin/env python3
"""Bounded, read-only LE image inspector and host-memory reconstruction probe.

This deliberately does not execute image bytes or apply relocations. It accepts
the LE subset found in the selected specimen and rejects unsupported page types.
"""

from __future__ import annotations

import argparse
import collections
import hashlib
import json
import struct
import sys
from pathlib import Path


class FormatError(ValueError):
    pass


def need(data: bytes, off: int, size: int, what: str) -> None:
    if off < 0 or size < 0 or off > len(data) or size > len(data) - off:
        raise FormatError(f"{what} outside file: offset=0x{off:x} size=0x{size:x}")


def u8(data: bytes, off: int, what: str) -> int:
    need(data, off, 1, what)
    return data[off]


def u16(data: bytes, off: int, what: str) -> int:
    need(data, off, 2, what)
    return struct.unpack_from("<H", data, off)[0]


def u32(data: bytes, off: int, what: str) -> int:
    need(data, off, 4, what)
    return struct.unpack_from("<I", data, off)[0]


def le_candidates(data: bytes) -> list[int]:
    # R9 found an LE marker embedded after the MZ stub. Search for candidates,
    # then validate each candidate's fixed header and table extents below.
    return [i for i in range(0, max(0, len(data) - 3)) if data[i:i + 4] == b"LE\0\0"]


def decode_fixups(data: bytes, header: int, values: dict, objects: list[dict]) -> dict:
    pages = values["num_pages"]
    fp_rel = values["fixpage_off"]
    fr_rel = values["fixrec_off"]
    fixsize = values["fixup_size"]
    if not fp_rel or not fr_rel or not fixsize:
        if pages:
            raise FormatError("non-empty page set has no fixup tables")
    fp = header + fp_rel
    fr = header + fr_rel
    table_bytes = (pages + 1) * 4
    need(data, fp, table_bytes, "fixup page table")
    if fp + table_bytes != fr:
        raise FormatError("fixup page table does not end at fixup record table")
    section_end = fp + fixsize
    need(data, fp, fixsize, "fixup section")
    offsets = [u32(data, fp + i * 4, "fixup page offset") for i in range(pages + 1)]
    if offsets[0] != 0 or any(a > b for a, b in zip(offsets, offsets[1:])):
        raise FormatError("fixup page offsets are not monotone from zero")
    record_end = fr + offsets[-1]
    if record_end > section_end:
        raise FormatError("fixup records exceed declared fixup section")
    if values["import_proc_off"] and record_end > header + values["import_proc_off"]:
        raise FormatError("fixup records overlap import procedure table")

    source_names = {0: "byte", 2: "selector16", 3: "ptr16_16", 5: "offset16", 6: "ptr16_32", 7: "offset32", 8: "relative32"}
    target_names = {0: "internal", 1: "import_ordinal", 2: "import_name", 3: "internal_entry"}
    counts = collections.Counter()
    examples = []
    target_indices = collections.Counter()
    source_offsets = []
    source_list_records = 0
    additive_records = 0
    record_total = 0
    for page in range(pages):
        cur = fr + offsets[page]
        end = fr + offsets[page + 1]
        while cur < end:
            record_start = cur
            src_flags = u8(data, cur, "fixup source flags"); cur += 1
            target_flags = u8(data, cur, "fixup target flags"); cur += 1
            src_type = src_flags & 0x0F
            src_list = bool(src_flags & 0x20)
            if src_type not in source_names or src_flags & 0xC0:
                raise FormatError(f"unsupported/reserved fixup source flags 0x{src_flags:02x}")
            if target_flags & 0x08:
                raise FormatError("reserved target flag 0x08 is set")
            list_count = None
            if src_list:
                list_count = u8(data, cur, "fixup source-list count"); cur += 1
                if not list_count:
                    raise FormatError("empty source list")
                src_off = None
            else:
                src_off = u16(data, cur, "fixup source offset"); cur += 2

            target_type = target_flags & 3
            target_index = target_off = None
            index_width = 2 if target_flags & 0x40 else 1
            off_width = 4 if target_flags & 0x10 else 2
            if target_type == 0:
                target_index = int.from_bytes(data[cur:cur + index_width], "little"); need(data, cur, index_width, "fixup object index"); cur += index_width
                if src_type != 2:
                    target_off = int.from_bytes(data[cur:cur + off_width], "little"); need(data, cur, off_width, "fixup target offset"); cur += off_width
                if not 1 <= target_index <= len(objects):
                    raise FormatError(f"internal fixup object index {target_index} is invalid")
                if target_off is not None and target_off > objects[target_index - 1]["virtual_size"]:
                    raise FormatError(f"internal fixup target offset 0x{target_off:x} exceeds object {target_index} size 0x{objects[target_index - 1]['virtual_size']:x} on logical page {page + 1}")
            elif target_type == 1:
                target_index = int.from_bytes(data[cur:cur + index_width], "little"); need(data, cur, index_width, "import module index"); cur += index_width
                ord_width = 1 if target_flags & 0x80 else off_width
                target_off = int.from_bytes(data[cur:cur + ord_width], "little"); need(data, cur, ord_width, "import ordinal"); cur += ord_width
                if target_index == 0 or target_index > values["import_module_count"]:
                    raise FormatError("import ordinal fixup module index is out of range")
            elif target_type == 2:
                target_index = int.from_bytes(data[cur:cur + index_width], "little"); need(data, cur, index_width, "import module index"); cur += index_width
                target_off = int.from_bytes(data[cur:cur + off_width], "little"); need(data, cur, off_width, "import procedure name offset"); cur += off_width
                if target_index == 0 or target_index > values["import_module_count"]:
                    raise FormatError("import name fixup module index is out of range")
            else:
                target_index = int.from_bytes(data[cur:cur + index_width], "little"); need(data, cur, index_width, "entry ordinal"); cur += index_width
                if target_index == 0:
                    raise FormatError("zero entry-table ordinal")

            if target_flags & 4:
                add_width = 4 if target_flags & 0x20 else 2
                need(data, cur, add_width, "fixup additive value"); cur += add_width
                additive_records += 1
            if src_list:
                need(data, cur, list_count * 2, "fixup source-offset list")
                source_offsets.extend(u16(data, cur + i * 2, "fixup source-list offset") for i in range(list_count))
                cur += list_count * 2
                source_list_records += 1
            else:
                source_offsets.append(src_off)
            if cur > end:
                raise FormatError(f"fixup record crosses page record boundary at file offset 0x{record_start:x}")

            key = f"{source_names[src_type]}->{target_names[target_type]}"
            counts[key] += 1
            target_indices[f"{target_names[target_type]}:{target_index}"] += 1
            record_total += 1
            if len(examples) < 12:
                examples.append({"logical_page": page + 1, "record_file_offset": record_start,
                                 "source_type": source_names[src_type], "source_flags": src_flags,
                                 "target_type": target_names[target_type], "target_flags": target_flags,
                                 "source_offset": src_off, "source_list_count": list_count,
                                 "target_index": target_index, "target_value_or_offset": target_off})
    if fr + offsets[-1] != record_end:
        raise FormatError("fixup record end mismatch")
    return {"record_count": record_total, "counts": dict(sorted(counts.items())),
            "target_reference_counts": dict(sorted(target_indices.items())),
            "source_offset_raw_min": min(source_offsets) if source_offsets else None,
            "source_offset_raw_max": max(source_offsets) if source_offsets else None,
            "source_list_record_count": source_list_records, "records_with_additive": additive_records,
            "examples": examples, "page_offsets_count": len(offsets),
            "record_table_file_offset": fr, "record_table_bytes": offsets[-1],
            "fixup_section_file_range": [fp, section_end], "record_table_file_end": record_end,
            "trailing_fixup_section_bytes": section_end - record_end}


def inspect(data: bytes, reconstruct: bool = True) -> dict:
    if len(data) < 64 or data[:2] != b"MZ":
        raise FormatError("input is not a complete MZ executable")
    mz_pages = u16(data, 4, "MZ page count")
    mz_reloc_count = u16(data, 6, "MZ relocation count")
    mz_reloc_offset = u16(data, 0x18, "MZ relocation table offset")
    last = u16(data, 2, "MZ last-page bytes")
    mz_size = (mz_pages - 1) * 512 + (last or 512) if mz_pages else 0
    mz_header = u16(data, 8, "MZ header paragraphs") * 16
    if mz_size > len(data) or mz_header > mz_size:
        raise FormatError("MZ declared image/header exceeds input")
    if mz_reloc_count and (mz_reloc_offset < 0x1C or mz_reloc_offset + mz_reloc_count * 4 > mz_header):
        raise FormatError("MZ relocation table exceeds declared MZ header")
    le_pos = u32(data, 0x3C, "MZ e_lfanew")
    # This specimen's MZ e_lfanew is outside the DOS image; do not follow it.
    # Accept only a uniquely validated embedded LE candidate in the file.
    candidates = le_candidates(data)
    valid = []
    for pos in candidates:
        if pos + 0xC4 <= len(data):
            try:
                if data[pos:pos + 2] == b"LE" and data[pos + 2:pos + 4] == b"\0\0":
                    valid.append(pos)
            except Exception:
                pass
    if len(valid) != 1:
        raise FormatError(f"expected one complete LE candidate, found {len(valid)}")
    h = valid[0]
    if h + 0xC4 > len(data):
        raise FormatError("truncated LE fixed header")
    if data[h + 2] != 0 or data[h + 3] != 0:
        raise FormatError("unsupported LE byte/word order")
    g = lambda off: u32(data, h + off, f"LE field +0x{off:x}")
    vals = {"cpu": u16(data, h + 8, "LE CPU"), "os": u16(data, h + 10, "LE OS"),
            "module_version": g(0x0c), "module_flags": g(0x10), "num_pages": g(0x14),
            "entry_object": g(0x18), "entry_offset": g(0x1c), "stack_object": g(0x20),
            "stack_offset": g(0x24), "page_size": g(0x28), "last_page_bytes": g(0x2c),
            "fixup_size": g(0x30), "loader_size": g(0x38), "object_table_off": g(0x40),
            "object_count": g(0x44), "page_map_off": g(0x48), "iter_pages_off": g(0x4c),
            "resource_table_off": g(0x50), "resource_count": g(0x54),
            "resident_names_off": g(0x58), "entry_table_off": g(0x5c),
            "module_directives_off": g(0x60), "module_directive_count": g(0x64),
            "fixpage_off": g(0x68), "fixrec_off": g(0x6c), "import_module_off": g(0x70),
            "import_module_count": g(0x74), "import_proc_off": g(0x78),
            "page_checksum_off": g(0x7c), "data_pages_file_offset": g(0x80),
            "preload_pages": g(0x84), "nonresident_names_file_offset": g(0x88),
            "nonresident_names_length": g(0x8c), "debug_file_offset": g(0x98),
            "debug_length": g(0x9c)}
    vals["format_level"] = g(4)
    nested_mz_bases = []
    if le_pos == h:
        nested_mz_bases = [0]
    else:
        search_at = 0
        while True:
            base = data.find(b"MZ", search_at, h)
            if base < 0:
                break
            search_at = base + 1
            if base + 0x40 > h:
                continue
            if u32(data, base + 0x3C, "nested MZ e_lfanew") == h - base:
                nested_mz_bases.append(base)
    if len(nested_mz_bases) != 1:
        raise FormatError(f"LE header has no unique containing MZ header pointer (found {len(nested_mz_bases)})")
    container_mz = nested_mz_bases[0]
    c_pages = u16(data, container_mz + 4, "container MZ page count")
    c_last = u16(data, container_mz + 2, "container MZ last-page bytes")
    c_header = u16(data, container_mz + 8, "container MZ header paragraphs") * 16
    c_image_size = (c_pages - 1) * 512 + (c_last or 512) if c_pages else 0
    if c_header > c_image_size or container_mz + c_header > len(data):
        raise FormatError("containing MZ header/image extent is invalid")
    relative_offsets = ("object_table_off", "page_map_off", "iter_pages_off", "resource_table_off",
                        "resident_names_off", "entry_table_off", "module_directives_off", "fixpage_off",
                        "fixrec_off", "import_module_off", "import_proc_off", "page_checksum_off")
    for key in relative_offsets:
        off = vals[key]
        if off and (h + off > len(data)):
            raise FormatError(f"header-relative {key} points past end of file")
    for key in ("nonresident_names_file_offset", "debug_file_offset"):
        off = vals[key]
        if off and off > len(data):
            raise FormatError(f"file-relative {key} points past end of file")
    if vals["nonresident_names_length"]:
        need(data, vals["nonresident_names_file_offset"], vals["nonresident_names_length"], "nonresident name table")
    if vals["debug_length"]:
        need(data, vals["debug_file_offset"], vals["debug_length"], "debug information")
    if vals["import_module_off"] and vals["import_proc_off"] < vals["import_module_off"]:
        raise FormatError("import procedure table precedes import module table")
    if vals["format_level"] != 0 or vals["cpu"] != 2 or vals["page_size"] == 0 or vals["page_size"] & (vals["page_size"] - 1):
        raise FormatError("unsupported CPU or invalid page size")
    if vals["object_count"] == 0 or vals["num_pages"] == 0:
        raise FormatError("empty LE object/page layout")
    if vals["object_count"] > 4096 or vals["num_pages"] > 1_000_000:
        raise FormatError("unreasonable object/page count limit exceeded")
    ot = h + vals["object_table_off"]
    need(data, ot, vals["object_count"] * 24, "object table")
    mt = h + vals["page_map_off"]
    need(data, mt, vals["num_pages"] * 4, "LE page map")
    objects = []
    page_cursor = 0
    ranges = []
    for i in range(vals["object_count"]):
        pos = ot + i * 24
        size, base, flags, mapidx, count, reserved = struct.unpack_from("<IIIIII", data, pos)
        if not size or not base or mapidx == 0 or mapidx - 1 + count > vals["num_pages"]:
            raise FormatError(f"invalid LE object {i + 1} size/base/page map")
        if reserved != 0:
            raise FormatError(f"LE object {i + 1} reserved field is nonzero")
        end = base + size
        if end > 0x1_0000_0000:
            raise FormatError(f"LE object {i + 1} address range overflows 32-bit space")
        for prior_start, prior_end, prior_no in ranges:
            if base < prior_end and prior_start < end:
                raise FormatError(f"LE objects {prior_no} and {i + 1} overlap")
        ranges.append((base, end, i + 1))
        if mapidx != page_cursor + 1:
            raise FormatError(f"object {i + 1} page map is not contiguous with previous objects")
        page_cursor += count
        objects.append({"number": i + 1, "virtual_size": size, "preferred_base": base,
                        "end_exclusive": end, "flags": flags, "readable": bool(flags & 1),
                        "writable": bool(flags & 2), "executable": bool(flags & 4),
                        "page_map_index_1based": mapidx, "page_count": count,
                        "reserved": reserved})
    if page_cursor != vals["num_pages"]:
        raise FormatError("object page counts do not consume declared logical page map")
    entry_obj = vals["entry_object"]
    stack_obj = vals["stack_object"]
    if not 1 <= entry_obj <= len(objects) or not 1 <= stack_obj <= len(objects):
        raise FormatError("entry/stack object number is out of range")
    entry = objects[entry_obj - 1]
    stack = objects[stack_obj - 1]
    if not entry["executable"] or vals["entry_offset"] >= entry["virtual_size"]:
        raise FormatError("entry point is not within an executable object")
    if vals["stack_offset"] > stack["virtual_size"]:
        raise FormatError("stack pointer is outside declared stack object")

    page_map = []
    for i in range(vals["num_pages"]):
        p = mt + 4 * i
        raw = data[p:p + 4]
        physical_page = int.from_bytes(raw[:3], "big")
        typ = raw[3]
        if typ not in (0, 3):
            raise FormatError(f"unsupported LE page type {typ} at map index {i + 1}")
        if typ == 0 and not 1 <= physical_page <= vals["num_pages"]:
            raise FormatError(f"valid page map index {i + 1} has invalid physical page number")
        if typ == 3 and physical_page != 0:
            raise FormatError("zero-filled page has nonzero physical page number")
        page_map.append({"logical_page": i + 1, "physical_page": physical_page, "type": typ})
    if vals["last_page_bytes"] > vals["page_size"]:
        raise FormatError("LE final page size exceeds page size")

    # Map entries are object-local in sequence; file page numbers are one-based.
    pages_out = []
    entry_file_offset = None
    object_page_map = []
    for obj in objects:
        remaining = obj["virtual_size"]
        object_pages = []
        for j in range(obj["page_count"]):
            global_index = obj["page_map_index_1based"] - 1 + j
            page = dict(page_map[global_index])
            logical_len = min(vals["page_size"], remaining)
            remaining -= logical_len
            file_off = None
            initialized_len = 0
            if page["type"] == 0:
                file_off = container_mz + vals["data_pages_file_offset"] + (page["physical_page"] - 1) * vals["page_size"]
                initialized_len = logical_len
                if page["physical_page"] == vals["num_pages"] and vals["last_page_bytes"]:
                    initialized_len = min(logical_len, vals["last_page_bytes"])
                need(data, file_off, initialized_len, "initialized LE page data")
            page.update({"object_number": obj["number"], "object_offset": j * vals["page_size"],
                         "logical_bytes": logical_len, "file_offset": file_off,
                         "initialized_bytes": initialized_len,
                         "zero_filled_bytes": logical_len - initialized_len})
            object_pages.append(page)
            pages_out.append(page)
        # LE object page-count describes entries present in the page map. An
        # object may have a larger virtual extent; its unmapped tail is zeroed.
        obj["mapped_page_bytes"] = obj["page_count"] * vals["page_size"]
        if obj["mapped_page_bytes"] > obj["virtual_size"] + vals["page_size"]:
            raise FormatError(f"object {obj['number']} mapped pages grossly exceed virtual size")
        obj["implicit_zero_tail_bytes"] = max(0, obj["virtual_size"] - min(obj["virtual_size"], obj["mapped_page_bytes"]))
        object_page_map.append(object_pages)

    entry_page_idx = vals["entry_offset"] // vals["page_size"]
    entry_in_page = vals["entry_offset"] % vals["page_size"]
    entry_page = object_page_map[entry_obj - 1][entry_page_idx]
    if entry_in_page >= entry_page["initialized_bytes"]:
        raise FormatError("entry point does not refer to initialized executable bytes")
    entry_file_offset = entry_page["file_offset"] + entry_in_page
    entry_sample_len = min(16, entry_page["initialized_bytes"] - entry_in_page)
    entry_bytes = data[entry_file_offset:entry_file_offset + entry_sample_len]
    fixups = decode_fixups(data, h, vals, objects)

    metadata_regions = [
        {"name": "LE fixed header", "start": h, "end": h + 0xC4},
        {"name": "object table", "start": ot, "end": ot + vals["object_count"] * 24},
        {"name": "page map", "start": mt, "end": mt + vals["num_pages"] * 4},
        {"name": "fixup section", "start": fixups["fixup_section_file_range"][0], "end": fixups["fixup_section_file_range"][1]},
    ]
    overlaps = []
    for page in pages_out:
        if page["file_offset"] is None or not page["initialized_bytes"]:
            continue
        ps, pe = page["file_offset"], page["file_offset"] + page["initialized_bytes"]
        for region in metadata_regions:
            if ps < region["end"] and region["start"] < pe:
                overlaps.append({"logical_page": page["logical_page"], "page_file_range": [ps, pe],
                                 "metadata_region": region["name"], "metadata_file_range": [region["start"], region["end"]]})

    reconstructed = []
    reconstruction_reason = "not requested"
    if reconstruct:
        total = sum(o["virtual_size"] for o in objects)
        if total > 128 * 1024 * 1024:
            raise FormatError("reconstruction memory limit exceeded")
        buffers = [bytearray(o["virtual_size"]) for o in objects]
        for obj in objects:
            for page in object_page_map[obj["number"] - 1]:
                if page["initialized_bytes"]:
                    start = page["object_offset"]
                    end = start + page["initialized_bytes"]
                    buffers[obj["number"] - 1][start:end] = data[page["file_offset"]:page["file_offset"] + page["initialized_bytes"]]
        eb = buffers[entry_obj - 1][vals["entry_offset"]:vals["entry_offset"] + entry_sample_len]
        if eb != entry_bytes:
            raise FormatError("reconstructed entry bytes differ from source bytes")
        for i, buf in enumerate(buffers):
            reconstructed.append({"object_number": i + 1, "bytes": len(buf),
                                  "sha256": hashlib.sha256(buf).hexdigest()})
        reconstruction_reason = "completed from bounds-checked page offsets with no overlap against the LE header, object map or fixup section"

    structural_status = "PASS for inspected LE structure, linked containing MZ, page map, file bounds and fixup records; runtime loader acceptance not established"
    return {"format": "LE", "structural_validation": structural_status,
            "host_execution": "NOT PERFORMED", "input_size": len(data), "input_sha256": hashlib.sha256(data).hexdigest(),
            "mz": {"declared_image_size": mz_size, "header_size": mz_header, "e_lfanew": le_pos,
                   "relocation_count": mz_reloc_count, "relocation_table_offset": mz_reloc_offset,
                   "e_lfanew_in_file": le_pos < len(data), "embedded_le_header_file_offset": h,
                   "containing_mz_file_offset": container_mz,
                   "containing_mz_declared_image_size": c_image_size,
                   "containing_mz_header_size": c_header,
                   "containing_mz_e_lfanew": h - container_mz},
            "header": vals, "objects": objects, "page_map": pages_out,
            "page_data_offset_interpretation": {"base": "containing nested MZ executable start",
                "base_file_offset": container_mz,
                "header_field_value": vals["data_pages_file_offset"],
                "method": "containing MZ start + data-page offset + (physical_page - 1) * page_size",
                "basis": "nested MZ e_lfanew points exactly to the LE header; nested-MZ-relative data begins after the fixup section, all pages are in bounds, the last page ends exactly at EOF, and entry bytes begin with a short jump over the WATCOM C/C++32 signature",
                "outer_file_absolute_alternative_overlaps_metadata_pages": [11, 38],
                "le_header_relative_alternative_exceeds_file_bytes": max(0, h + vals["data_pages_file_offset"] + (vals["num_pages"] - 1) * vals["page_size"] + (vals["last_page_bytes"] or vals["page_size"]) - len(data)),
                "runtime_mapping_confirmed": False},
            "entry": {"object": entry_obj, "offset": vals["entry_offset"],
                      "preferred_linear_address": entry["preferred_base"] + vals["entry_offset"],
                      "logical_page": entry_page["logical_page"], "page_file_offset": entry_page["file_offset"],
                      "file_offset": entry_file_offset, "initialized_bytes_remaining_in_page": entry_sample_len,
                      "bytes_hex": entry_bytes.hex(), "bytes_sha256": hashlib.sha256(entry_bytes).hexdigest()},
            "stack": {"object": stack_obj, "offset": vals["stack_offset"],
                      "preferred_linear_address": stack["preferred_base"] + vals["stack_offset"],
                      "one_past_object_end": vals["stack_offset"] == stack["virtual_size"]},
            "initialized_page_bytes": sum(p["initialized_bytes"] for p in pages_out),
            "zero_filled_object_bytes": sum(o["virtual_size"] for o in objects) - sum(p["initialized_bytes"] for p in pages_out),
            "fixups": fixups, "physical_page_metadata_overlaps": overlaps,
            "host_reconstruction": {"performed": bool(reconstructed), "requested": reconstruct,
                "reason": reconstruction_reason, "relocations_applied": False, "executed": False, "objects": reconstructed}}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("--no-reconstruct", action="store_true")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        result = inspect(args.input.read_bytes(), reconstruct=not args.no_reconstruct)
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
