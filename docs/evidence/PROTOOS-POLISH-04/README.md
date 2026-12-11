# PROTOOS-POLISH-04 evidence

POLISH-04 desktop comparison and acceptance evidence. The exact normal-GUI implementation source is `1485b262fbc343450eece64bc8b4138b21ae5b26` (source tree `b932e57e49bf69d85fb564c950841955a48c80af`). The equivalent starting-runtime comparison uses source commit `01532eef783f7c62649508e07841f5282cbd3171` with test-only verifier commit `633b3138ce82e01a5fa8653d3058a2ffb8925101`; that verifier update does not change kernel sources.

## Evidence map

- `baseline/` and `final/` contain genuine QEMU screenshots at 1280×720 plus acceptance JSON.
- `baseline/host-resource.json` and `final/host-resource.json` record the QEMU host CPU and working-set sample. [`measure-host-qemu.ps1`](measure-host-qemu.ps1) reproduces the 10-second warm-up, 10-second idle interval, and 100 relative-pointer events at 100 ms spacing.
- `final/resolution-probe.json` records the five requested resolution probes.
- `final/gui10-native-qemu.json` and `final/gui11-native-qemu.json` record focused native DOS regressions.
- `final/gui22-lifecycle.validation.json` and its provenance record the accepted 20-cycle GUI22 run with the final desktop source.
- `../PROTOOS-POLISH-03/final/gui07/explorer-root.png` and `document-top.png` are earlier accepted GUI-07 application output. They predate the POLISH-04 source and are retained as historical evidence, not represented as exact-source POLISH-04 screenshots.

### Final screenshots

![Final clean desktop](final/clean-desktop.png)

![Final Start menu](final/start-menu.png)

![Final multi-window desktop](final/multiple-windows-blue.png)

![Final Text Editor](final/text-editor.png)

The matching baseline images use the same filenames under `baseline/`. `classic-theme.png` shows the other accepted visual theme in both sets. There is no higher-resolution image because the probe did not activate a higher mode.

## Display and memory baseline

The BIOS/QEMU desktop ran at 1280×720, BGR888 (3 bytes per pixel), a 3,840-byte row and 2,764,800-byte framebuffer. The bootloader-provided display path selected 1280×720 despite requests for larger modes. Native desktop text before POLISH-04 used the compact 5×7 glyphs with 6×8 cell advance. The desktop composes damaged regions, tracks full-screen and damage repaints separately, and waits on events while idle; the serial `IDLE_REPAINTS` counter remained zero. The normal QEMU profile used 256 MiB RAM and one virtual CPU.

Final static desktop measurements were unchanged: `DESKTOP_STATE_BYTES`/`DESKTOP_STORAGE_BYTES` 103,704 bytes, Explorer instance 4,520 bytes, Document Viewer instance 4,464 bytes, framebuffer 2,764,800 bytes. These guest counters exclude host QEMU overhead. GUI22 lifecycle evidence separately reports 1 MiB guest RAM, 1,049,224 bytes machine state, 103,704 bytes desktop state, and 544-byte IRQ queue.

## Comparison and limits

The equivalent native GUI workload produced the same rendering/input counters on baseline and final: 3 full repaints, 1,004 damage repaints, 60 idle compose calls, 36,912,800 logical pixels written, 491 input events, queue high-water 75, zero dropped events, and 103,704 bytes desktop state. No measured rendering work reduction was observed, so no renderer optimization was claimed. The idle repaint counter was zero in both.

The single warmed host sample used QEMU 11.1.0, TCG single-thread, 256 MiB, 1 vCPU, and 1280×720. Baseline measured 2.50% of one host core idle and 8.53% during pointer input; final measured 1.40% idle and 10.54% during pointer input. The active sample is variable and the idle difference is a single-run observation; neither supports a general efficiency claim. Working-set start/end readings are in each JSON. No physical power or hardware claim is made.

Only 1280×720 was verified as available. Requests for 1600×900, 1920×1080, 2560×1440 and 3840×2160 each returned 1280×720. The pinned BIOS Stage-2 code caps VBE selection at 1280×720; the current boot path does not consume the configured higher maximum. No graphics-driver or bootloader architecture was changed. A future mode increase needs a separately reviewed bootloader configuration change and renewed memory/VRAM bounds evidence.

The exact-source GUI-07 FAT integration could not be rerun in this environment: native `mkfs.fat`/`mtools` are absent, and WSL could not start because its `ext4.vhdx` is missing. Existing GUI-07 Explorer/Viewer QEMU evidence and screenshots remain available under POLISH-03; POLISH-04's host tests and exact-source desktop tests passed, but there is no new-source Explorer/Viewer screenshot in this set.
