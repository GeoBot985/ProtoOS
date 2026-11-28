from __future__ import annotations
import argparse, hashlib, json
from pathlib import Path

EXPECTED_SHA = "cb2407319db7efb054351b59f19302af2c480aee"

def sha(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()

def main() -> int:
    ap = argparse.ArgumentParser(description="Validate GUI-03R-ENV captured evidence and optional local S-01 fixtures.")
    ap.add_argument("--fixture-dir", type=Path, help="outside-repository fixture directory used during the run")
    ap.add_argument("--verify-only", action="store_true", help="check the current checksum manifest without rewriting evidence-validation.json")
    args = ap.parse_args()
    root = Path(__file__).resolve().parent
    results = {}
    source = json.loads((root / "source-manifest.json").read_text(encoding="utf-8"))
    results["source_unchanged"] = source["verification_source_sha"] == EXPECTED_SHA and not source["non_documentation_paths_changed_since_implementation"]
    s01 = json.loads((root / "s01-qemu-results.json").read_text(encoding="utf-8"))
    rows = [run for case in s01["cases"] for run in case["runs"]]
    results["s01_guest_matrix"] = s01["source_sha"] == EXPECTED_SHA and s01["result"] == "PASS" and len(s01["cases"]) == 21 and len(rows) == 63 and all(r["pass"] and not r["timed_out"] and r["exit_code"] == 33 for r in rows)
    results["s01_three_runs_each"] = len(s01["cases"]) == 21 and all(len(c["runs"]) == 3 for c in s01["cases"])
    g0 = json.loads((root / "g0-results.json").read_text(encoding="utf-8"))
    results["s01_g0"] = g0["source_sha"] == EXPECTED_SHA and g0["result"] == "PASS" and len(g0["runs"]) == 3 and all(r["pass"] for r in g0["runs"])
    r5 = json.loads((root / "r5/suite-result.json").read_text(encoding="utf-8"))
    results["r5_positive"] = r5["source_sha"] == EXPECTED_SHA and r5["pass"] and len(r5["runs"]) == 3 and all(r["pass"] and r["exit_code"] == 33 and not r["timed_out"] for r in r5["runs"])
    r6 = json.loads((root / "r6/suite-result.json").read_text(encoding="utf-8"))
    results["r6_suite"] = r6["source_sha"] == EXPECTED_SHA and r6["pass"] and r6["g0"]["pass"] and len(r6["runs"]) == 4 and all(r["pass"] and not r["timed_out"] for r in r6["runs"])
    r7 = json.loads((root / "r7/suite-result.json").read_text(encoding="utf-8"))
    results["r7_suite"] = r7["source_sha"] == EXPECTED_SHA and r7["pass"] and r7["interactive"]["pass"] and r7["unsupported_mode"]["pass"]
    if args.fixture_dir:
        manifest = json.loads((args.fixture_dir / "manifest.json").read_text(encoding="utf-8"))
        fixtures = {**manifest["positive"], **manifest["negative"], **manifest["review_fixtures"]}
        checked = []
        for item in fixtures.values():
            path = args.fixture_dir / item["image"]
            checked.append(path.is_file() and path.stat().st_size == item["image_bytes"] if "image_bytes" in item else path.is_file())
            checked[-1] = checked[-1] and sha(path) == item["image_sha256"]
        results["fixture_images"] = len(fixtures) == 22 and len(checked) == 22 and all(checked)
    manifest_path = root / "SHA256SUMS.txt"
    if manifest_path.exists():
        records = [line.strip().split("  ", 1) for line in manifest_path.read_text(encoding="utf-8").splitlines() if line.strip()]
        checked = []
        for digest, rel in records:
            path = root / rel
            checked.append(path.is_file() and sha(path) == digest)
        results["sha256_manifest"] = bool(records) and all(checked)
        results["sha256_entries"] = len(records)
    payload = {"source_sha": EXPECTED_SHA, "results": results, "pass": all(v for k, v in results.items() if k != "sha256_entries")}
    if not args.verify_only:
        out = root / "evidence-validation.json"
        out.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for key, value in results.items():
        print(f"{key}: {value}")
    print("evidence validation:", "PASS" if payload["pass"] else "FAIL")
    return 0 if payload["pass"] else 1

if __name__ == "__main__":
    raise SystemExit(main())
