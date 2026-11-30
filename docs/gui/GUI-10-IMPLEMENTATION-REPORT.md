# ProtoOS GUI-10 — Implementation Report

**Verdict:** PASS — focused host verification and native Windows/QEMU acceptance passed.

**Branch:** `codex/gui-10-windowed-vga`

**Approved baseline:** `6decf1813c3eb5c1b1048957b8c86f6cde9a7e24`

**Tested implementation source SHA:** `e7e22bce2467410545bf0f941a8dff16ea6dbe05`

**Specification-first commit:** `c2ad1b272c8dbd9178c2fc06c3f3a244741c58b8`

## What changed

Added a Start-menu **DOS VGA Demo** managed window that executes the committed R7 `graphics.com` through the existing DOS16 `Machine`. Guest video writes remain inside modeled memory at `A000:0000`. The GUI snapshots the validated 64,000 visible indexed bytes into one static, generation-tagged atomic-byte buffer only at guest input-wait/termination presentation boundaries. Palette conversion, nearest-neighbour scaling, 4:3 fitting and clipping happen through the shared GUI renderer after the machine access guard is released.

The graphics session uses a separately bounded profile of 4,096 operation-equivalent steps per slice and a 250,000-step cumulative budget. The GUI-09 text-console profile remains at 32 steps per slice. A graphics slice returns to the event loop; an empty DOS input wait does not spin or keep the timer runnable. Timer ticks compose only when visible session state or a frame changes.

The VGA session forwards focused A/D/W/S as lowercase bytes and Escape to the guest. Native close cancels the session. The R7 program restored Mode 03h and exited through its own INT 21h AH=4Ch path in QEMU.

## Decisions, contracts and open questions

This work follows the approved GUI-10 specification and respects AD-001, AD-002, AD-003, AD-005/AD-009, AD-010, AD-011 and AD-012. It reuses the shared GUI/window/compositor, retains the single DOS workspace, and adds no permanent ABI, process model, graphics device, scheduler or memory-isolation change. GUI-08/09 remain available and their focused regressions pass.

OQ-2, OQ-3, OQ-5, OQ-6, OQ-23 and OQ-30 remain open outside this bounded experiment. No new owner decision was needed.

## Acceptance gates

| Gate | Result | Evidence |
|---|---|---|
| G0 — Design | PASS | Specification/profile committed before implementation at `c2ad1b272c8dbd9178c2fc06c3f3a244741c58b8`. |
| G1 — DOS interpreter | PASS | DOS16 host tests retain synchronous and incremental behavior; the GUI test checks REP STOSB progress, cumulative bounded execution, input suspension/resumption, mode selection, movement, termination and reuse. |
| G2 — Framebuffer and palette | PASS | Host tests cover the fixed R7 black/red palette and 4:3 letterbox geometry. QEMU verifies initial and moved 64,000-byte guest-frame FNV-1a hashes against the expected R7 images; captured output shows the red square. |
| G3 — GUI lifecycle | PASS | Host tests cover managed identity, focused keyboard routing and cancellation during execution. Native QEMU covers focused input isolation, minimizing/restoring the VGA window with the frame preserved, fresh relaunch and cancellation while waiting. Shared GUI lifecycle/theme regressions remain passing. |
| G4 — Native QEMU | PASS | Native Windows build and QEMU 11.1.0 run verified the committed fixture, incremental clear while Counter remained interactive, initial and moved frames, focused input, Mode 03h restoration, AH=4Ch exit 0, relaunch and close cleanup. |
| G5 — Focused regressions | PASS | DOS16 24 tests; GUI host 114 tests; focused GUI-08/09/10 verifier unit suite 24 tests; `dos-console` no-std check, formatting checks and Python syntax check. GitHub Actions were not run. |
| G6 — Resources/responsiveness | PASS with limits | Sizes, slice/budget, guest progress, frame-copy count and compositor pixel totals are recorded below. Physical RAM high-water, calibrated latency and power were not measured. |
| G7 — Evidence | PASS | Same-source build record, raw serial, QEMU command, screenshots, structured results, host command output and SHA-256 manifest are under `docs/gui/evidence/gui-10/`. |

## Commands and results

All commands ran locally on native Windows. GitHub Actions were not run.

