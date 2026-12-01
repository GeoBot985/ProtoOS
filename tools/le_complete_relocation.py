#!/usr/bin/env python3
"""Bounded complete LE relocation into private, non-executable host buffers.

Record decoding remains the responsibility of ``le_fixup_decoder``. This
module validates the GUI-17 OFFSET32, selector16, and paired cross-page
subset, materializes LE objects as bytearrays, and applies a fully preflighted
write plan. It does not create executable mappings or run image contents.
"""
from __future__ import annotations

import hashlib
import json
from collections import defaultdict

MAX_MATERIALIZED_OBJECT_BYTES = 8 * 1024 * 1024
MAX_LOGICAL_WRITES = 32_768
MAX_CROSS_PAGE_RECORDS = 256
U32_MAX = 0xFFFF_FFFF
U16_MAX = 0xFFFF


class RelocationError(ValueError):
    """The requested full-image relocation cannot be completed safely."""


def _objects(layout: dict) -> dict[int, dict]:
    objects = {int(o["index"]): o for o in layout.get("objects", [])}
    if not objects or len(objects) != len(layout.get("objects", [])):
        raise RelocationError("layout has no objects or duplicate object numbers")
    return objects


def _parameters(objects: dict[int, dict], placements: dict[int, int],
                selectors: dict[int, int]) -> None:
    expected = set(objects)
    if set(placements) != expected:
        raise RelocationError("placement must explicitly provide every LE object")
    if set(selectors) != expected:
        raise RelocationError("selector mapping must explicitly provide every LE object")
    spans = []
    for number, obj in objects.items():
        base = placements[number]
        size = obj["virtual_size"]
        if isinstance(base, bool) or not isinstance(base, int) or not 0 <= base <= U32_MAX:
            raise RelocationError(f"object {number} placement is outside 32-bit range")
        if isinstance(size, bool) or not isinstance(size, int) or size <= 0 or size > U32_MAX + 1 - base:
            raise RelocationError(f"object {number} placement range overflows 32-bit address space")
        spans.append((base, base + size, number))
        selector = selectors[number]
        if isinstance(selector, bool) or not isinstance(selector, int) or not 0 <= selector <= U16_MAX:
            raise RelocationError(f"object {number} selector is outside 16-bit range")
        # A selector with index zero is null even if TI/RPL bits are set.
        if selector >> 3 == 0:
            raise RelocationError(f"object {number} selector has a null descriptor index")
    spans.sort()
    for left, right in zip(spans, spans[1:]):
        if left[1] > right[0]:
            raise RelocationError(f"object placements {left[2]} and {right[2]} overlap")


def _page_index(layout: dict) -> tuple[dict[int, dict], dict[tuple[int, int], int]]:
    page_size = layout["header"]["page_size"]
    pages: dict[int, dict] = {}
    object_logical: dict[tuple[int, int], int] = {}
    for obj in layout["objects"]:
        for local_page in range(1, obj["needed_logical_pages"] + 1):
            number = obj["page_map_index"] + local_page - 1
            object_logical[(obj["index"], local_page)] = number
    for mapping in layout.get("page_mappings", []):
        obj_num = mapping["object_index"]
        local_page = mapping["logical_page_index"]
        number = object_logical.get((obj_num, local_page))
        if number is None or number in pages:
            raise RelocationError("layout has an inconsistent or duplicate logical page mapping")
        pages[number] = mapping
    if len(pages) != sum(o["needed_logical_pages"] for o in layout["objects"]):
        raise RelocationError("layout omits one or more object logical pages")
    return pages, object_logical


