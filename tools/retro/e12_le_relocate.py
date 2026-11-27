#!/usr/bin/env python3
"""Bounded host-only LE relocation planner, applier and independent verifier.

Only LE internal offset16 and offset32 records are supported. Specimen bytes
are parsed read-only and copied into ordinary Python bytearrays; nothing runs.
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import struct
import sys
from pathlib import Path

import e11_le_probe


class RelocationError(ValueError):
    pass


def need(data: bytes, off: int, size: int, what: str) -> None:
    if off < 0 or size < 0 or off > len(data) or size > len(data) - off:
        raise RelocationError(f"truncated/out-of-range {what}: offset=0x{off:x} size={size}")


def decode_records(data: bytes, layout: dict) -> list[dict]:
    """Decode the complete per-logical-page fixup table with strict bounds."""
    h, hdr = layout["mz"]["embedded_le_header_file_offset"], layout["header"]
    pages = hdr["num_pages"]
    fp, fr = h + hdr["fixpage_off"], h + hdr["fixrec_off"]
    need(data, fp, (pages + 1) * 4, "fixup page-offset table")
    offsets = list(struct.unpack_from(f"<{pages + 1}I", data, fp))
    if offsets[0] != 0 or any(a > b for a, b in zip(offsets, offsets[1:])):
        raise RelocationError("fixup page offsets are not monotone from zero")
    section_end = fp + hdr["fixup_size"]
    need(data, fp, hdr["fixup_size"], "fixup section")
    if fr + offsets[-1] > section_end:
        raise RelocationError("fixup records exceed declared section")
    page_by_num = {p["logical_page"]: p for p in layout["page_map"]}
    out = []
    for page_no in range(1, pages + 1):
        cur, end = fr + offsets[page_no - 1], fr + offsets[page_no]
        while cur < end:
            rec_at = cur
            need(data, cur, 2, "fixup flags")
            sf, tf = data[cur], data[cur + 1]; cur += 2
            typ, target_kind = sf & 0x0f, tf & 3
            if sf & 0xd0 or tf & 0x08:
                raise RelocationError(f"reserved flags in record at 0x{rec_at:x}")
            if sf & 0x20:
                raise RelocationError(f"source-list fixup unsupported at 0x{rec_at:x}")
            if typ not in (5, 7) or target_kind != 0:
                raise RelocationError(f"unsupported fixup type/target {typ}/{target_kind} at 0x{rec_at:x}")
            need(data, cur, 2, "source offset")
            raw_src = struct.unpack_from("<H", data, cur)[0]; cur += 2
            src = raw_src if raw_src < 0x8000 else raw_src - 0x10000
            index_width = 2 if tf & 0x40 else 1
            target_width = 4 if tf & 0x10 else 2
            need(data, cur, index_width, "target object index")
            target_obj = int.from_bytes(data[cur:cur + index_width], "little"); cur += index_width
            need(data, cur, target_width, "target object offset")
            target_off = int.from_bytes(data[cur:cur + target_width], "little"); cur += target_width
            if tf & 4:
                raise RelocationError(f"additive fixup unsupported at 0x{rec_at:x}")
            if cur > end:
                raise RelocationError(f"fixup record crosses logical page record boundary at 0x{rec_at:x}")
            page = page_by_num.get(page_no)
            if page is None or page["object_number"] is None:
                raise RelocationError(f"fixup source page {page_no} has no object")
            out.append({"record": len(out), "record_file_offset": rec_at,
                        "logical_page": page_no, "source_type": typ,
                        "source_offset_raw": raw_src, "source_offset_signed": src,
                        "source_object": page["object_number"],
                        "source_page_object_offset": page["object_offset"],
                        "source_page_bytes": page["logical_bytes"],
                        "target_object": target_obj, "target_offset": target_off,
                        "target_offset_width": target_width})
    return out


def plan_patches(records: list[dict], objects: list[dict]) -> list[dict]:
    """Validate every record and reject conflicting destinations before writes."""
    by_num = {o["number"]: o for o in objects}
    if len(by_num) != len(objects):
        raise RelocationError("duplicate object number")
    plan = []
    for r in records:
        so, to = r["source_object"], r["target_object"]
        if so not in by_num:
            raise RelocationError(f"invalid source object {so}")
        if to not in by_num:
            raise RelocationError(f"invalid target object {to}")
        width = {5: 2, 7: 4}.get(r["source_type"])
        if width is None:
            raise RelocationError(f"unsupported source type {r['source_type']}")
        src = r["source_page_object_offset"] + r["source_offset_signed"]
        if src < 0:
            raise RelocationError(f"negative effective source offset {src} in record {r['record']}")
        ssize = by_num[so]["virtual_size"]
        if src > ssize or width > ssize - src:
            raise RelocationError(f"patch [{src}, {src+width}) exceeds source object {so} size {ssize}")
        target = by_num[to]
        if r["target_offset"] > target["virtual_size"]:
            raise RelocationError(f"target offset exceeds object {to}")
        # LE OFFSET32 internal fixups produce a preferred linear address.
        # OFFSET16 produces an object-relative offset (not a selector or a
        # 32-bit preferred linear address); preserve that distinction.
        value = (target["preferred_base"] + r["target_offset"]) if width == 4 else r["target_offset"]
        if value >= 1 << (8 * width):
            raise RelocationError(f"relocation value 0x{value:x} does not fit {width * 8} bits")
        cross = (r["source_offset_signed"] < 0 or
                 r["source_offset_signed"] + width > r["source_page_bytes"])
        plan.append({**r, "source_offset": src, "width": width,
                     "value": value, "expected_hex": value.to_bytes(width, "little").hex(),
                     "cross_page": cross})
    # LE records split a page-crossing fixup into one record per page. The
    # signed source offset on the second page resolves to the same destination.
    # Permit only the exact, matching two-record representation documented by
    # the format; all other overlaps remain ambiguous and are rejected.
    spans = sorted((p["source_object"], p["source_offset"],
                    p["source_offset"] + p["width"], p["record"]) for p in plan)
    for a, b in zip(spans, spans[1:]):
        if a[0] == b[0] and b[1] < a[2]:
            pa, pb = plan[a[3]], plan[b[3]]
            first, second = sorted((pa, pb), key=lambda p: p["logical_page"])
            exact_cross_page_pair = (
                a[1] == b[1] and a[2] == b[2] and
                pa["width"] == pb["width"] and pa["value"] == pb["value"] and
                pa["target_object"] == pb["target_object"] and
                pa["target_offset"] == pb["target_offset"] and
                pa["source_type"] == pb["source_type"] and
                abs(pa["logical_page"] - pb["logical_page"]) == 1 and
                first["source_page_object_offset"] + first["source_page_bytes"] == second["source_page_object_offset"] and
                first["source_offset_signed"] >= 0 and
                first["source_offset_signed"] + first["width"] > first["source_page_bytes"] and
                second["source_offset_signed"] < 0
            )
            if not exact_cross_page_pair:
                raise RelocationError(f"overlapping relocation destinations records {a[3]} and {b[3]}")
    return plan


def reconstruct(data: bytes, layout: dict) -> dict[int, bytearray]:
    buffers = {o["number"]: bytearray(o["virtual_size"]) for o in layout["objects"]}
    for p in layout["page_map"]:
        if p["type"] == 3 or not p["initialized_bytes"]:
            continue
        start, n = p["object_offset"], p["initialized_bytes"]
        need(data, p["file_offset"], n, "mapped page data")
        buffers[p["object_number"]][start:start + n] = data[p["file_offset"]:p["file_offset"] + n]
    return buffers


def apply_plan(buffers: dict[int, bytearray], plan: list[dict]) -> dict[int, bytearray]:
    """Apply only to copies and only after the entire plan validates."""
    result = {n: bytearray(b) for n, b in buffers.items()}
    written = set()
    for p in plan:
        key = (p["source_object"], p["source_offset"], p["width"])
        if key in written:  # the second page record describes the same patch
            continue
        result[p["source_object"]][p["source_offset"]:p["source_offset"] + p["width"]] = bytes.fromhex(p["expected_hex"])
        written.add(key)
    return result


def verify_independently(records: list[dict], objects: list[dict],
                         relocated: dict[int, bytearray]) -> list[dict]:
    """Recompute target/source semantics from decoded rows, not plan output."""
    by_num = {o["number"]: o for o in objects}
    verified = []
    for r in records:
        if r["source_object"] not in by_num or r["target_object"] not in by_num:
            raise RelocationError("independent verifier found invalid object reference")
        width = 2 if r["source_type"] == 5 else 4 if r["source_type"] == 7 else 0
        if not width:
            raise RelocationError("independent verifier found unsupported encoding")
        dest = r["source_page_object_offset"] + r["source_offset_signed"]
        if dest < 0 or dest + width > len(relocated[r["source_object"]]):
            raise RelocationError("independent verifier found out-of-range destination")
        value = r["target_offset"] if width == 2 else by_num[r["target_object"]]["preferred_base"] + r["target_offset"]
        if value >= 1 << (8 * width):
            raise RelocationError("independent verifier found value overflow")
        expected = value.to_bytes(width, "little")
        actual = bytes(relocated[r["source_object"]][dest:dest + width])
        if actual != expected:
            raise RelocationError(f"verification mismatch record {r['record']}: {actual.hex()} != {expected.hex()}")
        verified.append({"record": r["record"], "source_object": r["source_object"],
                         "source_offset": dest, "width": width,
                         "expected_hex": expected.hex(), "actual_hex": actual.hex()})
    return verified


def run(exe: Path) -> dict:
    original = exe.read_bytes()
    layout = e11_le_probe.inspect(original, reconstruct=True)
    records = decode_records(original, layout)
    if len(records) != layout["fixups"]["record_count"]:
        raise RelocationError("independent fixup count differs from E11 baseline")
    source_hash = hashlib.sha256(original).hexdigest()
    unrelocated = reconstruct(original, layout)
    before_hashes = {n: hashlib.sha256(b).hexdigest() for n, b in unrelocated.items()}
    plan = plan_patches(records, layout["objects"])
    relocated = apply_plan(unrelocated, plan)
    verified = verify_independently(records, layout["objects"], relocated)
    if hashlib.sha256(exe.read_bytes()).hexdigest() != source_hash:
        raise RelocationError("input executable changed during read-only experiment")
    if {n: hashlib.sha256(b).hexdigest() for n, b in unrelocated.items()} != before_hashes:
        raise RelocationError("unrelocated original arrays were modified")
    counts = collections.Counter(p["source_type"] for p in plan)
    one_past = [p for p in plan if p["target_offset"] ==
                next(o["virtual_size"] for o in layout["objects"] if o["number"] == p["target_object"])]
    examples = plan[:5] + [q for q in plan if q["width"] == 2] + [q for q in plan if q["cross_page"]][:5]
    examples += one_past
    return {"result": "PASS", "input_sha256": source_hash,
            "input_size": len(original), "record_count": len(records),
            "supported_records": len(plan), "patches_planned": len(plan),
            "records_accounted_for_by_application": len(plan),
            "unique_destinations_written": len({(p["source_object"], p["source_offset"], p["width"]) for p in plan}),
            "patches_verified": len(verified),
            "counts_by_source_type": {"offset16": counts[5], "offset32": counts[7]},
            "cross_page_patches": sum(p["cross_page"] for p in plan),
            "overlapping_record_pairs": sum(p["source_offset_signed"] < 0 for p in plan),
            "overlapping_destinations": 0, "unsupported_records": 0,
            "one_past_target_records": len(one_past),
            "invalid_records": 0, "input_unchanged": True,
            "original_arrays_unchanged": True, "code_executed": False,
            "object_hashes_unrelocated": {str(n): h for n, h in before_hashes.items()},
            "object_hashes_relocated": {str(n): hashlib.sha256(b).hexdigest() for n,b in relocated.items()},
            "objects": [{"number": o["number"], "virtual_size": o["virtual_size"],
                         "preferred_base": o["preferred_base"]} for o in layout["objects"]],
            "examples": [{k: p[k] for k in ("record", "logical_page", "source_type", "source_offset_signed",
                         "source_object", "source_offset", "target_object", "target_offset", "value", "expected_hex", "cross_page")}
                         for p in examples],
            "method": "private Python bytearrays; complete prevalidated plan; copied-buffer application; independently recomputed verification"}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("executable", type=Path)
    ap.add_argument("--output", type=Path)
    args = ap.parse_args()
    try:
        result = run(args.executable)
    except (OSError, e11_le_probe.FormatError, RelocationError) as exc:
        print(f"REJECT: {exc}", file=sys.stderr)
        return 1
    rendered = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(rendered, encoding="utf-8")
    else:
        print(rendered, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
