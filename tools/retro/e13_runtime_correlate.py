#!/usr/bin/env python3
"""Compare short DOSBox-X runtime captures with E11/E12 private LE arrays."""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

import e11_le_probe
import e12_le_relocate


class CorrelationError(ValueError):
    pass


def num(value) -> int:
    return int(value, 0) if isinstance(value, str) else int(value)


def correlate(layout: dict, records: list[dict], plan: list[dict],
              mapping: dict, samples_doc: dict) -> dict:
    """Validate address provenance and compare bounded samples independently."""
    raw_objects = layout["objects"]
    meta = {o["number"]: o for o in raw_objects}
    unreloc = samples_doc["_unrelocated"]
    preferred = samples_doc["_preferred"]
    mapped = {}
    for row in mapping.get("objects", []):
        n = num(row["object"])
        if n not in meta or n in mapped:
            raise CorrelationError(f"unknown or duplicate runtime object {n}")
        base = num(row["linear_base"])
        size = num(row["virtual_size"])
        if size != meta[n]["virtual_size"]:
            raise CorrelationError(f"runtime size for object {n} differs from LE object size")
        if base < 0 or base + size > 0x100000000:
            raise CorrelationError(f"runtime object {n} address range is invalid")
        mapped[n] = {**row, "linear_base_value": base, "size_value": size}
    if set(mapped) != set(meta):
        raise CorrelationError("runtime mapping must identify every LE object")

    capture = mapping["capture_segment"]
    capture_selector = num(capture["selector"])
    capture_base = num(capture["base"])
    capture_limit = num(capture["limit"])
    plan_by_record = {p["record"]: p for p in plan}
    decoded_by_record = {r["record"]: r for r in records}
    sample_ids = set()
    comparisons = []
    for sample in samples_doc["samples"]:
        sid = sample["sample_id"]
        if not isinstance(sid, str) or not sid or sid in sample_ids:
            raise CorrelationError(f"invalid or duplicate sample id {sid!r}")
        sample_ids.add(sid)
        obj = num(sample["object"])
        if obj not in meta:
            raise CorrelationError(f"sample {sid}: invalid object {obj}")
        offset = num(sample["object_offset"])
        actual = bytes.fromhex(sample["actual_bytes_hex"])
        if not actual or len(actual) > 64:
            raise CorrelationError(f"sample {sid}: sample must contain 1..64 bytes")
        if offset < 0 or offset > meta[obj]["virtual_size"] or len(actual) > meta[obj]["virtual_size"] - offset:
            raise CorrelationError(f"sample {sid}: sample is outside object {obj}")
        selector = num(sample["selector"])
        seg_offset = num(sample["selector_offset"])
        linear = num(sample["runtime_address"])
        if selector <= 0 or selector > 0xffff:
            raise CorrelationError(f"sample {sid}: selector is outside 16-bit selector range")
        if seg_offset < 0 or seg_offset > 0xffffffff:
            raise CorrelationError(f"sample {sid}: selector offset is outside 32-bit range")
        if linear < 0 or linear > 0xffffffff or len(actual) - 1 > 0xffffffff - linear:
            raise CorrelationError(f"sample {sid}: runtime address range is outside 32-bit address space")
        if selector != capture_selector or selector != num(mapping["execution_state"]["cs"]):
            raise CorrelationError(f"sample {sid}: selector does not match captured execution selector")
        if seg_offset > capture_limit or len(actual) - 1 > capture_limit - seg_offset:
            raise CorrelationError(f"sample {sid}: selector limit does not cover the sample")
        if capture_base + seg_offset != linear:
            raise CorrelationError(f"sample {sid}: selector/base to linear-address translation mismatch")
        expected_runtime_address = mapped[obj]["linear_base_value"] + offset
        if linear != expected_runtime_address:
            raise CorrelationError(f"sample {sid}: runtime address does not map to declared object offset")

        kind = sample["kind"]
        preferred_bytes = None
        runtime_bytes = None
        record_info = None
        if kind == "object_bytes":
            expected_image = sample["expected_image"]
            image = unreloc if expected_image == "unrelocated" else preferred if expected_image == "e12_preferred" else None
            if image is None:
                raise CorrelationError(f"sample {sid}: unsupported expected image")
            preferred_bytes = bytes(image[obj][offset:offset + len(actual)])
            status = "match" if actual == preferred_bytes else "mismatch"
            explanation = sample.get("explanation", "")
        elif kind == "relocation":
            rn = num(sample["record"])
            if rn not in plan_by_record or rn not in decoded_by_record:
                raise CorrelationError(f"sample {sid}: unknown relocation record {rn}")
            p, r = plan_by_record[rn], decoded_by_record[rn]
            if (r["source_object"] != obj or p["source_offset"] != offset or
                    p["width"] != len(actual)):
                raise CorrelationError(f"sample {sid}: sample range does not match relocation record")
            preferred_bytes = bytes.fromhex(p["expected_hex"])
            target_base = mapped[r["target_object"]]["linear_base_value"]
            if p["width"] == 4:
                value = target_base + r["target_offset"]
                if value > 0xffffffff:
                    raise CorrelationError(f"sample {sid}: runtime OFFSET32 value overflows")
                runtime_bytes = value.to_bytes(4, "little")
                status = "match" if actual == runtime_bytes else "mismatch"
                explanation = "Runtime-rebased internal OFFSET32 value recomputed from observed target object base."
            else:
                # The unique specimen OFFSET16 disagrees with E12's preferred
                # result; its selector-relative runtime rule is deliberately
                # left unresolved instead of guessed here.
                status = "match" if actual == preferred_bytes else "mismatch"
                explanation = "Actual bytes compared with the E12 preferred-image result; runtime OFFSET16 selector semantics remain unresolved."
            record_info = {"record": rn, "logical_page": r["logical_page"],
                           "source_type": r["source_type"],
                           "target_object": r["target_object"],
                           "target_offset": r["target_offset"],
                           "target_runtime_base": target_base,
                           "target_runtime_linear_address": target_base + r["target_offset"],
                           "preferred_bytes_hex": preferred_bytes.hex(),
                           "runtime_expected_bytes_hex": runtime_bytes.hex() if runtime_bytes is not None else None}
        else:
            raise CorrelationError(f"sample {sid}: unsupported sample kind {kind}")
        comparisons.append({"sample_id": sid, "object": obj, "object_offset": offset,
                            "runtime_address": linear, "selector": selector,
                            "selector_base": capture_base,
                            "expected_bytes_hex": preferred_bytes.hex(),
                            "runtime_expected_bytes_hex": runtime_bytes.hex() if runtime_bytes is not None else None,
                            "actual_bytes_hex": actual.hex(), "result": status,
                            "category": sample["category"], "explanation": explanation,
                            "evidence": sample["evidence"], "relocation": record_info})

    if not comparisons:
        raise CorrelationError("at least one runtime sample is required")

    return {"result": "PASS" if all(c["result"] == "match" for c in comparisons) else "PARTIAL",
            "input_sha256": layout["input_sha256"],
            "runtime_mapping": [{"object": n, "preferred_base": meta[n]["preferred_base"],
                                 "runtime_base": row["linear_base_value"],
                                 "virtual_size": row["size_value"],
                                 "evidence": row["evidence"]} for n,row in sorted(mapped.items())],
            "execution_state": mapping["execution_state"],
            "sample_count": len(comparisons),
            "matches": sum(c["result"] == "match" for c in comparisons),
            "mismatches": sum(c["result"] == "mismatch" for c in comparisons),
            "comparisons": comparisons,
            "limits": ["DOSBox-X protected-mode guest state is CPL0, not a ProtoOS CPL3 application.",
                       "Runtime bases are observed for this run and DOSBox-X setup only.",
                       "OFFSET16 selector/segment semantics are unresolved; no correction was applied to E12."]}


