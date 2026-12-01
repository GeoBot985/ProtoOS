#!/usr/bin/env python3
"""Bounded, non-executing validation of a conservative 386 LE image layout."""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

import dos_executable_inspector as mz_inspector

SCHEMA = "protoos-le-load-plan-v1"
INSPECTOR_VERSION = "protoos-dos-executable-inspection-v1"
MAX_OBJECTS = 4096
MAX_LOGICAL_PAGES = 32768
MAX_PAGE_SIZE = 65536
MAX_OBJECT_VIRTUAL_SIZE = 64 * 1024 * 1024
MAX_TOTAL_VIRTUAL_SIZE = 128 * 1024 * 1024
MAX_FIXUP_SECTION = 8 * 1024 * 1024
MAX_PLAN_RECORDS = 32768
U32_MAX = 0xFFFFFFFF
PAGE_VALID = 0
PAGE_ITERATED = 1
PAGE_INVALID = 2
PAGE_ZEROED = 3


class LayoutError(ValueError):
    """Malformed or over-limit LE metadata."""


def _u32(data: bytes, off: int, label: str) -> int:
    mz_inspector.require(data, off, 4, label)
    return int.from_bytes(data[off:off + 4], "little")


def _checked_u32_add(a: int, b: int, label: str) -> int:
    if a < 0 or b < 0 or a > U32_MAX or b > U32_MAX or a + b > U32_MAX + 1:
        raise LayoutError(f"{label} exceeds 32-bit address/offset range")
    return a + b


def _range(start: int, size: int, file_size: int, label: str) -> tuple[int, int]:
    if start < 0 or size < 0 or start > file_size or size > file_size - start:
        raise LayoutError(f"{label} outside file (offset=0x{start:x}, size=0x{size:x})")
    return start, start + size


def _overlap(a: tuple[int, int], b: tuple[int, int]) -> bool:
    return a[0] < b[1] and b[0] < a[1]


def _read_object_records(data: bytes, start: int, count: int) -> list[dict]:
    records = []
    for index in range(count):
        off = start + index * 24
        _range(off, 24, len(data), f"LE object {index + 1}")
        size = _u32(data, off, "LE object virtual size")
        base = _u32(data, off + 4, "LE object relocation base")
        flags = _u32(data, off + 8, "LE object flags")
        map_index = _u32(data, off + 12, "LE object page-map index")
        map_count = _u32(data, off + 16, "LE object page-map count")
        reserved = _u32(data, off + 20, "LE object reserved field")
        records.append({"index": index + 1, "virtual_size": size,
                        "relocation_base": base, "flags": flags,
                        "page_map_index": map_index, "page_map_count": map_count,
                        "reserved": reserved})
    return records


