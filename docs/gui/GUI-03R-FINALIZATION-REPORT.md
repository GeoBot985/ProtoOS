# GUI-03R-FINAL — Correctness Closure and Integration Readiness

**Branch:** `codex/gui-03r-finalization`

**Base:** `codex/gui-03r-consolidation` at `d8cc204746adb4ba1a5738a61264430d45c52b14`

**Tested implementation source:** `7bd0f6b323ef9979ecfeaf2183e11693389358a1`

**Documentation updates:** documentation/evidence-only commits descend from the tested implementation; final HEAD is reported in the handoff.

**Status:** **Technically approved; documentation status corrected, awaiting independent review**. The GUI-03R implementation remains isolated and unmerged; PR #18 remains draft. S-01 and applicable Retro guest baselines passed under native Windows/QEMU 11.1 experimental verification. GitHub Actions were not run.

## GUI-03R-ENV verification closure

| Area | Result |
|---|---|
| GUI 40-test suite and GUI no_std check | PASS on implementation `7bd0f6b`; no product code changed since |
| Native GUI QEMU | PASS on implementation `7bd0f6b`; prior QMP and headless evidence remains valid |
| M-01–M-04 regressions | PASS as previously recorded; current source differs only in docs/evidence |
| S-01 G0 | PASS, 3/3 cold boots |
| S-01 complete FAT matrix | PASS, 21 fixture cases × 3 cold boots = 63/63; FAT host suite 8/8; no_std build PASS |
| Retro baseline guests | PASS: R5 positive 3/3, R6 full input/failure suite, R7 graphics/input and clean unsupported-mode rejection |
| Local documentation integrity | PASS |
| Evidence/source validation | PASS; source SHA, all 22 generated fixture hashes, structured results, raw output and SHA-256 manifest checked |
| Architecture boundary | Unchanged; AD-002, AD-008, AD-014, AD-015 respected; OQ-3/5/16/30 remain open |
| GitHub Actions | NOT RUN per owner instruction |

Results are **native Windows / QEMU 11.1 experimental acceptance evidence**. They do not claim Ubuntu/QEMU 8.2.2 equivalence. WSL stayed unavailable after the safe retry; no privileged host changes were made. No optional resource measurement was run. The implementation SHA remains `7bd0f6b323ef9979ecfeaf2183e11693389358a1`; GUI-03R is technically approved; PR #18 remains draft pending review, and any merge requires explicit owner authorization.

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
| GitHub Actions | **NOT RUN** — the owner previously instructed “No more GitHub Actions for us”; no workflow was triggered | `evidence/gui-03r-env/environment.json` |
| M-01 / M-02 native QEMU regressions | **PASS** — three cold boots each; source-attributed build/evidence and strict validators | `m02/` |
| M-03 native QEMU regression | **PASS** — standard, idle, fault modes: 3/3 each; lifecycle host tests 12/12 | `m03/` |
| M-04 native regressions | **PASS** — 12/12 application boots; six rollback injections; `elf64` 33/33, `fwcfg` 13/13, M-04 validator controls 18/18; app specimens 3/3 | `m04/` |
| S-01 standalone G0 / no_std | **PASS** — G0 3/3 cold boots; FAT no_std check passed; one fixture-independent FAT negative test passed | `s01/` |
| S-01 FAT host and QEMU matrix | **PASS** — 8 host tests; 21 fixture cases × 3 cold boots = 63/63; strict positive, corruption and MBR outcomes validated | `evidence/gui-03r-env/` (`s01-qemu-results.json`, raw serial/stdout/stderr logs) |
| Applicable Retro guest baselines | **PASS** — R5 positive 3/3; R6 G0 plus A/B, unsupported-key and timeout cases; R7 graphics/input/Escape and unsupported-mode case | `evidence/gui-03r-env/r5/`, `r6/`, `r7/` |
| Local documentation-integrity equivalent | **PASS** — required documents nonempty; no conflict markers | `evidence/gui-03r-env/documentation-integrity.log` |
| GitHub Actions | **NOT RUN** — owner instruction prohibits Actions; hosted documentation CI was not re-run | `evidence/gui-03r-env/environment.json` |

A bounded, non-destructive WSL restart (`wsl --shutdown`, exit 0) did not recover Ubuntu. Launching `Ubuntu-24.04` returned `Wsl/Service/CreateInstance/E_FAIL` (error 6, failure step 2); the registered WSL2 distro remains stopped. No Windows feature, host service, boot setting, distro registration, VHDX or WSL installation was changed. Native verification used Windows 11 Pro x64 build 26300, Python 3.13.17, pinned Rust nightly-2026-11-08 (`rustc 1.102.0-nightly (f5cedb83a, 2026-11-07)`, Cargo `1.102.0-nightly (c07ac2c4d, 2026-11-06)`), target `x86_64-unknown-none`, QEMU 11.1.0, NASM 2.16.01, Clang/LLD 23.1.5 and temporary user-scoped MSYS2 FAT fixture utilities. This is native Windows/QEMU 11.1 experimental evidence and is not represented as Ubuntu/QEMU 8.2.2 equivalence. Paths, versions, hashes and package provenance are in `evidence/gui-03r-env/environment.json`.

M-01–M-04 results remain valid from the previously tested implementation because the intervening and current changes are documentation/evidence-only; the non-documentation diff from implementation `7bd0f6b323ef9979ecfeaf2183e11693389358a1` to verification source `cb2407319db7efb054351b59f19302af2c480aee` is empty. Fresh verification now closes S-01: the fixture generator produced all 22 images outside the checkout, eight FAT host tests passed, the pinned no_std check passed, G0 passed 3/3, validator controls passed 9/9, and the complete 21-case FAT QEMU matrix passed 63/63. Directly relevant Retro console/display/input baselines passed: R5 positive 3/3; full R6; and R7 interactive plus unsupported-mode rejection. The full evidence package is `evidence/gui-03r-env/`; every retained file is SHA-256 indexed. The optional M-04 resource measurement was not rerun. GitHub Actions were not run per owner instruction. No architecture decisions or product source changed. GUI-03R is technically approved; PR #18 remains draft pending independent review, and no merge has been performed.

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

The original GUI-03R base is `codex/gui-03-interactive` at `37881f0309c017154ea8244fa0a3b01e918679f5`; GUI-03R itself was based on that branch. It is therefore the justified PR target: it carries the GUI-03R ancestry and avoids `main` and unrelated development. PR #18 remains **draft** pending independent review of this documentation correction. The previously outstanding regression matrix has since passed as recorded above. Merge into `codex/gui-03-interactive` requires separate explicit owner authorization; no merge has been performed.

No RAM/power/performance claims are made. The QEMU structured metrics are run-specific observations, not device power measurements. **OS boot path:** native QEMU headless and GUI paths passed as above; broader boot regressions remain NOT TESTED.
