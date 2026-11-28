# GUI-03R — Architecture Consolidation and Correctness Report

**Branch:** `codex/gui-03r-consolidation`
**Base:** `codex/gui-03-interactive` at `37881f0309c017154ea8244fa0a3b01e918679f5`
**Tested source commit:** `86996d1174132b1132769ebe5af70bf033c40180`
**Status:** Focused verification PASS; isolated for independent review. No merge or PR was created.

## Scope and architecture

GUI-03R corrects the existing experimental GUI foundation without making it a permanent OS contract. AD-002's optional shared GUI foundation and AD-008's core/auxiliary boundary remain respected. AD-014/015 retain their existing bounded resource and service policy. OQ-3, OQ-5, OQ-16 and OQ-30 remain open. No ADR, ABI, process, IPC, service-placement, kernel boot contract or OS architecture decision was changed. This remains an experimental GUI library and GUI-only native QEMU demonstration.

The native PS/2 decoder now reconstructs signed 9-bit mouse deltas from packet sign flags, rejects overflow movement while still applying button edges, clamps pointer coordinates, tracks left/right Ctrl and Alt independently, handles Caps Lock repeats and consumes/recoveries the full Pause sequence. Window stacking renumbers before `u32` z-order saturation, focusing the current window still raises it, and open/focus invalidation repaints both active/inactive decorations. A 20-window scene test exercises ordering, overlap hit-testing, move/exposed repaint and close/focus recovery.

Built-in app metadata is in the shared application registry used by the native Start/taskbar path and hosted `App::from_definition`. Fixed-capacity common widgets now include dynamic labels and grid buttons. Counter uses that same retained view/model in host and native runs; Calculator arithmetic and Editor buffer semantics are separate bounded application models rather than desktop-owned state. The native desktop still routes shell-level pointer capture, title controls and built-in app rendering; this work does not establish a generic application loader or permanent runtime boundary.

## Verification results

| Activity | Result | Evidence |
|---|---|---|
| GUI crate host tests | PASS — 36 passed, 0 failed | `evidence/gui-03r/final/cargo-test.log` |
| `no_std` GUI crate check | PASS | `evidence/gui-03r/final/cargo-no-std-check.log` |
| Python verifier syntax | PASS (`python -m py_compile kernel/scripts/verify_gui_qemu.py`, exit 0) | `evidence/gui-03r/verification-commands.txt` |
| 20-window overlap/lifecycle stress | PASS — test `twenty_window_desktop_stress_repaints_exposed_stacks_and_removes_lifecycle_state` | `evidence/gui-03r/final/cargo-test.log` |
| Native Counter acceptance | PASS — opened through Start registry; exactly one increment marker with value `1` | `evidence/gui-03r/final/gui.serial.log`, `result.json` |
| Headless baseline | PASS — unchanged M-01 validator; QEMU debug-exit status 33 expected | `evidence/gui-03r/final/headless.serial.log`, `result.json` |
| Native GUI QEMU | PASS — QMP shutdown status 0; no timeout; framebuffer, PS/2 input, drag/exposed repaint, theme, Counter and Calculator lifecycle checked | `evidence/gui-03r/final/gui.serial.log`, screenshots and `result.json` |
| Documentation integrity / GitHub Actions | NOT RUN — Actions were explicitly out of scope | — |
| Broader Retro, M-01–M-04 and S-01 matrices | NOT RUN — this was a focused GUI milestone | — |

The exact test-source SHA is `86996d1174132b1132769ebe5af70bf033c40180`. Kernel image builds use the pinned `nightly-2026-11-08` toolchain, `x86_64-unknown-none`, and QEMU 11.1.0 on Windows 10.0.26300 x64. The GUI crate host tests used the active Rust/Cargo 1.99.1 toolchain. Clang/LLD 23.1.5 were installed but not used by this task. The QEMU command uses `pc-i440fx-8.2`, single-vCPU TCG, 256 MiB and no network. This is native Windows/QEMU 11.1 experimental evidence; it does not assert equivalence with Ubuntu/QEMU 8.2.2.

An initial native run reached the Counter value marker but stopped in the verifier because its generic “app opened” wait returned the earlier Counter marker before Calculator was launched. The verifier was corrected to wait for Calculator ID 3 and to require exactly one Counter value-1 marker after the later Calculator launch proves the input queue advanced. The corrected final-source run passed. The partial first-run guest transcript is retained under `evidence/gui-03r/failed-attempt-01/` and is explicitly not counted as a passing run.

Measured during the QEMU GUI run: desktop state 2,888 bytes; IRQ input queue 544 bytes; two full-screen paints; 183 damage paints; zero dropped queued input events; 15,006,888 pixels written. These are observations for this demonstration and run, not power/performance claims.

## Reproduction

From a clean checkout of the tested commit in PowerShell:

```powershell
$env:PROTOOS_NATIVE_WINDOWS='1'
$env:Path="$env:USERPROFILE\.cargo\bin;$env:LOCALAPPDATA\Programs\LLVM\bin;C:\Program Files\qemu;$env:Path"
$env:GUI_EVIDENCE_DIR=Join-Path $env:TEMP 'ProtoOS-GUI03R\rerun'
python kernel/scripts/verify_gui_qemu.py
cargo test --manifest-path gui/Cargo.toml
cargo check --manifest-path gui/Cargo.toml --no-default-features
python -m py_compile kernel/scripts/verify_gui_qemu.py
```

The verifier builds both baseline and GUI images and performs the native guest interaction path. Raw output, serial transcripts, captures, toolchain metadata, artifact hashes and command descriptions are under `evidence/gui-03r/`; `SHA256SUMS.txt` covers each evidence file except itself. The QEMU image and Rust build cache remain outside the repository.

## Limitations and handoff

- Built-in app views and shell event routing are still partly expressed as native desktop branches. The registry and shared retained view are a bounded consolidation seam, not a fully data-driven application framework.
- Only the Counter's same model/widget path was exercised both by hosted interaction tests and native QEMU. The other built-in apps retain their existing native presentation, with their behavior models now tested in the GUI crate.
- The native Windows/QEMU run does not cover Linux/QEMU 8.2.2, real hardware, power draw, broad OS regressions or a production GUI service/process boundary.
- No source tree outside the isolated GUI-03R worktree was changed. No GitHub Actions run was triggered. `main` and the pre-existing GUI-03 branch remain untouched.

No owner decision is required to review this bounded work. Further application-framework generalization, permanent API contracts, alternate component placement or any GUI-04 work remains outside this goal.
