# GUI-11 — DOS Compatibility Lab Implementation Report

**Implementation status:** Complete for the approved GUI-11 specimen set; ready for independent review
**Integrated baseline:** `4c769a8c40e827d166ea329d7ee6a237cab1a05c` (GUI-10, PR #30 merged)
**Specification-first commit:** `d0b0fcdf2cee5c0dae599c057a4db6cac386a62c`
**Tested implementation source:** `2824f986da024d38022fc0c0f23684eb2e0376e2`
**Evidence relationship:** Host/QEMU results below were generated from that source commit; report and evidence updates are subsequent documentation-only commits.
**Branch:** `codex/gui-11-dos-compatibility`

## Summary

Added a fixed six-entry DOS specimen catalog and the DOS Compatibility Lab desktop application. GUI specimens run through the existing `protoos_dos16::Machine` and its single shared workspace. Execution remains incremental and bounded; keyboard input is bounded and routed through the focused Lab window; text and Mode 13h output reuse the existing GUI paths. Failed and expected-negative GUI runs retain bounded guest fault details, compare observed outcomes with catalog expectations, reset the shared machine, and release workspace ownership before reuse.

The host workflow hash-checks catalog files, performs explicitly limited static byte inspection, and runs all six specimens through the same DOS16 interpreter. Its runner creates a local `Machine` per specimen, resets that local machine, and reports `local_machine_reset`; release of the GUI's shared workspace is unavailable in this host-local context. The separate native Windows/QEMU verifier records shared-workspace cleanup from the integrated GUI. Both workflows produce source-pinned structured evidence.

## Acceptance gates

| Gate | Result | Evidence |
|---|---|---|
| G0 — Baseline and design | PASS | GUI-10 baseline is `4c769a8c40e827d166ea329d7ee6a237cab1a05c`; specification was committed first as `d0b0fcdf2cee5c0dae599c057a4db6cac386a62c`. No architecture decision or permanent ABI was introduced. |
| G1 — Catalog | PASS | Six stable IDs, committed COM bytes and source assembly for negative specimens, SHA-256/length validation, bounded profiles and deterministic expected outcomes. Inspector tests: 2/2. |
| G2 — Interpreter and diagnostics | PASS | Existing DOS16 machine reused; fault CS:IP and bounded instruction bytes/register snapshot captured; bounded slices and budgets retained. DOS16 tests: 24/24. |
| G3 — GUI execution | PASS | Selection, text, focused interactive input, VGA, negative specimens, stop/reset/switch, contention and lifecycle behavior. GUI tests: 120/120, including the snapshot-publication invariant. Native sequence passed. |
| G4 — Compatibility reports | PASS | Host JSON reports local-machine reset and explicitly marks shared-workspace release unavailable in that context. Native QEMU serial evidence separately reports shared-workspace cleanup. Both include source/specimen hashes and guest results. |
| G5 — Native QEMU | PASS | Same-source native Windows build and QEMU 11.1 acceptance passed at source `2824f986da024d38022fc0c0f23684eb2e0376e2`; QEMU was configured for 256 MiB. |
| G6 — Resource observations | PASS | Bounded sizes and observed instruction/operation counts are recorded below and in native serial/host JSON evidence. No physical RAM high-water, calibrated latency, or power claim is made. |
| G7 — Documentation | PASS | This report, static and dynamic compatibility reports, native logs/results, six screenshots, and SHA-256 manifest are committed under `docs/gui/`. |

## Focused verification

Commands were run locally on native Windows; no GitHub Actions were used.

| Command | Result |
|---|---|
| `$env:RUST_MIN_STACK='8388608'; cargo test --manifest-path dos16/Cargo.toml` | PASS — 24 tests |
| `$env:RUST_MIN_STACK='8388608'; cargo test --manifest-path gui/Cargo.toml --features dos-console` (after snapshot publication change) | PASS — 120 tests |
| `python -m unittest test_dos_compat_inspect test_run_dos_compat` (from `tools/`) | PASS — 4 tests |
| `python -m unittest test_verify_gui11_qemu test_verify_gui10_qemu test_verify_gui09_qemu test_verify_gui08_qemu test_verify_gui_qemu` (from `kernel/scripts/`) | PASS — 27 tests |
| `python -m py_compile ...` for the GUI-11 inspector, runner, cleanup test, and QEMU verifier/tests | PASS |
| `cargo fmt --manifest-path dos16/Cargo.toml -- --check`; `cargo fmt --manifest-path gui/Cargo.toml -- --check`; `rustfmt --edition 2024 --check kernel/core/src/arch/x86_64/gui.rs` | PASS |
| `python tools/run_dos_compat.py --source-sha 2824f986da024d38022fc0c0f23684eb2e0376e2` | PASS — six specimens assessed by the shared DOS16 interpreter; each records local reset and shared workspace release as unavailable |
| `$env:PROTOOS_NATIVE_WINDOWS='1'; python kernel/scripts/verify_gui11_qemu.py` | PASS — same-source GUI build, native QEMU scenario and evidence capture |

The native scenario verified Hello.COM output and exit 42; an instruction-stable interactive wait followed by uppercase `A` and exit 0; Mode 13h initial and moved frame hashes, visible square and Escape termination; exact unsupported opcode `0Fh` at `1000:0100`; shared-workspace release and fresh Hello relaunch; and a successful native Counter increment while DOS owned the workspace. The host-local runner makes no shared-workspace release claim.

The Windows host report used Cargo/Rust 1.99.1. The native kernel build used pinned `1.102.0-nightly (f5cedb83a, 2026-11-07)`, LLVM 23.1.5, and QEMU 11.1.0. Both executions report tested source SHA `2824f986da024d38022fc0c0f23684eb2e0376e2`. The JSON report records actual interpreter instruction counts separately from operation-equivalent counts. The implementation commit is the tested source snapshot; later report/evidence commits add no implementation changes.

## Resource observations

Native serial measurements for the DOS Compatibility Lab:

| Resource | Observed bound/size |
|---|---:|
| Shared DOS interpreter workspace | 1,049,224 bytes (`0x00100288`), one workspace |
| VGA snapshot | 64,000 bytes (`0x0000FA00`) |
| Six-entry catalog metadata | 1,008 bytes (`0x000003F0`) |
| DOS Lab session adapter | 720 bytes (`0x000002D0`) |
| GUI application slot | 4,744 bytes (`0x00001288`) |
| Lab input queue | 32 data bytes; 48 bytes including queue metadata (`0x30`) |
| DOS16 interpreter output buffer | 512 bytes |
| DOS execution-result capture | 64 bytes |
| DOS console presentation buffer | 128 bytes |
| Text profile | 32 operations per slice; 10,000 cumulative limit |
| Graphics profile | 4,096 operations per slice; 250,000 cumulative limit |
| Negative profiles | 32 operations per slice; specimen limits 128 or 64 |

Observed peak specimen instruction counts were 70,515 (graphics), 25 (interactive text), 9 (Hello), and 64 (budget-negative); unsupported-service and unsupported-opcode cases stopped at 2 and 1 instructions. The Lab's output and queue captures are fixed-capacity. The host report is written as a file and has no fixed guest-memory report buffer. Rejection/drop counts were zero in the accepted native scenario. Host JSON confirms each local machine was reset; the QEMU serial record confirms shared-workspace release after completion, expected failure, cancellation, and relaunch checks.

These are static structure sizes and observed QEMU guest counters, not measured system RAM high-water, physical-device results, latency benchmarks, or energy measurements.

## Changed paths

- DOS engine diagnostics and counters: `dos16/src/lib.rs`.
- GUI application, catalog, shared-session adapter, and desktop lifecycle: `gui/src/applications.rs`, `gui/src/dos_catalog.rs`, `gui/src/dos_execution.rs`, `gui/src/desktop.rs`, `gui/src/lib.rs`, `gui/examples/gui11_compat.rs`.
- Kernel integration and serial evidence: `kernel/core/Cargo.toml`, `kernel/core/src/arch/x86_64/gui.rs`.
- Native acceptance and updated shared menu geometry evidence: `kernel/scripts/verify_gui11_qemu.py`, `kernel/scripts/test_verify_gui11_qemu.py`, `kernel/scripts/verify_gui_qemu.py`, and the GUI-08/09/10/shared verifier tests under `kernel/scripts/`.
- Fixed negative COM specimens and assembly sources: `specimens/gui-11/`.
- Static catalog, inspector, host runner, and tests: `tools/dos_compat_catalog.json`, `tools/dos_compat_inspect.py`, `tools/run_dos_compat.py`, `tools/test_dos_compat_inspect.py`.
- Specification, this report, and generated evidence: `docs/gui/GUI-11-DOS-COMPATIBILITY-SPEC.md`, `docs/gui/GUI-11-IMPLEMENTATION-REPORT.md`, `docs/gui/evidence/gui-11/`.

## Decisions, limitations, and integration status

Applicable project direction and workflow: AD-002 (shared GUI/compositor), AD-005 and AD-009 (evidence-led development), and AD-011 (verification evidence). The fixed catalog follows the selective, bounded compatibility direction in AD-006. AD-008's core/auxiliary boundary was not expanded. No architecture contract or permanent application ABI changed.

Permanent DOS compatibility scope, arbitrary executable loading, DOS filesystem support, and broader instruction/service coverage remain outside this milestone and undecided. OQ-3 remains untouched; GUI-11 does not define a permanent native application format or ABI. The six specimens are evidence for this harness only, not a general DOS compatibility claim. Static opcode/interrupt scanning is incomplete and may produce false positives; the report states that limitation.

The integrated `main` boot path was exercised through the GUI-mode image in QEMU 11.1. **No physical hardware or power test was run.** All 11 GitHub Actions workflows remain disabled; no workflow YAML, branch protection, unrelated branch, `main`, or unrelated untracked workspace artifact was changed.

Native evidence and the source-pinned compatibility reports are under [`docs/gui/evidence/gui-11/`](evidence/gui-11/). `SHA256SUMS.txt` covers the evidence files and this report.
