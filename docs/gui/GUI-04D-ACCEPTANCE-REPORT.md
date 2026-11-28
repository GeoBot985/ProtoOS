# ProtoOS GUI-04D — Integration Acceptance

**Status:** PASS — GUI-04 integration acceptance and applicable local regressions passed; implementation is committed but unmerged for independent review.
**Branch:** `codex/gui-04d-acceptance`
**Tested source SHA:** `f7bdc9a52ff95f1fa4a6567f45169a722651ea44`
**Parent:** GUI-04C `codex/gui-04c-extensibility` at `851b2af0659773180063bf92dc323915c2a737b6`
**Environment:** Native Windows 11 x64 / QEMU 11.1.0 experimental acceptance evidence. No equivalence with Ubuntu/QEMU 8.2.2 is claimed.
**Evidence:** [`docs/gui/evidence/gui-04d/`](evidence/gui-04d/)

## Scope and result

GUI-04D made one bounded test-strengthening change in `gui/src/desktop.rs`: the capacity/reuse stress test fills all 21 application slots with a repeating mix of Counter, Calculator, Text Editor, and Notes Viewer, rejects the 22nd app instance, closes every instance, then performs 100 heterogeneous launch/close cycles. Each cycle fills the instance's eight-event queue, verifies the ninth enqueue is rejected, closes with events pending, checks stale-handle rejection and confirms the next reused slot has a new generation and empty queue. This change adds no architecture contract or runtime behavior.

The native graphical QEMU scenario passed for GUI boot, Start menu, Counter, Calculator, Editor and Notes; independent instance state; arithmetic and editing; input focus; movement; theme switching; minimize/restore; resize and clipping; taskbar use; close cleanup; exposed-region repaint; continued sibling operation; and idle behavior. The run ended by a QMP-issued quit with exit 0 and no timeout. The final 1280×720 screenshot is an actual guest framebuffer capture. The unchanged headless baseline also passed its strict M-01/M-02 validator with three cold boots.

The Notes resize acceptance used the supported 368×96 content bounds. The current GUI test image stays at 1280×720; higher resolution was not tested because no existing supported boot/display configuration was identified for it. No bootloader, memory, or display contract was changed to pursue a larger mode.

## Verification

All tests below were run against the same clean source commit `f7bdc9a52ff95f1fa4a6567f45169a722651ea44` using local Windows tools. GitHub Actions were not run.

| Activity | Result |
|---|---|
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | PASS |
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 59 passed, 0 failed, including the 100-cycle heterogeneous capacity/reuse test |
| GUI host and pinned `x86_64-unknown-none` no-default-feature checks | PASS |
| `python kernel/scripts/test_verify_gui_qemu.py` | PASS — 4 validator tests |
| Native GUI QEMU acceptance | PASS — QEMU 11.1.0, 1280×720, QMP exit 0, no timeout; semantic event/result and framebuffer evidence recorded |
| Unchanged M-01 baseline | PASS — 3 cold boots; expected debug-exit 33 |
| M-02 memory lifecycle | PASS — 3 source-attributed runs |
| M-03 | PASS — 9/9 boots across standard, idle, and fault modes |
| M-04 applications | PASS — 12/12 boots across four modes |
| M-04 rollback injection | PASS — 6/6 genuine QEMU failure-stage boots |
| FAT host suite | PASS — 8 integration/mutation tests; `x86_64-unknown-none` check passed |
| S-01 G0 | PASS — 3 cold boots |
| S-01 filesystem/corruption matrix | PASS — 21 cases × 3 cold boots |
| Retro R5 | PASS — 3 positive boots and 9 bounded negative cases |
| Retro R6 | PASS — G0 plus positive A/B, unsupported input, and timeout cases |
| Retro R7 | PASS — interactive VGA/keyboard and clean unsupported-mode rejection |
| GitHub Actions | NOT RUN, as required |

The first FAT host-suite invocation ran before fixture generation and failed because `S01_FIXTURE_DIR` did not yet exist. After generating fixtures first, the exact existing host tests passed 8/8. This was an invocation-order correction; no source, validator, or acceptance rule changed. Captured host transcripts, each structured result, QEMU serial/stdout/stderr, commands, screenshots, and checksums are in the evidence directory. Raw regression files attribute the suite to the tested SHA.

## Resource observations

| Measurement | Result |
|---|---:|
| GUI BIOS image | 2,589,696 bytes; SHA-256 is in `native-qemu/result.json` |
| Kernel ELF | SHA-256 is in `native-qemu/result.json` |
| `InteractiveDesktop` state | 13,720 bytes (static/fixed state) |
| Input IRQ queue | 544 bytes |
| Framebuffer mapping | 1280×720×3 = 2,764,800 bytes |
| Maximum app instances | 21, matching the remaining window capacity |
| Per-instance queued event payload | 8 × 20 = 160 bytes, excluding slot metadata and application state |
| Input events processed / queue high-water / dropped | 418 / 66 / 0 |
| Full-screen paints / damage paints / idle compose calls | 3 / 813 / 57 |
| Pixels written | 31,437,000 |

The 13,720-byte static desktop state aggregates the bounded runtime, application slots, window manager and shell state. Per-instance model sizes are not separately measured in the final Notes-enabled configuration; the eight-event payload is 160 bytes per slot. These observations do not measure total OS memory, stack headroom, power, or generalized performance. Demand-driven repaint remains active; idle composition calls did not produce a continuous full-screen repaint.

## Architecture and review boundary

The branch preserves the GUI-04 runtime as an in-process experiment. It adds no permanent ABI, plugin loading, process isolation, IPC, filesystem-backed apps, native application loader, service placement, or architecture decision. The Notes Viewer remains read-only and in-memory. The native application enum/registry remains closed and experiment-specific. AD-002, AD-003, AD-004, AD-008, AD-010, AD-014, and AD-015 remain respected; relevant open questions remain open. `main` is untouched. No branch was merged and no GitHub Actions were run.

**Kernel/QEMU path:** PASS for graphical GUI execution and unchanged headless M-01 baseline. This is experimental Windows/QEMU 11.1 evidence only.
