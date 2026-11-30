# ProtoOS GUI-08 — Implementation Report

**Verdict:** PASS — all GUI-08 gates G0–G7 completed

**Implementation branch:** `codex/gui-08-windowed-dos` (not merged)

**Starting baseline:** `1b46396a4480fc28932dcbd2f3bf0abd9e53b8f1`

**Tested implementation source SHA (focused correction):** `5ce516045061a64df0cb6bac9085e77903e3f240`

**Native QEMU acceptance source SHA:** `8f69b3d8ae88e93c834cc2825e69a3b728e84b87`

**Specification-first commit:** `27d834743d52c9cd37ed485da485d3fa5d4b5fff`

## What changed

Added a Start-menu DOS Hello application that loads the committed R5 `hello.com` bytes and runs them through the existing bounded `protoos-dos16::Machine`. A managed window shows captured DOS output, completion or error state, and the DOS exit code. A single preallocated interpreter workspace is leased and reset between launches; it is not stored in a GUI application instance. The workspace is reused after both successful and failed runs. GUI text rendering gained only the punctuation needed to render the DOS title and exit status legibly. The GUI QEMU verifier now requires execution-path serial evidence and visible output and exit text in the screenshot.

The interpreter's single-lease host workspace is statically reserved. The run is synchronous for the known nine-instruction specimen, within the 10,000-instruction cap. The observed QEMU input-drop counters were zero. This is a bounded integration experiment, not general DOS support or CPL3 isolation.

## Decisions and open questions

The applicable decisions are AD-001, AD-002, AD-003, AD-004, AD-005, AD-009, AD-010, AD-011, AD-012, AD-014, AD-015 and the existing bootable-baseline decisions AD-016–AD-019, only to the extent identified in the specification. They were respected; no architecture decision or contract was changed. Core/auxiliary scope was not expanded. OQ-3, OQ-4, OQ-5, OQ-6, OQ-23 and OQ-30 remain open. No permanent DOS ABI, process model, scheduler, allocator, IPC or isolation mechanism was selected.

## Acceptance gates

| Gate | Result | Evidence |
|---|---|---|
| G0 — Architecture and memory design documented | PASS | `GUI-08-WINDOWED-DOS-SPEC.md`, committed before code |
| G1 — Reuse existing interpreter | PASS | GUI feature uses `protoos-dos16::Machine`; fixture-path and DOS call counters are asserted |
| G2 — Managed desktop window | PASS | Native QEMU Start-menu launch; move, focus, minimize, restore and close all verified |
| G3 — Real `.COM`, output and exit | PASS | Fixture loaded, 9 instructions, AH=09h and AH=4Ch once each, 24 output bytes, exit `0x2A` / 42; screenshot text pixels verified |
| G4 — Controlled failures and relaunch | PASS | GUI host tests cover invalid input, unsupported opcode/service, budget exhaustion, workspace contention, fixture-verification cleanup and fresh relaunch |
| G5 — Desktop/window regressions | PASS | 107 GUI host tests; native desktop theme/window lifecycle plus native Counter increment; one native GUI baseline smoke is included in the focused QEMU scenario |
| G6 — Native QEMU and visual evidence | PASS | Windows, QEMU 11.1.0, 256 MiB, serial/QMP; desktop remains responsive, input-drop count zero; five screenshots retained |
| G7 — Report, evidence and hashes | PASS | This report and native evidence are committed with the tested source SHA and artifact hashes |

## Commands and results

All commands below ran on native Windows from the repository root. Exit code was 0 for each command.

| Command | Result |
|---|---|
| `python kernel/scripts/verify_gui08_qemu.py` (`PROTOOS_NATIVE_WINDOWS=1`) | PASS; native build and QEMU acceptance; `result.json` records both launches and visual text checks |
| `python -m unittest discover -s kernel/scripts -p 'test_verify_gui*.py'` | PASS; 29 tests |
| `cargo test --manifest-path gui/Cargo.toml --features dos-hello` | PASS; 107 tests, including fixture-verification failure followed by successful workspace reuse |
| `$env:RUST_MIN_STACK='8388608'; cargo test --manifest-path dos16/Cargo.toml` | PASS; 20 tests |
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | PASS |
| `rustfmt +nightly-2026-11-08 --edition 2024 --check kernel/core/src/arch/x86_64/gui.rs` | PASS |

The focused correction source/test commit is `5ce516045061a64df0cb6bac9085e77903e3f240`. The native QEMU acceptance evidence below remains attributed to `8f69b3d8ae88e93c834cc2825e69a3b728e84b87`; QEMU was not rerun because this correction only changes lease release ordering during a host-tested cleanup path.

