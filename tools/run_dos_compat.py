"""Run all approved catalog specimens through the actual DOS16 interpreter."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys

from dos_compat_inspect import DEFAULT_CATALOG, inspect_catalog


def cleanup_is_reported(result: dict) -> bool:
    return (
        result.get("local_machine_reset") is True
        and result.get("shared_workspace_release") == "UNAVAILABLE_HOST_LOCAL_MACHINE"
        and "workspace_released" not in result
    )


def main() -> int:
    repo = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--catalog", type=Path, default=DEFAULT_CATALOG)
    parser.add_argument("--evidence-dir", type=Path, default=repo / "docs/gui/evidence/gui-11")
    args = parser.parse_args()
    inspection = inspect_catalog(repo, args.catalog)
    command = ["cargo", "run", "--manifest-path", "gui/Cargo.toml", "--features", "dos-console",
               "--example", "gui11_compat", "--", args.source_sha]
    completed = subprocess.run(command, cwd=repo, text=True, capture_output=True, check=False)
    if completed.returncode:
        print(completed.stdout, end="", file=sys.stdout)
        print(completed.stderr, end="", file=sys.stderr)
        return completed.returncode
    lines = [line for line in completed.stdout.splitlines() if line.startswith("{\"schema\":")]
    if not lines:
        print("compatibility runner did not emit a JSON result object", file=sys.stderr)
        return 1
    dynamic = json.loads(lines[-1])
    if dynamic.get("source_commit") != args.source_sha or len(dynamic.get("specimens", [])) != 6:
        print("compatibility runner source/catalog provenance mismatch", file=sys.stderr)
        return 1
    expected_hashes = {s["confirmed_metadata"]["id"]: s["confirmed_metadata"]["sha256"] for s in inspection["specimens"]}
    for result in dynamic["specimens"]:
        if result["source_commit"] != args.source_sha or result["specimen_sha256"] != expected_hashes.get(result["specimen_id"]):
            print(f"compatibility result provenance mismatch: {result.get('specimen_id')}", file=sys.stderr)
            return 1
        if result["expectation_result"] not in ("PASS", "EXPECTED_FAILURE") or not cleanup_is_reported(result):
            print(f"compatibility expectation failed for {result['specimen_id']}: {result['expectation_result']}", file=sys.stderr)
            return 1
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    (args.evidence_dir / "static-inspection.json").write_text(json.dumps(inspection, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    result = {
        **dynamic,
        "tested_source_sha": args.source_sha,
        "host": sys.platform,
        "rustc": subprocess.check_output(["rustc", "--version", "--verbose"], cwd=repo, text=True).strip(),
        "cargo": subprocess.check_output(["cargo", "--version"], cwd=repo, text=True).strip(),
        "command": command,
        "limitations": [
            "Execution uses the shared protoos_dos16::Machine; the host runner is not a separate interpreter.",
            "Static byte candidates are not a complete disassembly and can include false positives.",
            "The reported FNV-1a output/frame hashes are evidence identifiers, not cryptographic integrity hashes.",
        ],
    }
    (args.evidence_dir / "compatibility-results.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    rows = ["| ID | Specimen | Observed outcome | Expectation | Instructions | Operations | Input bytes | Output bytes |",
            "|---|---|---|---|---:|---:|---:|---:|"]
    for item in dynamic["specimens"]:
        rows.append(f"| {item['specimen_id']} | {item['specimen_id']} | {item['observed_outcome']} | {item['expectation_result']} | {item['instruction_count']} | {item['operation_count']} | {item['accepted_input']} | {item['output_length']} |")
    summary = "# GUI-11 DOS Compatibility Results\n\n" + f"Tested source commit: `{args.source_sha}`\n\n" + "The six fixed catalog entries were statically hash-checked and dynamically executed by `protoos_dos16::Machine`. Negative specimens are reported as expected failures, not as compatible DOS applications.\n\n" + "\n".join(rows) + "\n\nStatic scan candidates are explicitly incomplete byte-pattern observations; see `static-inspection.json`.\n"
    (args.evidence_dir / "compatibility-summary.md").write_text(summary, encoding="utf-8")
    print(json.dumps({"source_sha": args.source_sha, "specimens": len(dynamic["specimens"]), "verdict": "PASS"}, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
