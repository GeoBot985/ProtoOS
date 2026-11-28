# GUI-03R-FINAL — Correctness Closure and Integration Readiness

**Branch:** `codex/gui-03r-finalization`  
**Base:** `codex/gui-03r-consolidation` at `d8cc204746adb4ba1a5738a61264430d45c52b14`  
**Tested implementation source:** `7bd0f6b323ef9979ecfeaf2183e11693389358a1`  
**Documentation updates:** documentation/evidence-only commits descend from the tested implementation; final HEAD is reported in the handoff.  
**Status:** **BLOCKED for acceptance/review readiness** — focused GUI validation and M-01–M-04 native regressions pass; S-01 FAT/Retro guest matrices remain untested.

## Change

`WindowManager::close()` now damages the closed window's bounds and, only when that window held focus, the bounds of the highest-z visible window promoted to focus. Closing an unfocused window leaves focus unchanged and damages only the closed window. The bounded `DamageSet` remains in use; the change does not request full-screen repaint. No architecture contract or decision was changed.

New tests cover focused and unfocused close behavior, focus/lifecycle transitions, and a composed framebuffer where a non-overlapping promoted window's title-bar pixel changes from the inactive to active theme color without another full-screen repaint. The existing 20-window z-order lifecycle stress test remains unchanged and passes.

## Verification on exact implementation source

| Check | Result | Evidence |
|---|---|---|
| GUI crate host tests | **PASS** — 40 passed, 0 failed, including four new tests and existing 20-window stress | `gui-cargo-test.log` |
| GUI no_std check | **PASS** | `gui-no-std-check.log` |
| Python verifier syntax | **PASS** | `python-syntax-check.log` |
| Headless M-01 boot path | **PASS** — native QEMU 11.1, expected debug-exit 33, strict unchanged validator passed | `headless.serial.log`, `result.json` |
| Native Windows/QEMU GUI acceptance | **PASS** — QMP exit 0, no timeout; Counter value 1 exactly once; PS/2 mouse and keyboard, drag/exposed repaint, theme, Calculator minimize/restore/close, cooperative input/work interleaving all validated | `gui.serial.log`, screenshots, `result.json`, `commands.json` |
| Cross-milestone host validator controls | **PASS** — 62 tests, using a temporary empty S-01 fixture manifest solely to satisfy module import; tests exercise transcript validators, not fixture generation or guest boot | `cross-milestone-validator-tests.log` |
| Kernel evidence/validator host tests | **PASS** — 34 tests | `kernel-validator-tests.log` |
| GitHub Actions | **NOT RUN** — the owner previously instructed “No more GitHub Actions for us”; no workflow was triggered | `environment.json` |
| M-01 / M-02 native QEMU regressions | **PASS** — three cold boots each; source-attributed build/evidence and strict validators | `m02/` |
| M-03 native QEMU regression | **PASS** — standard, idle, fault modes: 3/3 each; lifecycle host tests 12/12 | `m03/` |
| M-04 native regressions | **PASS** — 12/12 application boots; six rollback injections; `elf64` 33/33, `fwcfg` 13/13, M-04 validator controls 18/18; app specimens 3/3 | `m04/` |
| S-01 standalone G0 / no_std | **PASS** — G0 3/3 cold boots; FAT no_std check passed; one fixture-independent FAT negative test passed | `s01/` |
| S-01 FAT fixture-dependent host/QEMU matrix | **NOT TESTED** — `fat16-raw.img` and generated FAT16/FAT32/corruption fixtures are absent; WSL is unavailable | `s01/fat-host-tests.log` records fixture setup failure |
| Retro guest baselines | **NOT TESTED** — QEMU-native availability exists, but NASM is not installed and local WSL is unavailable; transcript-validator unit tests are not guest execution evidence | No guest result claimed |
| Local documentation-integrity equivalent | **PASS** — required documents nonempty; no conflict markers | `documentation-integrity-local.txt` |
| GitHub Actions | **NOT RUN** — owner instruction prohibits Actions; CI documentation check remains unavailable | `environment.json` |

