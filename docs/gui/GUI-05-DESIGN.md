# ProtoOS GUI-05 — Usability Design

**Status:** Bounded implementation design for the GUI-05 usability milestone.
**Baseline:** GUI-04D documentation HEAD `b2bb56ebfbaeec4a6e7761701ba45cbcf77d1883`; GUI-04D tested implementation `f7bdc9a52ff95f1fa4a6567f45169a722651ea44`.

## Evidence and scope

The GUI-04D Notes Viewer framebuffer capture shows text split at fixed character counts, including words split between rows. Source inspection confirms `WrappedLines` cuts every `max_chars` Unicode scalar values without looking for whitespace. The taskbar renderer also draws every non-minimized window as `VisualState::Normal`, even when its window is focused. New application windows use a fixed 24-pixel cascade, which can create avoidable overlap when open screen regions exist.

GUI-05 will address these observed issues with three local changes:

1. Make `TextViewport` prefer whitespace boundaries when wrapping. Preserve hard newlines, Unicode scalar boundaries, deterministic splitting for overlong words, and fixed allocation. Text content remains borrowed and read-only.
2. Render the taskbar entry for the focused window in the existing `Focused` visual state; minimized windows remain visibly disabled and other windows remain normal. This reuses the shared theme/button renderer.
3. Place newly launched applications in one of a bounded set of screen positions. Select the candidate with the least overlap area against visible, non-minimized windows, breaking ties deterministically toward a centered, upper position. Respect the existing screen bounds, taskbar area, and window-manager clamping. This is a launch heuristic only; it does not change drag, resize, focus, or stacking authority.

## Validation

Hosted tests will cover wrapping at whitespace, preservation of hard blank lines, long unbroken words, multibyte Unicode, zero-width viewports, taskbar visual-state selection, and deterministic placement around existing windows. Native Windows/QEMU evidence will show Calculator, Text Editor, and Notes Viewer open together, with focused and inactive taskbar entries, and a second capture in the alternate theme. The accepted 1280×720 mode remains the target. Higher resolution is not part of this bounded change unless an existing supported mode can be demonstrated without changing memory/display contracts.

No application API/ABI, kernel interface, process model, IPC, service placement, display contract, or architecture decision is introduced. Demand-driven composition remains unchanged; the new placement code runs only during application launch.
