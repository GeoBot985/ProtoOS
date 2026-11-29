# DISP-01 command record

All commands below ran in the DISP-01 Windows worktree with the pinned project toolchain. `SOURCE_SHA` means `53b1a9329234b448935883f956679f417eb428d5`, unless the result JSON says the baseline revision `d66a1baf33496cff6d0af83b9a55b96b6b8c0ba7`.

## Pinned baseline build and matrix

```powershell
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:PROTOOS_QEMU = 'C:\Program Files\qemu\qemu-system-x86_64.exe'
$env:PROTOOS_LLVM_ROOT = 'C:\Users\Geo\AppData\Local\Programs\LLVM\bin'
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
$env:PROTOOS_M01_SOURCE_SHA = 'd66a1baf33496cff6d0af83b9a55b96b6b8c0ba7'
$env:M01_CACHE_DIR = '<Linux-independent local cache outside the repository>'
python kernel/scripts/build.py --mode gui
python kernel/scripts/probe_gui_resolutions.py `
  --qemu $env:PROTOOS_QEMU `
  --image "$env:M01_CACHE_DIR/artifacts/gui/m01-bios.img" `
  --source-sha $env:PROTOOS_M01_SOURCE_SHA `
  --out-dir '<external baseline evidence directory>' `
  --timeout 30
```

The baseline probe exited 1 with aggregate verdict `PARTIAL`, as expected: four requests selected 1280×720. Each guest boot and QMP quit exited successfully (QEMU status 0), including the 1280×720 match.

## Isolated VESA-ceiling builds

The external checkout was made from upstream tag `v0.11.17` at commit `ec8a8b4b59bd94f3c0280adc1bcdae530251b003`. For each requested nonbaseline mode, the corresponding patch in `patches/` changed only the two existing `max_width`/`max_height` constants in `bios/stage-2/src/main.rs`. These minimal patches have zero context to avoid whitespace noise; apply them with `git apply --unidiff-zero <patch>`. `kernel/image/Cargo.toml` was temporarily pointed to that external checkout while preserving `version = "=0.11.17"`; Cargo.lock was regenerated for that temporary path dependency. Both project files were restored after the experiment.

For each mode (`800x600`, `1024x768`, `1920x1080`, `2560x1440`):

```powershell
$env:PROTOOS_M01_SOURCE_SHA = '53b1a9329234b448935883f956679f417eb428d5'
$env:M01_CACHE_DIR = '<unique external cache for this mode>'
python kernel/scripts/build.py --mode gui
python kernel/scripts/probe_gui_resolutions.py `
  --qemu $env:PROTOOS_QEMU `
  --image "$env:M01_CACHE_DIR/artifacts/gui/m01-bios.img" `
  --source-sha $env:PROTOOS_M01_SOURCE_SHA `
  --out-dir '<external evidence directory for this mode>' `
  --timeout 30 `
  --modes '<requested mode>'
```

The exact command array, selected/guest/screenshot dimensions, QEMU exit code, serial hash and QMP PPM hash are preserved in each `*-resolution-probe.json`. The GUI verifier's full QEMU command and result are recorded in `gui-2560/commands.json` and `gui-2560/result.json`.

## Full 2560×1440 GUI acceptance

The unchanged `kernel/scripts/verify_gui_qemu.py` acceptance assertions were executed through the small wrapper `gui-2560/explicit-source-wrapper.py` so the verifier could receive the explicit tested source SHA while the temporary dependency path override made the worktree dirty. The wrapper only replaces `git_source_sha()` with that known SHA; it does not alter verifier checks, QEMU command, timeout, marker assertions or interaction criteria.

```powershell
$env:PYTHONPATH = '<worktree>\kernel\scripts'
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:PROTOOS_QEMU = 'C:\Program Files\qemu\qemu-system-x86_64.exe'
$env:PROTOOS_LLVM_ROOT = 'C:\Users\Geo\AppData\Local\Programs\LLVM\bin'
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
$env:M01_CACHE_DIR = '<external GUI build cache>'
$env:GUI_EVIDENCE_DIR = '<external GUI evidence directory>'
python gui-2560/explicit-source-wrapper.py `
  53b1a9329234b448935883f956679f417eb428d5 --timeout 120
```

Verifier process exit status: `0`; structured verdict: `PASS`; GUI QMP quit status: `0`; timeout: `false`. The preceding same-source headless M-01 baseline completed its expected debug-exit with status `33`; its structured acceptance was `PASS` and it did not time out.

The full GUI test was run on the patched dependency and source SHA `53b1a932...`. A separate experiment after restoring the dependency was a deliberate control: its 2560×1440 request selected 1280×720 and the strict probe correctly returned `PARTIAL`/exit 1. This is preserved under `unpatched-2560-control/`.

## Locally recorded verification before documentation commit

- GUI host suite, previously completed on the GUI-06R source commit: 78 passed.
- Both no-default-feature checks, pinned `x86_64-unknown-none` check, formatting, Python verifier tests (8 passed), and Python byte-compilation: PASS on the GUI-06R gate.
- Native Windows/QEMU 11.1 GUI-06R acceptance: PASS at its recorded source SHA. DISP-01 then reran the full acceptance at 2560×1440 on the current DISP source SHA.
- No GitHub Actions were triggered. No M-01–M-04/S-01 full regression matrix was rerun for this display feasibility experiment.