The documented Linux environment could not be used: `wsl.exe -d Ubuntu-24.04 ...` returned `Wsl/Service/CreateInstance/E_FAIL` (error code 6, failure step 2). No WSL configuration was changed. The native host used Windows 11 x64, Python 3.13.17, pinned build rustc `1.102.0-nightly (f5cedb83a, 2026-11-07)` / Cargo `1.102.0-nightly (c07ac2c4d, 2026-11-06)`, target `x86_64-unknown-none`, and QEMU `11.1.0 (v11.1.0-12130-ge470268ff4)`. This is native Windows/QEMU 11.1 experimental evidence and is not represented as Ubuntu/QEMU 8.2.2 equivalence. Full host details and exact QEMU arguments are in `environment.json` and `result.json`.

M-01 through M-04 guest regressions have now been exercised on this exact source with the locally supported native Windows toolchain and QEMU 11.1. These are valuable targeted regression results but are not Ubuntu/QEMU 8.2.2 evidence. S-01 G0 and no_std checks passed, while the full fixture-dependent FAT matrix and Retro guest baselines remain unverified because their required local dependencies are absent. The branch remains blocked for acceptance until those outstanding regressions are completed in an authorized environment.

## Commands

From the repository root, after selecting the native Windows toolchain:

```powershell
cargo test --manifest-path gui/Cargo.toml
cargo check --manifest-path gui/Cargo.toml --no-default-features
$env:PROTOOS_NATIVE_WINDOWS='1'
$env:GUI_EVIDENCE_DIR='<separate evidence directory>'
$env:M01_CACHE_DIR='<separate build cache>'
python kernel/scripts/verify_gui_qemu.py
python -m unittest discover -s kernel/tests -v
# For transcript-validator unit tests only, set S01_FIXTURE_DIR to a directory
# containing a minimal manifest.json; this does not execute S-01 guest fixtures.
python -m unittest discover -s kernel/scripts -p 'test_verify_*.py' -v
```

Equivalent local documentation-integrity checks used by `.github/workflows/docs-integrity.yml`:

```powershell
$required = @('AGENTS.md','docs/FOUNDING_CHARTER.md','docs/ARCHITECTURE_DECISIONS.md','docs/OPEN_QUESTIONS.md','docs/DEVELOPMENT_PLAN.md','docs/INDEPENDENT_REVIEW.md')
foreach ($file in $required) { if (-not (Test-Path $file) -or (Get-Item $file).Length -eq 0) { throw "Missing or empty: $file" } }
if (Get-ChildItem AGENTS.md,docs -Filter '*.md' -Recurse | Select-String -Pattern '^<{7} |^={7}$|^>{7} ') { throw 'Potential merge conflict markers found' }
```

## Evidence

Raw serial/stdout/stderr logs, screenshots, the structured verifier result, command description, host-validation transcripts and environment record are in `docs/gui/evidence/gui-03r-final/`. `SHA256SUMS.txt` covers every evidence file other than itself. Build artifacts and caches remain outside the tracked source tree. The tested implementation is the parent source commit above; subsequent report/status/manifest changes are documentation/evidence only.

## Architecture and integration

AD-002, AD-008, AD-014 and AD-015 remain unchanged. OQ-3, OQ-5, OQ-16 and OQ-30 remain open. No GUI ABI, process model, app loader, kernel/service placement, IPC or scheduler decision was introduced. Main, `codex/gui-03-interactive`, and `codex/gui-03r-consolidation` were not edited.

The original GUI-03R base is `codex/gui-03-interactive` at `37881f0309c017154ea8244fa0a3b01e918679f5`; GUI-03R itself was based on that branch. It is therefore the justified PR target: it carries the GUI-03R ancestry and avoids `main` and unrelated development. The PR is prepared as **draft/blocked** until the unrun regression matrix is completed. No merge is authorized.

No RAM/power/performance claims are made. The QEMU structured metrics are run-specific observations, not device power measurements. **OS boot path:** native QEMU headless and GUI paths passed as above; broader boot regressions remain NOT TESTED.


