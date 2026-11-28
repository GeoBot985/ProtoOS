# GUI-03R-ENV verification evidence

**Verification source:** `cb2407319db7efb054351b59f19302af2c480aee`
**Tested GUI implementation:** `7bd0f6b323ef9979ecfeaf2183e11693389358a1`
**Environment:** Native Windows 11 Pro x64, QEMU 11.1.0, Rust nightly-2026-11-08.
**Classification:** Native Windows / QEMU 11.1 experimental acceptance evidence. These results do not claim equivalence with Ubuntu/QEMU 8.2.2.
**GitHub Actions:** NOT RUN, per owner instruction.

## Results

| Verification | Result |
|---|---|
| FAT fixture generation | PASS — 22 image fixtures created outside the repository; manifest and SHA-256 values retained |
| FAT parser host tests | PASS — 8 tests (2 bounded mutation, 6 fixture cases) |
| FAT no-std build | PASS — pinned nightly, `x86_64-unknown-none` |
| S-01 G0 | PASS — 3/3 cold QEMU boots |
| S-01 transcript validator controls | PASS — 9/9 tests |
| S-01 FAT QEMU matrix | PASS — 21 cases × 3 cold boots = 63/63; strict expected positive and corruption outcomes |
| R5 positive guest baseline | PASS — 3/3 cold QEMU boots, exit 33 |
| R6 guest baseline | PASS — G0 plus positive A/B input, unsupported-key and timeout cases; expected exits validated |
| R7 guest baseline | PASS — guest graphics/keyboard/Escape interaction and unsupported-mode rejection |
| Evidence/source validation | PASS — see `evidence-validation.json`; raw files are covered by `SHA256SUMS.txt` |
| Architecture boundary | PASS — no architecture, product source, test validator, threshold, or acceptance-criteria changes |

The applicable Retro baselines are R5 (the interpreter used by the interactive console), R6 (the directly shared framebuffer and PS/2 path), and R7 (guest-generated VGA graphics plus emulated keyboard input). R2–R4, R8, R10 and R11 are present in the source ancestry but exercise compatibility-mode/application loading paths outside the GUI change surface; they were not imported or rerun for this GUI-only verification task. R9 is a feasibility assessment and has no guest test suite.

## Exact commands

All commands ran from the repository root with evidence/build paths under `%TEMP%\ProtoOS-GUI03R-env`, except fixture tools cached under `%USERPROFILE%\.cache\protoos-fat-tools\root` and NASM under `%LOCALAPPDATA%\ProtoOS\tools\nasm-2.16.01`.

```powershell
$env:PROTOOS_NATIVE_WINDOWS='1'
$env:PROTOOS_M01_SOURCE_SHA='cb2407319db7efb054351b59f19302af2c480aee'
$env:RUSTUP_TOOLCHAIN='nightly-2026-11-08'
$env:RUST_MIN_STACK='8388608'
$env:S01_FIXTURE_DIR="$env:TEMP\ProtoOS-GUI03R-env\fixtures"
$env:S01_FAT_TOOLS="$env:USERPROFILE\.cache\protoos-fat-tools\root"
$env:M01_CACHE_DIR="$env:TEMP\ProtoOS-GUI03R-env\kernel-cache"
$env:M01_EVIDENCE_DIR="$env:TEMP\ProtoOS-GUI03R-env\evidence"
python fat/scripts/generate_fixtures.py
cargo test --manifest-path fat/Cargo.toml --locked
cargo +nightly-2026-11-08 check --manifest-path fat/Cargo.toml --locked --target x86_64-unknown-none
python kernel/scripts/verify_s01_g0.py
python kernel/scripts/test_verify_s01_qemu.py
python kernel/scripts/verify_s01_qemu.py
python kernel/scripts/verify_r5_qemu.py --suite positive --runs 3 --timeout 20 --evidence-dir "$env:TEMP\ProtoOS-GUI03R-env\evidence\r5"
python kernel/scripts/verify_r6_qemu.py --suite all --timeout 35 --evidence-dir "$env:TEMP\ProtoOS-GUI03R-env\evidence\r6"
python kernel/scripts/verify_r7_qemu.py --timeout 90 --evidence-dir "$env:TEMP\ProtoOS-GUI03R-env\evidence\r7"
```

The test scripts recorded exact per-run QEMU commands, guest serial output, QEMU stdout/stderr, exit codes, timeout state, source SHA, fixture/specimen hashes and validation results. Images and build caches remain outside the checkout. The fixture tool packages and NASM release archive are recorded by URL and SHA-256 in `environment.json`.

## WSL and limitations

A non-destructive `wsl --shutdown` completed with exit 0. Launching Ubuntu 24.04 then failed with `Wsl/Service/CreateInstance/E_FAIL` (error 6, failure step 2); Ubuntu remained registered as WSL2 and stopped. WSL, Windows features, services, boot settings and the Ubuntu VHDX were not modified. Native Windows/QEMU provided the supported fallback.

The optional M-04 resource measurement was not rerun. GitHub Actions were not run. Previous GUI 40/40, no-std, native GUI QEMU, and M-01–M-04 results remain valid at implementation `7bd0f6b...`; the `source-manifest.json` records that the intervening source HEAD contained no non-documentation changes. No RAM, power, or performance claim is made by this verification.