def build_load_plan(data: bytes, filename: str = "", max_input_size: int = mz_inspector.DEFAULT_MAX_INPUT_SIZE) -> dict:
    """Return a deterministic metadata-only load plan; never maps or executes bytes."""
    identity = {"name": Path(filename).name if filename else None,
                "size_bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    base = {"schema": SCHEMA, "format": "LE", "execution_performed": False,
            "guest_memory_allocated": False, "input": identity,
            "inspector_version": INSPECTOR_VERSION,
            "supported_subset": "little-endian format-level-0 386 LE; bounded object/page tables; ordinary file-backed pages and zero-filled pages/tails; entry/stack metadata; fixup-table offsets only; no record decoding or relocation application",
            "objects": [], "page_mappings": [], "entry": {}, "stack": {},
            "fixups": {"metadata_validated": False, "records_semantically_decoded": False,
                       "relocations_applied": False, "page_ranges": []},
            "unsupported_features": [], "errors": [], "totals": {}}
    try:
        inspected = mz_inspector.inspect(data, filename, max_input_size)
        ext = inspected.get("extended_header")
        if not ext or ext.get("format") != "LE":
            base["status"] = "UNSUPPORTED_FORMAT"
            base["unsupported_features"].append("input is not a recognized MZ-wrapped LE image")
            return base
        h = ext["file_offset"]
        _range(h, 0xC4, len(data), "LE fixed header")
        if data[h + 2] != 0 or data[h + 3] != 0:
            raise LayoutError("only little-endian LE is supported")
        format_level = _u32(data, h + 4, "LE format level")
        cpu = int.from_bytes(data[h + 8:h + 10], "little")
        os_type = int.from_bytes(data[h + 10:h + 12], "little")
        flags = _u32(data, h + 0x10, "LE module flags")
        page_count = _u32(data, h + 0x14, "LE page count")
        entry_object = _u32(data, h + 0x18, "LE entry object")
        entry_offset = _u32(data, h + 0x1C, "LE entry offset")
        stack_object = _u32(data, h + 0x20, "LE stack object")
        stack_offset = _u32(data, h + 0x24, "LE stack offset")
        page_size = _u32(data, h + 0x28, "LE page size")
        last_page_bytes = _u32(data, h + 0x2C, "LE last-page byte count")
        fixup_size = _u32(data, h + 0x30, "LE fixup section size")
        object_rel = _u32(data, h + 0x40, "LE object-table offset")
        object_count = _u32(data, h + 0x44, "LE object count")
        map_rel = _u32(data, h + 0x48, "LE page-map offset")
        fixpage_rel = _u32(data, h + 0x68, "LE fixup-page-table offset")
        fixrec_rel = _u32(data, h + 0x6C, "LE fixup-record-table offset")
        import_module_rel = _u32(data, h + 0x70, "LE import-module-table offset")
        import_module_count = _u32(data, h + 0x74, "LE import-module count")
        import_proc_rel = _u32(data, h + 0x78, "LE import-procedure-table offset")
        data_pages_offset = _u32(data, h + 0x80, "LE data-pages file offset")
        iterated_rel = _u32(data, h + 0x4C, "LE iterated-data-map offset")
        if format_level != 0 or cpu != 2:
            base["status"] = "UNSUPPORTED_FORMAT"
            base["unsupported_features"].append(f"requires LE format level 0 and 386 CPU (found level={format_level}, cpu={cpu})")
            return base
        if not page_count or page_count > MAX_LOGICAL_PAGES:
            raise LayoutError(f"LE page count outside supported limit 1..{MAX_LOGICAL_PAGES}")
        if not object_count or object_count > MAX_OBJECTS:
            raise LayoutError(f"LE object count outside supported limit 1..{MAX_OBJECTS}")
        if page_size < 512 or page_size > MAX_PAGE_SIZE or page_size & (page_size - 1):
            raise LayoutError("LE page size must be a power of two between 512 and 65536")
        if last_page_bytes > page_size:
            raise LayoutError("LE last-page byte count exceeds page size")
        if fixup_size > MAX_FIXUP_SECTION:
            raise LayoutError(f"LE fixup section exceeds {MAX_FIXUP_SECTION}-byte limit")
        if object_rel < 0xC4 or map_rel < 0xC4:
            raise LayoutError("LE object table/page map overlaps the fixed header")
        object_table = _checked_u32_add(h, object_rel, "LE object-table file offset")
        map_table = _checked_u32_add(h, map_rel, "LE page-map file offset")
        object_range = _range(object_table, object_count * 24, len(data), "LE object table")
        map_range = _range(map_table, page_count * 4, len(data), "LE page map")
        fixed_range = (h, h + 0xC4)
        if _overlap(object_range, map_range) or _overlap(object_range, fixed_range) or _overlap(map_range, fixed_range):
            raise LayoutError("LE fixed header, object table and page map overlap")
        objects = _read_object_records(data, object_table, object_count)
        total_virtual = 0
        declared_ranges = []
        page_ranges = []
        previous_map_end = 1
        for obj in objects:
            i = obj["index"]
            size, base_addr = obj["virtual_size"], obj["relocation_base"]
            mindex, mcount = obj["page_map_index"], obj["page_map_count"]
            if not size:
                raise LayoutError(f"LE object {i} has zero virtual size")
            if size > MAX_OBJECT_VIRTUAL_SIZE:
                raise LayoutError(f"LE object {i} exceeds per-object virtual-size limit")
            total_virtual += size
            if total_virtual > MAX_TOTAL_VIRTUAL_SIZE:
                raise LayoutError("aggregate LE virtual size exceeds supported limit")
            if _checked_u32_add(base_addr, size, f"LE object {i} address range") > U32_MAX + 1:
                raise LayoutError(f"LE object {i} address range overflows 32-bit space")
            if obj["reserved"] != 0:
                raise LayoutError(f"LE object {i} reserved field is nonzero")
            needed_pages = (size + page_size - 1) // page_size
            if mcount > needed_pages:
                raise LayoutError(f"LE object {i} has more mapped pages than its virtual size")
            if mcount:
                if not mindex or mindex > page_count or mcount > page_count - mindex + 1:
                    raise LayoutError(f"LE object {i} page-map range is outside the table")
                start, end = mindex, mindex + mcount
                if start != previous_map_end:
                    raise LayoutError("LE object page-map ranges must be ordered and cover the declared map without gaps")
                previous_map_end = end
                page_ranges.append((start, end, i))
            elif mindex not in (0, previous_map_end, page_count + 1):
                raise LayoutError(f"LE object {i} has an invalid empty page-map index")
            obj["needed_logical_pages"] = needed_pages
            obj["declared_linear_range"] = [base_addr, base_addr + size]
            obj["attributes"] = {"readable": bool(obj["flags"] & 1),
                                  "writable": bool(obj["flags"] & 2),
                                  "executable": bool(obj["flags"] & 4),
                                  "resource": bool(obj["flags"] & 8),
                                  "discardable": bool(obj["flags"] & 0x10),
                                  "shared": bool(obj["flags"] & 0x20),
                                  "preload": bool(obj["flags"] & 0x40),
                                  "invalid_pages_attribute": bool(obj["flags"] & 0x80),
                                  "raw_flags_hex": f"0x{obj['flags']:08x}"}
            if obj["flags"] & ~0xFFFF:
                base["unsupported_features"].append(f"object {i} has high-order flags outside the understood 16-bit LE attribute field")
            if obj["flags"] & 0x8000:
                base["unsupported_features"].append(f"object {i} requests I/O privilege-level semantics")
        if previous_map_end != page_count + 1:
            raise LayoutError("object page-map ranges do not consume the declared page map")
        sorted_ranges = sorted((o["relocation_base"], o["relocation_base"] + o["virtual_size"], o["index"]) for o in objects)
        for a, b in zip(sorted_ranges, sorted_ranges[1:]):
            if a[1] > b[0]:
                base["unsupported_features"].append(f"objects {a[2]} and {b[2]} overlap in declared linear address space")
        if len(objects) > MAX_PLAN_RECORDS or page_count > MAX_PLAN_RECORDS:
            raise LayoutError("LE load-plan record limit exceeded")
        # LE page numbers are 24-bit, one-based file-page identifiers. The LE
        # data-pages offset is file-relative; LX uses a different 8-byte map.
        logical_entries = []
        for idx in range(page_count):
            off = map_table + idx * 4
            raw = data[off:off + 4]
            physical_page = int.from_bytes(raw[:3], "big")
            page_type = raw[3]
            logical_entries.append((physical_page, page_type))
        physical_ids = sorted({number for number, kind in logical_entries
                               if kind == PAGE_VALID and number != 0})
        max_physical_page = physical_ids[-1] if physical_ids else 0
        physical_numbering_supported = not physical_ids or len(physical_ids) == max_physical_page
        if not physical_numbering_supported:
            base["unsupported_features"].append("sparse physical file-page numbering is not supported")
        physical_data_size = (0 if not max_physical_page else
                              (max_physical_page - 1) * page_size + (last_page_bytes or page_size))
        data_end = _checked_u32_add(data_pages_offset, physical_data_size, "LE data-pages extent")
        data_range = _range(data_pages_offset, data_end - data_pages_offset, len(data), "LE data-pages section")
        metadata_ranges = [("fixed header", fixed_range), ("object table", object_range), ("page map", map_range)]
        if any(_overlap(data_range, r) for _, r in metadata_ranges):
            raise LayoutError("LE data-pages section overlaps header or loader metadata")
        for name, r in metadata_ranges:
            for other_name, other in metadata_ranges:
                if name < other_name and _overlap(r, other):
                    raise LayoutError(f"LE {name} overlaps {other_name}")
        total_file_backed = 0
        total_zero = 0
        mappings = []
        for obj in objects:
            mapped = obj["page_map_count"]
            map_start = obj["page_map_index"] - 1 if mapped else 0
            for logical_index in range(obj["needed_logical_pages"]):
                if len(mappings) >= MAX_PLAN_RECORDS:
                    raise LayoutError("LE load-plan record limit exceeded")
                object_offset = logical_index * page_size
                valid_length = min(page_size, obj["virtual_size"] - object_offset)
                mapping = {"object_index": obj["index"], "logical_page_index": logical_index + 1,
                           "object_offset": object_offset,
                           "declared_linear_address": obj["relocation_base"] + object_offset,
                           "valid_byte_length": valid_length, "file_backed_range": None,
                           "zero_fill_range_within_page": None,
                           "page_semantics": "implicit_zero_fill" if logical_index >= mapped else None,
                           "loadable_by_supported_subset": True}
                if logical_index >= mapped:
                    mapping["zero_fill_range_within_page"] = [0, valid_length]
                    total_zero += valid_length
                    mappings.append(mapping)
                    continue
                physical_page, page_type = logical_entries[map_start + logical_index]
                mapping["physical_page_number"] = physical_page
                mapping["page_type"] = page_type
                if page_type == PAGE_VALID:
                    if physical_page == 0:
                        raise LayoutError("LE file-backed page reference is zero")
                    page_start = _checked_u32_add(data_pages_offset, (physical_page - 1) * page_size,
                                                  "LE file page offset")
                    physical_len = (last_page_bytes or page_size) if physical_page == max_physical_page else page_size
                    _range(page_start, physical_len, len(data), f"LE physical page {physical_page}")
                    file_len = min(valid_length, physical_len)
                    if file_len:
                        mapping["file_backed_range"] = [page_start, page_start + file_len]
                    if not physical_numbering_supported:
                        mapping["loadable_by_supported_subset"] = False
                    if file_len < valid_length:
                        mapping["zero_fill_range_within_page"] = [file_len, valid_length]
                        mapping["page_semantics"] = "file_backed_with_zero_tail"
                        total_zero += valid_length - file_len
                    else:
                        mapping["page_semantics"] = "file_backed"
                    total_file_backed += file_len
                elif page_type == PAGE_ZEROED:
                    if physical_page != 0:
                        raise LayoutError("LE zero-filled page must not identify a file page")
                    mapping["zero_fill_range_within_page"] = [0, valid_length]
                    mapping["page_semantics"] = "zero_filled"
                    total_zero += valid_length
                elif page_type == PAGE_INVALID:
                    if physical_page != 0:
                        raise LayoutError("LE invalid page must not identify a file page")
                    mapping["page_semantics"] = "invalid_page"
                    mapping["loadable_by_supported_subset"] = False
                    base["unsupported_features"].append(f"object {obj['index']} logical page {logical_index + 1} is invalid")
                elif page_type == PAGE_ITERATED:
                    mapping["page_semantics"] = "iterated_page_not_expanded"
                    mapping["loadable_by_supported_subset"] = False
                    base["unsupported_features"].append(f"object {obj['index']} logical page {logical_index + 1} uses unsupported iterated-page encoding")
                else:
                    mapping["page_semantics"] = f"unsupported_page_type_{page_type}"
                    mapping["loadable_by_supported_subset"] = False
                    base["unsupported_features"].append(f"object {obj['index']} logical page {logical_index + 1} has unsupported page type {page_type}")
                mappings.append(mapping)

        # Entry and stack addresses are preferred-layout values only; no process
        # address space, selector, physical frame, or page table is created.
        if not 1 <= entry_object <= object_count:
            raise LayoutError("LE entry object reference is invalid")
        entry_obj = objects[entry_object - 1]
        if entry_offset >= entry_obj["virtual_size"]:
            raise LayoutError("LE entry offset lies outside its object")
        if not entry_obj["flags"] & 4:
            base["unsupported_features"].append("LE entry object is not marked executable")
        if not 1 <= stack_object <= object_count:
            raise LayoutError("LE stack object reference is invalid")
        stack_obj = objects[stack_object - 1]
        if stack_offset > stack_obj["virtual_size"]:
            raise LayoutError("LE stack offset lies outside its object")
        if not stack_obj["flags"] & 2:
            base["unsupported_features"].append("LE stack object is not marked writable")
        base["entry"] = {"object_index": entry_object, "offset": entry_offset,
                          "declared_linear_address": entry_obj["relocation_base"] + entry_offset,
                          "within_executable_object": bool(entry_obj["flags"] & 4)}
        stack_address = stack_obj["relocation_base"] + stack_offset
        if stack_address > U32_MAX:
            base["unsupported_features"].append("declared stack boundary is one-past the 32-bit linear address space")
        base["stack"] = {"object_index": stack_object, "offset": stack_offset,
                          "one_past_object_end": stack_offset == stack_obj["virtual_size"],
                          "declared_linear_address": stack_address,
                          "within_writable_object": bool(stack_obj["flags"] & 2)}

        fixup_detail = _validate_fixups(data, h, page_count, fixup_size,
                                        _u32(data, h + 0x68, "LE fixup-page-table offset"),
                                        _u32(data, h + 0x6C, "LE fixup-record-table offset"),
                                        metadata_ranges, data_range)
        base["fixups"] = fixup_detail
        if fixup_detail["record_table_bytes"]:
            base["unsupported_features"].append("non-empty fixup records are bounded but not semantically decoded or applied")
        if import_module_count:
            base["unsupported_features"].append("external import-module resolution is not implemented")
        if iterated_rel:
            base["unsupported_features"].append("iterated-data map is present; iterated page expansion is not implemented")
        base["objects"] = objects
        base["page_mappings"] = mappings
        base["totals"] = {"object_virtual_bytes_sum": total_virtual,
                           "declared_linear_span_bytes": max(r[1] for r in sorted_ranges) - min(r[0] for r in sorted_ranges),
                           "file_backed_bytes": total_file_backed,
                           "uninitialized_zero_fill_bytes": total_zero,
                           "logical_page_mappings": len(mappings),
                           "guest_memory_allocated": False}
        base["header"] = {"file_offset": h, "format_level": format_level, "cpu_type": cpu,
                          "os_type": os_type, "module_flags": flags, "page_count": page_count,
                          "page_size": page_size, "last_page_bytes": last_page_bytes,
                          "data_pages_file_offset": data_pages_offset,
                          "object_table_file_range": list(object_range),
                          "page_map_file_range": list(map_range),
                          "import_module_count": import_module_count,
                          "import_module_table_offset": import_module_rel,
                          "import_procedure_table_offset": import_proc_rel}
        base["status"] = "VALID_WITH_UNSUPPORTED_FEATURES" if base["unsupported_features"] else "VALID_SUPPORTED_LAYOUT"
        return base
    except (mz_inspector.FormatError, LayoutError) as exc:
        base["status"] = "MALFORMED_LAYOUT"
        base["errors"].append(str(exc))
        return base


