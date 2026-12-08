# ProtoOS GUI-02 — First Desktop Report

**Status:** PARTIAL — recognizable native desktop rendered; native interaction is unavailable in the current event/input path
**Implementation source:** `26dfee2b47ea999e633c77168d08762085c22436` (`codex/gui-foundation`)
**GUI-01 report:** [`GUI-01-RENDERING-REPORT.md`](GUI-01-RENDERING-REPORT.md)
**Native evidence:** [`evidence/native-qemu/gui-desktop.png`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/gui/evidence/native-qemu/gui-desktop.png), [`gui.serial.log`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/gui/evidence/native-qemu/gui.serial.log)

## Visible result

The native QEMU capture shows a branded ProtoOS desktop with a taskbar, two overlapping decorated windows, labels, buttons and the software-rendered background. The compositor and both windows use the same desktop drawing functions and theme data. `gui-desktop.png` is a 1280×720 screenshot extracted from QEMU's framebuffer through QMP. The serial log confirms one desktop-ready marker and the existing M-01 boot-success marker.

The Hello, calculator, text-editor and custom-canvas examples run against the same hosted renderer. The Hello test activates a button and receives a semantic action without an application-authored message pump. The editor example is an interactive text-input model; file I/O is intentionally absent. The theme-switch affordance is displayed in the static desktop, while hosted tests render the same components in two visibly different themes.

## Gate result

GUI-02's native static-display objective is demonstrated. The UI state model already supports focus, stacking, visibility, close/minimize state and hosted event routing, but the native boot environment has no GUI blocking input/event source. Existing R6 keyboard support is a bounded polling experiment; reusing it here would keep the CPU polling rather than provide the requested event-driven idle behavior. No general input service or scheduler was added. Thus the native desktop does not yet drag/resize windows, switch themes or respond to native keyboard/mouse input. This is reported as **PARTIAL**, consistent with the goal's explicit static-desktop-with-missing-input outcome; no interaction is implied by the screenshot.

## Decisions and next step

This branch proposes logical renderer, toolkit, window manager/compositor, theme, shell and platform-adapter boundaries. It deliberately does not settle process placement, IPC, a stable native API/ABI, input delivery, persistent geometry storage or a scheduler mechanism. AD-001/002/003/004/005/007/008/009/010/011 and the still-open AD-014/015/OQ-16/OQ-30 boundaries are respected; no contract or ADR was edited.

The next owner review should decide whether a bounded GUI input/event experiment can build on the existing PS/2 path or should wait for a separate event service. This handoff stops at GUI-02; it does not create or start GUI-03.

Native evidence is **experimental Windows/QEMU 11.1** evidence. It is not equivalent to the Ubuntu/QEMU 8.2.2 environment, bare-metal behavior, a complete interactive desktop, process isolation, or a production-ready application platform.
