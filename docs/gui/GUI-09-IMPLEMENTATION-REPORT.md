# ProtoOS GUI-09 — Implementation Report

**Verdict:** PASS — focused host tests and native Windows/QEMU acceptance passed.

**Branch:** `codex/gui-09-interactive-dos`

**Approved baseline:** `d077d5950902591cda2a32cbcf33761110f8f08b`

**Tested implementation source SHA:** `cc0a52c90b352db81edf0eb9de4c332202e28e5f`

**Specification-first commits:** `b375d0f902f23e6c2a68105b567ad9d2b8172b15`, `6252d7bc98f826cb858b559706f43fdbcd3e1b7b`

## What changed

The DOS16 interpreter now provides bounded resumable slices. Normal instructions, AH=09h scan/output steps, and REP STOSB bytes share a 32 operation slice allowance; the existing cumulative 10,000 operation limit is retained. AH=01h and AH=08h preserve a pending input operation and return without recounting guest work while the input queue is empty. Existing synchronous entry points drive the same interpreter core to completion.

The GUI adds a Start-menu DOS Console using the committed R6 `interactive.com` fixture. A 32-byte FIFO accepts printable ASCII and Enter only from the focused window. The Console keeps its output, status and counters in a bounded instance adapter while one global interpreter workspace remains leased across runnable and waiting states. Every machine access is protected by a short access guard; completion, error and close reset the machine before releasing the lease. Closing a waiting window cancels the session, and relaunch starts from a clean fixture state.

The existing event loop runs at most one DOS slice after an input/open event or on each 10 Hz PIT tick when runnable. A waiting session does not keep the PIT enabled by itself. Other timer-backed GUI activity may proceed while waiting without advancing the DOS counters.

## Decisions, contracts and open questions

This work follows the GUI-09 implementation specification and respects AD-001, AD-002, AD-003, AD-004, AD-005 as amended by AD-009, AD-010, AD-011 and AD-012. The existing QEMU boot integration remains within the already approved baseline and GUI experiment. No charter, ADR, permanent ABI, IPC, scheduler or process contract changed. The DOS interpreter remains trusted in-process code; this does not establish CPL3 isolation.

OQ-2, OQ-3, OQ-5, OQ-6, OQ-23 and OQ-30 remain open as recorded. The chosen slice size, queue shape and session mechanics are limited to GUI-09 and do not resolve those questions.

## Focused acceptance gates

| Gate | Result | Evidence |
|---|---|---|
| Incremental DOS execution | PASS | 24 DOS16 tests cover AH=01h/AH=08h suspension and resume, AH=09h/REP slicing, synchronous parity and cumulative budget. |
| Session ownership and reuse | PASS | GUI tests cover lease held during wait, fixture verification cleanup, cancellation, stale handles, queue limits, GUI-08 contention and clean relaunch. |
| Desktop focus and lifecycle | PASS | The Console appears at Start row 9; a host desktop test verifies only focused input is queued and closing the waiting window releases the lease. |
| Focused regressions | PASS | 24 DOS16 tests, 110 GUI tests, 21 focused GUI verifier tests, Python syntax check and Rust formatting check passed. |
| Native interactive QEMU scenario | PASS | Native Windows and QEMU 11.1.0; waiting prompt, five stable timer ticks, unfocused key isolation, cancellation, relaunch, actual `A` input, output and exit 0 verified. |
| Evidence package | PASS | Source-attributed native build, raw serial, QEMU command, screenshots, result record and `SHA256SUMS.txt` are retained under `docs/gui/evidence/gui-09/`. |

The waiting snapshots recorded 5 guest instructions and one AH=01h call on every observed tick. While Counter was focused, accepted DOS input remained zero. The relaunched fixture accepted one focused ASCII byte, generated the expected 32 output bytes, called AH=4Ch once and exited with code 0. The waiting-session close marker recorded workspace-active zero.

## Commands and results

Commands ran locally on native Windows with the repository's pinned nightly and QEMU 11.1.0. GitHub Actions were not run.

| Command | Result |
|---|---|
| `$env:RUST_MIN_STACK='8388608'; cargo test --manifest-path dos16/Cargo.toml` | PASS — 24 tests; doc tests 0. |
| `$env:RUST_MIN_STACK='8388608'; cargo test --manifest-path gui/Cargo.toml --features dos-console` | PASS — 110 tests; doc tests 0. |
| `python -m unittest test_verify_gui09_qemu test_verify_gui08_qemu test_verify_gui_qemu` from `kernel/scripts` | PASS — 21 tests. |
| `python -m py_compile verify_gui09_qemu.py test_verify_gui09_qemu.py` from `kernel/scripts` | PASS. |
| `rustfmt --edition 2024 --check dos16/src/lib.rs gui/src/applications.rs gui/src/desktop.rs gui/src/dos_execution.rs kernel/core/src/arch/x86_64/gui.rs` | PASS. |
| `git diff --check` | PASS. |
| `$env:PROTOOS_NATIVE_WINDOWS='1'; python kernel/scripts/verify_gui09_qemu.py` | PASS — native build and interactive QEMU scenario; result is source-attributed to the tested implementation SHA. |