def _validate_fixups(data: bytes, header: int, page_count: int, fixup_size: int,
                     fixpage_rel: int, fixrec_rel: int,
                     metadata_ranges: list[tuple[str, tuple[int, int]]],
                     data_range: tuple[int, int]) -> dict:
    result = {"metadata_validated": False, "records_semantically_decoded": False,
              "relocations_applied": False, "page_ranges": [],
              "section_file_range": None, "record_table_bytes": 0}
    if fixup_size == 0:
        if fixpage_rel or fixrec_rel:
            raise LayoutError("empty LE fixup section has nonzero table offsets")
        result["metadata_validated"] = True
        result["page_ranges"] = [[0, 0] for _ in range(page_count)]
        return result
    if not fixpage_rel or not fixrec_rel:
        raise LayoutError("non-empty LE fixup section is missing a table offset")
    if fixup_size > MAX_FIXUP_SECTION:
        raise LayoutError("LE fixup section exceeds supported limit")
    fixpage = _checked_u32_add(header, fixpage_rel, "LE fixup-page-table file offset")
    fixrec = _checked_u32_add(header, fixrec_rel, "LE fixup-record-table file offset")
    page_table_bytes = (page_count + 1) * 4
    page_table_range = _range(fixpage, page_table_bytes, len(data), "LE fixup page table")
    section_range = _range(fixpage, fixup_size, len(data), "LE fixup section")
    if fixrec != page_table_range[1]:
        raise LayoutError("LE fixup record table does not immediately follow the page-offset table")
    if fixrec > section_range[1]:
        raise LayoutError("LE fixup record table begins outside fixup section")
    for name, span in metadata_ranges:
        if _overlap(section_range, span):
            raise LayoutError(f"LE fixup section overlaps {name}")
    if _overlap(section_range, data_range):
        raise LayoutError("LE fixup section overlaps data pages")
    offsets = [_u32(data, fixpage + i * 4, "LE fixup page offset") for i in range(page_count + 1)]
    if offsets[0] != 0:
        raise LayoutError("LE fixup-page offsets must start at zero")
    if any(a > b for a, b in zip(offsets, offsets[1:])):
        raise LayoutError("LE fixup-page offsets are not monotone")
    record_bytes = section_range[1] - fixrec
    if offsets[-1] > record_bytes:
        raise LayoutError("LE per-page fixup ranges exceed fixup section")
    for i, (start, end) in enumerate(zip(offsets, offsets[1:]), start=1):
        result["page_ranges"].append([start, end])
    result.update({"metadata_validated": True,
                   "page_table_file_range": list(page_table_range),
                   "record_table_file_offset": fixrec,
                   "record_table_bytes": offsets[-1],
                   "section_file_range": list(section_range),
                   "trailing_section_bytes": record_bytes - offsets[-1]})
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--max-input-size", type=int, default=mz_inspector.DEFAULT_MAX_INPUT_SIZE)
    args = parser.parse_args()
    if args.max_input_size <= 0:
        print("REJECT: --max-input-size must be positive", file=sys.stderr)
        return 1
    try:
        if args.input.stat().st_size > args.max_input_size:
            raise LayoutError(f"input exceeds configured size limit ({args.input.stat().st_size} > {args.max_input_size} bytes)")
        with args.input.open("rb") as stream:
            data = stream.read(args.max_input_size + 1)
        plan = build_load_plan(data, args.input.name, args.max_input_size)
    except (OSError, LayoutError) as exc:
        print(f"REJECT: {exc}", file=sys.stderr)
        return 1
    rendered = json.dumps(plan, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(rendered, encoding="utf-8")
    else:
        sys.stdout.write(rendered)
    return 1 if plan["status"] == "MALFORMED_LAYOUT" else 0


if __name__ == "__main__":
    raise SystemExit(main())