def _record_value(record: dict, placements: dict[int, int],
                  selectors: dict[int, int], objects: dict[int, dict]) -> tuple[int, int]:
    src_type = record.get("source_type_value")
    target_type = record.get("target_type_value")
    flags = record.get("target_flags")
    source_flags = record.get("source_flags")
    if src_type not in (2, 7) or source_flags != src_type:
        raise RelocationError(f"record {record.get('record_index')} has unsupported source flags/type")
    if target_type != 0 or flags not in (0x00, 0x10):
        raise RelocationError(f"record {record.get('record_index')} has unsupported target type/flags")
    if record.get("source_list") or record.get("source_list_count") != 1 or len(record.get("source_offsets", [])) != 1:
        raise RelocationError(f"record {record.get('record_index')} uses an unsupported source list")
    if "additive_value" in record or flags & 0x04 or flags & 0x08:
        raise RelocationError(f"record {record.get('record_index')} uses additive or chained semantics")
    target = record.get("target_object")
    if target not in objects:
        raise RelocationError(f"record {record.get('record_index')} references invalid target object {target}")
    width = 2 if src_type == 2 else 4
    if src_type == 2:
        if flags != 0 or record.get("target_offset") is not None:
            raise RelocationError(f"record {record.get('record_index')} selector form has unexpected target fields")
        value = selectors[target]
    else:
        offset = record.get("target_offset")
        if isinstance(offset, bool) or not isinstance(offset, int) or not 0 <= offset <= objects[target]["virtual_size"]:
            raise RelocationError(f"record {record.get('record_index')} target offset is outside object {target}")
        value = placements[target] + offset
        if value > U32_MAX:
            raise RelocationError(f"record {record.get('record_index')} target address overflows 32 bits")
    if not 0 <= value < (1 << (8 * width)):
        raise RelocationError(f"record {record.get('record_index')} value does not fit {width * 8} bits")
    return width, value


