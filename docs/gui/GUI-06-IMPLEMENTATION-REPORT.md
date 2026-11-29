# ProtoOS GUI-06 — Desktop Infrastructure Implementation

**GUI-06 baseline verdict:** PARTIAL under the unmodified pinned BIOS bootloader; GUI-06R correction: PASS. DISP-01 later demonstrated 2560×1440 using a temporary, isolated bootloader source override. See [`docs/display/DISP-01-HIGH-RESOLUTION-FEASIBILITY.md`](../display/DISP-01-HIGH-RESOLUTION-FEASIBILITY.md). No permanent display or bootloader change is included.

**Branch:** `codex/gui-06-desktop-infrastructure`

**Tested implementation source:** `c02f72f8b3496bdf91bcdd94f09c1de08c648db7`

**Base:** GUI-05 usability branch at `15025350a1c80982a52b75b290ccc646d7481d80`

**Verification environment:** Native Windows 11 x64 / QEMU 11.1.0 experimental evidence. No Ubuntu/QEMU 8.2.2 equivalence is claimed.

**Evidence:** [`docs/gui/evidence/gui-06/`](evidence/gui/evidence/gui-06/)

## Delivered behavior

- Five fixed desktop shortcuts use compact procedural glyphs and labels. Counter, Calculator, Text Editor, and Notes Viewer resolve through the existing bounded registry; About opens a dialog. Selection, empty-space deselection, double-click activation, keyboard arrows/Enter/Escape, focus indication, hit-testing, and affected-region repaint are implemented.
- The reusable fixed-capacity menu model now backs Start and the new desktop context menu. Mouse hover/click, keyboard Up/Down/Enter/Escape, outside dismissal, disabled entries, separators, and edge clamping are covered. Refresh Desktop requests repaint only. Display Information reports the detected framebuffer.
- A single bounded modal overlay supports About, Display Information, and the Yes/No demonstration. It receives input before its owner, blocks owner input, handles Enter/Escape, restores live window focus, and closes with its owner. It does not allocate an app-runtime instance.
- Focus handling routes to the active modal/menu/window/desktop target; Shift+Tab traverses controls in reverse. Existing GUI-05 applications, themes, window movement/resize, minimize/restore, exposed repaint, and idle checks remain in the native scenario.

No approved architectural decision or contract was changed. AD-002's shared GUI foundation and AD-005/AD-009's bounded evidence-driven workflow were respected. Core/auxiliary placement, permanent GUI and application contracts, and other existing open questions remain undecided.

## Gate results

| Gate | Verdict | Evidence |
|---|---|---|
| GUI-06A — Icons | PASS | 77 GUI tests; native selected/deselected framebuffer difference of 126 pixels; double-click launched Counter window `0x10a`. |
| GUI-06B — Menus | PASS | Host menu behavior tests; native right-click context menu, keyboard traversal, Refresh Desktop, and existing Start menu behavior. |
| GUI-06C — Dialogs | PASS | Host bounded lifecycle/focus tests; native About, Display Information and confirmation screenshots; the Counter owner received no pointer action while modal and resumed with counter value 1 after dismissal. |
| GUI-06D — Input/focus | PASS for the exercised paths | GUI host routing/focus tests, including reverse Tab; native keyboard menu/dialog actions, modal blocking/focus restoration, mouse icon/context interaction, and unchanged GUI-05 input/window scenario. |
| GUI-06E — Resolution | PARTIAL at original baseline; see DISP-01 follow-up | The original five-mode run used the unmodified bootloader and selected 1280×720 for all requests. DISP-01 separately passed all five exact modes, including 2560×1440, with an isolated temporary bootloader ceiling patch. |
| GUI-06F — Integrated acceptance | PASS at 1280×720 | Same-source headless baseline and full GUI QMP acceptance passed; QEMU exit status 0, no timeout. Actual guest screenshots and logs are checked into the evidence tree. |

## Verification results

