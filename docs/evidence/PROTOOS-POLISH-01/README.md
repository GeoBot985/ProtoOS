# PROTOOS-POLISH-01 evidence

## Scope and source

The normal `kernel/gui` profile only was changed. GUI22, GUI-23, new ABI work, filesystem changes and release publishing remain out of scope. The code revision under verification is `b2df78450ebbd629bdd69110a4458d9decfa858e`. The earlier baseline screenshot is from `4dd01074eae644204afe995aec8bfb7746e3fa99`.

The baseline image records the original desktop during a real QEMU UI run. Its acceptance run later timed out in the text-editor signal check; it is a visual baseline, not a passing baseline acceptance result.

## Native acceptance

Command, run from the clean Windows checkout with the project's opt-in native toolchain flag:

```powershell
$env:PROTOOS_NATIVE_WINDOWS = '1'
python tests/kernel/verify_gui_qemu.py
```

The verifier builds both baseline and GUI images, boots QEMU 11.1.0 under single-threaded TCG, checks the headless path, then drives GUI interactions through QMP and checks guest serial markers and framebuffer changes. The observed guest framebuffer is 1280x720 with 256 MiB configured guest RAM. That is a tested configuration, not a measured minimum or a 1440p/4K claim.

`qemu-result.json`, `gui-serial.log` and `commands.json` retain the exact command, source SHA, hashes, serial trace and PASS/FAIL result. The evidence files will be refreshed from the final clean-source run before handoff.

## Visual captures

All `after-*` screenshots were captured directly from the QEMU guest by the native GUI verifier. The before screenshot is the earlier guest capture described above.

- Before: [baseline multi-window desktop](baseline-multiwindow.png)
- After: [clean desktop](after-clean-desktop.png), [Start menu](after-start-menu.png), [multiple windows and taskbar](after-multiple-windows.png)
- Themes: [Classic](after-classic-theme.png), [Blue](after-blue-theme.png)
- Interactions: [shortcut selected](after-selected-shortcut.png), [shortcut deselected after selecting a window](after-deselected-shortcut.png), [before resize](after-resize-before.png), [after resize](after-resize.png), [minimized](after-minimized.png), [restored](after-restored.png)

## Runtime observations and limits

The QMP workload processed 485 input events with 0 dropped and a queue high-water mark of 72. Rendering counters for that workload were 3 full-screen repaints, 997 damage repaints, 59 idle compose calls, and 36,743,360 pixels written. These are workload counters from this QEMU run; they do not measure wall-clock latency, physical RAM use, host power, or device power.

The final QMP flow validates start-menu use, shortcut selection and Enter activation, focus, editor typing across two windows, Calculator input, notes navigation and scrolling, resize, minimize/restore, context menus, dialogs, theme switching, repaint after movement, and clean QEMU termination. Timer-based desktop double-click behavior has a host GUI regression test; this QMP run uses Enter for shortcut activation and does not claim native QEMU double-click acceptance.

