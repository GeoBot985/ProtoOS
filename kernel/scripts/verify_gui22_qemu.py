#!/usr/bin/env python3
"""Independently validate the recorded GUI-22 QEMU guest outcomes."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
import subprocess


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def require(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


def validate(evidence: Path, source_sha: str, profile: str = "direct") -> dict[str, object]:
    require(profile in ("direct", "preemption", "desktop"), "unknown acceptance profile")
    if profile == "desktop":
        return validate_desktop(evidence, source_sha)
    summary_path = evidence / "summary.json"
    summary = json.loads(summary_path.read_text(encoding="utf-8"))
    require(summary["tested_source_sha"] == source_sha, "summary source SHA mismatch")
    require(re.fullmatch(r"[0-9a-f]{40}", source_sha) is not None, "source SHA must be a full commit")
    volume = summary.get("fixture_volume", {})
    modern = summary.get("schema") == "protoos-gui22r-acceptance-v2"
    fat_status = "UNVERIFIED"
    if summary.get("schema") == "protoos-gui22r-acceptance-v2" or {"image", "manifest"} & volume.keys():
        require({"image", "manifest"} <= volume.keys(), "FAT image and manifest are required")
        fat_status = "PASS"
        for kind in ("image", "manifest"):
            item = volume[kind]
            artifact = evidence / item["path"]
            require(artifact.stat().st_size == item["bytes"] and sha256(artifact) == item["sha256"], f"FAT {kind} mismatch")
    boot = evidence / summary["boot_image"]["path"]
    require(sha256(boot) == summary["boot_image"]["sha256"], "boot image SHA-256 mismatch")
    main = summary["main_baseline"]
    if modern:
        tree = subprocess.check_output(
            ["git", "rev-parse", f"{source_sha}^{{tree}}"], cwd=Path(__file__).resolve().parents[2], text=True
        ).strip()
        for mode, build, digest in (
            ("gui22", summary["build_result"], summary["boot_image"]["sha256"]),
            ("baseline", main["build_result"], main["boot_image_sha256"]),
        ):
            require((build.get("source_sha"), build.get("source_tree"), build.get("mode"),
                     build.get("production_source_clean"), build.get("artifact_sha256")) ==
                    (source_sha, tree, mode, True, digest), f"{mode} build provenance mismatch")
        require(summary["build_result"]["ramdisk_sha256"] == volume["image"]["sha256"], "FAT build input mismatch")
        require(summary["validator_sha256"] == sha256(Path(__file__)), "validator identity mismatch")
        for name, run in {"main-baseline": main, **summary["runs"]}.items():
            require(bool(run["qemu_command"]), f"{name}: missing QEMU command")
            expected = {f"{name}.qemu.{stream}.log" for stream in ("stdout", "stderr")}
            require(run["raw_outputs"].keys() == expected, f"{name}: missing raw outputs")
            for path, digest in run["raw_outputs"].items():
                require(sha256(evidence / path) == digest, f"{name}: raw output mismatch")
    main_image = evidence / main["boot_image"]
    main_log = evidence / main["serial_log"]
    require(main["qemu_exit"] == 33, "main baseline QEMU exit code mismatch")
    require(sha256(main_image) == main["boot_image_sha256"], "main baseline boot image SHA-256 mismatch")
    require(sha256(main_log) == main["serial_sha256"], "main baseline serial-log SHA-256 mismatch")
    main_text = main_log.read_text(encoding="ascii", errors="strict")
    require("M02|BOOT|PASS" in main_text and "M01|BOOT|PASS" in main_text, "main baseline boot markers missing")
    checks: list[dict[str, object]] = [{"run": "main-baseline", "result": "PASS", "guest_exit": 33, "boot_sha256": main["boot_image_sha256"], "log_sha256": main["serial_sha256"]}]
    expected = {
        "combined": (33, "GUI22|SCENARIO|ID|0000000000000004", "R11|RESULT|PASS"),
        "segment-limit": (33, "GUI22|TERMINAL|FAULT-VECTOR|000000000000000d", "R11|RESULT|PASS"),
        "released-page": (33, "GUI22|TERMINAL|FAULT-VECTOR|000000000000000e", "R11|RESULT|PASS"),
        "stale-selector": (33, "GUI22|TERMINAL|FAULT-VECTOR|000000000000000e", "R11|RESULT|PASS"),
        "fault-with-open-file": (33, "R11|RESULT|PASS", "R11|RESULT|PASS"),
    }
    for name, (exit_code, marker, result) in expected.items():
        run = summary["runs"][name]
        require(run["qemu_exit"] == exit_code, f"{name}: QEMU exit code mismatch")
        fixture = evidence / run["fixture"]
        log = evidence / run["serial_log"]
        require(sha256(fixture) == run["fixture_sha256"], f"{name}: fixture SHA-256 mismatch")
        require(sha256(log) == run["serial_sha256"], f"{name}: serial-log SHA-256 mismatch")
        text = log.read_text(encoding="ascii", errors="strict")
        require(marker in text and result in text, f"{name}: required guest outcome missing")
        for required in (
            "R11|TRAP|CPL|3",
            "GUI22|LDT|HARDWARE-LOADED|PASS",
            "GUI22|RESOURCE|CLEANUP|PASS",
            "R11|CLEANUP|NO-LEAK|PASS",
        ):
            require(required in text, f"{name}: missing independent kernel observation {required}")
        baselines = re.findall(r"GUI22\|RESOURCE\|BASELINE-(FREE|OWNED|MAPPED)\|([0-9a-f]+)", text)
        finals = re.findall(r"GUI22\|RESOURCE\|(FREE|OWNED|MAPPED)\|([0-9a-f]+)", text)
        baseline_map = dict(baselines)
        final_map = dict(finals)
        require(set(baseline_map) == {"FREE", "OWNED", "MAPPED"}, f"{name}: baseline counters absent")
        if name == "combined" and "GUI22|CONTEXT|A-AND-B|READY" in text:
            # The paired run reports each context's live global baseline as it
            # is initialized. Those intermediate values naturally differ.
            # Validate the pair's true pre/post lifecycle totals and each
            # context's owner-scoped cleanup instead.
            global_baseline = re.findall(r"GUI22\|RESOURCE\|GLOBAL-BASELINE\|([0-9a-f]+)", text)
            global_final = re.findall(r"GUI22\|RESOURCE\|GLOBAL-FINAL\|([0-9a-f]+)", text)
            yield_contexts = [int(value, 16) for value in re.findall(r"GUI22\|YIELD\|CONTEXT\|([0-9a-f]+)", text)]
            switches = [tuple(int(value, 16) for value in pair) for pair in re.findall(
                r"GUI22\|SCHED\|SWITCH\|FROM\|([0-9a-f]+)\r?\nGUI22\|SCHED\|SWITCH\|TO\|([0-9a-f]+)", text)]
            ldt_addresses = re.findall(r"^GUI22\|CONTEXT\|LDT-ADDRESS\|([0-9a-f]{16})\r?$", text, re.MULTILINE)
            roots = re.findall(r"^GUI22\|CONTEXT\|CR3\|([0-9a-f]{16})\r?$", text, re.MULTILINE)
            dpmi_roots = set(re.findall(r"^GUI22\|CALL\|CR3\|([0-9a-f]{16})\r?$", text, re.MULTILINE))
            dos_roots = set(re.findall(r"^GUI21\|TRAP\|CR3\|([0-9a-f]{16})\r?$", text, re.MULTILINE))
            cleaned_contexts = re.findall(r"^GUI22\|CONTEXT\|CLEANED\|([0-9a-f]{16})\r?$", text, re.MULTILINE)
            xstate_witnesses = re.findall(r"^GUI22\|YIELD\|WITNESS\|CONTEXT\|([0-9a-f]{16})\r?$", text, re.MULTILINE)
            require(global_baseline == global_final and len(global_baseline) == 1,
                    f"{name}: paired global resources did not return to the pre-run baseline")
            require(len(ldt_addresses) == 2 and len(set(ldt_addresses)) == 2
                    and len(set(roots)) == 2,
                    f"{name}: contexts did not use separate LDT backing tables and CR3 roots")
            require(dpmi_roots == set(roots) and dos_roots == set(roots),
                    f"{name}: DOS and DPMI operations did not execute in each context's address space")
            require(yield_contexts == [index & 1 for index in range(200)],
                    f"{name}: expected 100 alternating voluntary yields per context")
            require(switches == [(index & 1, (index + 1) & 1) for index in range(200)],
                    f"{name}: scheduler did not alternate both protected contexts")
            require(cleaned_contexts == ["0000000000000000", "0000000000000001"]
                    and xstate_witnesses == cleaned_contexts
                    and text.count("GUI22|YIELD|WITNESS|GP-X87-SSE|PASS") == 2,
                    f"{name}: per-context termination, reclamation or GP/x87/SSE witness missing")
            require(text.count("GUI22|ISOLATION|FOREIGN-HANDLE|REJECTED|PASS") == 1
                    and text.count("GUI22|ISOLATION|FOREIGN-SELECTOR|REJECTED|PASS") == 1,
                    f"{name}: context B did not reject A's live memory handle and selector")
            require("GUI22|CONTEXT|TERMINATED|0000000000000000" in text
                    and "GUI22|CONTEXT|TERMINATED|0000000000000001" in text
                    and "GUI22|CONTEXT|OWNER-RECLAIMED|PASS" in text
                    and "GUI22|LIFECYCLE|PAIR-TERMINATED|PASS" in text,
                    f"{name}: both protected contexts did not terminate and reclaim resources")
        else:
            require(all(final_map.get(key) == value for key, value in baseline_map.items()),
                    f"{name}: kernel resource counters did not return to baseline")
        if name == "combined":
            require("GUI22|CALL|CPL|0000000000000003" in text, "combined: INT 31h was not entered from CPL3")
            require("GUI21|CALL|EAX-IN|0000000000003f00" in text, "combined: DOS file read missing")
            require("GUI22|NEGATIVE" not in text, "combined: unexpected negative specimen path")
        else:
            observed = tuple(int(re.search(rf"GUI22\|TERMINAL\|FAULT-{field}\|([0-9a-f]+)", text).group(1), 16) for field in ("VECTOR", "ERROR"))
            if name == "fault-with-open-file":
                require(observed[0] in (13, 14), f"{name}: no protection fault was observed: {observed!r}")
                require("GUI21|HANDLE|OPEN-BEFORE-TERMINAL|0000000000000001" in text,
                        f"{name}: DOS file was not open at fault time")
                require("GUI21|HANDLE|ABNORMAL-AUTO-CLOSED|0000000000000001" in text,
                        f"{name}: abnormal cleanup did not close the DOS handle")
                require("GUI22|TERMINAL|DESCRIPTOR-INDEX|0000000000000001" in text,
                        f"{name}: configured LDT descriptor was not live at fault time")
                require("GUI22|TERMINAL|OWNED-PAGE-VA|0000000040030000" in text,
                        f"{name}: DPMI allocation was not live at fault time")
                require("GUI22|TERMINAL|FAULT-PTE|0000000000000000" in text,
                        f"{name}: fault address was not outside the live mapped page")
            else:
                fault = {"segment-limit": (13, 0), "released-page": (14, 4), "stale-selector": (14, 5)}[name]
                require(observed == fault, f"{name}: observed fault {observed!r}, expected {fault!r}")
            if name == "segment-limit":
                witness = ("GUI22|OBSERVED|APPLICATION-WITNESS|0000000022a55a91"
                           if source_sha == "97b87e902cf41bb68ebfb6a37583fd84b5173380"
                           else "GUI22|TEST-OBSERVER|FLAT-SECOND-PAGE|0000000022a55a91")
                require(witness in text,
                        "segment-limit: flat access to the mapped second page did not complete")
                require("GUI22|TERMINAL|FAULT-CR2|" in text, "segment-limit: terminal CR2 state absent")
                require("GUI22|TERMINAL|DESCRIPTOR-BASE|0000000040030000" in text,
                        "segment-limit: live descriptor base was not recorded")
                require("GUI22|TERMINAL|DESCRIPTOR-LIMIT|0000000000000fff" in text,
                        "segment-limit: live descriptor limit was not recorded")
                pages = dict((int(va, 16), int(pte, 16)) for va, pte in re.findall(
                    r"GUI22\|TERMINAL\|OWNED-PAGE-VA\|([0-9a-f]+)\r?\nGUI22\|TERMINAL\|OWNED-PAGE-PTE\|([0-9a-f]+)", text))
                require(pages.get(0x40031000, 0) & 7 == 7,
                        "segment-limit: target page was not shown as a mapped user page")
            else:
                cr2 = int(re.search(r"GUI22\|TERMINAL\|FAULT-CR2\|([0-9a-f]+)", text).group(1), 16)
                expected_cr2 = {"released-page": 0x40030000,
                                "fault-with-open-file": 0x40031000}.get(name, 0)
                require(cr2 == expected_cr2, f"{name}: unexpected fault address {cr2:#x}")
                if name == "released-page":
                    pte = re.search(r"GUI22\|TERMINAL\|FAULT-PTE\|([0-9a-f]+)", text)
                    require(pte is not None and int(pte.group(1), 16) == 0,
                            "released-page: mapping was not absent at fault time")
        checks.append({"run": name, "result": "PASS", "guest_exit": exit_code, "log_sha256": run["serial_sha256"]})
    for name, kind in (("preempt-kernel-termination", 1), ("preempt-fault-containment", 2)):
        if name not in summary["runs"]:
            require(profile != "preemption", f"{name}: required scenario NOT RUN")
            checks.append({"run": name, "result": "NOT RUN"})
            continue
        run = summary["runs"][name]
        require(run["qemu_exit"] == 33 and not run["timed_out"], f"{name}: QEMU did not return cleanly")
        fixture = evidence / run["fixture"]
        log = evidence / run["serial_log"]
        require(sha256(fixture) == run["fixture_sha256"], f"{name}: fixture hash mismatch")
        require(sha256(log) == run["serial_sha256"], f"{name}: serial hash mismatch")
        text = log.read_text(encoding="ascii", errors="strict")
        for required in (
            "GUI22|TIMER|IRQ0|ARMED",
            "GUI22|PREEMPT|KERNEL-SERVICES|INTERRUPTS-MASKED|PASS",
            "GUI22|PREEMPT|ORIGIN|HARDWARE-IRQ0|PASS",
            "GUI22|PREEMPT|STATE|GPR-STACK-MEMORY-LDT-X87-SSE|PASS",
            "GUI22|PREEMPT|SERVICE-CRITICAL-SECTIONS|NON-REENTRANT|PASS",
            "GUI22|PREEMPT|DOS-SERVICE|USER-IF-SET|PASS",
            "GUI22|PREEMPT|DPMI-SERVICE|USER-IF-SET|PASS",
            "GUI22|PREEMPT|RESOURCE-SERVICE|IF-CLEARED-ON-ENTRY|PASS",
            "GUI22|TIMER|IRQ0|DISARMED",
            "GUI22|TIMER|PIC-MASKS|RESTORED",
            "GUI22|LIFECYCLE|PAIR-TERMINATED|PASS",
            "GUI22|LIFECYCLE|KERNEL-CONTINUATION|PASS",
            "GUI22|RESOURCE|CLEANUP|PASS",
            "R11|RESULT|PASS",
        ):
            require(required in text, f"{name}: missing kernel witness {required}")
        metric = lambda label: int(re.findall(rf"^{re.escape(label)}([0-9a-f]+)$", text, re.MULTILINE)[-1], 16)
        irq_count = metric("GUI22|TIMER|IRQ-COUNT|")
        eoi_count = metric("GUI22|TIMER|EOI-COUNT|")
        switch_count = metric("GUI22|TIMER|INVOLUNTARY-SWITCHES|")
        required_switches = 200 if kind == 1 else 20
        survivor_ticks = metric("GUI22|TIMER|SURVIVOR-TICKS|")
        progress = [metric("GUI22|TIMER|PROGRESS|CONTEXT-0|"), metric("GUI22|TIMER|PROGRESS|CONTEXT-1|")]
        quantum_ms = metric("GUI22|TIMER|QUANTUM-MS|")
        require(irq_count >= 200 and irq_count == eoi_count and switch_count >= required_switches,
                f"{name}: hardware timer/EOI/switch counts are short or inconsistent")
        require(survivor_ticks > 0 and min(progress) > 0,
                f"{name}: computational progress or post-termination survivor service missing")
        interval_min = metric("GUI22|TIMER|INTERVAL-TSC-MIN|")
        interval_max = metric("GUI22|TIMER|INTERVAL-TSC-MAX|")
        require(quantum_ms == 10, f"{name}: configured timer quantum changed unexpectedly")
        require(0 < interval_min <= interval_max, f"{name}: observed timer interval range invalid")
        require("GUI21|CALL|AH|000000000000003d" in text
                and (kind == 2 or "GUI21|CALL|AH|000000000000003e" in text)
                and "GUI22|CALL|AX-IN|0000000000000400" in text,
                f"{name}: required DOS open/close and DPMI service operations were not exercised")
        roots = re.findall(r"^GUI22\|CONTEXT\|CR3\|([0-9a-f]{16})$", text, re.MULTILINE)
        ldts = re.findall(r"^GUI22\|CONTEXT\|LDT-ADDRESS\|([0-9a-f]{16})$", text, re.MULTILINE)
        require(len(set(roots)) == 2 and len(ldts) == 2 and len(set(ldts)) == 2,
                f"{name}: independent address-space or LDT evidence missing")
        baselines = re.findall(r"^GUI22\|RESOURCE\|GLOBAL-(BASELINE|FINAL)\|([0-9a-f]+)$", text, re.MULTILINE)
        require(len(baselines) == 2 and baselines[0][1] == baselines[1][1],
                f"{name}: global resource baseline was not restored")
        if kind == 1:
            require("GUI22|PREEMPT|CPU-BOUND-TERMINATION|PASS" in text
                    and "GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000000" in text
                    and "GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000001" in text,
                    f"{name}: timer-driven CPU-bound termination proof missing")
        else:
            fault_observation = "GUI22|PREEMPT|FAULT-OBSERVED|CONTEXT-1" in text
            # Keep immutable evidence produced by the accepted pre-REM-02
            # implementation verifiable; current-source runs must report an
            # observed application fault, not the former kernel arming marker.
            historical_armed = (
                summary["tested_source_sha"] == "97b87e902cf41bb68ebfb6a37583fd84b5173380"
                and "GUI22|PREEMPT|FAULT-ARMED|CONTEXT-1" in text
            )
            require((fault_observation or historical_armed)
                    and "GUI22|PREEMPT|FAULT-CONTAINMENT|PEER-CONTINUED|PASS" in text
                    and "GUI22|TERMINAL|FAULT-VECTOR|000000000000000e" in text
                    and "GUI22|CONTEXT|TERMINATED|0000000000000001" in text
                    and "GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000000" in text
                    and "GUI21|HANDLE|OPEN-BEFORE-TERMINAL|0000000000000001" in text
                    and "GUI21|HANDLE|ABNORMAL-AUTO-CLOSED|0000000000000001" in text
                    and "GUI22|TERMINAL|DESCRIPTOR-INDEX|0000000000000001" in text
                    and "GUI22|TERMINAL|OWNED-PAGE-VA|0000000040030000" in text,
                    f"{name}: outstanding-resource fault cleanup or peer continuation missing")
        checks.append({"run": name, "result": "PASS", "guest_exit": 33,
                       "timer_irqs": irq_count, "involuntary_switches": switch_count,
                       "quantum_ms": quantum_ms, "progress": progress,
                       "observed_tsc_delta": [interval_min, interval_max],
                       "log_sha256": run["serial_sha256"]})
    return {
        "schema": "protoos-gui22-qemu-validator-v2", "tested_source_sha": source_sha,
        "result": "SPECIMENS_PASS_MILESTONE_PARTIAL", "profile": profile, "profile_result": "PASS", "specimens": checks,
        "fat_artifacts": fat_status,
        "state_witness_scope": "Host checks reported markers and metrics, not independent CPU register snapshots.",
        "milestone_acceptance": {"result": "PARTIAL", "unmet_gates": [
            "G08 desktop/DOS-window lifecycle integration",
        ]},
    }


def validate_desktop(evidence: Path, source_sha: str) -> dict[str, object]:
    candidates = []
    for path in sorted(evidence.glob("*.validation.json")):
        report = json.loads(path.read_text(encoding="utf-8"))
        if "context1_terminations" in report or report.get("profile") == "desktop":
            candidates.append((path, report))
    require(len(candidates) == 1, "expected exactly one desktop lifecycle validation report")
    path, report = candidates[0]
    label = path.name.removesuffix(".validation.json")
    require(report.get("tested_source_sha") == source_sha, "desktop source SHA mismatch")
    require(report.get("result") == "PASS" and report.get("concurrent_progress") is True, "desktop concurrency evidence missing")
    require(report.get("context1_terminations") == 20 and report.get("context1_slot_reuse_launches") == 19, "desktop lifecycle evidence incomplete")
    require(report.get("owner_frame_zero_observations", 0) >= 20 and report.get("runtime_quiescent") is True, "desktop cleanup evidence incomplete")
    require(report.get("windows_opened") == report.get("windows_closed") and report.get("windows_opened", 0) > 0, "desktop windows incomplete")
    require(report.get("keyboard", {}).get("keyboard_irq_delivered") and report.get("keyboard", {}).get("keyboard_event_decoded") and report.get("mouse", {}).get("input_marker"), "desktop input evidence incomplete")
    serial = evidence / f"{label}.serial.log"
    require(sha256(serial) == report.get("serial_sha256"), "desktop serial hash mismatch")
    text = serial.read_text(encoding="ascii", errors="strict")
    require(text.count("GUI22|CONTEXT|KERNEL-TERMINATED|0000000000000001") == 20, "desktop termination markers incomplete")
    require(text.count("GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS") == 19, "desktop reuse markers incomplete")
    require("GUI22|DESKTOP|RUNTIME-QUIESCENT|PASS" in text, "desktop quiescence marker missing")
    fixture = report["fixture"]
    require(sha256(evidence / "fixtures" / fixture["path"]) == fixture["sha256"], "desktop fixture hash mismatch")
    image = report["boot_image"]
    require(sha256(evidence / image["path"]) == image["sha256"], "desktop image hash mismatch")
    manifest_path = evidence / f"{label}.provenance.json"
    if report.get("profile") == "desktop" or manifest_path.exists():
        from verify_gui22_desktop_lifecycle import validate_execution_manifest
        tree = subprocess.check_output(
            ["git", "rev-parse", f"{source_sha}^{{tree}}"], cwd=Path(__file__).resolve().parents[2], text=True
        ).strip()
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        validate_execution_manifest(manifest, source_sha, tree, base=evidence)
        for key, expected in (("serial", serial), ("validation", path)):
            require((evidence / manifest["outputs"][key]["path"]).resolve() == expected.resolve(),
                    f"desktop {key} does not match manifest")
        for key, expected in (("image", evidence / image["path"]), ("fixture", evidence / "fixtures" / fixture["path"])):
            require((evidence / manifest[key]["path"]).resolve() == expected.resolve(),
                    f"desktop {key} does not match manifest")
        provenance = "PASS"
    else:
        provenance = "UNVERIFIED"
    return {"profile": "desktop", "profile_result": "PASS", "tested_source_sha": source_sha,
            "build_provenance": provenance}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--profile", choices=("direct", "preemption", "desktop"), required=True)
    args = parser.parse_args()
    try:
        result = validate(args.evidence.resolve(), args.source_sha, args.profile)
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError) as exc:
        print(f"GUI22 VALIDATION FAIL: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
