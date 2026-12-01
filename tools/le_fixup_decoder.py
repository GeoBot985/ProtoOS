#!/usr/bin/env python3
"""Bounded, read-only decoder for the documented 386 LE fixup subset.

This consumes the validated GUI-15 load plan and the original bytes. It never
maps executable memory or writes into the input image.
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import sys
from pathlib import Path

import dos_executable_inspector as mz
import le_image_layout

SCHEMA = "protoos-le-fixup-analysis-v1"
MAX_RECORDS = 32_768
MAX_SOURCE_LIST = 128
MAX_JSON_RECORDS = 32_768

SOURCE_NAMES = {0: "byte", 1: "undefined_1", 2: "selector16", 3: "pointer16_16",
                4: "undefined_4", 5: "offset16", 6: "pointer16_32", 7: "offset32",
                8: "self_relative32"}
TARGET_NAMES = {0: "internal_object", 1: "import_ordinal", 2: "import_name",
                3: "internal_entry_ordinal"}
SOURCE_WIDTHS = {0: 1, 2: 2, 3: 4, 5: 2, 6: 6, 7: 4, 8: 4}


class FixupError(ValueError):
    """Fixup record stream is malformed or exceeds a fixed safety bound."""


def _u(data: bytes, pos: int, size: int, end: int, label: str) -> tuple[int, int]:
    if size < 0 or pos < 0 or pos > end or size > end - pos or end > len(data):
        raise FixupError(f"truncated {label} at file offset 0x{pos:x}")
    return int.from_bytes(data[pos:pos + size], "little"), pos + size


def _page_owners(plan: dict) -> dict[int, tuple[dict, int]]:
    owners: dict[int, tuple[dict, int]] = {}
    for obj in plan["objects"]:
        first = obj["page_map_index"]
        for local in range(obj["page_map_count"]):
            page_number = first + local
            if page_number in owners:
                raise FixupError(f"logical page {page_number} has multiple object owners")
            owners[page_number] = (obj, local * plan["header"]["page_size"])
    return owners


def _target_payload(data: bytes, pos: int, end: int, target_type: int,
                    flags: int, source_type: int) -> tuple[dict, int]:
    object_width = 2 if flags & 0x40 else 1
    offset_width = 4 if flags & 0x10 else 2
    add_width = 4 if flags & 0x20 else 2
    payload: dict = {"target_type": TARGET_NAMES.get(target_type, "unknown"),
                     "target_type_value": target_type}
    if target_type == 0:
        payload["target_object"], pos = _u(data, pos, object_width, end, "internal target object")
        if source_type == 2:  # 16-bit selector fixup carries no target offset.
            payload["target_offset"] = None
        else:
            payload["target_offset"], pos = _u(data, pos, offset_width, end, "internal target offset")
    elif target_type == 1:
        payload["import_module_ordinal"], pos = _u(data, pos, object_width, end, "import module ordinal")
        ordinal_width = 1 if flags & 0x80 else offset_width
        payload["import_ordinal"], pos = _u(data, pos, ordinal_width, end, "imported ordinal")
    elif target_type == 2:
        payload["import_module_ordinal"], pos = _u(data, pos, object_width, end, "import module ordinal")
        payload["import_name_offset"], pos = _u(data, pos, offset_width, end, "import name offset")
    elif target_type == 3:
        ordinal_width = 2 if flags & 0x40 else 1
        payload["entry_ordinal"], pos = _u(data, pos, ordinal_width, end, "internal entry ordinal")
    else:
        raise FixupError(f"unknown target type {target_type}; record length cannot be determined")
    if flags & 0x04:
        payload["additive_value"], pos = _u(data, pos, add_width, end, "additive value")
        payload["additive_width"] = add_width
    return payload, pos


def _decode_one(data: bytes, start: int, end: int, logical_page: int,
                owner: tuple[dict, int] | None, index: int) -> tuple[list[dict], int]:
    pos = start
    source_flags, pos = _u(data, pos, 1, end, "source flags")
    target_flags, pos = _u(data, pos, 1, end, "target flags")
    source_type = source_flags & 0x0F
    target_type = target_flags & 0x03
    source_list = bool(source_flags & 0x20)
    if source_list:
        count, pos = _u(data, pos, 1, end, "source-list count")
        if count > MAX_SOURCE_LIST:
            raise FixupError(f"source-list count {count} exceeds {MAX_SOURCE_LIST}")
        offsets = None
    else:
        raw, pos = _u(data, pos, 2, end, "source offset")
        offsets = [raw - 0x10000 if raw & 0x8000 else raw]
        count = 1
    target, pos = _target_payload(data, pos, end, target_type, target_flags, source_type)
    if source_list:
        offsets = []
        for _ in range(count):
            raw, pos = _u(data, pos, 2, end, "source-list offset")
            offsets.append(raw - 0x10000 if raw & 0x8000 else raw)
    if pos <= start or pos > end:
        raise FixupError("record not fully consumed within its page-record range")
    record_length = pos - start
    supported, reasons = _relocation_support(source_flags, target_flags, source_type, target_type)
    if owner is None:
        reasons.append("logical page has no mapped LE object")
        supported = False
    row = {"record_index": index, "record_file_offset": start,
           "record_length": record_length, "logical_page": logical_page,
           "source_type": SOURCE_NAMES.get(source_type, "unknown"),
           "source_type_value": source_type, "source_flags": source_flags,
           "target_flags": target_flags, "source_offsets": offsets,
           "source_list": source_list, "source_list_count": len(offsets),
           "source_object": owner[0]["index"] if owner else None,
           "source_object_page_offset": owner[1] if owner else None,
           **target, "supported_for_relocation": supported,
           "unsupported_features": list(reasons)}
    return [row], pos


def _relocation_support(source_flags: int, target_flags: int,
                        source_type: int, target_type: int) -> tuple[bool, list[str]]:
    reasons = []
    if source_flags & 0xC0:
        reasons.append("reserved source flag bits are set")
    if source_flags & 0x10:
        reasons.append("alias-dependent target semantics")
    if source_type not in (5, 7):
        reasons.append(f"source type {SOURCE_NAMES.get(source_type, 'unknown')} is not implemented")
    if target_type != 0:
        reasons.append(f"target type {TARGET_NAMES.get(target_type, 'unknown')} is not implemented")
    elif target_flags & 0x04:
        reasons.append("internal additive relocation arithmetic is not independently verified for LE")
    if target_flags & 0x08:
        reasons.append("internal chaining is not implemented")
    return not reasons, reasons


def decode(data: bytes, plan: dict, max_input_size: int = mz.DEFAULT_MAX_INPUT_SIZE) -> dict:
    """Decode all bounded page streams or report exact partial coverage."""
    result = {"schema": SCHEMA, "execution_performed": False,
              "relocations_applied_to_input": False, "status": "DECODE_COMPLETE",
              "input": {"size_bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()},
              "pages": [], "records": [], "counts_by_source_type": {},
              "counts_by_target_type": {}, "counts_by_target_flags": {},
              "counts_by_logical_page": {}, "counts_by_referenced_object": {},
              "unsupported_features": [], "errors": [], "limits": {
                  "input_bytes": max_input_size, "records": MAX_RECORDS,
                  "source_offsets_per_record": MAX_SOURCE_LIST,
                  "json_record_rows": MAX_JSON_RECORDS}}
    if max_input_size <= 0 or len(data) > max_input_size:
        result["status"] = "MALFORMED_FIXUP_STREAM"
        result["errors"].append(f"input exceeds configured size limit ({len(data)} > {max_input_size})")
        return result
    if plan.get("status") not in ("VALID_SUPPORTED_LAYOUT", "VALID_WITH_UNSUPPORTED_FEATURES"):
        result["status"] = "UNSUPPORTED_IMAGE_LAYOUT"
        result["errors"].append(f"GUI-15 load plan status is {plan.get('status')}")
        return result
    if plan.get("format") != "LE" or not plan.get("fixups", {}).get("metadata_validated"):
        result["status"] = "UNSUPPORTED_IMAGE_LAYOUT"
        result["errors"].append("validated LE fixup metadata is required")
        return result
    fx = plan["fixups"]
    rec_start = fx.get("record_table_file_offset")
    rec_bytes = fx.get("record_table_bytes")
    ranges = fx.get("page_ranges")
    if not isinstance(rec_start, int) or not isinstance(rec_bytes, int) or not isinstance(ranges, list):
        result["status"] = "UNSUPPORTED_IMAGE_LAYOUT"
        result["errors"].append("load plan omits fixup stream offsets")
        return result
    if rec_start < 0 or rec_bytes < 0 or rec_start > len(data) or rec_bytes > len(data) - rec_start:
        result["status"] = "MALFORMED_FIXUP_STREAM"
        result["errors"].append("validated fixup record range does not fit input")
        return result
    owners = _page_owners(plan)
    page_count = plan["header"]["page_count"]
    if len(ranges) != page_count:
        result["status"] = "UNSUPPORTED_IMAGE_LAYOUT"
        result["errors"].append("fixup page-range count differs from LE logical page count")
        return result
    record_index = 0
    malformed = False
    for logical_page, pair in enumerate(ranges, start=1):
        if (not isinstance(pair, list) or len(pair) != 2 or
                not all(isinstance(v, int) for v in pair) or pair[0] < 0 or pair[1] < pair[0] or pair[1] > rec_bytes):
            malformed = True
            result["errors"].append({"logical_page": logical_page, "record_file_offset": rec_start,
                                     "reason": "invalid page-record range"})
            result["pages"].append({"logical_page": logical_page, "decoded_bytes": 0,
                                    "declared_bytes": 0, "complete": False})
            continue
        rel_start, rel_end = pair
        cursor, stop = rec_start + rel_start, rec_start + rel_end
        owner = owners.get(logical_page)
        page_records_start = cursor
        before_count = len(result["records"])
        while cursor < stop:
            if record_index >= MAX_RECORDS:
                malformed = True
                result["errors"].append({"logical_page": logical_page, "record_file_offset": cursor,
                                         "reason": f"record count exceeds {MAX_RECORDS}"})
                break
            try:
                rows, next_cursor = _decode_one(data, cursor, stop, logical_page, owner, record_index)
            except FixupError as exc:
                malformed = True
                result["errors"].append({"logical_page": logical_page, "record_file_offset": cursor,
                                         "reason": str(exc)})
                break
            if len(result["records"]) + len(rows) > MAX_JSON_RECORDS:
                malformed = True
                result["errors"].append({"logical_page": logical_page, "record_file_offset": cursor,
                                         "reason": f"JSON record output exceeds {MAX_JSON_RECORDS} rows"})
                break
            result["records"].extend(rows)
            record_index += 1
            cursor = next_cursor
        complete = cursor == stop
        result["pages"].append({"logical_page": logical_page, "object_index": owner[0]["index"] if owner else None,
                                "object_offset": owner[1] if owner else None,
                                "record_file_range": [page_records_start, stop],
                                "decoded_bytes": cursor - page_records_start,
                                "declared_bytes": stop - page_records_start,
                                "record_rows": len(result["records"]) - before_count,
                                "complete": complete})
    if malformed:
        result["status"] = "MALFORMED_FIXUP_STREAM"
    object_by_index = {o["index"]: o for o in plan["objects"]}
    page_size = plan["header"]["page_size"]
    for record in result["records"]:
        issues = []
        target_object = record.get("target_object")
        if record["target_type_value"] == 0:
            if target_object not in object_by_index:
                issues.append(f"target object {target_object} is outside object table")
            elif record["target_offset"] is not None and record["target_offset"] > object_by_index[target_object]["virtual_size"]:
                issues.append(f"target offset exceeds object {target_object} virtual size")
        source_object = record.get("source_object")
        if record["source_type_value"] in (5, 7) and source_object in object_by_index:
            width = 2 if record["source_type_value"] == 5 else 4
            object_size = object_by_index[source_object]["virtual_size"]
            page_start = record["source_object_page_offset"]
            for source_offset in record["source_offsets"]:
                destination = page_start + source_offset
                if source_offset < -(width - 1) or source_offset >= page_size:
                    issues.append(f"source offset {source_offset} cannot describe a page-local field")
                elif destination < 0 or destination > object_size or width > object_size - destination:
                    issues.append(f"source range [{destination},{destination + width}) exceeds object {source_object}")
                elif source_offset < 0 or source_offset + width > page_size:
                    issues.append("cross-page relocation is outside the experimental application subset")
        if not record["source_offsets"]:
            issues.append("source list contains zero locations")
        record["semantic_errors"] = issues
        if issues:
            record["supported_for_relocation"] = False
            record["unsupported_features"].extend(issues)
    if not malformed and any(not r["supported_for_relocation"] for r in result["records"]):
        result["status"] = "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES"
    counts = collections.Counter(r["source_type"] for r in result["records"])
    result["counts_by_source_type"] = dict(sorted(counts.items()))
    counts = collections.Counter(r["target_type"] for r in result["records"])
    result["counts_by_target_type"] = dict(sorted(counts.items()))
    counts = collections.Counter(f"0x{r['target_flags']:02x}" for r in result["records"])
    result["counts_by_target_flags"] = dict(sorted(counts.items()))
    counts = collections.Counter(str(r["logical_page"]) for r in result["records"])
    result["counts_by_logical_page"] = dict(sorted(counts.items(), key=lambda kv: int(kv[0])))
    counts = collections.Counter(str(r["target_object"]) for r in result["records"] if "target_object" in r)
    result["counts_by_referenced_object"] = dict(sorted(counts.items()))
    unsupported = collections.Counter(reason for r in result["records"] for reason in r["unsupported_features"])
    result["unsupported_features"] = [{"feature": key, "record_rows": value}
                                      for key, value in sorted(unsupported.items())]
    result["coverage"] = {"record_bytes_total": rec_bytes,
                          "record_bytes_decoded": sum(p["decoded_bytes"] for p in result["pages"]),
                          "records_decoded": record_index,
                          "source_rows_emitted": sum(max(1, r["source_list_count"]) for r in result["records"]),
                          "complete_pages": sum(bool(p["complete"]) for p in result["pages"]),
                          "pages_total": len(result["pages"]),
                          "potentially_relocatable_rows": sum(r["source_list_count"] for r in result["records"]
                                                               if r["supported_for_relocation"]),
                          "semantic_issue_records": sum(bool(r.get("semantic_errors")) for r in result["records"])}
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--max-input-size", type=int, default=mz.DEFAULT_MAX_INPUT_SIZE)
    args = parser.parse_args()
    try:
        if args.max_input_size <= 0:
            raise ValueError("--max-input-size must be positive")
        if args.input.stat().st_size > args.max_input_size:
            raise ValueError("input exceeds configured size limit")
        data = args.input.read_bytes()
        plan = le_image_layout.build_load_plan(data, args.input.name, args.max_input_size)
        result = decode(data, plan, args.max_input_size)
    except (OSError, ValueError) as exc:
        print(f"REJECT: {exc}", file=sys.stderr)
        return 1
    rendered = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(rendered, encoding="utf-8")
    else:
        sys.stdout.write(rendered)
    return 1 if result["status"] in ("MALFORMED_FIXUP_STREAM", "UNSUPPORTED_IMAGE_LAYOUT") else 0


if __name__ == "__main__":
    raise SystemExit(main())
