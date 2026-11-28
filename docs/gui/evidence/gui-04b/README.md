# GUI-04B evidence package

All current GUI-04B implementation and regression results are attributed to source commit `7c5d4ff90e185e4d32f99c9b91efd646033bbeb6`. The tested executable tree is that commit; later commits in the branch contain documentation/evidence only. Execution was on native Windows 11 x64 with QEMU 11.1.0 (`v11.1.0-12130-ge470268ff4`). These results are not Ubuntu/QEMU 8.2.2 equivalence evidence.

## Contents

- `environment.json`: host, tool paths, versions, and executable SHA-256 values. No credentials are recorded.
- `host-verification-transcript.txt`: formatting, 52 GUI tests, hosted/no_std checks, pinned `x86_64-unknown-none` check, Python verifier compile, and whitespace validation.
- `native-qemu/final/`: exact GUI/headless commands, structured acceptance result, serial output, QEMU streams, and seven real QEMU screenshots.
- `native-qemu/attempt-*` and `native-qemu/full-attempt-*`: selected raw serial logs from failed attempts retained to show the constructor double fault and successive verifier/interaction corrections. The detailed causes are in `GUI-04-IMPLEMENTATION-REPORT.md`.
- `regressions/m01-m02/`: three M-01 cold boots, M-02 results, and S-01 G0 evidence.
- `regressions/m03/`: all nine M-03 runs and structured results.
- `regressions/m04/`: all twelve M-04 runs and six rollback-stage runs.
- `regressions/s01/`: all 21 S-01 cases, each with three cold-boot serial logs, QEMU streams, build logs, and the validator's structured result.
- `regressions/retro-r5/`, `retro-r6/`, `retro-r7/`: source-attributed host/guest results, commands or QMP input records, serial logs, build/environment records, and selected native screenshots/specimens.
- `size_probe/` and `resource-measurement.txt`: reproducible static size probe and recorded result.
- `regression-summary.json`: compact machine-readable outcome index.
- `SHA256SUMS.txt`: SHA-256 for all 483 other files in this package; it excludes itself by design. All 60 JSON artifacts parsed successfully, all seven GUI screenshots were present, and each recorded checksum was re-verified after packaging.

## Reproduction commands

To reproduce the recorded results, check out `7c5d4ff90e185e4d32f99c9b91efd646033bbeb6` and run from the repository root in PowerShell. Set `PROTOOS_NATIVE_WINDOWS=1` for QEMU-backed verifiers and use external cache paths so generated artifacts remain outside source control. Later documentation-only commits do not change the tested executable source.

```powershell
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:M01_CACHE_DIR = Join-Path $env:USERPROFILE '.cache\protoos-gui04b-regressions'
$env:PROTOOS_M01_SOURCE_SHA = '7c5d4ff90e185e4d32f99c9b91efd646033bbeb6'
$env:GUI_EVIDENCE_DIR = Join-Path $env:TEMP 'ProtoOS-GUI04B-full-attempt-04'
python kernel/scripts/verify_gui_qemu.py --timeout 30

cargo fmt --manifest-path gui/Cargo.toml -- --check
cargo test --manifest-path gui/Cargo.toml --locked
cargo check --manifest-path gui/Cargo.toml --locked --no-default-features
cargo +nightly-2026-11-08 check --manifest-path gui/Cargo.toml --locked --no-default-features --target x86_64-unknown-none

$env:M01_CACHE_DIR = Join-Path $env:USERPROFILE '.cache\protoos-gui04b-regressions'
python kernel/scripts/run_qemu.py --runs 3 --timeout 20
python kernel/scripts/verify_m02.py
python kernel/scripts/verify_m03.py --runs-per-mode 3 --timeout 20

$env:M01_CACHE_DIR = Join-Path $env:USERPROFILE '.cache\protoos-gui04b-m04'
python kernel/scripts/build_m04_apps_windows.py
python kernel/scripts/build.py --mode m04
python kernel/scripts/verify_m04.py --runs 3 --timeout 20
python kernel/scripts/verify_m04_rollback.py

$env:S01_FIXTURE_DIR = Join-Path $env:USERPROFILE '.cache\protoos-s01\fixtures'
$env:M01_CACHE_DIR = Join-Path $env:USERPROFILE '.cache\protoos-gui04b-s01'
python fat/scripts/generate_fixtures.py
python kernel/scripts/verify_s01_g0.py
python kernel/scripts/verify_s01_qemu.py

python kernel/scripts/verify_r5_qemu.py --suite all --runs 3 --timeout 20 --evidence-dir (Join-Path $env:USERPROFILE '.cache\protoos-gui04b-retro\r5')
python kernel/scripts/verify_r6_qemu.py --suite all --timeout 35 --evidence-dir (Join-Path $env:USERPROFILE '.cache\protoos-gui04b-retro\r6')
python kernel/scripts/verify_r7_qemu.py --timeout 60 --evidence-dir (Join-Path $env:USERPROFILE '.cache\protoos-gui04b-retro\r7')
```

The committed raw JSON records contain the exact commands, QEMU statuses, fixtures and per-run results used for this acceptance. GitHub Actions were not run.
