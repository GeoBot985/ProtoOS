# ProtoOS GUI-03 — Interactive Desktop Implementation Report

**Status:** PASS for the bounded GUI-03 native QEMU experiment and hosted reference API; isolated branch, not merged.
**Branch/base:** `codex/gui-03-interactive`, based on reviewed GUI-02 `3f19e4289994c26b810726d580aab0b6299be7a9`.
**Tested source:** `a0d0cb538d90d9b7ca7c1ac6aa084e25f1a110b2` (source under test; later documentation/evidence commits do not change executable code).
**Environment:** Native Windows x86-64, Python 3.13.17. The default shell Rust tools report rustc `1.99.1 (58cf8f9c3 2026-10-13)` and Cargo `1.99.1 (5f94df478 2026-08-27)`; the pinned GUI/kernel build uses rustc and Cargo `1.102.0-nightly` (2026-11-07). QEMU `11.1.0 (v11.1.0-12130-ge470268ff4)`, one `qemu64` vCPU using TCG and `pc-i440fx-8.2`. QEMU executable: `C:\Program Files\qemu\qemu-system-x86_64.EXE`, SHA-256 `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd`.

## Result by gate

| Gate | Result | Evidence / boundary |
|---|---|---|
| G0 native input feasibility | PASS | See [GUI-03-INPUT-ARCHITECTURE.md](GUI-03-INPUT-ARCHITECTURE.md). GUI-only PS/2 IRQ1/IRQ12 path is feasible and exercised; 1-vCPU restriction remains. |
| G1 input adapters/queue | PASS | Native QMP PS/2 mouse and keyboard input reached the dispatcher. Fixed allocation-free queue: 544 bytes, high-water 24, dropped 0, 54 processed events. Hosted tests cover Set-1 decoding, modifiers, packet sync/sign/overflow/clamping and queue overflow recovery. |
| G2 window-manager integration | PASS | The `WindowManager` supplies bounds, focus, stacking, visibility, lifecycle and hit-test state. Native QEMU dragged Settings, focused/started Calculator, minimized/restored it from taskbar, then closed it. Resize/maximize and stale/invalid transitions are covered by hosted model tests; those controls were not separately exercised in the native QMP run. |
| G3 damage composition | PASS | Native drag changed 73,245 pixels and an exposed lower-window sample exactly matched expected RGB `(245,248,250)`. Theme changed 921,395 pixels. Final guest counts: two full-screen paints (initial plus theme), 149 damage paints, seven no-damage compose calls, and 13,993,360 total pixels accounted by the compositor. No idle call repainted pixels. |
| G4 desktop shell | PASS | Native pointer, drag/focus, Settings theme control, Start menu, Calculator launch, minimize/taskbar restore and close all produced guest state markers. Screenshots accompany the serial trace. |
| G5 high-level developer API | PASS — hosted | Runnable `App::new(...).window(...).label(...).button(...).run_with_events(...)` test returns a semantic Quit action. No native `App` process/runtime or permanent ABI is claimed. |
| G6 geometry | PASS — hosted | Default placement, role-specific save/restore, size-only/disabled policies and display changes are tested in memory. No filesystem persistence. |
| G7 keyboard navigation | PASS — bounded | Native Tab then Enter activated the focused Settings theme control. Hosted tests cover text input/backspace and focus/action behavior. Native Escape, international layouts, clipboard and full editing were not exhaustively tested. |
| G8 responsiveness | PASS — cooperative only | The verifier injects mouse movement at 20% progress and requires IRQ/event handling before 40% and before task completion. The task advances in bounded timer-driven chunks. This is not independent CPU scheduling, asynchronous I/O, isolation, or a guarantee for arbitrary CPU-bound code. |
| G9 visual polish | PASS for bounded target | Original pointer, active/inactive decoration, title controls, two themes, taskbar and clipped/exposed-region redraw are visible in the four native captures. No animation, GPU, or frame-rate claim. |

The optional gates are not acceptance requirements. This milestone does not implement multi-vCPU input, USB/tablet devices, international/Unicode text, persistent settings, independent native applications, process teardown, general callbacks, an application ABI, IPC, a production compositor, or architecture placement decisions.

## Verification commands and outcomes

