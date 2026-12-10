# PROTOOS-POLISH-01 evidence

## Scope and source

The normal `kernel/gui` profile was polished within its existing architecture. GUI22, GUI-23, ABI or filesystem changes, app-format changes, Wine work, hardware targets, and release publishing are out of scope. The final tested source revision is `569e606c2d62db3a43e4f7ac1614fb3a87436171`; the visual baseline screenshot is from `4dd01074eae644204afe995aec8bfb7746e3fa99`.

The baseline image was captured from the original desktop in QEMU. Its separate acceptance run later timed out in the text-editor signal check, so it is a visual baseline rather than a passing baseline test result.

## Native QEMU acceptance

The final-source native Windows acceptance command was:

```powershell
$env:PROTOOS_NATIVE_WINDOWS = '1'
python tests/kernel/verify_gui_qemu.py
```

Result: **PASS**. It built the baseline and GUI images with pinned nightly Rust, booted QEMU 11.1.0 using single-threaded TCG, validated the headless baseline, then drove the normal desktop through QMP. QEMU exited cleanly. The tested framebuffer was 1280x720 with 256 MiB configured guest RAM; this does not establish minimum RAM or 1440p/4K support.

The interaction flow covered the Start menu, focus and window movement, two independent editor windows and text input, Calculator, Notes navigation and scrolling, resize, minimize/restore, context menus, dialogs, theme changes, shortcut selection and Enter activation, repaint checks, and clean shutdown. The Start menu-linked native DOS demonstrations were also checked separately at this source revision:

- DOS Hello, repeat launch and visible text: **PASS** ([result](gui08-dos-hello-result.json))
- DOS Console, typed input and relaunch: **PASS** ([result](gui09-dos-console-result.json))
- VGA graphics movement, minimize/restore and cancellation: **PASS** ([result](gui10-vga-result.json))
- Compatibility Lab hello, interactive, graphics and unsupported-opcode cases: **PASS** ([result](gui11-compat-lab-result.json))

The QMP flow uses Enter to activate a selected desktop shortcut. Timer-based desktop double-click behavior has a host GUI regression test; native QEMU double-click acceptance is not claimed.

Detailed final-run artifacts: [QEMU result](qemu-result.json), [commands and hashes](commands.json), and [guest serial trace](gui-serial.log).

## Before and after captures

These images were captured from the guest framebuffer. The final run also contains 23 hashed screenshots in `qemu-result.json`.

- Before: [baseline desktop](baseline-multiwindow.png)
- After: [clean desktop](after-clean-desktop.png), [Start menu](after-start-menu.png), [multiple windows and taskbar](after-multiple-windows.png)
- Themes: [Classic](after-classic-theme.png), [Blue](after-blue-theme.png)
- Interactions: [shortcut selected](after-selected-shortcut.png), [selection cleared after window focus](after-deselected-shortcut.png), [before resize](after-resize-before.png), [after resize](after-resize.png), [minimized](after-minimized.png), [restored](after-restored.png)

## Tests and observed workload

- `cargo test --manifest-path gui/Cargo.toml`: **106 passed**.
- `cargo test --manifest-path gui/Cargo.toml --features dos-console`: **125 passed**.
- `python -m pytest tests/kernel/test_verify_gui_qemu.py tests/kernel/test_verify_gui08_qemu.py -q`: **18 passed**.
- Native Windows/QEMU verifiers `verify_gui_qemu.py` and `verify_gui08_qemu.py` through `verify_gui11_qemu.py`: **all PASS** on the final source SHA above.

The desktop interaction workload processed 485 input events, dropped 0, and reached a queue high-water mark of 72. It recorded 3 full-screen repaints, 997 damage repaints, 59 idle compose calls, and 36,743,360 pixels written. Reported static desktop state and IRQ queue sizes were 103,704 bytes and 544 bytes. These are implementation/workload counters, not measured process RAM, wall-clock latency, or a paired before/after performance benchmark. The earlier baseline run did not complete its interaction acceptance, so no reliable baseline timing or render-counter comparison is available. QEMU does not support host or physical-device power claims.

## Decisions and remaining limits

The changes follow AD-002, AD-005/009, AD-010, and AD-011. AD-021 keeps GUI22 on its separate branch; no GUI22/GUI-23 or architecture-contract changes were made. Open questions remain open and no new owner approval was needed. The main QEMU boot path passed baseline and GUI checks.

The current fixed 5x7 font remains small; high-DPI, 1440p/4K layouts and native-QEMU double-click activation were not validated. Taskbar paging and double-click timing have host regression coverage, while final QMP validates the normal interactions listed above.

No release was published.
