#!/usr/bin/env python3
"""Validate the committed E13 evidence bundle and its internal cross-links."""
from __future__ import annotations

import json
import sys
from pathlib import Path


class EvidenceError(ValueError):
    pass


def load(path: Path) -> dict:
    try:
        value = json.loads(path.read_text(encoding="utf-8-sig"))
    except (OSError, json.JSONDecodeError) as exc:
        raise EvidenceError(f"cannot parse {path.name}: {exc}") from exc
    if not isinstance(value, dict):
        raise EvidenceError(f"{path.name} must contain a JSON object")
    return value


def validate(root: Path) -> dict:
    mapping = load(root / "runtime-object-mapping.json")
    samples = load(root / "runtime-memory-samples.json")
    result = load(root / "correlation-results.json")
    env = load(root / "environment.json")
    if mapping.get("source_e12_commit") != "260eb57bc4bda9b4940765aa8046675e2ec17ce1":
        raise EvidenceError("mapping source is not the accepted E12 commit")
    if mapping.get("specimen_sha256") != env.get("specimen", {}).get("sha256"):
        raise EvidenceError("mapping and environment specimen hashes differ")
    if result.get("input_sha256") != env.get("specimen", {}).get("sha256"):
        raise EvidenceError("correlation input hash differs from specimen manifest")
    rows = samples.get("samples")
    comparisons = result.get("comparisons")
    if not isinstance(rows, list) or not rows or not isinstance(comparisons, list):
        raise EvidenceError("samples and comparisons must be non-empty arrays")
    by_id = {}
    for row in rows:
        sid = row.get("sample_id")
        if not isinstance(sid, str) or not sid or sid in by_id:
            raise EvidenceError(f"invalid or duplicate input sample id {sid!r}")
        try:
            actual = bytes.fromhex(row["actual_bytes_hex"])
        except (KeyError, ValueError) as exc:
            raise EvidenceError(f"invalid sample bytes for {sid}") from exc
        if not 1 <= len(actual) <= 64:
            raise EvidenceError(f"sample {sid} is outside the 1..64 byte limit")
        by_id[sid] = row
    seen = set()
    matches = mismatches = 0
    relocations = []
    for row in comparisons:
        sid = row.get("sample_id")
        if sid not in by_id or sid in seen:
            raise EvidenceError(f"missing/duplicate comparison for {sid!r}")
        seen.add(sid)
        if bytes.fromhex(row["actual_bytes_hex"]) != bytes.fromhex(by_id[sid]["actual_bytes_hex"]):
            raise EvidenceError(f"comparison bytes differ from capture for {sid}")
        if row.get("result") == "match":
            matches += 1
        elif row.get("result") == "mismatch":
            mismatches += 1
        else:
            raise EvidenceError(f"invalid comparison result for {sid}")
        if row.get("relocation") is not None:
            relocations.append(row["relocation"])
    if seen != set(by_id):
        raise EvidenceError("not every input sample has exactly one comparison")
    expected_status = "PASS" if mismatches == 0 else "PARTIAL"
    if (result.get("sample_count"), result.get("matches"), result.get("mismatches"), result.get("result")) != (
        len(rows), matches, mismatches, expected_status
    ):
        raise EvidenceError("summary counts/status do not match individual comparisons")
    if len(relocations) < 5 or not any(r.get("source_type") == 5 for r in relocations):
        raise EvidenceError("evidence must include at least five relocations and the OFFSET16 case")
    transcript = root / "debugger-transcript.jsonl"
    try:
        lines = transcript.read_text(encoding="utf-8").splitlines()
        parsed = [json.loads(line) for line in lines]
    except (OSError, json.JSONDecodeError) as exc:
        raise EvidenceError(f"invalid debugger JSONL: {exc}") from exc
    if not parsed or any(not isinstance(x.get("request"), str) or not isinstance(x.get("response"), list) for x in parsed):
        raise EvidenceError("debugger JSONL records have an invalid shape")
    if any("C:\\Users\\" in json.dumps(x) for x in parsed):
        raise EvidenceError("debugger JSONL contains an unsanitized local Windows path")
    return {"result": result["result"], "samples": len(rows), "matches": matches,
            "mismatches": mismatches, "relocations": len(relocations),
            "debugger_records": len(parsed)}


def main() -> int:
    root = (Path(__file__).resolve().parents[2] /
            "docs/retro/evidence/e13-runtime-image")
    try:
        summary = validate(root)
    except EvidenceError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    print("PASS: " + json.dumps(summary, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
