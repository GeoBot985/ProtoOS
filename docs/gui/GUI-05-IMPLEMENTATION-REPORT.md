# ProtoOS GUI-05 — Desktop Usability and Widget Polish

**Verdict:** PASS for the bounded GUI-05 acceptance on native Windows/QEMU 11.1.
**Branch:** `codex/gui-05-usability` (stacked on `codex/gui-04d-acceptance`)
**Tested source:** `346595f00418a4232215c422ff89e87b1bb40c4c`
**Base:** GUI-04D documentation closeout `b2bb56ebfbaeec4a6e7761701ba45cbcf77d1883`; GUI-04D tested code was `f7bdc9a52ff95f1fa4a6567f45169a722651ea44`.
**Environment label:** Native Windows 11 x64 / QEMU 11.1.0 experimental acceptance evidence. This does not claim equivalence with Ubuntu/QEMU 8.2.2.
**Evidence:** [`docs/gui/evidence/gui-05/`](evidence/gui-05/), including a SHA-256 manifest.

## Changes

- `TextViewport` now prefers whitespace boundaries while wrapping. Hard newlines and trailing blank lines remain visible, Unicode is split on scalar boundaries, and overlong words split deterministically. The viewport remains fixed-capacity and uses borrowed text.
- The focused application is drawn with the existing focused taskbar visual state; minimized entries remain disabled and inactive windows retain the normal state.
- New application windows choose the least-overlapping candidate among a bounded set of positions, with deterministic tie-breaking. Existing window-manager clamping, focus, stacking, drag/resize, and damage behavior remain authoritative.
- The QEMU verifier now consumes live application bounds and the demonstration captures a three-app desktop in both existing Blue and Classic themes. These are test and GUI improvements only.

No architecture decisions, permanent ABI, process model, IPC, service placement, display contract, kernel memory contract, application loader, or persistence mechanism changed. AD-002, AD-003, AD-004, AD-005/009, AD-008, AD-010, AD-014 and AD-015 remain respected. Relevant open questions remain open.

## Verification

The following focused host checks were rerun on the tested source before documentation-only closeout. Raw output is in `evidence/gui-05/host-verification.txt`; the commands can be repeated using `evidence/gui-05/host-verification.ps1`.