| Command | Result |
|---|---|
| `$env:RUST_MIN_STACK='8388608'; cargo test --manifest-path dos16/Cargo.toml` | PASS — 24 tests; doc tests 0. |
| `$env:RUST_MIN_STACK='8388608'; cargo test --manifest-path gui/Cargo.toml --features dos-console` | PASS — 114 tests; doc tests 0. |
| `cargo check --manifest-path gui/Cargo.toml --features dos-console --no-default-features` | PASS — `no_std` GUI/DOS VGA feature check. |
| `cargo fmt --manifest-path gui/Cargo.toml -- --check`; `cargo fmt --manifest-path dos16/Cargo.toml -- --check`; `rustfmt --edition 2024 --check kernel/core/src/arch/x86_64/gui.rs` | PASS. |
| `python -m unittest test_verify_gui10_qemu test_verify_gui09_qemu test_verify_gui08_qemu test_verify_gui_qemu` from `kernel/scripts` | PASS — 24 tests. |
| `python -m py_compile verify_gui10_qemu.py test_verify_gui10_qemu.py verify_gui_qemu.py` | PASS. |
| `$env:PROTOOS_NATIVE_WINDOWS='1'; python kernel/scripts/verify_gui10_qemu.py` | PASS — native same-source GUI build and QEMU acceptance; raw transcript and screenshots retained. |

## Native QEMU and resource evidence

- Tested source SHA: `e7e22bce2467410545bf0f941a8dff16ea6dbe05`.
- Toolchain: Rust `1.102.0-nightly (f5cedb83a 2026-11-07)`, Cargo `1.102.0-nightly (c07ac2c4d 2026-11-06)`, target `x86_64-unknown-none`.
- QEMU: `11.1.0 (v11.1.0-12130-ge470268ff4)`, one `qemu64` vCPU, TCG single-thread, 256 MiB configured, no network.
- BIOS image: 4,686,848 bytes; SHA-256 `2db8b0e8450e926ab71a2b0cd451ad9c3b380c8069984dca5fb5f1a6f2134ec9`.
- Kernel ELF SHA-256: `71931b70bc1378e31c005e6f266d098a85c541d3bc38d556330d8b6ec61ba37b`.
- Initial guest VGA image FNV-1a-64: `c1a6e98c90ae2725`, square at `(152,92)`.
- Moved guest VGA image FNV-1a-64: `c2fbc264a3ec6725`, square at `(156,94)` after DDDDSS.
- Final guest instruction count: `0x11373` (70,515); initial frame copied once, then one changed frame for each of six moves (7 total). The session accepted six movement bytes plus Escape, rejected zero input bytes and released the workspace after completion and close.

| Resource/measure | Observed |
|---|---:|
| DOS `Machine` / interpreter workspace | 1,049,184 bytes (`0x100260`) |
| Modeled guest RAM | 1,048,576 bytes (1 MiB) |
| Static VGA snapshot | 64,000 bytes (`0xfa00`) |
| VGA per-window adapter | 104 bytes (`0x68`) |
| Native application enum | 4,520 bytes (`0x11a8`) |
| Runtime instance slot | 4,744 bytes (`0x1288`) |
| Input FIFO | 48 bytes (`0x30`): 32 bytes plus indices/alignment |
| Operations per slice / total guest budget | 4,096 / 250,000 |
| GUI compositor cumulative pixels-written counter | 24,441,008 across the whole QEMU session; not VGA-only |
| Native input queue high-water | 39 entries; no overflow recovery marker observed |

The fixed slice arithmetic bounds the 64,000-byte clear to at most 16 slices (about 1.6 seconds at the configured 10 Hz timer if timer-driven). Actual wall-clock guest latency was not separately instrumented. Physical RAM high-water, calibrated performance/latency and power remain unmeasured. The existing GUI QEMU boot path **PASS** in the same-source native build; no new kernel or boot architecture is in scope.

## Changed paths

- `docs/gui/GUI-10-WINDOWED-VGA-SPEC.md`
- `dos16/src/lib.rs`
- `gui/src/applications.rs`
- `gui/src/desktop.rs`
- `gui/src/dos_execution.rs`
- `kernel/core/src/arch/x86_64/gui.rs`
- `kernel/scripts/verify_gui_qemu.py`
- `kernel/scripts/test_verify_gui_qemu.py`
- `kernel/scripts/test_verify_gui08_qemu.py`
- `kernel/scripts/test_verify_gui09_qemu.py`
- `kernel/scripts/verify_gui10_qemu.py`
- `kernel/scripts/test_verify_gui10_qemu.py`
- `docs/gui/GUI-10-IMPLEMENTATION-REPORT.md`
- `docs/gui/evidence/gui-10/`

All 11 GitHub Actions workflows remain `disabled_manually`. No GitHub Actions run was requested or started. The independent `main` ref remains at GUI-09 baseline `6decf1813c3eb5c1b1048957b8c86f6cde9a7e24`; this branch is not merged.

## Limitations

The result is the specified R7 Mode 13h specimen path, not general DOS VGA or DOS game compatibility. There is one shared DOS interpreter workspace and no DAC programming, planar/VBE/SVGA modes, sound, DOS filesystem, DMA, native framebuffer pointer or permanent graphics ABI. QEMU evidence does not establish physical power behavior or performance on hardware.
