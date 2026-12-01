#!/usr/bin/env python3
"""Apply a fully validated LE fixup subset to bounded inert host buffers."""
from __future__ import annotations

import hashlib
from collections import defaultdict

MAX_RELOCATION_WRITES = 32_768
MAX_OUTPUT_BYTES = 8 * 1024 * 1024
MAX_PAGE_BOUNDARY_OPERATIONS = 256
U32_MAX = 0xFFFF_FFFF


class RelocationError(ValueError):
    """Relocation plan cannot be applied safely to the selected host buffers."""


def _materialize(data: bytes, plan: dict) -> dict[int, bytearray]:
    total = sum(o["virtual_size"] for o in plan["objects"])
    if total > MAX_OUTPUT_BYTES:
        raise RelocationError(f"synthetic output allocation {total} exceeds {MAX_OUTPUT_BYTES}")
    buffers = {o["index"]: bytearray(o["virtual_size"]) for o in plan["objects"]}
    for page in plan["page_mappings"]:
        span = page.get("file_backed_range")
        if span is None:
            continue
        start, end = span
        if start < 0 or end < start or end > len(data):
            raise RelocationError("validated LE page range no longer fits source bytes")
        dest = page["object_offset"]
        target = buffers[page["object_index"]]
        if dest > len(target) or end - start > len(target) - dest:
            raise RelocationError("page materialization exceeds bounded object buffer")
        target[dest:dest + end - start] = data[start:end]
    return buffers


