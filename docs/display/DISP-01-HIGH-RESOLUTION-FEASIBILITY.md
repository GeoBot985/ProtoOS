# ProtoOS DISP-01 — High-Resolution Framebuffer Feasibility

**Verdict: PASS — native 2560×1440 framebuffer and desktop scenario demonstrated with a temporary, isolated BIOS bootloader source override.**

**Tested ProtoOS source:** `53b1a9329234b448935883f956679f417eb428d5` (`codex/disp-01-high-resolution-feasibility`).

**Baseline:** corrected GUI-06R branch at `d66a1baf33496cff6d0af83b9a55b96b6b8c0ba7`. The original 1280×720 five-mode probe was also retained at this SHA. GUI-06R itself was natively accepted at `5ba47cf8a39d57229a41e866fb07f564ee4de6f` and is recorded separately in the GUI-06 implementation report.

## Scope and constraints

This was a feasibility experiment, not a permanent bootloader change. The pinned `bootloader = 0.11.17` dependency was not upgraded. Its official source was checked out outside the repository at tag `v0.11.17`, commit `ec8a8b4b59bd94f3c0280adc1bcdae530251b003`. Temporary local path overrides in `kernel/image/Cargo.toml` and `kernel/Cargo.lock` were restored before documentation was prepared; neither override is committed. No kernel, display contract, architecture decision, `main`, GUI-04/05 branch, or GitHub Actions workflow was changed by DISP-01.

## Finding: bootloader policy, not QEMU firmware capability

In the pinned source, `bios/stage-2/src/vesa.rs::VesaInfo::query` obtains the VBE mode list with BIOS INT 10h, queries each mode, and filters for linear-framebuffer attributes `0x90` and supported packed/direct-color memory models. `VesaInfo::get_best_mode` rejects any mode wider or taller than its two arguments, then chooses the largest remaining width and height. In `bios/stage-2/src/main.rs`, those arguments were hard-coded to 1280 and 720, with a TODO to obtain them from kernel configuration. The bootloader enables the chosen VBE mode and passes its physical base, dimensions, format, stride and byte length in `BiosInfo`.

With the unmodified dependency, five independent cold QEMU boots requested 800×600, 1024×768, 1280×720, 1920×1080 and 2560×1440. Guest metadata and QMP screenshots were all 1280×720. This establishes the original cap as bootloader selection policy. An isolated build with each cap raised to a tested size selected the exact requested mode at all five sizes, including 2560×1440; therefore this QEMU VGA/VBE setup advertised those modes. The mode selection is empirical evidence of firmware advertisement; the mode list itself was not separately dumped.

The exact temporary diffs from the pristine upstream file are committed under [`evidence/disp-01/patches/`](evidence/disp-01/patches/). The main experiment raises the existing ceiling to 2560×1440 only; smaller ceilings were used in separate builds to verify exact lower-mode selection. No VESA selection logic was rewritten.

The native GUI test harness required a high-resolution coordinate adjustment, committed on the DISP branch as `11d15ad` and `53b1a93`. At 2560×1440, its sample Text Editor at `(2164,16,380,280)` covered the desktop icon column. The first run reached the icon test but timed out waiting for icon selection; the guest had not faulted. The harness now saturates/rebases the pointer before the icon target and closes that sample Editor after its editor assertions, then verifies icon selection. No guest code or assertion was removed. The original failed serial log, screenshot set and traceback are preserved under `evidence/disp-01/gui-2560-harness-failure/`; the corrected full scenario passes.

## Native resolution results

Environment: Windows 11 Pro x64; QEMU `11.1.0 (v11.1.0-12130-ge470268ff4)`; single-threaded TCG, `qemu64`, one vCPU, 256 MiB guest RAM, `pc-i440fx-8.2`, standard QEMU VGA, serial capture and QMP screendump. Exact commands, serial logs, screenshots, per-build metadata and hashes are in [`evidence/disp-01/`](evidence/disp-01/).

| Requested | Bootloader ceiling | Guest | QMP screenshot | Actual RGB888 stride / bytes | QEMU / desktop result |
|---|---:|---:|---:|---:|---|
| 800×600 | 800×600 | 800×600 | 800×600 | 2,400 B / 1,440,000 | PASS; exit 0, input ready |
| 1024×768 | 1024×768 | 1024×768 | 1024×768 | 3,072 B / 2,359,296 | PASS; exit 0, input ready |
| 1280×720 | unmodified 1280×720 | 1280×720 | 1280×720 | 3,840 B / 2,764,800 | PASS; exit 0, input ready |
| 1920×1080 | 1920×1080 | 1920×1080 | 1920×1080 | 5,760 B / 6,220,800 | PASS; exit 0, input ready |
| 2560×1440 | 2560×1440 | 2560×1440 | 2560×1440 | 7,680 B / 11,059,200 | PASS; exit 0, input ready |

All five patched-ceiling rows have matching requested, guest and screenshot dimensions. The original unmodified five-mode matrix remains a `PARTIAL` result: four requests fell back to 1280×720 and one matched. It is not relabeled as a pass. A separate 2560×1440 boot at baseline source SHA `d66a1baf...` passed the same strict resolution validator. The final full desktop scenario then passed at source SHA `53b1a932...` with the 2560×1440 ceiling, proving the result on the corrected DISP branch.

One post-restore control is also retained: after restoring the package dependency, a fresh build again selected 1280×720 for a 2560×1440 request (`unpatched-2560-control`). This confirms the experiment depends on the isolated bootloader source override and is not active in the ordinary pinned build.

## Framebuffer memory and mapping safety

