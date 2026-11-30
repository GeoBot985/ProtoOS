#!/usr/bin/env python3
"""Validate and statically summarize the committed GUI-11 DOS catalog.

This is byte-pattern inspection only. Candidates are not a disassembly and are
never presented as complete instruction or DOS-service inventories.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

DEFAULT_CATALOG = Path(__file__).with_name("dos_compat_catalog.json")


def inspect_catalog(repo_root: Path, catalog_path: Path) -> dict:
    catalog = json.loads(catalog_path.read_text(encoding="utf-8"))
    if catalog.get("schema") != "protoos-dos-compat-catalog-v1":
        raise ValueError("unsupported catalog schema")
    specimens = catalog.get("specimens")
    if not isinstance(specimens, list) or not specimens:
        raise ValueError("catalog has no specimen list")
    ids: set[str] = set()
    results = []
    for item in specimens:
        specimen_id = item.get("id")
        if not isinstance(specimen_id, str) or not re.fullmatch(r"COM-[0-9]{2}", specimen_id):
            raise ValueError(f"invalid specimen ID: {specimen_id!r}")
        if specimen_id in ids:
            raise ValueError(f"duplicate specimen ID: {specimen_id}")
        ids.add(specimen_id)
        relpath = Path(item["path"])
        if relpath.is_absolute() or ".." in relpath.parts or relpath.suffix.lower() != ".com":
            raise ValueError(f"unsafe or unsupported executable path for {specimen_id}")
        path = (repo_root / relpath).resolve()
        if repo_root.resolve() not in path.parents:
            raise ValueError(f"specimen path escapes repository: {specimen_id}")
        data = path.read_bytes()
        actual_hash = hashlib.sha256(data).hexdigest()
        if actual_hash != item.get("sha256", "").lower():
            raise ValueError(f"SHA-256 mismatch for {specimen_id}: {actual_hash}")
        if not data or len(data) > 0xFEFF:
            raise ValueError(f"invalid COM image size for {specimen_id}: {len(data)}")
        if item.get("assembly_source"):
            source = (repo_root / item["assembly_source"]).resolve()
            if repo_root.resolve() not in source.parents or not source.is_file():
                raise ValueError(f"missing audited source for {specimen_id}")
        interrupts = sorted({data[index + 1] for index, byte in enumerate(data[:-1]) if byte == 0xCD})
        opcode_candidates = {}
        for opcode in (0x0F, 0x66, 0x67, 0xF2, 0xF3):
            count = data.count(bytes((opcode,)))
            if count:
                opcode_candidates[f"0x{opcode:02x}"] = count
        results.append({
            "confirmed_metadata": {
                "id": specimen_id,
                "name": item["name"],
                "category": item["category"],
                "path": relpath.as_posix(),
                "bytes": len(data),
                "sha256": actual_hash,
                "profile": item["profile"],
                "slice_budget": item["slice_budget"],
                "total_budget": item["total_budget"],
                "expected": item["expected"],
                "limitations": item.get("limitations", ""),
            },
            "static_candidates": {
                "interrupt_immediates_after_cd": [f"0x{value:02x}" for value in interrupts],
                "selected_opcode_byte_counts": opcode_candidates,
                "warning": "Raw byte patterns can be false positives or miss indirect/dynamic behavior; not a complete disassembly.",
            },
            "dynamically_observed": None,
        })
    return {"schema": "protoos-dos-compat-inspection-v1", "specimens": results}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo-root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--catalog", type=Path, default=DEFAULT_CATALOG)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        result = inspect_catalog(args.repo_root, args.catalog)
    except (OSError, ValueError, KeyError, json.JSONDecodeError) as error:
        print(f"catalog inspection failed: {error}", file=sys.stderr)
        return 1
    encoded = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(encoded, encoding="utf-8")
    else:
        print(encoded, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