def plan_relocations(decoded: dict, layout: dict,
                     placements: dict[int, int],
                     record_indices: set[int] | None = None) -> list[dict]:
    """Validate all selected fixups and reject every ambiguous write overlap."""
    if decoded.get("status") not in ("DECODE_COMPLETE", "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES"):
        raise RelocationError("a complete decode is required before relocation planning")
    objects = {o["index"]: o for o in layout["objects"]}
    if set(placements) != set(objects):
        raise RelocationError("placement must explicitly provide every LE object")
    for number, obj in objects.items():
        base = placements[number]
        if not isinstance(base, int) or not 0 <= base <= U32_MAX:
            raise RelocationError(f"object {number} placement is outside 32-bit range")
        if obj["virtual_size"] > U32_MAX + 1 - base:
            raise RelocationError(f"object {number} placement overflows 32-bit address space")

    selected_records = [r for r in decoded["records"]
                        if record_indices is None or r["record_index"] in record_indices]
    page_size = layout["header"]["page_size"]
    boundary_count = sum(
        1 for record in selected_records
        for source_offset in record["source_offsets"]
        if source_offset < 0 or source_offset + (2 if record["source_type_value"] == 5 else 4) > page_size)
    if boundary_count > MAX_PAGE_BOUNDARY_OPERATIONS:
        raise RelocationError(f"page-boundary operation count {boundary_count} exceeds "
                              f"{MAX_PAGE_BOUNDARY_OPERATIONS}")

    page_owner = {}
    for obj in layout["objects"]:
        for local in range(obj["page_map_count"]):
            page_owner[obj["page_map_index"] + local] = (obj, local * layout["header"]["page_size"])

    planned = []
    boundary_count = 0
    for record in decoded["records"]:
        if record_indices is not None and record["record_index"] not in record_indices:
            continue
        if not record.get("supported_for_relocation"):
            raise RelocationError(f"record {record['record_index']} is unsupported")
        source_obj_num = record["source_object"]
        target_obj_num = record.get("target_object")
        if source_obj_num not in objects:
            raise RelocationError(f"invalid source object {source_obj_num}")
        if target_obj_num not in objects:
            raise RelocationError(f"invalid target object {target_obj_num}")
        source_obj = objects[source_obj_num]
        target_obj = objects[target_obj_num]
        source_page_offset = record["source_object_page_offset"]
        width = {5: 2, 7: 4}[record["source_type_value"]]
        target_offset = record.get("target_offset")
        if target_offset is None or target_offset > target_obj["virtual_size"]:
            raise RelocationError(f"target offset outside object {target_obj_num}")
        target_value = placements[target_obj_num] + target_offset + record.get("additive_value", 0)
        if target_value > U32_MAX:
            raise RelocationError(f"target value 0x{target_value:x} overflows 32 bits")
        # LE OFFSET16 names an object-relative offset; OFFSET32 names the
        # placed linear target address. This is intentionally a narrow model.
        value = (target_offset + record.get("additive_value", 0)
                 if width == 2 else target_value)
        if value >= 1 << (8 * width):
            raise RelocationError(f"relocation value 0x{value:x} does not fit {width * 8} bits")
        for source_offset in record["source_offsets"]:
            if source_offset < -(width - 1) or source_offset >= layout["header"]["page_size"]:
                raise RelocationError(f"source offset {source_offset} cannot describe a page-local fixup")
            destination = source_page_offset + source_offset
            if destination < 0 or destination > source_obj["virtual_size"] or width > source_obj["virtual_size"] - destination:
                raise RelocationError(f"source range [{destination},{destination + width}) exceeds object {source_obj_num}")
            if source_offset < 0 or source_offset + width > layout["header"]["page_size"]:
                raise RelocationError("page-crossing relocation is explicitly unsupported for LE")
            planned.append({"record_index": record["record_index"],
                            "record_file_offset": record["record_file_offset"],
                            "logical_page": record["logical_page"],
                            "source_object": source_obj_num,
                            "source_offset": destination,
                            "source_offset_in_page": source_offset,
                            "source_page_object_offset": source_page_offset,
                            "source_page_bytes": min(layout["header"]["page_size"],
                                source_obj["virtual_size"] - source_page_offset),
                            "width": width, "target_object": target_obj_num,
                            "target_offset": target_offset,
                            "additive_value": record.get("additive_value", 0),
                            "value": value, "expected_hex": value.to_bytes(width, "little").hex(),
                            "crosses_page": source_offset < 0 or source_offset + width > layout["header"]["page_size"]})
            if len(planned) > MAX_RELOCATION_WRITES:
                raise RelocationError("relocation write cap exceeded")

    by_destination: dict[tuple, list[dict]] = defaultdict(list)
    for item in planned:
        by_destination[(item["source_object"], item["source_offset"], item["width"])].append(item)
    spans = sorted((p["source_object"], p["source_offset"],
                    p["source_offset"] + p["width"], index)
                   for index, p in enumerate(planned))
    for left, right in zip(spans, spans[1:]):
        if left[0] != right[0] or right[1] >= left[2]:
            continue
        a, b = planned[left[3]], planned[right[3]]
        exact_split = (left[1] == right[1] and left[2] == right[2] and
                       a["logical_page"] + 1 == b["logical_page"] and
                       a["value"] == b["value"] and
                       a["target_object"] == b["target_object"] and
                       a["target_offset"] == b["target_offset"] and
                       a["additive_value"] == b["additive_value"] and
                       a["source_offset_in_page"] >= 0 and
                       a["source_offset_in_page"] + a["width"] > a["source_page_bytes"] and
                       b["source_offset_in_page"] < 0 and
                       b["source_page_object_offset"] ==
                           a["source_page_object_offset"] + a["source_page_bytes"])
        if not exact_split:
            raise RelocationError(f"overlapping/conflicting relocation destinations {left[:3]} and {right[:3]}")
    return planned


def apply_relocations(data: bytes, layout: dict, planned: list[dict]) -> dict:
    """Copy validated pages, then modify private non-executable bytearrays."""
    original_hash = hashlib.sha256(data).hexdigest()
    original_copy = bytes(data)
    before = _materialize(data, layout)
    before_hashes = {str(n): hashlib.sha256(buf).hexdigest() for n, buf in before.items()}
    output = {n: bytearray(buf) for n, buf in before.items()}
    writes = {}
    for row in planned:
        key = (row["source_object"], row["source_offset"], row["width"])
        if key in writes:
            continue
        writes[key] = row["expected_hex"]
    for (obj, offset, width), expected_hex in writes.items():
        output[obj][offset:offset + width] = bytes.fromhex(expected_hex)
    after_hashes = {str(n): hashlib.sha256(buf).hexdigest() for n, buf in output.items()}
    return {"buffers_before": before, "buffers_after": output,
            "input_sha256_before": original_hash,
            "input_sha256_after": hashlib.sha256(data).hexdigest(),
            "input_unchanged": data == original_copy,
            "object_sha256_before": before_hashes,
            "object_sha256_after": after_hashes,
            "writes": [{"object": obj, "offset": off, "width": width,
                        "expected_hex": hex_bytes} for (obj, off, width), hex_bytes in sorted(writes.items())],
            "status": "RELOCATED_COMPLETE" if len(writes) == len({(r['source_object'], r['source_offset'], r['width']) for r in planned}) else "RELOCATED_PARTIAL"}