The focused native scenario also exercised desktop readiness, Start, a standard native Counter application, theme change, and the DOS window lifecycle. It did not rerun the historical full GUI/OS matrix. The OS main QEMU boot path **PASS** for the GUI image used by this scenario.

## Native build and execution evidence

- Rust: `rustc 1.102.0-nightly (f5cedb83a 2026-11-07)`, LLVM 23.1.5; Cargo `1.102.0-nightly (c07ac2c4d 2026-11-06)`.
- QEMU: `11.1.0 (v11.1.0-12130-ge470268ff4)`.
- Target: `x86_64-unknown-none`; QEMU machine `pc-i440fx-8.2`, CPU `qemu64`, one vCPU, 256 MiB, TCG single-thread, no network.
- BIOS image: 4,686,848 bytes, SHA-256 `7c5dd5c0b0fa4f85d454862d6367ee6d07cb5c90209cac4bc5fe4547c923e753`.
- Kernel ELF SHA-256: `57ef7e7d7e8497da92ea90c81913821fb3e3de8f222acb105fe299ca33bbe662`.
- Raw serial log SHA-256: `530ce18ed9959609c1bda33827dec336d6b60b3ea69b682ce4efc5dda5fb3b42`.
- Build log SHA-256: `8d55eb956c312385a2433418d742a3d17714362444f55289babcae63d2c82a11`.
- Both executions loaded 53 fixture bytes, ran 9 instructions, called AH=09h once and AH=4Ch once, captured 24 bytes, returned 42, released the logical lease, and recorded zero input drops. First/second elapsed values were 32,641,480 and 3,073,120 raw TSC ticks. These are uncalibrated virtual TSC observations, not wall-clock latency or a performance guarantee.
- `result.json` reports visible DOS output and exit-line pixel counts of 295 and 232 in the initial DOS screenshot, and repeats the execution markers on relaunch.

### Resource observations

| Item | Measured value | Interpretation |
|---|---:|---|
| `Machine` workspace | 1,049,176 bytes (`0x100258`) | One statically reserved workspace, reused; not freed on close |
| Configured guest RAM | 1,048,576 bytes (1 MiB) | Interpreter's modeled guest RAM |
| DOS adapter | 112 bytes (`0x70`) | Presentation/session adapter size |
| `NativeApplication` enum | 4,520 bytes (`0x11a8`) | Same size as GUI-07 baseline |
| Runtime application slot | 4,744 bytes (`0x1288`) | Same size as GUI-07 baseline; the interpreter was not added to it |
| Interpreter workspaces | 1 reserved; 0 active after each run | Logical lease released and reset |
| QEMU RAM | 256 MiB | Configured VM memory, not measured physical high-water |

Physical RAM high-water, physical-device power, and frequency-calibrated latency were not measured; no claims about them are made. The captured R5 path and counters prove the program used the interpreter's DOS output and termination services; they do not establish untrusted-code isolation.

## Changed paths

The tested implementation changed these paths relative to the specified baseline:

- `docs/gui/GUI-08-WINDOWED-DOS-SPEC.md`
- `dos16/src/lib.rs`
- `gui/Cargo.lock`
- `gui/Cargo.toml`
- `gui/src/applications.rs`
- `gui/src/desktop.rs`
- `gui/src/dos_execution.rs`
- `gui/src/lib.rs`
- `gui/src/renderer.rs`
- `gui/src/runtime.rs`
- `kernel/Cargo.lock`
- `kernel/core/Cargo.toml`
- `kernel/core/src/arch/x86_64/gui.rs`
- `kernel/scripts/test_verify_gui08_qemu.py`
- `kernel/scripts/test_verify_gui_qemu.py`
- `kernel/scripts/verify_gui08_qemu.py`
- `kernel/scripts/verify_gui_qemu.py`

The evidence directory `docs/gui/evidence/gui-08/native-qemu/` contains `result.json`, exact command records, the build log, stdout/stderr, raw serial output, and five 1280×720 screenshots. See `SHA256SUMS.txt` in that directory for retained artifact hashes. No GitHub Actions ran, no changes were made to `main`, and no merge or push was performed.

## Limitations and follow-up

Only the committed noninteractive R5 specimen is supported. Arbitrary `.COM` loading, interactive keyboard input, graphics, filesystem services, multiple simultaneous DOS machines and broader DOS compatibility remain out of scope. The run-to-completion path is suitable only for this measured, instruction-bounded specimen; any future expansion needs fresh responsiveness evidence and owner-approved scope. No additional owner approval is required for this implementation as specified. QEMU boot evidence is for the host QEMU target only; Raspberry Pi 5 and other physical/ISA targets were not tested.