| Activity | Result |
|---|---|
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | PASS |
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 63 passed, 0 failed |
| `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | PASS |
| `cargo +nightly-2026-11-08 check --manifest-path gui/Cargo.toml --locked --no-default-features --target x86_64-unknown-none` | PASS |
| `python -m unittest discover -s kernel/scripts -p 'test_verify_gui_qemu.py' -v` | PASS — 7 tests |
| Python byte-compilation of QEMU verifier and tests | PASS |
| `git diff --check` | PASS |
| Native GUI QEMU scenario | PASS — QEMU 11.1.0, 1280×720, QMP quit exit 0, no timeout |
| Same-source headless M-01 baseline in the GUI verifier | PASS — strict validator, expected debug-exit 33, no timeout |
| GitHub Actions | NOT RUN, as instructed |

The native run built baseline and GUI BIOS images at 2,589,696 bytes each. The GUI image SHA-256 is `ad55dffc40860b90af6bfb065b1412cc507530bf05e379fb6e73bd542eeb65ec`; the baseline image SHA-256 is `a3ce9856f5d3ba01dd20540fc3a18a5a39a80c6c17dac9f5583da7a31dd3c17f`. The final GUI kernel ELF SHA-256 is `5f311afacf20596b2ee3135d0d2fec453e0152c72ddc5dc8030a36463de7b637`. Complete QEMU command lines, tool versions, validation outputs, serial logs, and QEMU stdout/stderr are captured in `evidence/gui-05/native-qemu/`.

The verifier's ambient environment summary reports PATH `rustc 1.99.1`; the actual image build records use the explicitly selected `nightly-2026-11-08` toolchain (`rustc` and `cargo` 1.102.0-nightly, LLVM 23.1.5). The ambient compiler was not used to build the BIOS images. Python was 3.13.17 and QEMU was 11.1.0 (`v11.1.0-12130-ge470268ff4`). Executable paths and SHA-256 values are in `evidence/gui-05/toolchain.txt`.

The guest scenario verified Start menu and launch interactions, Counter instances, Calculator arithmetic and pending-expression close behavior, independent Editor state and backspace, Notes selection/navigation/scrolling, focus routing, drag, Notes resize and repaint, minimize/restore, close cleanup, theme switching, continued sibling operation, and idle behavior. The sample scene records Calculator `0x103`, Text Editor `0x108`, and Notes Viewer `0x109` together, with Notes focused. Blue and Classic framebuffer captures are actual guest screenshots at 1280×720. The QEMU verifier also checked semantic serial events and framebuffer differences; no serial PASS marker was used as a substitute for the screenshot acceptance.

The verifier ran one headless baseline boot at this GUI-05 source. The broader unchanged M-01–M-04, S-01, and Retro R5–R7 regression matrix passed on the immediately preceding GUI-04D source `f7bdc9a52ff95f1fa4a6567f45169a722651ea44` and is documented with raw evidence in `GUI-04D-ACCEPTANCE-REPORT.md` and `evidence/gui-04d/`. That matrix was not rerun after GUI-only changes; this report does not attribute those regression results to GUI-05 source.

## Resource observations and limits

At GUI-05 source, `InteractiveDesktop` occupies 13,720 bytes and the input IRQ queue 544 bytes. The framebuffer is 1280×720×3 = 2,764,800 bytes. The sample runtime recorded 440 processed input events, queue high-water 63, zero dropped events, 3 full-screen paints, 857 damage paints, 57 idle composition calls, and 31,419,760 pixels written. These counters are from this finite run and do not represent a power or generalized performance measurement. The GUI did not introduce an idle full-screen redraw loop.

The GUI kernel ELF is 604,600 bytes on disk; `llvm-size -A` reports 278,191 bytes in its aggregate `.text` section and 668,624 bytes in `.bss`. These are whole-kernel section totals; the current build does not isolate GUI-only executable size. The BIOS image is padded and is not a useful code-size measurement. No total OS RAM, per-app final instance size, stack headroom, or power use was measured. The measurements and raw tool output are included in `native-qemu/result.json` and the host evidence.

## Failures and corrections

Several early QEMU attempts exposed hardcoded coordinates in the verifier after window placement and resize changed geometry. The verifier now reads bounds emitted by the actual guest and derives pointer coordinates from those bounds; the resize flow also tracks the updated pointer origin. The sample screenshot sequence was adjusted to restore the Editor and leave the cursor over desktop background. Full textual verifier-console and serial logs for the failed attempts are preserved under `evidence/gui-05/failed-attempts/`; large intermediate PPM captures were excluded. The failures were test-driver assumptions, were not converted to PASS markers, and were followed by the passing full scenario at the tested source SHA above.

## Remaining limitations

- Only the 1280×720 framebuffer actually returned by the native QEMU run was validated. The image build requests a minimum framebuffer of 1024×768, but the captured guest framebuffer is 1280×720; the current verifier does not select or parameterize another mode. Higher resolutions, including 2560×1440, remain untested, and no display or memory contract was changed to pursue them.
- Focused/cold QEMU execution is evidence for the existing experimental GUI kernel path, not production desktop readiness.
- GUI-04's runtime remains an in-process experiment. The native application registry is closed and experiment-specific; no dynamic plugin or stable application ABI is implied.
- Broad M-01–M-04/S-01/Retro regressions were not repeated at GUI-05 source because the changes are confined to GUI behavior and its verifier. GUI-05's own GUI tests and same-source headless baseline passed.

**QEMU boot path:** PASS — native GUI boot and same-source headless M-01 baseline. **Independent review:** requested via the unmerged stacked PR; no branch was merged, `main` was not modified, and no GitHub Actions were run.

## GUI-05R Audit Corrections

**Status:** PASS. Corrected implementation source: `252b2da3af3c68e9a427439aa1c4bc072b663ac5` on `codex/gui-05-usability`; documentation/evidence closeout follows this tested source. The PR head is recorded in the PR and final handoff.

### Finding and correction

The defect was confirmed before changing the iterator. The new logical-output regression failed at source base `6d3157fa32a05abe47485ed8c9c854cea033da6c`: input `"abcd \n\nnext"` at width four produced `["abcd", "next"]`, dropping the intentional blank line. Raw test output and exit 101 are preserved in `evidence/gui-05r/pre-fix-regression.txt`.

Cause: the soft-wrap separator scan used `char::is_whitespace`, then trimmed and skipped every whitespace character. LF is whitespace, so a wrap at the preceding space could consume one or more hard line breaks. `WrappedLines` now tracks when the prior output segment ended in a soft wrap, selects/trims/skips only soft whitespace (excluding CR and LF), and processes a following LF or CRLF as the terminator of that continuation. Additional consecutive newlines still produce empty logical lines. The iterator remains borrowed, fixed-state and allocation-free; no app, scroll, clipping, or architecture interface changed.

The added `text_wrapping_preserves_explicit_newlines_at_soft_wrap_boundaries` test asserts output lines for exact-width text, trailing separators before LF, the reported blank-line case, CRLF, repeated/leading/trailing newlines, long words, Unicode, whitespace-only content, tab separators, widths zero and one, and exact-width word boundaries.

### Verification at corrected source

| Command / activity | Result |
|---|---|
| Pre-fix `cargo test --manifest-path gui/Cargo.toml --locked text_wrapping_preserves_explicit_newlines_at_soft_wrap_boundaries -- --nocapture` | FAIL as expected — reproduced lost blank line; exit 101 |
| Focused corrected regression | PASS — 1 test |
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | PASS |
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 64 passed |
| `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | PASS |
| `cargo +nightly-2026-11-08 check --manifest-path gui/Cargo.toml --locked --no-default-features --target x86_64-unknown-none` | PASS |
| `python -m unittest discover -s kernel/scripts -p 'test_verify_gui_qemu.py' -v` | PASS — 7 tests |
| `python -m py_compile kernel/scripts/verify_gui_qemu.py kernel/scripts/test_verify_gui_qemu.py` | PASS |
| `git diff --check` | PASS |
| Native `python kernel/scripts/verify_gui_qemu.py` | PASS — Windows/QEMU 11.1.0, 1280×720, QMP exit 0, headless expected exit 33, no timeout |

Native verification was rerun because the correction changes how the actual `TextViewport` renders a boundary case. Structured results, screenshots, command data, serial logs, QEMU stdout/stderr, console output and toolchain provenance are in `evidence/gui-05r/native-qemu/`. The new QEMU run is attributed to `252b2da3af3c68e9a427439aa1c4bc072b663ac5`; earlier GUI-05 screenshots/results remain intact and attributed to `346595f00418a4232215c422ff89e87b1bb40c4c`. The broader M-01–M-04/S-01/Retro matrix remains attributed to GUI-04D source `f7bdc9a52ff95f1fa4a6567f45169a722651ea44` and was not repeated because this change is confined to the GUI text iterator and its tests.

### PR evidence-count correction

The existing GUI-05 manifest has 39 unique entries; the verification script confirmed all referenced files exist and match their SHA-256 values. PR #24's description was updated from 37 to 39. The new GUI-05R evidence is separate under `evidence/gui-05r/` and has its own checksum manifest.
