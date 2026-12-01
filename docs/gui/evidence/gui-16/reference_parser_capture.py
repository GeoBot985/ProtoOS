#!/usr/bin/env python3
"""Capture structural rows from the separately implemented DOS LE parser.

The pinned reference module is fetched separately and is never copied here.
This script only reads the executable and records offsets/metadata, not bytes.
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import importlib.util
import json
import struct
import sys
import types
from pathlib import Path

REFERENCE_COMMIT = "c15bbe6280b61a04baa62157c71962578f8f2827"
REFERENCE_SHA256 = "4fd5e119881e0502179b7dc6b040a4fac277a532e9ef0c110412d530b9b470d8"
TESTED_SOURCE_SHA = "3f7821337dfba26c40a76cca9f6956840bd6e07e"
SOURCE_WIDTHS = {0: 1, 2: 2, 3: 4, 5: 2, 6: 6, 7: 4, 8: 4}


def load_reference(path: Path):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest != REFERENCE_SHA256:
        raise ValueError(f"pcrecomp reference hash mismatch: {digest}")
    stub = types.ModuleType("disasm32")
    stub.NOT_COMPILED = set()
    sys.modules.setdefault("disasm32", stub)
    spec = importlib.util.spec_from_file_location("gui16_pcrecomp_le_parse", path)
    if spec is None or spec.loader is None:
        raise ValueError("cannot load independent LE reference parser")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def capture(exe_path: Path, reference_path: Path,
            previous_gui_json: Path | None = None,
            current_gui_json: Path | None = None) -> dict:
    data = exe_path.read_bytes()
    module = load_reference(reference_path)
    image = module.LEImage(data)
    record_base = image.hdr + image.fixrec
    ranges = [struct.unpack_from("<II", data, image.hdr + image.fixpage + 4 * i)
              for i in range(image.npages + 1)]
    page_starts = {i + 1: record_base + ranges[i][0] for i in range(image.npages)}
    page_ends = {i + 1: record_base + ranges[i][1] for i in range(image.npages)}
    cursors = dict(page_starts)
    rows = []
    iterator = image.fixups()
    parser_error = None
    try:
        while True:
            next(iterator)
            local = iterator.gi_frame.f_locals
            page = local["page"]
            end = local["p"]
            start = cursors[page]
            src = local["src"]
            flags = local["flags"]
            source_type = src & 0x0F
            row = {
                "record_index": len(rows),
                "logical_page": page,
                "record_file_offset": start,
                "next_record_file_offset": end,
                "record_length": end - start,
                "source_flags": src,
                "source_type_value": source_type,
                "source_offsets": list(local["srcoffs"]),
                "source_list": bool(src & 0x20),
                "target_flags": flags,
                "target_type_value": flags & 0x03,
                "target_object": local.get("tobj"),
                "target_offset": None if source_type == 2 else local.get("toff"),
            }
            if flags & 0x04:
                row["additive_value"] = local.get("add", 0)
            rows.append(row)
            cursors[page] = end
    except StopIteration:
        pass
    except Exception as exc:  # Reference parser stop is retained as evidence.
        parser_error = f"{type(exc).__name__}: {exc}"

    page_checks = {
        str(page): {"parsed_end": cursors[page], "declared_end": page_ends[page],
                    "complete": cursors[page] == page_ends[page]}
        for page in page_starts
    }
    counts = {
        "records": len(rows),
        "record_bytes_consumed": sum(r["record_length"] for r in rows),
        "source_types": dict(collections.Counter(str(r["source_type_value"]) for r in rows)),
        "target_types": dict(collections.Counter(str(r["target_type_value"]) for r in rows)),
        "target_flags": dict(collections.Counter(f"0x{r['target_flags']:02x}" for r in rows)),
        "referenced_objects": dict(collections.Counter(str(r["target_object"]) for r in rows)),
        "source_list_records": sum(r["source_list"] for r in rows),
        "chained_records": sum(bool(r["target_flags"] & 0x08) for r in rows),
        "additive_records": sum(bool(r["target_flags"] & 0x04) for r in rows),
        "selectors": sum(r["source_type_value"] == 2 for r in rows),
        "out_of_table_internal_targets": sum(
            r["target_type_value"] == 0 and r["target_object"] not in range(1, len(image.objects) + 1)
            for r in rows),
    }
    crossing = [r for r in rows if any(
        off < 0 or off + SOURCE_WIDTHS.get(r["source_type_value"], 1) > image.page_size
        for off in r["source_offsets"])]
    selected = []

    def select(label, predicate):
        row = next((r for r in rows if predicate(r)), None)
        if row is not None:
            selected.append({"category": label, **row})

    select("normal_offset32_internal",
           lambda r: r["source_type_value"] == 7 and r["target_flags"] == 0)
    select("target_flag_0x10_offset32_internal",
           lambda r: r["source_type_value"] == 7 and r["target_flags"] == 0x10)
    for row in rows:
        if row["source_type_value"] == 2:
            selected.append({"category": "internal_selector_no_target_offset", **row})
    if crossing:
        for label, row in (("cross_page_record", crossing[0]),):
            selected.append({"category": label, **row})
        first = crossing[0]
        expected_next = first["source_offsets"][0] - image.page_size
        paired = next((r for r in rows if r["logical_page"] == first["logical_page"] + 1
                       and r["source_type_value"] == first["source_type_value"]
                       and r["source_offsets"] == [expected_next]
                       and r["target_object"] == first["target_object"]
                       and r["target_offset"] == first["target_offset"]
                       and r["target_flags"] == first["target_flags"]), None)
        if paired:
            selected.append({"category": "cross_page_continuation", **paired})

    previous_rows = []
    if previous_gui_json:
        previous = json.loads(previous_gui_json.read_text(encoding="utf-8"))["records"]
        old_invalid = [r for r in previous if r.get("target_type_value") == 0
                       and r.get("target_object") not in range(1, len(image.objects) + 1)]
        by_start = {r["record_file_offset"]: r for r in rows}
        for old in old_invalid:
            exact = by_start.get(old["record_file_offset"])
            containing = next((r for r in rows if r["record_file_offset"] < old["record_file_offset"]
                               < r["next_record_file_offset"]), None)
            previous_rows.append({
                "old_record_index": old["record_index"],
                "logical_page": old["logical_page"],
                "old_record_start": old["record_file_offset"],
                "old_record_end": old["record_file_offset"] + old["record_length"],
                "old_target_object": old["target_object"],
                "is_reference_boundary": exact is not None,
                "containing_reference_record": containing["record_index"] if containing else None,
                "containing_reference_range": [containing["record_file_offset"],
                                               containing["next_record_file_offset"]]
                if containing else None,
            })

    comparison = None
    if current_gui_json:
        current = json.loads(current_gui_json.read_text(encoding="utf-8"))["records"]
        compare_fields = (
            ("logical_page", "logical_page"), ("record_file_offset", "record_file_offset"),
            ("record_length", "record_length"), ("source_flags", "source_flags"),
            ("source_type_value", "source_type_value"), ("source_offsets", "source_offsets"),
            ("target_flags", "target_flags"), ("target_type_value", "target_type_value"),
            ("target_object", "target_object"), ("target_offset", "target_offset"),
        )
        mismatches = []
        for index, (reference_row, current_row) in enumerate(zip(rows, current)):
            differences = {left: [reference_row.get(left), current_row.get(right)]
                           for left, right in compare_fields
                           if reference_row.get(left) != current_row.get(right)}
            if differences and len(mismatches) < 20:
                mismatches.append({"index": index, "differences": differences})
        comparison = {"reference_record_count": len(rows),
                      "decoder_record_count": len(current),
                      "matching_records": len(rows) == len(current) and not mismatches,
                      "first_mismatches": mismatches}

    return {
        "schema": "protoos-gui16-independent-record-audit-v1",
        "tested_source_sha": TESTED_SOURCE_SHA,
        "reference": {
            "repository": "https://github.com/sp00nznet/pcrecomp",
            "commit": REFERENCE_COMMIT,
            "path": "tools/le/le_parse.py",
            "sha256": REFERENCE_SHA256,
            "basis_and_limit": "Separate DOS LE parser; its source cites IBM's LX document. This corroborates the observed DOS LE interpretation, but is not a normative LE specification.",
        },
        "input": {"size_bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()},
        "parser_error": parser_error,
        "counts": counts,
        "page_ranges": page_checks,
        "all_page_ranges_consumed": parser_error is None and all(x["complete"] for x in page_checks.values()),
        "cross_page_records": len(crossing),
        "selected_records": selected,
        "corrected_decoder_comparison": comparison,
        "previous_decoder_out_of_table_examples": previous_rows,
        "previous_decoder_out_of_table_count": len(previous_rows),
        "previous_invalid_starts_inside_reference_records": sum(
            x["containing_reference_record"] is not None and not x["is_reference_boundary"]
            for x in previous_rows),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("reference_parser", type=Path)
    parser.add_argument("--previous-gui-json", type=Path)
    parser.add_argument("--current-gui-json", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    result = capture(args.executable, args.reference_parser,
                     args.previous_gui_json, args.current_gui_json)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"records={result['counts']['records']} pages_consumed={result['all_page_ranges_consumed']} "
          f"out_of_table={result['counts']['out_of_table_internal_targets']} "
          f"old_false_starts={result['previous_invalid_starts_inside_reference_records']}")
    return 1 if result["parser_error"] or not result["all_page_ranges_consumed"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
