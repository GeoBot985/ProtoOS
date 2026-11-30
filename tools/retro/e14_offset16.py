#!/usr/bin/env python3
"""Reproduce bounded E14 OFFSET16 record and competing-value calculations.

This tool analyzes the selected external specimen and constructs one small
synthetic LE fixup record. It does not load or execute LE code.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

import e11_le_probe
import e12_le_relocate


EXPECTED_SHA256 = "b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27"
SYNTHETIC_CASES = (
    (0x60000, 0x0002),
    (0x61234, 0x0002),
    (0x1FE000, 0x0002),
    (0x120100, 0x0010),
)


def decode_one_record(raw: bytes) -> dict:
    """Decode a single synthetic OFFSET16 internal record with E12's parser."""
    # One-page fixup table: offsets 0 and len(raw), followed by the record.
    data = bytearray(8 + len(raw))
    data[4:8] = len(raw).to_bytes(4, "little")
    data[8:] = raw
    layout = {
        "mz": {"embedded_le_header_file_offset": 0},
        "header": {"num_pages": 1, "fixpage_off": 0, "fixrec_off": 8,
                   "fixup_size": len(data)},
        "page_map": [{"logical_page": 1, "object_number": 1,
                      "object_offset": 0, "logical_bytes": 4096}],
    }
    rows = e12_le_relocate.decode_records(bytes(data), layout)
    if len(rows) != 1:
        raise ValueError(f"expected one decoded record, found {len(rows)}")
    return rows[0]


def synthetic_hypotheses() -> list[dict]:
    raw = bytes((0x05, 0x00, 0x00, 0x00, 0x02, 0x02, 0x00))
    record = decode_one_record(raw)
    if (record["source_type"], record["target_object"],
            record["target_offset"], record["target_offset_width"]) != (5, 2, 2, 2):
        raise ValueError("synthetic record did not decode as bounded internal OFFSET16")

    rows = []
    for base, target_offset in SYNTHETIC_CASES:
        case_record = bytes((0x05, 0x00, 0x00, 0x00, 0x02,
                             target_offset & 0xFF, (target_offset >> 8) & 0xFF))
        case_decoded = decode_one_record(case_record)
        if case_decoded["target_offset"] != target_offset:
            raise ValueError("synthetic target offset did not round-trip through LE record")
        objects = [
            {"number": 1, "virtual_size": 4096, "preferred_base": 0x10000},
            {"number": 2, "virtual_size": 64, "preferred_base": base},
        ]
        plan = e12_le_relocate.plan_patches([case_decoded], objects)
        h1 = target_offset
        # Independently calculate H2 as a 16-bit field receiving low16(linear).
        h2 = (base + target_offset) & 0xFFFF
        rows.append({"target_base": base, "target_offset": target_offset,
                     "synthetic_record_hex": case_record.hex(),
                     "record_stored_value_h1_object_relative": plan[0]["value"],
                     "independent_h1_expected": h1,
                     "h2_low16_runtime_linear": h2,
                     "h1_h2_distinguished": h1 != h2,
                     "loader_execution": "NOT TESTED — host-side parser/math only"})
    return rows


def specimen_record(executable: Path) -> dict:
    data = executable.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != EXPECTED_SHA256:
        raise ValueError(f"unexpected specimen SHA-256 {digest}")
    layout = e11_le_probe.inspect(data, reconstruct=True)
    records = e12_le_relocate.decode_records(data, layout)
    selected = records[10969]
    if selected["record"] != 10969:
        raise ValueError("record index is not 10969")
    page_start = selected["record_file_offset"]
    raw = data[page_start:page_start + 7]
    buffers = e12_le_relocate.reconstruct(data, layout)
    before = bytes(buffers[2][0x0F:0x11])
    target_object = next(o for o in layout["objects"]
                         if o["number"] == selected["target_object"])
    expected_fields = (70, 2, 15, 5, 2, 2)
    observed_fields = (selected["logical_page"], selected["source_object"],
                       selected["source_offset_signed"], selected["source_type"],
                       selected["target_object"], selected["target_offset"])
    if observed_fields != expected_fields or raw != bytes.fromhex("05000f00020200"):
        raise ValueError(f"record 10969 mismatch: {observed_fields}, {raw.hex()}")
    return {"specimen_size": len(data), "specimen_sha256": digest,
            "record_number": 10969, "record_file_offset": page_start,
            "record_file_offset_hex": hex(page_start), "raw_record_hex": raw.hex(),
            "source_flags": raw[0], "target_flags": raw[1],
            "source_logical_page": selected["logical_page"],
            "source_offset_raw": selected["source_offset_raw"],
            "source_offset_signed": selected["source_offset_signed"],
            "source_object": selected["source_object"],
            "source_object_offset": 0x0F, "source_type": selected["source_type"],
            "destination_width": 2, "pre_relocation_bytes_hex": before.hex(),
            "target_object": selected["target_object"],
            "target_object_flags": target_object["flags"],
            "target_object_flags_hex": hex(target_object["flags"]),
            "target_object_executable": bool(target_object["flags"] & 0x0004),
            "target_object_16bit_default": not bool(target_object["flags"] & 0x2000),
            "target_offset": selected["target_offset"],
            "target_offset_width": selected["target_offset_width"],
            "target_flags_additive": bool(raw[1] & 0x04),
            "target_flags_object_number_16bit": bool(raw[1] & 0x40),
            "target_flags_offset_32bit": bool(raw[1] & 0x10),
            "runtime_base_e13": 0x1FE000,
            "h1_value": selected["target_offset"],
            "h2_value": (0x1FE000 + selected["target_offset"]) & 0xFFFF}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path,
                        help="unchanged external Doom 1.9 shareware DOOM.EXE")
    parser.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args()
    try:
        specimen = specimen_record(args.executable)
        hypotheses = synthetic_hypotheses()
    except (OSError, ValueError, e11_le_probe.FormatError,
            e12_le_relocate.RelocationError, IndexError, KeyError) as exc:
        print(f"REJECT: {exc}", file=sys.stderr)
        return 1
    args.output_dir.mkdir(parents=True, exist_ok=True)
    (args.output_dir / "offset16-record.json").write_text(
        json.dumps(specimen, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    (args.output_dir / "hypothesis-matrix.json").write_text(
        json.dumps({"synthetic_record_hex": "one validated record per case",
                    "record_validated_by": "tools/retro/e12_le_relocate.py decode_records",
                    "interpretations": [
                        {"id": "H1", "name": "object-relative", "formula": "target_offset"},
                        {"id": "H2", "name": "low16 runtime linear", "formula": "(runtime_base + target_offset) & 0xffff"},
                        {"id": "H3", "name": "other segment/runtime rule", "formula": None}],
                    "cases": hypotheses,
                    "scope": "controlled host calculations; no external LE loader executed"},
                   indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({"result": "PASS", "specimen_sha256": specimen["specimen_sha256"],
                      "raw_record_hex": specimen["raw_record_hex"],
                      "synthetic_cases": len(hypotheses),
                      "distinguishing_cases": sum(r["h1_h2_distinguished"] for r in hypotheses),
                      "loader_execution": "NOT TESTED"}, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