Final source was clean at the beginning of the native test. The repeatable native command (from repository root) was:

```powershell
$env:PROTOOS_NATIVE_WINDOWS='1'
$env:GUI_EVIDENCE_DIR='C:\Users\Geo\.cache\protoos-gui\evidence-final-<source-short-sha>'
python kernel/scripts/verify_gui_qemu.py --timeout 45
```

The verifier built baseline and GUI modes, ran the unchanged headless M-01/M-02 boot path, booted GUI mode, used QMP to inject real emulated PS/2 events, checked serial state and framebuffer changes, and shut QEMU down through QMP. It additionally injects mouse movement between the guest's 20% and 40% cooperative-work progress markers and requires the mouse IRQ/event marker between those progress markers, before task completion. Final verification at the source SHA returned **PASS**, baseline validator pass with expected `isa-debug-exit` status 33, GUI QEMU host exit status 0, no timeout. GUI build image SHA-256 was `11bacdb44850bce8c9024f0de4caff08bbb093c0def9db966fa3851bc6c07872`; kernel ELF SHA-256 `1821ffb12c374450e0aba53c237018405441350ec947f2cd104b8e9c43f68f8b`. The headless baseline image SHA-256 was `047a981b4625e62bf91bc09d82314d9c9c4a817fbd05376fde28ce0246a3eb0d`.

Focused host verification:

```powershell
cargo test --manifest-path gui/Cargo.toml
cargo check --manifest-path gui/Cargo.toml --no-default-features
python -m py_compile kernel/scripts/verify_gui_qemu.py
git diff --check
```

Result at the tested source SHA: **26 passed, 0 failed**; no-default-features check, Python compilation and whitespace check passed. Kernel GUI build passed with existing unrelated kernel warnings. No GitHub Actions were triggered, no full R2/R8/R10/R11 or storage matrix was rerun, and no other regression was implied.

The native serial trace records `M01|BOOT|PASS`, GUI framebuffer safety/ready, PS/2 IRQ ready, mouse/key input, event dispatch, window movement, theme change, Start, Calculator open/focus/minimize/restore/close, zero dropped events, and final repaint/resource counters. It reports 55 processed events, queue high-water 24, zero dropped events, 1,304 bytes of desktop state and 544 bytes of IRQ queue. The verifier validates exact markers, four screenshots, a nonblank RGB capture (18 sampled distinct colors), the exposed Welcome pixel, theme/frame differences, taskbar/window transitions, and progress/event ordering. A first verification attempt exposed two harness-only false negatives: its original distinct-channel sample misclassified a real frame, and its screenshot raced startup redraw. The verifier was corrected to wait for a settled frame and count distinct sampled RGB pixels. The final run also demonstrates input between progress chunks; all final evidence comes from the corrected verifier at the tested source SHA.

## Reproducible evidence

See [`evidence/gui-03/`](evidence/gui-03/): `result.json` contains source/toolchain/build/QEMU metadata, command arguments, exit statuses, hashes, metrics and verdict; `commands.json` records commands and the input sequence; `gui.serial.log` and `headless.serial.log` are raw guest output; four PNGs show initial, moved, theme-changed and Calculator-closed frames; `SHA256SUMS.txt` covers each evidence file. The tested source SHA is recorded in every machine-readable manifest. The result is **native Windows / QEMU 11.1 experimental evidence**, not an Ubuntu/QEMU 8.2.2 reproduction.

## Reuse and architecture

Potentially reusable as experimental source: hosted GUI toolkit/API, window model, damage renderer, and the narrowly scoped PS/2 decoder/adapter. Native IRQ/vector/PIC/device code is feature-gated and specific to this single-vCPU QEMU setup. Reuse elsewhere requires separate review and device/architecture validation.

AD-001–AD-009, AD-010/011, AD-014 and AD-015 were respected and not edited. No permanent GUI ABI, driver service placement, IPC, scheduler, application isolation, or compositor location was chosen. OQ-5, OQ-16 and OQ-30 remain open. Headless boot remains available and passed; **main boot path: PASS in the focused unchanged headless baseline; no `main` changes**. RAM/power claims are limited to the recorded GUI state, queue, repaint and pixel counters; whole-system power was not measured.
