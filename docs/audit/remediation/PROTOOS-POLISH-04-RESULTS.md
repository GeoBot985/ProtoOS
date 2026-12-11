# PROTOOS-POLISH-04 results

**Result: PASS with documented display and integration limits.** The existing desktop is more readable at its supported 1280×720 mode. The work adds a second discrete bitmap text size and consistent metrics, fixes text layout for affected applications, and preserves the accepted normal GUI and GUI22 paths. No graphics or font architecture was added. No rendering optimization was justified by the measured counters.

## Source and implementation

- Starting runtime source: `01532eef783f7c62649508e07841f5282cbd3171`.
- Exact normal desktop acceptance source: `1485b262fbc343450eece64bc8b4138b21ae5b26`, tree `b932e57e49bf69d85fb564c950841955a48c80af`.
- Baseline verifier-only commit: `633b3138ce82e01a5fa8653d3058a2ffb8925101`; the verifier geometry/input corrections are test code, not kernel changes.
- Functional paths changed: `gui/src/renderer.rs`, `gui/src/applications.rs`, `gui/src/app.rs`, `gui/src/desktop/view.rs`, `gui/src/file_explorer.rs`, `gui/src/widgets.rs`. `tests/kernel/verify_gui_qemu.py` carries the corresponding deterministic input fixes. The DOS formatting-only changes are isolated in commit `48f9bb0` (`gui/src/applications/dos.rs`).

The renderer retains its original lightweight, software bitmap approach and adds Compact 6×8 and Display 12×16 text cells with shared measurement. Display text is used for readable headings, menus, and document/editor content where it fits. Editor cursor/selection math and Explorer row sizing/wrapping use the rendered metrics. Notes reserve a heading band to prevent overlap. No third-party font was added, so there is no external font licensing burden. DOS VGA text modes and their compact presentation remain intact.

## Display, rendering, and resources

The verified framebuffer is 1280×720 BGR888, 3 bytes per pixel, 3,840 bytes per row, totaling 2,764,800 bytes. The pre-change desktop used 5×7 glyphs with 6×8 cells. The normal profile uses 256 MiB guest RAM and one vCPU. Final desktop state and storage are each 103,704 bytes; Explorer instance state is 4,520 bytes and Document Viewer instance state is 4,464 bytes. These guest figures do not include QEMU host memory.

An equivalent baseline/final workload recorded 3 full-screen repaints, 1,004 damage repaints, 60 idle compose calls, 36,912,800 logical pixels written, 491 input events, input queue high-water 75, and zero dropped input events on both revisions. Desktop state remained 103,704 bytes. Idle repaint count was zero. These measurements show no rendering-work reduction, so no performance win is claimed.

The reproducible QEMU host sample is in [`baseline/host-resource.json`](../../evidence/PROTOOS-POLISH-04/baseline/host-resource.json) and [`final/host-resource.json`](../../evidence/PROTOOS-POLISH-04/final/host-resource.json), using [`measure-host-qemu.ps1`](../../evidence/PROTOOS-POLISH-04/measure-host-qemu.ps1). It used QEMU 11.1.0, TCG single-thread, 256 MiB, 1 vCPU, 1280×720, a 10-second warm-up, then 10 seconds idle and 100 relative-pointer events at 100 ms spacing. Baseline host CPU was 2.50% of one core idle and 8.53% during input; final was 1.40% idle and 10.54% during input. These are single process samples with visible run-to-run variation, not calibrated power or a general efficiency result. Working-set values are recorded in the JSON.

## Resolution and visual evidence

The resolution probe reports `1280×720 → 1280×720` and each request for 1600×900, 1920×1080, 2560×1440, and 3840×2160 also returned 1280×720. The limit is in the pinned BIOS Stage-2 VBE selection, which caps the chosen mode at 1280×720 and does not currently consume the configured larger maximum. No higher mode was enabled or claimed. A future resolution change needs an approved bootloader configuration adjustment and a renewed VRAM/framebuffer bounds check.

The screenshot set is under [`docs/evidence/PROTOOS-POLISH-04/`](../../evidence/PROTOOS-POLISH-04/): clean desktop, Start menu, multi-window desktop, Editor, themes, File Explorer, and Document Viewer. No screenshots were upscaled. The exact-source GUI-07 test and screenshots ran at repository revision `61b9760ae5e14d0ae716ad0475d3107ab0d5f5e1`, after the evidence-only commit. Its recovered 8 MiB FAT16 fixture matched the prior provenance SHA-256 `76f7da5afb61c01d9e7f99589ae3a5f718911b0b5179472c413bec4bf359b4cd`; image, manifest, and expected payloads are retained in the POLISH-04 evidence directory for repeat runs.