| Activity | Result |
|---|---|
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 77 passed, 0 failed. |
| `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | PASS. |
| Pinned nightly `x86_64-unknown-none` no-default GUI check | PASS. |
| Pinned nightly GUI formatting check | PASS. |
| Python QEMU-verifier tests | PASS — 8 passed. |
| Python byte-compilation of GUI verifier, test and resolution probe | PASS. |
| Native build via `kernel/scripts/build.py --mode baseline` and `--mode gui` | PASS at tested source SHA. The actual kernel/image path uses nightly Cargo artifact dependencies. |
| Native headless M-01 QEMU baseline | PASS — QEMU expected debug-exit status 33, no timeout, validated serial transcript. |
| Native full GUI QEMU/QMP scenario | PASS — QMP quit status 0, no timeout; framebuffer 1280×720; semantic checks and actual screenshot differences passed. |
| GitHub Actions | NOT RUN as instructed. |
| Broad M-01–M-04, S-01, and Retro R5–R7 matrices | NOT RERUN. GUI-specific changes did not change those acceptance implementations; prior source attribution remains in the relevant milestone reports. The same-source headless baseline and GUI boot were run. |

Raw host outputs are under `evidence/gui-06/host/`. Native build hashes, QEMU commands, exact source SHA, serial transcript hashes, framebuffer screenshots, and structured verdicts are in `evidence/gui-06/native-qemu/`. Two failed verifier attempts were retained with explanations under `evidence/gui-06/failed-attempts/`; both exposed incorrect test coordinates, not guest defects. The final corrected full run passed.

An exploratory direct `cargo check` that forced the entire mixed kernel workspace onto `x86_64-unknown-none` failed with Rust exit 101 when Cargo tried to compile the host-side `m01-image` executable for a `no_std` target (`E0463`, `std` unavailable). That invocation is not the project's image build; the complete failure output is retained in `evidence/gui-06/host/exploratory-workspace-check.txt`. The canonical `kernel/scripts/build.py --mode baseline` and `--mode gui` artifact-dependency builds both succeeded at the tested source SHA.

## Resource observations

At tested GUI-06 source, `InteractiveDesktop` was 14,032 bytes, an increase of 312 bytes over the GUI-05R 13,720-byte observation. The input IRQ queue remained 544 bytes. Actual framebuffer information was 1280×720, RGB888 at 3 bytes/pixel, 3,840-byte stride: 2,764,800 bytes. The finite GUI scenario reported 3 full-screen repaints, 891 damage repaints, 57 idle compose calls, 32,676,600 pixels written, 440 processed events, queue high-water 66, and zero drops. These are run counters, not a power or general performance claim. No continuous redraw loop was added.

## Limitations and next investigation

In the original GUI-06 run, the pinned BIOS bootloader capped its VESA search at 1280×720. GUI-06 did not modify the third-party bootloader, kernel memory mappings, or display architecture. DISP-01 subsequently verified the source-level ceiling and demonstrated exact selection at 800×600, 1024×768, 1280×720, 1920×1080 and 2560×1440 through temporary local dependency overrides; the ordinary pinned build still selects 1280×720. See the DISP-01 report for the separate source SHA, native evidence, framebuffer safety checks and limitations.

GUI-06 demonstrated desktop interactions within its unmodified 1280×720 baseline. The later DISP-01 experiment demonstrates the same desktop scenario at 2560×1440 only with its isolated temporary bootloader build; it does not make high-resolution selection the default. This remains an experimental GUI, not a production GUI or a permanent widget/shell API. Main remains unchanged, no PR has been merged, no GitHub Actions ran, and GUI-07 has not begun.

## GUI-06R — Outside-click dismissal correction (2026-11-29)

**GUI-06R verdict: PASS.** This correction addresses the independent-review finding that an outside click could dismiss an open menu and then continue into the underlying desktop/window handler. The pointer handler now dismisses and invalidates the menu, clears pointer capture, returns the appropriate close notice, and stops processing that click. Valid menu-item activation remains unchanged.

**Corrected source and native-test SHA:** `5ba47cf8a39d57229a41e866fb07f564ee4de6f1` on `codex/gui-06-desktop-infrastructure` (PR #25). The earlier GUI-06 evidence above remains attributed to `c02f72f8b3496bdf91bcdd94f09c1de08c648db7`; it is not relabeled as GUI-06R evidence.

The added hosted regression exercises outside clicks over empty desktop space, the Counter shortcut, the Counter button, the taskbar Start button, and another window. It checks that the menu-close event is the only response, capture is cleared, window focus/count and application-instance count remain stable, the Counter value does not change, and pointer release is not forwarded. It then verifies an independent click activates the Counter. It also covers Escape dismissal. Existing tests continue to cover valid Start-menu activation, menu navigation, and disabled-row behavior.

The native Windows/QEMU acceptance was rerun at the exact SHA above using the existing GUI scenario plus a new real QMP interaction: open the context menu, click the Counter control beneath it, verify no application signal, then click independently and verify Counter value 1. The subsequent modal-owner input-blocking test still passes and Counter resumes at value 2.

| Verification | Result at `5ba47cf8a39d57229a41e866fb07f564ee4de6f1` |
|---|---|
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 78 passed, 0 failed |
| Hosted no-default-feature GUI check | PASS |
| `x86_64-unknown-none` no-default-feature GUI check | PASS |
| Pinned nightly formatting | PASS |
| QEMU verifier Python unit tests | PASS — 8 passed |
| Python byte-compilation of GUI verifier/tests/probe | PASS |
| Native Windows headless baseline, QEMU 11.1.0 | PASS — expected debug-exit status 33, timeout false, M-01 transcript validated |
| Native Windows GUI acceptance, QEMU 11.1.0 | PASS — QMP quit status 0, timeout false, 1280×720 RGB888, input queue drops 0; outside-click and next-click assertions true |
| GitHub Actions | NOT RUN, as instructed |
| Broad M-01–M-04 / S-01 / Retro regressions | NOT RERUN; this is a bounded GUI input correction |

Raw final-source evidence, including QEMU commands/result JSON, guest serial logs, screenshot files, tool output, host checks, and per-file SHA-256 manifest is committed under [`docs/gui/evidence/gui-06r/`](evidence/gui/evidence/gui-06r/). The native run used the documented pinned local Windows toolchain and does not claim Ubuntu/QEMU 8.2.2 equivalence. The initial GUI-06 resolution limitation remains unchanged and is investigated separately by DISP-01.

No architecture decision, kernel behavior, or permanent display contract changed. `main` is untouched; PR #25 remains unmerged; GitHub Actions were not run; GUI-07 has not begun.