The final 2560×1440 guest reported framebuffer base `0xfd000000`, 3 bytes per pixel, stride 7,680 bytes and byte length `0x00a8c000` (11,059,200 bytes). The bootloader's queried VBE mode record selects `Bgr` for the returned channel positions; the current guest serial summary does not print a separate pixel-format marker. The bootloader calculates its handoff length from `height × bytes_per_scanline`; here the product is exact and page-aligned. Its exclusive end is `0xfda8c000`, below 4 GiB. No alternate or inferred stride was used.

Before carrying the bootloader framebuffer subtree into the new page tables, `kernel/core/src/arch/x86_64/paging.rs::install` rejects zero/oversized ranges, checks `start + length` for overflow, verifies the fixed reserved virtual range and same PML4 subtree, and checks every covered page is writable, supervisor-only and NX. The current limit is 64 MiB; the measured 11.06 MiB is below it. The runtime emitted `GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS`. The mapping check validates every covered page before the desktop accesses it. This experiment did not change that mapping contract.

## 2560×1440 desktop acceptance

The existing `kernel/scripts/verify_gui_qemu.py` full native GUI scenario passed at source SHA `53b1a9329234b448935883f956679f417eb428d5`. Its same-source headless M-01 baseline passed; the expected debug-exit status was 33, with no timeout. The GUI QMP run quit normally with status 0, no timeout, and emitted one each of the M-01 boot, GUI desktop-ready, input-ready and framebuffer-safety markers.

At 2560×1440 the scenario exercised desktop icons, taskbar and Start menu, context menu and keyboard traversal, centered dialogs, window drag/move, resize, mouse coordinates, keyboard focus/input, Counter/Calculator/Text Editor/Notes Viewer launches and interactions, theme changes, damage repaint and idle composition. It verified outside-menu dismissal did not activate the underlying Counter and a subsequent independent click did; modal pointer blocking and owner resume also passed. Automated framebuffer checks observed changed pixels for drag, calculator, icons, dialogs, notes resize/scroll and theme changes. The 2560×1440 final screenshot is [`gui-09-final-desktop.png`](evidence/disp-01/gui-2560/gui-09-final-desktop.png); the full evidence includes 23 scenario screenshots.

The image is visibly sparse at this size because desktop/window dimensions are fixed logical pixel sizes rather than resolution-scaled. This is a usability observation, not a clipped-coordinate failure: the test exercised interactions and captured framebuffer differences at the high-resolution coordinates. General DPI scaling and adaptive layout were not tested or implemented.

## Resource and performance observations

- Kernel ELF: 658,600 bytes; SHA-256 `fdeda83d577e0d308e4db6ffe469de80bb0f7a3a3e1c628e320c6e854833eb92`.
- GUI desktop state: 14,032 bytes; input IRQ queue: 544 bytes.
- Framebuffer: one mapped 11,059,200-byte RGB888/Bgr region; no second full-frame buffer was added.
- Scenario counters: 3 full-screen repaints, 1,823 damage repaints, 57 idle compose calls and 79,401,468 pixels written; 906 input events processed, queue high-water 108 and 0 dropped.
- Rendering latency was not measured; no power or general performance claim is made.

## Verification inventory and limitations

- **PASS:** original bootloader cap verified from pinned upstream source and baseline QEMU evidence.
- **PASS:** exact 800×600, 1024×768, 1280×720, 1920×1080 and 2560×1440 mode selection with guest metadata and QMP screenshot agreement.
- **PASS:** full 2560×1440 native GUI scenario, same-source headless baseline, input readiness and mapping-safety marker.
- **PASS:** captured and checksummed build metadata, raw serial logs, QMP screenshot-derived PNGs, commands and mode results.
- **NOT TESTED:** physical displays/GPU hardware, non-QEMU firmware, alternate boot modes, high-DPI scaling, other aspect ratios, native display selection without a bootloader change, latency and power.
- **NOT TESTED:** full M-01–M-04/S-01 and Retro suite rerun; the only OS regression run here was the verifier's same-source M-01 headless baseline plus the relevant full GUI QMP scenario.
- **NOT TESTED:** GitHub Actions, intentionally disabled for this task.

The experiment proves feasibility with the current QEMU BIOS/VBE path and a temporary bootloader ceiling change. It does not prove that the unchanged pinned bootloader can select high resolutions or that all real hardware advertises them.

## Recommendation

Do not retain the one-off 2560 ceiling as a machine-independent permanent change based solely on this experiment. The pinned bootloader itself calls for configuration-driven limits. A future separately authorized integration should pass an explicit maximum mode policy through supported bootloader configuration (or a reviewed upstream capability), then retain a safe default and validate reported range/permissions as the kernel already does. This report does not authorize a bootloader fork, a display ABI, or an architecture change.

## Evidence and provenance

The machine-generated evidence directory has a SHA-256 manifest at `evidence/disp-01/SHA256SUMS.txt`. The raw QMP PPM captures were converted losslessly to RGB PNG for repository size; the original PPM byte counts and hashes remain in each `resolution-probe.json`/GUI result. Tool versions, QEMU executable hash, upstream commit and source blob are recorded in `evidence/disp-01/toolchain-and-revisions.json`.

The evidence manifest covers 101 generated source, command, log, result, patch and screenshot files; its hashes are computed from the committed Git blob bytes so Windows checkout line-ending conversion does not change them. The documentation/evidence commits follow tested source SHA `53b1a9329234b448935883f956679f417eb428d5` in this branch's history. No GitHub Actions were run. This work is for independent review and is not merged.