def run(exe: Path, mapping_path: Path, samples_path: Path) -> dict:
    data = exe.read_bytes()
    layout = e11_le_probe.inspect(data, reconstruct=True)
    records = e12_le_relocate.decode_records(data, layout)
    plan = e12_le_relocate.plan_patches(records, layout["objects"])
    unreloc = e12_le_relocate.reconstruct(data, layout)
    preferred = e12_le_relocate.apply_plan(unreloc, plan)
    mapping = json.loads(mapping_path.read_text(encoding="utf-8-sig"))
    sample_doc = json.loads(samples_path.read_text(encoding="utf-8-sig"))
    sample_doc["_unrelocated"] = unreloc
    sample_doc["_preferred"] = preferred
    result = correlate(layout, records, plan, mapping, sample_doc)
    result["sample_specification_sha256"] = hashlib.sha256(samples_path.read_bytes()).hexdigest()
    result["mapping_sha256"] = hashlib.sha256(mapping_path.read_bytes()).hexdigest()
    return result


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("executable", type=Path)
    ap.add_argument("mapping", type=Path)
    ap.add_argument("samples", type=Path)
    ap.add_argument("--output", type=Path)
    args = ap.parse_args()
    try:
        result = run(args.executable, args.mapping, args.samples)
    except (OSError, json.JSONDecodeError, e11_le_probe.FormatError,
            e12_le_relocate.RelocationError, CorrelationError, KeyError, ValueError) as exc:
        print(f"REJECT: {exc}", file=sys.stderr)
        return 1
    rendered = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(rendered, encoding="utf-8")
    else:
        sys.stdout.write(rendered)
    return 0 if result["result"] == "PASS" else 2


if __name__ == "__main__":
    raise SystemExit(main())