def verify_independently(decoded: dict, layout: dict, placements: dict[int, int],
                         experiment: dict,
                         record_indices: set[int] | None = None) -> list[dict]:
    """Recompute each expected value directly from records and object metadata."""
    if experiment.get("status") not in ("RELOCATED_COMPLETE", "RELOCATED_PARTIAL"):
        raise RelocationError("relocation result is not verifiable")
    objects = {o["index"]: o for o in layout["objects"]}
    verified = []
    for record in decoded["records"]:
        if record_indices is not None and record["record_index"] not in record_indices:
            continue
        source_num = record["source_object"]
        target_num = record["target_object"]
        width = 2 if record["source_type_value"] == 5 else 4
        target = objects[target_num]
        addend = record.get("additive_value", 0)
        numeric = (record["target_offset"] + addend if width == 2 else
                   placements[target_num] + record["target_offset"] + addend)
        if numeric < 0 or numeric >= 1 << (8 * width):
            raise RelocationError("independent verifier calculated an unrepresentable value")
        expected = numeric.to_bytes(width, "little")
        for source_offset in record["source_offsets"]:
            destination = record["source_object_page_offset"] + source_offset
            actual = bytes(experiment["buffers_after"][source_num][destination:destination + width])
            if actual != expected:
                raise RelocationError(f"record {record['record_index']} mismatch: {actual.hex()} != {expected.hex()}")
            verified.append({"record_index": record["record_index"], "source_object": source_num,
                             "destination_offset": destination, "width": width,
                             "expected_hex": expected.hex(), "actual_hex": actual.hex()})
    return verified


def run_synthetic(data: bytes, layout: dict, decoded: dict,
                  placements: dict[int, int],
                  record_indices: set[int] | None = None) -> dict:
    """Run all-or-nothing relocation and independent exact-byte checks."""
    snapshot = bytes(data)
    plan = plan_relocations(decoded, layout, placements, record_indices)
    run = apply_relocations(data, layout, plan)
    selected = ({r["record_index"] for r in decoded["records"]}
                if record_indices is None else record_indices)
    verification = verify_independently(decoded, layout, placements, run, selected)
    all_rows = sum(r["source_list_count"] for r in decoded["records"])
    selected_rows = sum(r["source_list_count"] for r in decoded["records"]
                        if r["record_index"] in selected)
    if selected_rows != all_rows:
        run["status"] = "RELOCATED_PARTIAL"
    for row in run["writes"]:
        old = run["buffers_before"][row["object"]][row["offset"]:row["offset"] + row["width"]]
        if bytes(old) == bytes.fromhex(row["expected_hex"]):
            raise RelocationError("fixture placeholder already equals relocated value")
    if data != snapshot or not run["input_unchanged"]:
        raise RelocationError("source image changed during host-only relocation")
    # Every byte outside selected destination spans must remain identical.
    touched = defaultdict(set)
    for write in run["writes"]:
        touched[write["object"]].update(range(write["offset"], write["offset"] + write["width"]))
    unchanged = True
    for obj, before in run["buffers_before"].items():
        after = run["buffers_after"][obj]
        for index, value in enumerate(before):
            if index not in touched[obj] and after[index] != value:
                unchanged = False
                break
    if not unchanged:
        raise RelocationError("a byte outside relocation destinations changed")
    return {"status": run["status"], "placements": {str(k): v for k, v in placements.items()},
            "selected_record_indices": sorted(selected),
            "records": len(decoded["records"]), "source_rows": len(verification),
            "unique_writes": len(run["writes"]), "all_rows_independently_verified": len(verification) ==
                selected_rows,
            "untouched_bytes_unchanged": unchanged, "input_unchanged": run["input_unchanged"],
            "input_sha256_before": run["input_sha256_before"], "input_sha256_after": run["input_sha256_after"],
            "object_sha256_before": run["object_sha256_before"], "object_sha256_after": run["object_sha256_after"],
            "writes": run["writes"], "verified_rows": verification,
            "execution_performed": False, "executable_mapping_created": False,
            "memory_model": "bounded Python bytearray objects (inert data), not executable memory"}
