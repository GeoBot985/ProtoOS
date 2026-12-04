# GUI-22L-H exact-source evidence

Tested implementation source: `a7165eacee87d61df4ef96e9e5f3fa48d09f0d80` on `codex/gui-22-dpmi-memory-descriptors` (PR #42, draft). The implementation and report are not a final GUI-22 acceptance claim: this package records the passed checks and the outstanding desktop lifecycle gates.

## Results

- Native Windows build: `python kernel/scripts/build.py --mode gui22-desktop` passed with Rust nightly `1.102.0` and QEMU `11.1.0`. Kernel ELF SHA-256: `1086087ebe0aff6fe07466d9c1f281759c37e729e0ec931ffebdbc384b81f45e`; boot image SHA-256: `035a17188d274205ad28b5ee2d77b7aba9f5b1b410ee987793ff5e3dca4d3be5`.
- Official GUI-22 acceptance: all included specimens passed, including the cold M-01 baseline, combined DOS/DPMI specimen, segment-limit (WHPX where available plus TCG fallback), released-page, stale-selector, fault-with-open-file, CPU-bound kernel termination and fault containment. The two preemption runs each recorded 240 IRQ0 events and 221 involuntary context switches with both contexts progressing. The runner reports `SPECIMENS_PASS_MILESTONE_PARTIAL`; G08 desktop lifecycle remains unmet.
- GUI host suite: 121/121 passed.
- Kernel script host suite: 121/121 passed with the repository tracked S-01 fixture path supplied through `S01_FIXTURE_DIR`.
- Main baseline QEMU boot: passed in the official suite (debug-exit 33).
- Desktop lifecycle: partial. The repeated QMP attempt failed to activate Start-menu item 11. The required 20 launch/termination cycles, post-fault relaunch, stable resource/window counts and final timer quiescence were not established.

## Commands and environment

Build command (PowerShell, at the tested commit):

```powershell
$sha=(git rev-parse HEAD).Trim()
$env:PROTOOS_NATIVE_WINDOWS='1'
$env:PROTOOS_M01_SOURCE_SHA=$sha
$env:PROTOOS_M01_SOURCE_DIR=(Get-Location).Path
$env:M01_CACHE_DIR=(Join-Path (Get-Location) 'target/gui22l-h-build')
$env:RUSTUP_TOOLCHAIN='nightly-2026-11-08'
$env:S01_RAMDISK_PATH=(Join-Path (Get-Location) 'docs/gui/evidence/gui-22/acceptance/gui21-fat16.img')
python kernel/scripts/build.py --mode gui22-desktop
```

Official acceptance command:

```powershell
python kernel/scripts/run_gui22_acceptance.py --source-sha a7165eacee87d61df4ef96e9e5f3fa48d09f0d80 --evidence-dir docs/gui/evidence/gui-22/acceptance/gui22l-h-uncommitted/official-final --with-preemption
```

Host checks:

```powershell
cargo test --manifest-path gui/Cargo.toml --all-features
$env:S01_FIXTURE_DIR=(Join-Path (Get-Location) 'docs/retro/evidence/r2-def077725242f37141cbbfadfc116fcc93f80c7e/regressions/s01')
python -m unittest discover -s kernel/scripts -p 'test_*.py'
```

The official QEMU acceptance uses one vCPU and 256 MiB guest RAM. This task did not measure host process RAM, power, or calibrated performance; no such claims are made. M-02, M-03, M-04, GUI-20, GUI-21, R11, GUI-22L-D/E/F/G/H full lifecycle matrix was not rerun at this exact source. Historical source-attributed results remain in their original directories; the final exact-source comprehensive regression matrix remains required.

Raw build logs and official per-specimen serial, QEMU stdout/stderr, fixture, command, and summary artifacts are in [`official-gui22/`](official-gui22/). The desktop runner source and failed lifecycle attempt are in [`desktop-lifecycle-attempt/`](desktop-lifecycle-attempt/). Historical H evidence remains untouched in `gui22l-h-uncommitted/`.
