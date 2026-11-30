# ProtoOS GUI-04C — Application Extensibility

**Status:** PASS — Notes Viewer implementation and focused native acceptance complete; PR #22 is open and unmerged for independent review.
**Branch:** `codex/gui-04c-extensibility`
**GUI-04B base:** `codex/gui-04b-native-runtime` at `9c14ab7bdf5674176bba4c723fa817f5e1056097`
**Tested source SHA:** `4922c59062cb7081032129675f968a5b1062fed1`
**Evidence:** [`docs/gui/evidence/gui-04c/`](evidence/gui-04c/)
**Environment:** Native Windows x64 / QEMU 11.1.0 experimental evidence. This does not claim equivalence with Ubuntu/QEMU 8.2.2.

## Outcome

The fourth registered native application, Notes Viewer, launches through the shared application registry and uses the same bounded runtime, event dispatch, renderer, window manager, and shell path as Counter, Calculator, and Text Editor. It presents four immutable, built-in notes and maintains independent selection, focus, viewport, and bounds per instance. No filesystem access, persistence, executable loading, process isolation, IPC, or permanent application API was introduced.

**Can a new application be added without changing the desktop's application-specific behavior? Yes, for this bounded runtime.** Notes behavior and rendering are implemented in `gui/src/applications.rs`; reusable list and text controls are in `gui/src/widgets.rs`. The closed native enum and definition registry still require an adapter variant and registration entry. This is registry wiring, not a plugin or stable extension ABI. The desktop contains no Notes-specific input or rendering branch.

## Implementation details

- `gui/src/applications.rs`: added Notes Viewer definition, four deterministic notes, adapter state, list selection, keyboard navigation, pane focus, viewport scrolling, resize updates, theme-aware rendering, and native registry adapter delegation.
- `gui/src/widgets.rs` and `gui/src/lib.rs`: exported reusable `ListView` and `TextViewport`; added bounded selection/scroll semantics and character-boundary text wrapping without allocation.
- `gui/src/desktop.rs`: registered the fourth definition and enlarged the bounded native runtime. Generic menu sizing now follows registry count. A shared resize defect was corrected so every live runtime instance receives updated content bounds.
- `kernel/core/src/arch/x86_64/gui.rs`: private serial markers expose resize dimensions for the acceptance test; no public kernel interface was added.
- `kernel/scripts/verify_gui_qemu.py` and `kernel/scripts/test_verify_gui_qemu.py`: added the native scenario and regression tests for split serial-marker writes.

The text viewport wraps by character count to fit the fixed-width renderer. It does not yet prefer word boundaries; this is recorded as a GUI-05 usability improvement. The native resize scenario shrinks Notes to 368 × 96 pixels and confirms the shell and application bounds agree.

## Verification

All final checks below are attributed to `4922c59062cb7081032129675f968a5b1062fed1` unless otherwise noted.

| Check | Result |
|---|---|
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | PASS |
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 59 passed, 0 failed |
| GUI host `--no-default-features` check | PASS |
| Pinned `nightly-2026-11-08`, `x86_64-unknown-none`, `--no-default-features` check | PASS |
| `python kernel/scripts/test_verify_gui_qemu.py` | PASS — 4 checks, including incomplete marker-prefix and marker-count cases |
| Python verifier byte-compilation and `git diff --check` | PASS |
| Baseline native headless boot | PASS — validator accepted expected debug-exit status 33; QEMU did not time out |
| Native graphical boot and interaction sequence | PASS — QEMU 11.1.0, 1280 × 720 framebuffer, QMP quit exit 0, no timeout |
| GitHub Actions | NOT RUN, as required |

The QEMU scenario confirmed the existing Counter, Calculator, and Editor checks, then exercised Notes registry launch, mouse selection, keyboard navigation, clipped-to-width scrolling with changed framebuffer, three resize markers and 368 × 96 resulting bounds, a second independent instance, minimize and taskbar restore, alternate-theme rendering, focus, and independent close. Exact outcomes and hashes are in `result.json`; raw guest serial, QEMU stdout/stderr, host transcript, and screenshots are included beside it.

The run measured 13,720 bytes of desktop runtime state, 544 bytes of IRQ event queue, 2,764,800 framebuffer bytes, 418 processed events, queue high-water 72, and zero dropped input events. It reported three full-screen paints (initial plus two theme changes), 813 damage paints, and 57 idle composition calls. These are experiment counters and static state measurements, not total RAM, power, or performance claims. The GUI image was 2,589,696 bytes; its SHA-256 and the kernel ELF SHA-256 are recorded in `result.json`.

## Failures corrected during verification

Three failed native attempts are retained in `evidence/gui-04c/failed-attempts/`:

1. The verifier still required two full-screen paints after adding a second theme-change scenario. The guest produced three as expected. The assertion now requires exactly three, preserving damage repaint and input queue checks.
2. The serial reader accepted a marker prefix before the window ID and newline were written. The guest did emit the minimize marker; validation raced the serial file. Wait and marker-count paths now require complete lines, with four host tests covering partial writes and offsets.
3. The newly added Notes restore interaction left the emulated pointer on the taskbar, while the subsequent menu click used the previous pointer origin. The QMP sequence now tracks the actual pointer origin. The final run passed the complete sequence.

These corrections changed only bounded verification behavior and UI presentation; they did not weaken the acceptance criteria. The earlier GUI-04B runtime-construction double fault and its fix remain documented in the parent implementation report and original evidence. GUI-04C made no stack-size change.

## Architecture and limitations

AD-002, AD-003, AD-004, AD-008, AD-010, AD-014, and AD-015 remain respected. OQ-3, OQ-5, OQ-16, and OQ-30 remain open. No architecture register or contract changed. This remains an in-process experiment; the closed adapter enum/registry is not a permanent application ABI. Filesystem persistence, external application loading, IPC, process isolation, GPU acceleration, and alternate display resolutions remain outside this gate.

**Kernel/boot path:** PASS for the GUI image and unchanged headless baseline on the native Windows/QEMU 11.1 environment. This is experimental evidence only.