def plan_complete_relocations(decoded: dict, layout: dict,
                               placements: dict[int, int],
                               selectors: dict[int, int]) -> list[dict]:
    """Validate the entire decoded stream and return unique logical writes."""
    if decoded.get("status") not in ("DECODE_COMPLETE", "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES"):
        raise RelocationError("a complete GUI-16R decode is required")
    if layout.get("format") != "LE" or layout.get("status") not in (
            "VALID_SUPPORTED_LAYOUT", "VALID_WITH_UNSUPPORTED_FEATURES"):
        raise RelocationError("a validated supported-subset LE layout is required")
    objects = _objects(layout)
    _parameters(objects, placements, selectors)
    page_size = layout["header"]["page_size"]
    pages, object_logical = _page_index(layout)
    records = decoded.get("records", [])
    coverage = decoded.get("coverage", {})
    if len(records) != coverage.get("records_decoded"):
        raise RelocationError("decoded record count disagrees with coverage metadata")
    if sum(r.get("source_list_count", 0) for r in records) != coverage.get("source_rows_emitted"):
        raise RelocationError("decoded source-row count disagrees with coverage metadata")
    if len(records) != len({r.get("record_index") for r in records}):
        raise RelocationError("decoded record indices are not unique")
    if len(records) > 32_768:
        raise RelocationError("decoded record count exceeds the GUI-16R limit")

    candidates = []
    boundary_records = 0
    for record in records:
        index = record.get("record_index")
        source_obj = record.get("source_object")
        if source_obj not in objects:
            raise RelocationError(f"record {index} has invalid source object {source_obj}")
        width, value = _record_value(record, placements, selectors, objects)
        local_page = record["source_object_page_offset"] // page_size + 1
        logical = object_logical.get((source_obj, local_page))
        mapping = pages.get(logical)
        if logical != record.get("logical_page") or mapping is None:
            raise RelocationError(f"record {index} page does not match its object mapping")
        if not mapping.get("loadable_by_supported_subset", False) or mapping.get("page_semantics") not in (
                "file_backed", "file_backed_with_zero_tail", "zero_filled", "implicit_zero_fill"):
            raise RelocationError(f"record {index} source page representation is unsupported")
        page_start = mapping["object_offset"]
        if page_start != record["source_object_page_offset"]:
            raise RelocationError(f"record {index} object-page offset is inconsistent")
        source_offset = record["source_offsets"][0]
        if source_offset < -(width - 1) or source_offset >= page_size:
            raise RelocationError(f"record {index} source offset is outside the valid signed page range")
        crosses = source_offset < 0 or source_offset + width > page_size
        if crosses:
            boundary_records += 1
            if boundary_records > MAX_CROSS_PAGE_RECORDS:
                raise RelocationError("cross-page record count exceeds its explicit cap")
        destination = page_start + source_offset
        obj = objects[source_obj]
        if destination < 0 or destination > obj["virtual_size"] or width > obj["virtual_size"] - destination:
            raise RelocationError(f"record {index} source bytes exceed object {source_obj}")
        candidates.append({"record_index": index, "logical_page": logical,
                           "source_object": source_obj, "source_page_offset": page_start,
                           "source_offset_in_page": source_offset,
                           "source_offset": destination, "width": width,
                           "target_object": record["target_object"],
                           "target_offset": record.get("target_offset"),
                           "target_flags": record["target_flags"], "value": value,
                           "expected_hex": value.to_bytes(width, "little").hex(),
                           "crosses_page": crosses})

    grouped: dict[tuple[int, int, int], list[dict]] = defaultdict(list)
    for item in candidates:
        grouped[(item["source_object"], item["source_offset"], item["width"])].append(item)
    operations = []
    for (source_obj, destination, width), items in sorted(grouped.items()):
        if len(items) == 1:
            if items[0]["crosses_page"]:
                raise RelocationError(f"record {items[0]['record_index']} has no cross-page continuation")
            operations.append({**items[0], "record_indices": [items[0]["record_index"]],
                               "cross_page_pair": None})
            continue
        if len(items) != 2:
            raise RelocationError(f"destination {(source_obj, destination, width)} has conflicting duplicates")
        first, second = sorted(items, key=lambda r: r["logical_page"])
        same_target = all(first[k] == second[k] for k in (
            "target_object", "target_offset", "target_flags", "value", "expected_hex", "width"))
        adjacent = second["logical_page"] == first["logical_page"] + 1
        page_contiguous = second["source_page_offset"] == first["source_page_offset"] + page_size
        upper = first["source_offset_in_page"] >= 0 and first["source_offset_in_page"] + width > page_size
        lower = second["source_offset_in_page"] < 0
        exact_ranges = (first["source_offset"] == destination and
                        second["source_offset"] == destination and
                        destination < first["source_page_offset"] + page_size and
                        destination + width > first["source_page_offset"] + page_size)
        if not (same_target and adjacent and page_contiguous and upper and lower and exact_ranges):
            raise RelocationError(f"destination {(source_obj, destination, width)} is not a verified page pair")
        operations.append({**first, "record_indices": [first["record_index"], second["record_index"]],
                           "cross_page_pair": {"first_page": first["logical_page"],
                                               "continuation_page": second["logical_page"],
                                               "first_source_offset": first["source_offset_in_page"],
                                               "continuation_source_offset": second["source_offset_in_page"]}})

    if len(operations) > MAX_LOGICAL_WRITES:
        raise RelocationError("logical relocation write count exceeds its explicit cap")
    covered = [i for operation in operations for i in operation["record_indices"]]
    if sorted(covered) != sorted(r["record_index"] for r in records):
        raise RelocationError("logical write plan does not account for every decoded record exactly once")
    spans = sorted((p["source_object"], p["source_offset"],
                    p["source_offset"] + p["width"], p["record_indices"]) for p in operations)
    for left, right in zip(spans, spans[1:]):
        if left[0] == right[0] and right[1] < left[2]:
            raise RelocationError(f"conflicting overlapping writes {left[:3]} and {right[:3]}")
    return operations


def _materialize(data: bytes, layout: dict) -> dict[int, bytearray]:
    total = sum(o["virtual_size"] for o in layout["objects"])
    if total * 2 > MAX_MATERIALIZED_OBJECT_BYTES:
        raise RelocationError(
            f"before/after object buffers require {total * 2} bytes, exceeding "
            f"{MAX_MATERIALIZED_OBJECT_BYTES}")
    objects = _objects(layout)
    buffers = {number: bytearray(obj["virtual_size"]) for number, obj in objects.items()}
    for page in layout["page_mappings"]:
        obj = page["object_index"]
        target = buffers[obj]
        start = page["object_offset"]
        valid = page["valid_byte_length"]
        if start < 0 or valid < 0 or start > len(target) or valid > len(target) - start:
            raise RelocationError("page mapping lies outside its bounded object")
        span = page.get("file_backed_range")
        if span is not None:
            begin, end = span
            if begin < 0 or end < begin or end > len(data) or end - begin > valid:
                raise RelocationError("file-backed page extent no longer fits source bytes")
            target[start:start + end - begin] = data[begin:end]
        zero = page.get("zero_fill_range_within_page")
        if zero is not None:
            zero_start, zero_end = zero
            if zero_start < 0 or zero_end < zero_start or zero_end > valid:
                raise RelocationError("zero-fill range lies outside its logical page")
            target[start + zero_start:start + zero_end] = b"\0" * (zero_end - zero_start)
    return buffers


