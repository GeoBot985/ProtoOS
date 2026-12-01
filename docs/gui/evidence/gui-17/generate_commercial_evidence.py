#!/usr/bin/env python3
"""Rebuild GUI-17 evidence from the external local specimen and pinned parser."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import sys
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tools" / "fixtures"))
import le_fixup_decoder  # noqa: E402
import le_image_layout  # noqa: E402
from le_complete_relocation import apply_complete  # noqa: E402
from generate_gui17_le_specimen import build_specimen  # noqa: E402

ARCHIVE_SHA256 = "fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c"
EXE_SHA256 = "a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6"
TESTED_SOURCE_SHA = "46949aab2377226238f7c991a8ffa12dcae7f794"
REFERENCE_COMMIT = "c15bbe6280b61a04baa62157c71962578f8f2827"
REFERENCE_SHA256 = "4fd5e119881e0502179b7dc6b040a4fac277a532e9ef0c110412d530b9b470d8"

RUNS = [
    {"name": "placement_a", "placements": {1: 0x100000, 2: 0x140000},
     "selectors": {1: 0x28, 2: 0x30}},
    {"name": "placement_b", "placements": {1: 0x500000, 2: 0x540000},
     "selectors": {1: 0x38, 2: 0x40}},
]


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def load_reference(path: Path):
    if sha(path.read_bytes()) != REFERENCE_SHA256:
        raise ValueError("independent parser source hash does not match pinned evidence")
    # The pinned parser imports disasm32 only to support optional function
    # analysis. GUI-17 calls LEImage parsing/building only; capstone is absent
    # on this host, so supply the one unused constant that import requires.
    sys.path.insert(0, str(path.parent / "disasm"))
    disasm_stub = types.ModuleType("disasm32")
    disasm_stub.NOT_COMPILED = set()
    sys.modules["disasm32"] = disasm_stub
    spec = importlib.util.spec_from_file_location("gui17_pinned_le_reference", path)
    if spec is None or spec.loader is None:
        raise ValueError("could not load pinned independent parser")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def mapping_by_page(layout: dict) -> dict[int, dict]:
    result = {}
    for obj in layout["objects"]:
        for page in layout["page_mappings"]:
            if page["object_index"] != obj["index"]:
                continue
            number = obj["page_map_index"] + page["logical_page_index"] - 1
            result[number] = page
    return result


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--archive", type=Path, required=True)
    ap.add_argument("--input", type=Path, required=True, help="extracted _P_.EXE outside Git")
    ap.add_argument("--reference-parser", type=Path, required=True,
                    help="tools/le/le_parse.py from the pinned pcrecomp commit")
    ap.add_argument("--output", type=Path, required=True)
    args = ap.parse_args()
    archive = args.archive.read_bytes()
    data = args.input.read_bytes()
    if sha(archive) != ARCHIVE_SHA256 or sha(data) != EXE_SHA256:
        raise SystemExit("archive or executable hash differs from the authorized specimen pin")
    reference = load_reference(args.reference_parser)
    layout = le_image_layout.build_load_plan(data, "_P_.EXE")
    decoded = le_fixup_decoder.decode(data, layout)
    if layout.get("format") != "LE" or layout["status"] not in (
            "VALID_SUPPORTED_LAYOUT", "VALID_WITH_UNSUPPORTED_FEATURES"):
        raise SystemExit(f"LE layout rejected: {layout.get('status')} {layout.get('errors')}")
    if decoded["coverage"]["records_decoded"] != 15_700 or decoded["status"] != "DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES":
        raise SystemExit("GUI-16R record stream did not match its pinned complete baseline")

    page_by_number = mapping_by_page(layout)
    records_by_index = {row["record_index"]: row for row in decoded["records"]}
    runs = []
    pairs = None
    selectors = None
    for config in RUNS:
        result = apply_complete(data, layout, decoded, config["placements"], config["selectors"])
        if result["status"] != "RELOCATED_COMPLETE_SYNTHETIC_SELECTORS":
            raise SystemExit(f"unexpected classification: {result['status']}")
        # Independently compare every materialized object byte against the
        # separate DOS LE parser's OFFSET32 relocation. That implementation
        # leaves selector bytes untouched, so only those seven two-byte
        # destinations are excluded from the byte comparison.
        parser = reference.LEImage(data)
        image, lowest, ext_objects, ext_relocs = parser.build(base=config["placements"][1])
        if any(o["addr"] != config["placements"][o["index"]] for o in ext_objects):
            raise SystemExit("external parser placement convention differs from GUI-17 input")
        selector_spans = {(op["source_object"], op["source_offset"], op["width"])
                          for op in result["operations"] if op["width"] == 2}
        checked = 0
        mismatch = None
        for obj in ext_objects:
            expected = image[obj["addr"] - lowest:obj["addr"] - lowest + obj["vsize"]]
            actual = result["buffers"][obj["index"]]
            if len(expected) != len(actual):
                raise SystemExit("external parser object size differs from GUI-15 plan")
            for offset, (left, right) in enumerate(zip(expected, actual)):
                if any(n == obj["index"] and start <= offset < start + width
                       for n, start, width in selector_spans):
                    continue
                checked += 1
                if left != right:
                    mismatch = (obj["index"], offset, left, right)
                    break
            if mismatch:
                break
        if mismatch:
            raise SystemExit(f"independent DOS LE parser byte mismatch: {mismatch}")
        ext_counts = {str(t): sum(1 for row in ext_relocs if row["type"] == t)
                      for t in sorted({row["type"] for row in ext_relocs})}
        if ext_counts.get("7") != 15_680 or ext_counts.get("2") != 7:
            raise SystemExit(f"unexpected independent parser fixup counts: {ext_counts}")
        run_pairs = []
        for op in result["operations"]:
            pair = op["cross_page_pair"]
            if not pair:
                continue
            refs = []
            for index in op["record_indices"]:
                record = records_by_index[index]
                page = page_by_number[record["logical_page"]]
                refs.append({"record_index": index,
                             "logical_page": record["logical_page"],
                             "record_file_offset": record["record_file_offset"],
                             "record_length": record["record_length"],
                             "source_offset_in_page": record["source_offsets"][0],
                             "source_object_page_offset": record["source_object_page_offset"],
                             "target_object": record["target_object"],
                             "target_offset": record["target_offset"],
                             "target_flags": record["target_flags"],
                             "page_file_backed_range": page.get("file_backed_range"),
                             "physical_page_number": page.get("physical_page_number")})
            refs.sort(key=lambda row: row["logical_page"])
            adjacent_file_pages = (refs[0]["page_file_backed_range"] is not None and
                                   refs[1]["page_file_backed_range"] is not None and
                                   refs[0]["page_file_backed_range"][1] == refs[1]["page_file_backed_range"][0])
            run_pairs.append({"object": op["source_object"],
                              "destination_offset": op["source_offset"],
                              "width": op["width"], "records": refs,
                              "adjacent_file_page_bytes": adjacent_file_pages})
        if pairs is None:
            pairs = run_pairs
        elif run_pairs != pairs:
            raise SystemExit("cross-page logical pair set changed between placements")
        if len(run_pairs) != 13 or not all(row["adjacent_file_page_bytes"] for row in run_pairs):
            raise SystemExit("real stream does not contain 13 adjacent file-backed pairs")
        if selectors is None:
            selectors = []
            for op in result["operations"]:
                if op["width"] != 2:
                    continue
                row = records_by_index[op["record_index"]]
                selectors.append({"record_index": op["record_index"],
                                  "logical_page": row["logical_page"],
                                  "record_file_offset": row["record_file_offset"],
                                  "source_object": op["source_object"],
                                  "destination_offset": op["source_offset"],
                                  "target_object": op["target_object"],
                                  "selector_value": config["selectors"][op["target_object"]]})
        if len(selectors or []) != 7:
            raise SystemExit("real stream does not contain seven selector records")
        runs.append({"name": config["name"],
                     "status": result["status"],
                     "placements": result["placements"],
                     "synthetic_selectors": result["selectors"],
                     "records_accounted": result["records_accounted"],
                     "source_rows_accounted": result["source_rows_accounted"],
                     "logical_relocation_operations": result["logical_relocation_operations"],
                     "merged_cross_page_representations": result["merged_cross_page_representations"],
                     "selector_writes": result["selector_writes"],
                     "unsupported_records": result["unsupported_records"],
                     "unresolved_records": result["unresolved_records"],
                     "conflicts": result["conflicts"],
                     "successful_writes": result["successful_writes"],
                     "planned_write_set_sha256": result["planned_write_set_sha256"],
                     "independent_write_set_sha256": result["independent_write_set_sha256"],
                     "planned_operation_manifest_sha256": result["planned_operation_manifest_sha256"],
                     "independent_write_set_match": result["independent_write_set_match"],
                     "independent_parser": {"fixup_rows_by_source_type": ext_counts,
                                            "flat_reference_image_bytes": len(image),
                                            "offset32_object_bytes_checked": checked,
                                            "offset32_object_bytes_match": mismatch is None,
                                            "selector_writes_performed": 0,
                                            "selector_sites_excluded_from_byte_compare": len(selector_spans)},
                     "source_unchanged": result["source_unchanged"],
                     "untouched_bytes_unchanged": result["untouched_bytes_unchanged"],
                     "object_sha256_before": result["object_sha256_before"],
                     "object_sha256_after": result["object_sha256_after"],
                     "object_bytes_per_copy": result["object_bytes_per_copy"],
                     "before_after_object_buffer_bytes": result["before_after_object_buffer_bytes"],
                     "entry_metadata": result["entry_metadata"],
                     "stack_metadata": result["stack_metadata"],
                     "execution_performed": False,
                     "executable_mapping_created": False})

    synthetic_data = build_specimen()
    synthetic_layout = le_image_layout.build_load_plan(synthetic_data, "gui17-synthetic.le")
    synthetic_decoded = le_fixup_decoder.decode(synthetic_data, synthetic_layout)
    synthetic_runs = []
    literals = {
        "placement_a": {"object1+0x100": "20001400", "object1+0x20": "3000",
                        "object1+0xffe": "80001400", "object2+0x80": "30011000"},
        "placement_b": {"object1+0x100": "20005400", "object1+0x20": "4000",
                        "object1+0xffe": "80005400", "object2+0x80": "30015000"}}
    for config in RUNS:
        result = apply_complete(synthetic_data, synthetic_layout, synthetic_decoded,
                                config["placements"], config["selectors"])
        buffer = result["buffers"]
        actual = {"object1+0x100": bytes(buffer[1][0x100:0x104]).hex(),
                  "object1+0x20": bytes(buffer[1][0x20:0x22]).hex(),
                  "object1+0xffe": bytes(buffer[1][0xFFE:0x1002]).hex(),
                  "object2+0x80": bytes(buffer[2][0x80:0x84]).hex()}
        if actual != literals[config["name"]] or bytes(buffer[2][4096:]) != bytes(4096):
            raise SystemExit("synthetic literal or zero-fill expectation failed")
        synthetic_runs.append({"name": config["name"], "status": result["status"],
                               "placements": result["placements"],
                               "synthetic_selectors": result["selectors"],
                               "records_accounted": result["records_accounted"],
                               "logical_relocation_operations": result["logical_relocation_operations"],
                               "merged_cross_page_representations": result["merged_cross_page_representations"],
                               "selector_writes": result["selector_writes"],
                               "literal_expected_bytes": literals[config["name"]],
                               "literal_actual_bytes": actual,
                               "zero_fill_verified": bytes(buffer[2][4096:]) == bytes(4096),
                               "entry_metadata": result["entry_metadata"],
                               "stack_metadata": result["stack_metadata"],
                               "object_sha256_before": result["object_sha256_before"],
                               "object_sha256_after": result["object_sha256_after"],
                               "object_bytes_per_copy": result["object_bytes_per_copy"],
                               "before_after_object_buffer_bytes": result["before_after_object_buffer_bytes"],
                               "source_unchanged": result["source_unchanged"],
                               "untouched_bytes_unchanged": result["untouched_bytes_unchanged"]})

    evidence = {"schema": "protoos-gui17-commercial-relocation-v1",
                "tested_source_sha": TESTED_SOURCE_SHA,
                "input": {"archive_name": args.archive.name, "archive_sha256": sha(archive),
                          "executable_name": "_P_.EXE", "executable_size_bytes": len(data),
                          "executable_sha256": sha(data), "executable_modified": False},
                "layout": {"format": layout["format"], "status": layout["status"],
                           "objects": [{k: o[k] for k in ("index", "virtual_size", "relocation_base",
                                                         "page_map_index", "page_map_count")}
                                       for o in layout["objects"]],
                           "page_size": layout["header"]["page_size"],
                           "page_count": layout["header"]["page_count"],
                           "entry": layout["entry"], "stack": layout["stack"],
                           "materialized_bytes": layout["totals"]["object_virtual_bytes_sum"]},
                "decoder": {"status": decoded["status"],
                            "records": decoded["coverage"]["records_decoded"],
                            "source_rows": decoded["coverage"]["source_rows_emitted"],
                            "record_bytes": decoded["coverage"]["record_bytes_decoded"],
                            "records_by_source_type": decoded["counts_by_source_type"],
                            "unsupported_features_before_gui17": decoded["unsupported_features"]},
                "cross_page_findings": {"structural_basis": "The pinned independent DOS LE implementation documents repeated negative source offsets and writes only when the complete field fits the logical object buffer; IBM Revision 10 explicitly describes that record structure for LX. The IBM text is an LX cross-check, not a normative LE citation.",
                                        "records": 26, "verified_pairs": len(pairs or []),
                                        "logical_writes": len(pairs or []),
                                        "all_adjacent_file_page_bytes": all(p["adjacent_file_page_bytes"] for p in pairs or []),
                                        "pairs": pairs},
                "selector_findings": {"structural_basis": "The DOS LE parser independently confirms source type 0x02, a 16-bit source field, an internal target object and no target-offset field. It deliberately leaves selector bytes to the runtime. GUI-17 writes the explicit harness selector for that target object; values are hypothetical, not actual DOS/4GW assignments.",
                                      "records": len(selectors or []), "records": selectors},
                "independent_reference": {"repository": "sp00nznet/pcrecomp",
                                          "commit": REFERENCE_COMMIT,
                                          "path": "tools/le/le_parse.py",
                                          "sha256": REFERENCE_SHA256,
                                          "caveat": "Separate DOS LE parser and offset relocation implementation; source cites IBM LX documentation. It does not apply selector writes. GUI-17 excluded selector destinations from its byte comparison and independently verified them under explicit synthetic mappings."},
                "runs": runs,
                "synthetic_fixture": {"path": "tools/fixtures/gui17_le_complete.bin (generated, not committed)",
                                      "size_bytes": len(synthetic_data),
                                      "sha256": sha(synthetic_data),
                                      "commercial_content": False,
                                      "source_bytes_before": {"object1+0x100": "cccccccc",
                                                               "object1+0x20": "dddd",
                                                               "object1+0xffe": "e1e2e3e4",
                                                               "object2+0x80": "cccccccc"},
                                      "record_count": len(synthetic_decoded["records"]),
                                      "runs": synthetic_runs},
                "safety": {"host_only_bytearrays": True, "executable_memory": False,
                           "instruction_execution": False,
                           "archive_or_executable_written": False,
                           "commercial_relocated_bytes_recorded": False}}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"wrote {args.output}: {len(runs)} placements, {decoded['coverage']['records_decoded']} records")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