## Validation

- `cargo fmt --manifest-path gui/Cargo.toml -- --check` — PASS.
- `cargo test --manifest-path gui/Cargo.toml --lib` — PASS, 112 tests.
- `cargo test --manifest-path gui/Cargo.toml --lib --features dos-console` — PASS, 131 tests.
- With `S01_FIXTURE_DIR=tests/fixtures/s01`: `python -m unittest discover -s tests/kernel -p "test_*.py"` — PASS, 176 tests.
- Native Windows QEMU normal GUI acceptance at the exact final runtime source — PASS, including keyboard/mouse, move/resize/focus, menus/themes, application instances, Notes, dialogs, context menu, native double-click activation, zero queue drops, and clean QMP quit.
- `verify_gui07_qemu.py` — PASS at source `61b9760ae5e14d0ae716ad0475d3107ab0d5f5e1`: FAT root/folder navigation, two independent Explorers, two distinct documents with scroll, unsupported binary rejection, 20-entry pagination, Explorer move/resize/minimize/restore/close/reopen, theme switch, Calculator result 5, multiline Editor cursor/Delete, unchanged idle framebuffer, and clean termination. The framebuffer stayed 1280×720.
- `verify_gui10_qemu.py` — PASS. VGA guest rendering/movement/minimize-restore and DOS session termination verified.
- `verify_gui11_qemu.py` — PASS. DOS lab programs, document editor, graphics, unsupported opcode handling, and fresh relaunch verified.
- GUI22 final-source 20-cycle QEMU lifecycle — PASS with the accepted regenerated fixture and FAT image SHA `ea8fd0d53635bd4efb13dba168ec768a8d671be1978aeccde29c926b3931cfc6`: 20 protected-context terminations, 19 slot reuses, 23 windows opened/closed, no dropped input, runtime quiescence and stable timer count after quiescence.
- Resolution probe — PARTIAL by design: 1280×720 verified; the four higher requests remained capped at 1280×720.
- `git diff --check` — PASS; Git reported only the normal LF-to-CRLF conversion notice for the edited README.

## POLISH-03 evidence retention

Before pruning raw files, the external archive was checked against all 662 selected `.img`, `.ppm`, and `.log` entries. Every archived byte count and SHA-256 matched the owner-machine source and archive manifest; ZIP `testzip` returned PASS. Archive: `../ProtoOS-POLISH-03-archive/PROTOOS-POLISH-03-evidence.zip`, SHA-256 `4563a099bd57da0b55eaad03cea6cb3fc6bc374795904f0b63e4b4db289eac94`, 1,165 files, 593,824,102 uncompressed bytes. The per-file manifest is retained as [`ARCHIVE-MANIFEST.json`](../../evidence/PROTOOS-POLISH-03/ARCHIVE-MANIFEST.json), with restore instructions in the POLISH-03 evidence README. This archive is a local owner-machine copy and is not hosted remotely.

The active POLISH-03 tree now keeps 504 reports, source/fixture data, manifests, validators, validation JSON, and PNG evidence, using 7,672,199 bytes. Before curation, the directory occupied 594,085,724 bytes. The active checkout reduction is 586,413,525 bytes (about 98.7%); tracked working-tree files fell from 98,650,994 to 7,412,066 bytes. Git history was not rewritten, so the packed object store remains 190.37 MiB. A pre-existing 29.92 MiB `.git/objects/6d/tmp_obj_5sODdX` garbage file was observed and left untouched.

## Project decisions and remaining questions

Work followed AD-002 (shared optional GUI foundation), AD-004 (event-driven idle), AD-005/AD-009 (bounded prototype and incremental validation), AD-011 (claim-specific source evidence), and AD-012 (responsive scheduling). AD-008's core/auxiliary boundary and the no-kernel-architecture boundary were respected. No permanent architecture decision or owner approval was needed. OQ-16 (graphics protocol/mode path), OQ-22 (physical power evidence), and OQ-24 (resource metrics) remain open. QEMU is not hardware or calibrated energy evidence.

The BIOS boot path still boots and passes native QEMU acceptance at 1280×720. No release was published and work did not proceed to another milestone.