def _reference_writes(decoded: dict, layout: dict, placements: dict[int, int],
                      selectors: dict[int, int]) -> dict[tuple[int, int, int], bytes]:
    """Independent write-set reconstruction from decoded rows and page metadata.

    This intentionally does not call the production planner. It groups rows by
    their object-relative destination and independently resolves exact
    continuation pairs.
    """
    objects = _objects(layout)
    size = layout["header"]["page_size"]
    page_by_number, object_logical = _page_index(layout)
    grouped: dict[tuple[int, int, int], list[dict]] = defaultdict(list)
    for row in decoded["records"]:
        src = row["source_type_value"]
        width = 2 if src == 2 else 4 if src == 7 else 0
        if not width or row["source_flags"] != src or row["target_type_value"] != 0:
            raise RelocationError("reference verifier encountered unsupported source/target form")
        source_obj = row["source_object"]
        target_obj = row["target_object"]
        if source_obj not in objects or target_obj not in objects:
            raise RelocationError("reference verifier encountered an invalid object number")
        if src == 2:
            if row.get("target_offset") is not None or row["target_flags"] != 0:
                raise RelocationError("reference verifier selector fields are inconsistent")
            number = selectors[target_obj]
        else:
            off = row.get("target_offset")
            if not isinstance(off, int) or not 0 <= off <= objects[target_obj]["virtual_size"]:
                raise RelocationError("reference verifier target offset is invalid")
            number = placements[target_obj] + off
        if number < 0 or number >= 1 << (width * 8):
            raise RelocationError("reference verifier value does not fit source width")
        page_start = row["source_object_page_offset"]
        local_page = page_start // size + 1
        global_page = object_logical.get((source_obj, local_page))
        mapping = page_by_number.get(global_page)
        if mapping is None or row["logical_page"] != global_page or mapping["object_offset"] != page_start:
            raise RelocationError("reference verifier page/object mapping disagrees")
        site = page_start + row["source_offsets"][0]
        if site < 0 or site + width > objects[source_obj]["virtual_size"]:
            raise RelocationError("reference verifier source range lies outside object")
        key = (source_obj, site, width)
        grouped[key].append({"page": global_page, "offset": row["source_offsets"][0],
                             "value": number, "bytes": number.to_bytes(width, "little"),
                             "target": target_obj, "target_offset": row.get("target_offset"),
                             "flags": row["target_flags"], "source_type": src})
    expected = {}
    for key, rows in grouped.items():
        if len(rows) == 1:
            row = rows[0]
            if row["offset"] < 0 or row["offset"] + key[2] > size:
                raise RelocationError("reference verifier found an unpaired page-straddling record")
            expected[key] = row["bytes"]
            continue
        if len(rows) != 2:
            raise RelocationError("reference verifier found a duplicate or conflicting destination")
        a, b = sorted(rows, key=lambda r: r["page"])
        if not (b["page"] == a["page"] + 1 and a["offset"] >= 0 and
                a["offset"] + key[2] > size and b["offset"] < 0 and
                a["value"] == b["value"] and a["bytes"] == b["bytes"] and
                a["target"] == b["target"] and a["target_offset"] == b["target_offset"] and
                a["flags"] == b["flags"] and a["source_type"] == b["source_type"]):
            raise RelocationError("reference verifier found a mismatched page continuation")
        expected[key] = a["bytes"]
    if len(expected) > MAX_LOGICAL_WRITES:
        raise RelocationError("reference write count exceeds its explicit cap")
    return expected


def _write_map_digest(writes: dict[tuple[int, int, int], bytes]) -> str:
    rows = [{"object": key[0], "offset": key[1], "width": key[2], "value": value.hex()}
            for key, value in sorted(writes.items())]
    encoded = json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(encoded).hexdigest()