The QEMU verifier ran the same-source GUI kernel build. Thus the main QEMU boot path **PASS** for the GUI image used by this scenario. No historical full OS acceptance matrix was rerun.

## Native build and execution evidence

- Rust: `rustc 1.102.0-nightly (f5cedb83a 2026-11-07)`, LLVM 23.1.5; Cargo `1.102.0-nightly (c07ac2c4d 2026-11-06)`.
- Target: `x86_64-unknown-none`; QEMU `11.1.0 (v11.1.0-12130-ge470268ff4)`, one `qemu64` vCPU, 256 MiB, TCG single-thread, no network.
- BIOS image: 4,686,848 bytes; SHA-256 `34d7b69e472e3a2f765818c0bea03e0e3d440b2ca718d920137b11999c3a6efe`.
- Kernel ELF SHA-256: `b896acefaaf1bb9f7969c0d0cf4aade1cddfcf7a5f2c7001b9e6113502aec479`.
- Raw serial log SHA-256: `b98f74fc9d95e919bd672078d32167e1e39d8738b9364e2f26e1d4df72c151ad`.
- Native build log SHA-256: `102340acd9d4f20bebbd4b9862852c7f920f09ec9401739e73ca3fb9a42a0747`.
- Screenshot checks found 149 visible prompt pixels and 184 visible response pixels in the captured 1280×720 output. The three captures show the initial wait, clean relaunch, and completed output/exit status.

### Resource and responsiveness observations

| Item | Measured value | Interpretation |
|---|---:|---|
| Interpreter workspace | 1,049,184 bytes (`0x100260`) | One statically reserved workspace shared with DOS Hello. |
| Modeled guest RAM | 1,048,576 bytes (1 MiB) | Existing interpreter memory model. |
| Session adapter | 240 bytes (`0xf0`) | Bounded per-window status, output and input state. |
| Input FIFO storage | 48 bytes (`0x30`) | 32 payload bytes plus ring indices and alignment. |
| Native application enum | 4,520 bytes (`0x11a8`) | No interpreter RAM embedded in app instances. |
| Runtime app slot | 4,744 bytes (`0x1288`) | Interpreter storage remains outside runtime slots. |
| Slice allowance | 32 operations | Maximum work requested per DOS slice. |
| Waiting guest progress | 0 across five ticks | Instructions stayed at 5; AH=01h calls stayed at 1. |

The native flow demonstrates event-driven waiting and unchanged guest counters while unrelated GUI timer work runs. Physical RAM high-water, device power and calibrated execution latency were not measured; no claims about those quantities are made. **NOT APPLICABLE — no new kernel/boot path is in scope** beyond the existing GUI integration used for QEMU acceptance.

## Changed paths

Relative to the committed GUI-09 specification/profile, implementation and test commits changed:

- `dos16/src/lib.rs`
- `gui/Cargo.toml`
- `gui/src/applications.rs`
- `gui/src/desktop.rs`
- `gui/src/dos_execution.rs`
- `kernel/core/Cargo.toml`
- `kernel/core/src/arch/x86_64/gui.rs`
- `kernel/scripts/verify_gui_qemu.py`
- `kernel/scripts/test_verify_gui_qemu.py`
- `kernel/scripts/test_verify_gui08_qemu.py`
- `kernel/scripts/verify_gui09_qemu.py`
- `kernel/scripts/test_verify_gui09_qemu.py`
- `docs/gui/GUI-09-IMPLEMENTATION-REPORT.md`
- `docs/gui/evidence/gui-09/native-qemu/`
- `docs/PROJECT_STATUS.md`

The requested source path was pushed only on the GUI-09 branch for independent review. All 11 GitHub Actions workflows remain disabled. `main` was not changed, the PR is intended to remain draft, and the unrelated untracked workspace artifact was preserved.

## Limitations

This fixture demonstrates one input and one resumption cycle. The work does not add general DOS compatibility, multiple concurrent DOS machines, DOS filesystem or graphics services, arbitrary `.COM` loading, a new scheduler, a permanent application ABI or process isolation. No new owner approval is required for the specified implementation.
