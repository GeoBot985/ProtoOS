#!/usr/bin/env python3
"""Collect reproducible M-04 section, storage and guest resource measurements."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from datetime import datetime, timezone

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
CACHE = Path(os.environ.get("M04_CACHE_DIR", Path.home() / ".cache/protoos-m04"))
BUILD_CACHE = Path(os.environ.get("M01_CACHE_DIR", CACHE / "kernel-build"))
EVIDENCE = CACHE / "evidence"
ARTIFACTS = BUILD_CACHE / "artifacts"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sections(path: Path) -> dict[str, int]:
    output = subprocess.check_output(["size", "-A", str(path)], text=True)
    result: dict[str, int] = {}
    for line in output.splitlines():
        match = re.match(r"([^ ]+)\s+(\d+)\s+", line)
        if match:
            result[match.group(1)] = int(match.group(2))
    return result


def metric(text: str, marker: str) -> int:
    values = re.findall(rf"^{re.escape(marker)}([0-9a-f]{{16}})$", text, re.M)
    if len(values) != 1:
        raise RuntimeError(f"expected exactly one {marker} metric, got {values}")
    return int(values[0], 16)


def main() -> int:
    source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    build_result = json.loads((ARTIFACTS / "build-result.json").read_text())
    run_result = json.loads((EVIDENCE / "m04-native-runs.json").read_text())
    if build_result.get("mode") != "m04" or build_result.get("source_sha") != source_sha:
        raise SystemExit("M-04 build artifact is missing or has a different source revision")
    if run_result.get("source_sha") != source_sha or run_result.get("kernel_sha256") != build_result.get("kernel_elf_sha256"):
        raise SystemExit("M-04 boot evidence does not match the current kernel build")

    size_cache = CACHE / "size-m03"
    env = os.environ.copy()
    env["M01_CACHE_DIR"] = str(size_cache)
    command = [sys.executable, str(ROOT.parent / "tools/kernel/build.py"), "--mode", "m03-standard"]
    log = EVIDENCE / "m03-size-baseline-build.log"
    build = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    log.write_bytes(build.stdout)
    if build.returncode:
        raise RuntimeError(f"M-03 size baseline build failed; see {log}")

    m03_elf = size_cache / "artifacts/kernel.elf"
    m04_elf = ARTIFACTS / "kernel.elf"
    m03_sections, m04_sections = sections(m03_elf), sections(m04_elf)
    records = [run for run in run_result["runs"] if run["scenario"] in ("a1", "a2")]
    if len(records) != 6:
        raise SystemExit("expected six passing A1/A2 native runs for resource measurements")
    outputs = [run["serial_output"] for run in records]
    metrics = {
        "payload_staging_bytes": [metric(text, "M04|RESOURCE|PAYLOAD_STAGING_BYTES|") for text in outputs],
        "directory_staging_bytes": [metric(text, "M04|RESOURCE|DIRECTORY_STAGING_BYTES|") for text in outputs],
        "loaded_image_descriptor_bytes": [metric(text, "M04|RESOURCE|LOADED_IMAGE_BYTES|") for text in outputs],
        "lease_array_bytes": [metric(text, "M04|RESOURCE|LEASE_ARRAY_BYTES|") for text in outputs],
        "application_frame_limit": [metric(text, "M04|RESOURCE|MAX_APPLICATION_FRAMES|") for text in outputs],
        "application_stack_bytes": [metric(text, "M04|RESOURCE|APPLICATION_STACK_BYTES|") for text in outputs],
        "guard_bytes_unmapped": [metric(text, "M04|RESOURCE|GUARD_BYTES|") for text in outputs],
        "peak_allocator_leases": [metric(text, "M03|MEMORY|PEAK_LEASES|") for text in outputs],
        "timer_irqs": [metric(text, "M03|TIMER|IRQ_COUNT|") for text in outputs],
        "context_switches": [metric(text, "M03|SCHED|CONTEXT_SWITCHES|") for text in outputs],
        "tsc_delta_min": [metric(text, "M03|TIMER|TSC_DELTA_MIN|") for text in outputs],
        "tsc_delta_max": [metric(text, "M03|TIMER|TSC_DELTA_MAX|") for text in outputs],
    }
    for name in (
        "payload_staging_bytes", "directory_staging_bytes", "loaded_image_descriptor_bytes",
        "lease_array_bytes", "application_frame_limit", "application_stack_bytes", "guard_bytes_unmapped",
    ):
        values = metrics[name]
        if len(set(values)) != 1:
            raise RuntimeError(f"resource metric {name} changed across equivalent A1/A2 runs: {values}")

    apps = CACHE / "artifacts/apps"
    result = {
        "schema": "protoos-m04-resource-measurements-v1", "source_sha": source_sha,
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "baseline": {"mode": "m03-standard", "kernel_elf_sha256": sha256(m03_elf), "sections_bytes": m03_sections},
        "m04": {"mode": "m04", "kernel_elf_sha256": sha256(m04_elf), "sections_bytes": m04_sections,
                "boot_image_bytes": (ARTIFACTS / "m01-bios.img").stat().st_size,
                "boot_image_sha256": sha256(ARTIFACTS / "m01-bios.img")},
        "section_delta_m04_minus_m03": {name: m04_sections.get(name, 0) - m03_sections.get(name, 0)
                                         for name in sorted(set(m03_sections) | set(m04_sections))},
        "application_sizes_and_hashes": {name: {"bytes": (apps / f"{name}.elf").stat().st_size,
                                                  "sha256": sha256(apps / f"{name}.elf")}
                                          for name in ("a1", "a2", "fault")},
        "guest_observed_metrics_over_six_success_runs": metrics,
        "measurement_limits": [
            "TSC values are QEMU TCG observations, not calibrated hardware latency.",
            "Allocated stack-page size is measured; maximum stack bytes actually touched are not instrumented.",
            "Kernel ELF section deltas compare same-source M-03 standard and M-04 build modes.",
            "No physical power, battery, ARM64, or hostile-binary security measurement is implied.",
        ],
    }
    output = EVIDENCE / "resource-measurements.json"
    output.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(f"M04 resource measurements PASS; .text delta={result['section_delta_m04_minus_m03']['.text']} bytes; evidence={output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