def _operation_manifest_digest(operations: list[dict]) -> str:
    rows = [{"object": op["source_object"], "offset": op["source_offset"],
             "width": op["width"], "value": op["expected_hex"],
             "records": op["record_indices"]} for op in operations]
    encoded = json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(encoded).hexdigest()


def apply_complete(data: bytes, layout: dict, decoded: dict,
                   placements: dict[int, int], selectors: dict[int, int]) -> dict:
    """Preflight, materialize, apply, and independently verify an entire image."""
    source_sha = hashlib.sha256(data).hexdigest()
    if layout.get("input", {}).get("sha256") != source_sha or decoded.get("input", {}).get("sha256") != source_sha:
        raise RelocationError("source bytes do not match the validated layout and decoded stream")
    original_hash = hashlib.sha256(data).hexdigest()
    original = bytes(data)
    operations = plan_complete_relocations(decoded, layout, placements, selectors)
    reference = _reference_writes(decoded, layout, placements, selectors)
    planned = {(op["source_object"], op["source_offset"], op["width"]):
               bytes.fromhex(op["expected_hex"]) for op in operations}
    if planned != reference:
        raise RelocationError("production plan differs from independently reconstructed write set")
    before = _materialize(data, layout)
    after = {number: bytearray(contents) for number, contents in before.items()}
    for (obj, offset, width), value in planned.items():
        after[obj][offset:offset + width] = value
    # Check every actual byte against the independent expected write map.
    touched: dict[int, set[int]] = defaultdict(set)
    for (obj, offset, width), value in reference.items():
        if bytes(after[obj][offset:offset + width]) != value:
            raise RelocationError(f"independent byte verification failed at object {obj}+0x{offset:x}")
        touched[obj].update(range(offset, offset + width))
    unchanged = all(before[obj][i] == after[obj][i]
                    for obj in before for i in range(len(before[obj])) if i not in touched[obj])
    if not unchanged:
        raise RelocationError("a byte outside a relocation destination changed")
    if data != original:
        raise RelocationError("source image changed during host-side relocation")
    before_hashes = {str(obj): hashlib.sha256(buf).hexdigest() for obj, buf in before.items()}
    after_hashes = {str(obj): hashlib.sha256(buf).hexdigest() for obj, buf in after.items()}
    record_indexes = [r["record_index"] for r in decoded["records"]]
    merged = sum(len(op["record_indices"]) == 2 for op in operations)
    selectors_written = sum(op["width"] == 2 for op in operations)
    status = ("RELOCATED_COMPLETE_SYNTHETIC_SELECTORS" if selectors_written else "RELOCATED_COMPLETE")
    summary = {"status": status, "records_accounted": len(record_indexes),
               "source_rows_accounted": sum(r["source_list_count"] for r in decoded["records"]),
               "logical_relocation_operations": len(operations),
               "merged_cross_page_representations": merged,
               "selector_writes": selectors_written, "unsupported_records": 0,
               "unresolved_records": 0, "conflicts": 0, "successful_writes": len(planned),
               "planned_write_set_sha256": _write_map_digest(planned),
               "independent_write_set_sha256": _write_map_digest(reference),
               "planned_operation_manifest_sha256": _operation_manifest_digest(operations),
               "placements": {str(k): placements[k] for k in sorted(placements)},
               "selectors": {str(k): selectors[k] for k in sorted(selectors)},
               "object_sha256_before": before_hashes,
               "object_sha256_after": after_hashes,
               "object_bytes_per_copy": sum(o["virtual_size"] for o in layout["objects"]),
               "before_after_object_buffer_bytes": 2 * sum(o["virtual_size"] for o in layout["objects"]),
               "source_sha256_before": original_hash,
               "source_sha256_after": hashlib.sha256(data).hexdigest(),
               "source_unchanged": data == original,
               "untouched_bytes_unchanged": unchanged,
               "independent_write_set_match": planned == reference,
               "entry_metadata": dict(layout.get("entry", {})),
               "stack_metadata": dict(layout.get("stack", {})),
               "execution_performed": False, "executable_mapping_created": False,
               "buffers": after,
               "operations": operations}
    return summary
