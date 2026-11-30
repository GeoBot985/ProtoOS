# ProtoOS GUI-06 — Desktop Infrastructure Design

**Status:** Bounded implementation design and experiment record

**Implementation branch:** `codex/gui-06-desktop-infrastructure`

**Starting point:** GUI-05R stack at `15025350a1c80982a52b75b290ccc646d7481d80`

## Scope and architecture

GUI-06 adds shell-owned desktop shortcuts, reusable bounded menus, and one modal-dialog slot to the existing in-process GUI experiment. The desktop shell owns icon selection, menu/dialog policy, pointer timing, focus routing, and shell actions. Existing application definitions still launch through the bounded GUI-04 runtime. The window manager remains authoritative for app-window identity, geometry, focus, stacking, visibility, minimize/restore, and damage. Dialogs are shell overlays and do not create application instances.

This design follows the existing shared compositor/interchangeable-shell direction in AD-002 and the experiment's bounded scope. It introduces no persistent settings, executable loader, application ABI, process model, IPC, syscall, display contract, or new kernel subsystem. OQ items concerning the permanent GUI/window/application contracts remain open.

## Desktop icons

`gui/src/icon.rs` declares five fixed shortcuts: Counter, Calculator, Text Editor, Notes Viewer, and About ProtoOS. Each icon has a compact procedural glyph, label, selection region, and selected/focus presentation. The first four resolve through the existing application registry. About opens an informational dialog. Icons are drawn after wallpaper and before app windows, so ordinary windows occlude them. Selection and deselection add damage only for affected icon rectangles.

One click selects. A subsequent click on the same shortcut within five PIT ticks (the existing 10 Hz tick, a bounded 500 ms window) activates it. There is no busy wait or new general timer service: the existing PIT interrupt is unmasked only while a double-click is pending. Arrow keys move icon selection, Enter activates, and Escape clears it. Empty desktop click clears selection. Fixed capacity and geometry avoid a desktop-object database.

## Menus and dialogs

`gui/src/menu.rs` provides a fixed-capacity menu model with labels, action identifiers, disabled items, separators, hover/keyboard selection, activation, and dismissal. It skips disabled/separator entries during keyboard traversal and clears stale selection when the pointer enters a non-action row. Start-menu actions still use the existing registry and theme behavior. The empty-desktop right-click menu offers Refresh Desktop, About ProtoOS, Display Information, and a bounded confirmation demonstration. Refresh requests repaint only; the context menu clamps to the screen bounds.

`gui/src/dialog.rs` holds at most one modal dialog. About and Display Information report implemented state, including actual framebuffer dimensions, stride, bytes per pixel, pixel format, and available metadata. The confirmation sample returns a bounded Yes/No result. A dialog overlays its desktop owner, consumes pointer and keyboard input before the owner, supports Enter and appropriate Escape handling, and restores the previous live window focus when dismissed. Closing an owner closes its dialog. No dialog is represented as an app or runtime instance.

## Input and focus

The existing focus path is ordered as modal dialog, open menu, window controls/application, desktop icon, then background. Right-button transitions from the existing PS/2 decoder become one `PointerContext` event per press. The shell dismisses menus on outside input or focus changes. Captured window move/resize and app input retain their existing release/reset behavior. Tab cycles supported application controls; Shift+Tab reverses the order. Shell controls also support reverse focus traversal. Keyboard events continue to the focused application unless a modal dialog or menu owns them.

## Resolution and layout

Layout uses the actual framebuffer rectangle and existing clipping/damage machinery rather than scaling every element. The display dialog reads framebuffer metadata from the native GUI path. Host geometry tests exercise small and larger synthetic surfaces. Native GUI acceptance was executed at the actually selected 1280×720 mode. Requested alternate resolutions are reported separately in `GUI-06-RESOLUTION-REPORT.md`; they were not inferred from QEMU arguments.

The pinned `bootloader-x86_64-bios-stage-2` 0.11.17 source has a TODO followed by fixed VESA maxima of 1280×720 and selects the best advertised mode at or below those maxima. Native QEMU mode probes requesting each acceptance size all reported 1280×720. This milestone does not fork or patch that bootloader; alternate native resolutions remain a display-path experiment.

## Resource and validation approach

The implementation uses fixed arrays and existing surface drawing. GUI host tests check capacity, bounds, focus, lifecycle, input, and paint behavior. Native QMP tests require semantic guest events and compare actual framebuffer pixels for selection and dialog rendering. The full GUI-05 interaction remains in the same-source run. A separate headless baseline verifies the existing non-GUI boot path. See the source-attributed raw logs and hashes in `docs/gui/evidence/gui-06/`.
