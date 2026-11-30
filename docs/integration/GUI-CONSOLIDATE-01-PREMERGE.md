# GUI-CONSOLIDATE-01 Premerge Report

**Verdict: PASS — GUI-CONSOLIDATE-01G Counter diagnosis and consolidated native acceptance passed; ready for owner integration approval**
**Review date:** 2026-11-30
**Repository:** `GeoBot985/ProtoOS`
**Original `origin/main`:** `eee34b766e0f0015785f7e4ef7221185b6cafc5a`
**Staging branch:** `codex/gui-consolidate-01`
**Initial staging merge:** `4d2de8b5a00d1281e404027f8b6a717614400ef0`
**Corrected GUI-07 source branch/head:** `origin/codex/gui-07-file-explorer` / `afe8b0b0e4544f64b82e9b9e14685bfbe67f596d`
**Tested implementation source:** `14accd5db034bf470b9b2e3e232239f750ac4461`
**Refreshed source merge:** `97f02386e27e96c20d0889eeef7bbb45c0ed612a` (tree `727618cf492505ea23462cb8844433f7853ca556`)

This is a source consolidation candidate only. `main` has not been changed. GitHub Actions were not run. The candidate is prepared for the owner's explicit integration decision.

## 1. Branch and pull-request inventory

All branch refs below were fetched from `origin`; GUI PR state was checked with the connected GitHub repository integration on 2026-11-30.

| Milestone | Branch head | PR | Relationship / status | Prior acceptance / integration note |
|---|---|---:|---|---|
| GUI foundation | `3f19e4289994c26b810726d580aab0b6299be7a9` | — | Ancestor of GUI-03 | Present in the GUI stack. |
| GUI-03 interactive | `3202f593de7e75c926844bb9a925182b668bda8e` | #18 merged into this branch | Ancestor of GUI-04A | PR #18 did not merge to `main`; its merge commit is in this stack. |
| GUI-03R consolidation | `d8cc204746adb4ba1a5738a61264430d45c52b14` | #18 history | Ancestor of GUI-03 | Preserved through the GUI-03 history. |
| GUI-03R finalization | `7f758523d95052cacc826c9b21909e087218f12b` | #18 merged | Ancestor of GUI-03 | PR #18 merged into GUI-03. |
| GUI-04A | `c4484ad5c5258808b76ac42df808de5ae072c071` | #19 open | Ancestor of GUI-04B | Accepted on its stacked branch. |
| GUI-04B | `9c14ab7bdf5674176bba4c723fa817f5e1056097` | #21 open | Ancestor of GUI-04C | Accepted on its stacked branch. |
| GUI-04C | `851b2af0659773180063bf92dc323915c2a737b6` | #22 open | Ancestor of GUI-04D | Accepted on its stacked branch. |
| GUI-04D | `b2bb56ebfbaeec4a6e7761701ba45cbcf77d1883` | #23 open | Ancestor of GUI-05 | Acceptance report records native testing. |
| GUI-05/05R | `15025350a1c80982a52b75b290ccc646d7481d80` | #24 open | Ancestor of GUI-06 | Accepted source and report retained. |
| GUI-06/06R | `d66a1baf33496cff6d0af83b9a55b96b6b8c0ba7` | #25 open | Ancestor of GUI-07 | Accepted source and report retained. |
| GUI-07/07R | `afe8b0b0e4544f64b82e9b9e14685bfbe67f596d` | #27 open | Terminal GUI branch | GUI-CONSOLIDATE-01R corrections and focused evidence are pushed; three relevant review threads are resolved. |
| DISP-01 | `27aabdb30742e36751e823f14d9d0439239bf7a2` (remote ref) | #26 open | Excluded | No ancestor relationship to GUI-07 candidate. Temporary VESA ceiling override is not in candidate tree. |
| Engineer-overlay roadmap | `docs/future-dbg01-engineer-overlay` | #20 open | Excluded | No ancestor relationship to GUI-07 candidate. |

PR #19, #21–#27 (except #18) remain open and unmerged; #18 is merged only into `codex/gui-03-interactive`. No PR in the GUI stack is represented as already integrated into `main`.

## 2. Git ancestry and dependency graph

The parent chain is linear and each parent head is an ancestor of its child; each parent/child merge base equals the stated parent head:

```text
eee34b7 origin/main
  └─ GUI foundation 3f19e42
      └─ GUI-03 3202f59 (contains PR #18 merge)
          └─ GUI-04A c4484ad
              └─ GUI-04B 9c14ab7
                  └─ GUI-04C 851b2af
                      └─ GUI-04D b2bb56e
                          └─ GUI-05 1502535
                              └─ GUI-06 d66a1ba
                                  └─ GUI-07/07R 2f15837
```

Every GUI branch has `origin/main` as merge base and zero main-only commits. Branch-only counts relative to main: GUI foundation 117; GUI-03 148; GUI-03R consolidation 141; GUI-03R finalization 147; GUI-04A 151; GUI-04B 163; GUI-04C 180; GUI-04D 182; GUI-05 196; GUI-06 207; GUI-07 252. `git cherry` found no GUI-07 implementation patch equivalence already applied to main. Parent-only/child-only counts were respectively 0/31, 0/7, 0/1, 0/3, 0/12, 0/17, 0/2, 0/14, 0/11 and 0/38 along the displayed parent chain; no divergence was found.

The GUI-03 first-parent history includes Retro R2–R4 integration commits #13–#16, which are also ancestors of GUI-07. Retro R5–R11 branches are not ancestors of the candidate. DISP-01 and the engineer-overlay branch are also not ancestors. The R2–R4 ancestry is retained as part of the existing kernel/compatibility foundation; this consolidation does not add those isolated R5–R11 experiments.

## 3. Strategy and candidate construction

**Chosen strategy: prepared integration branch.** The ordered-PR strategy would require retargeting and merging a long open stack before an integrated baseline could be validated, and would mutate multiple PR bases. The isolated branch instead preserves all original branches, records ancestry through non-fast-forward merges, and permits review without touching main.

A worktree was created at `C:\Users\Geo\Documents\Codex\ProtoOS.worktrees\gui-consolidate-01`, based on the exact fetched main SHA. `origin/codex/gui-07-file-explorer` was merged with `--no-ff`; it completed without conflicts or manual resolution. The merge commit is `4d2de8b5a00d1281e404027f8b6a717614400ef0`, with parents `eee34b766e0f0015785f7e4ef7221185b6cafc5a` and `c72505d08a0b05906ad808d94543084e356538e1`.

The candidate was refreshed additively by merging the pushed corrected GUI-07 branch at `afe8b0b0e4544f64b82e9b9e14685bfbe67f596d`; no history was rewritten. The refreshed merge tree is `727618cf492505ea23462cb8844433f7853ca556`. Comparing it with the corrected GUI-07 tree shows exactly one extra path: this staging-only premerge report. All implementation, source documentation, and source evidence files match. No conflict resolutions, dependency changes, or architecture changes were introduced. The candidate does not include the DISP-01 temporary bootloader override.

## 4. Correction and review closure

The three relevant PR #27 inline findings are resolved after source corrections and focused evidence were pushed:

1. **P2 — duplicate content inset:** `Explorer::render` and `DocumentViewer::render` use the client rectangle supplied by the compositor directly. Hit testing continues to use full window bounds, so rendered content is inset once and visible row/toolbar coordinates align. Tests cover first and second visible rows and both Blue and Classic themes.
2. **P2 — child navigation page:** `FsAction::Navigate` resets `request.page` to zero. Tests and the native scenario cover a parent on page two, multi-page child navigation, return to the parent, and a three-entry child.
3. **P2 — incomplete UTF-8 at physical EOF:** the existing reader rejects the incomplete scalar at physical EOF. A focused cross-chunk UTF-8 test and the native scenario demonstrate the boundary behavior and controlled `UNSUPPORTED_NAME_ENCODING` viewer error.

Two verifier marker-offset defects were harness-only and were corrected without changing guest acceptance conditions. The final successful run is attributed to implementation source `33552fba87633949dd2f04c38fac734a3fe2b0fa`. Raw final serial output and screenshots are in `docs/gui/evidence/gui-consolidate-01r/`; attempt 01's raw serial log is preserved. Attempt 02's captured serial log is empty and is identified as such in the evidence README.

## 5. Focused verification

Checks ran on native Windows. GitHub Actions and the broad regression matrices were not run.

| Check | Command | Result |
|---|---|---|
| GUI library tests | `cargo test --manifest-path gui/Cargo.toml --locked --lib` | **PASS** — 99 passed, 0 failed. |
| GUI no-default host check | `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | **PASS**. |
| GUI verifier tests | `python -m unittest discover -s kernel/scripts -p 'test_verify_gui*.py' -v` | **PASS** — 20 tests. |
| GUI-07 verifier tests | `python -m unittest discover -s kernel/scripts -p 'test_verify_gui07*.py' -v` | **PASS** — 12 tests. |
| Python syntax | `python -m py_compile kernel/scripts/generate_gui07_fixture.py kernel/scripts/verify_gui_consolidate_01r.py` | **PASS**. |
| GUI Rust formatting | `cargo +nightly-2026-11-08 fmt --manifest-path gui/Cargo.toml -- --check` | **PASS**. |
| Focused filesystem formatting | `rustup run nightly-2026-11-08 rustfmt --check --edition 2024 kernel/core/src/arch/x86_64/s01_fs.rs` | **PASS**. |
| Corrective patch whitespace | `git diff --check` | **PASS** for corrective source changes; raw historical evidence was preserved verbatim. |
| Native GUI scenario | `python kernel/scripts/verify_gui_consolidate_01r.py` | **PASS** — one QEMU scenario, seven guest assertions. Raw evidence and hashes are committed. |
| Full S-01, M-01–M-04, Retro, DISP-01 matrices | Not run | **NOT RUN** — outside this bounded correction scope. |
| GitHub Actions | Not run | **NOT RUN** — no hosted workflows were triggered. |

The focused run used pinned Rust nightly `1.102.0-nightly` / LLVM `23.1.5`, QEMU `11.1.0`, and an external 8 MiB FAT16 guest-data fixture. BIOS image SHA-256: `065eb505dd5bfdc5f7ef5ac7876acadc7427782210f32d19bfe196a3a7dd437e`; kernel ELF SHA-256: `8eaaba70844828c6c60a5078f761ea63e7a968b2bb3fba1a0aade14e0dde5292`; FAT16 fixture SHA-256: `ff3600cc288327fd81b7e50863fac36159fdfed9f0108691cd7cbc0658003b3e`. The verifier terminated the interactive guest after assertions, so QEMU process exit 1 is recorded as harness termination rather than guest shutdown status. Evidence files include the exact QEMU command, source SHA, serial output, screenshots, build/fixture provenance, and 40-entry SHA-256 manifest.

## 6. Main change, exclusions, rollback, and next gate

The candidate is based on `origin/main` at `eee34b766e0f0015785f7e4ef7221185b6cafc5a`. If approved, integration would add the GUI-03 through corrected GUI-07R history and this report; it excludes DISP-01 and R5–R11. `main` remains at its original SHA and has not been modified.

Before any eventual integration, fetch `main`, reconfirm the approved base and candidate provenance, and obtain owner approval for the exact operation. If fast-forwarded, rollback must use a revert commit rather than rewriting published history.

**Historical disposition at initial report publication:** the corrected GUI-07 source was pushed, the three relevant PR #27 threads were resolved, and the refreshed candidate was prepared for owner review. GUI-CONSOLIDATE-01F's initial attempt is retained in Section 7; its failure was resolved by the GUI-CONSOLIDATE-01G harness corrections in Section 8.

## 7. GUI-CONSOLIDATE-01F correction and initial failed acceptance attempt (historical; superseded by Section 8)

The initial staging candidate `2868ac7c10b2261bf1b1cd84274352130906049e` had a duplicate M-01 boot success marker: GUI's feature-specific block emitted `M01|BOOT|SERIAL_OK` and `M01|BOOT|PASS`, then the generic success block emitted both again. The correction adds `feature = "gui"` to the generic block's `not(any(...))` exclusions. GUI-specific reporting and all non-GUI configurations retain their existing reporting. `verify_gui_qemu.py` now requires exactly one of both M-01 success markers and the existing framebuffer, desktop-ready and input-ready markers. A host regression rejects missing and duplicate boot markers.

Correction commit and tested source: `2732cb56d6a1a4d8ca30f52b4658d5cc99586e9a`, pushed to `codex/gui-consolidate-01`. Changed source paths: `kernel/core/src/main.rs`, `kernel/scripts/verify_gui_qemu.py`, `kernel/scripts/test_verify_gui_qemu.py`.

Focused verifier tests passed (9/9); Python syntax, edited-file Rust formatting (`rustfmt --check --config skip_children=true`), and `git diff --check` passed. Recursive rustfmt on `main.rs` also traversed unrelated existing R10/R11 modules and reported pre-existing formatting differences; no unrelated files were changed.

On native Windows with QEMU 11.1.0, the baseline M-01 smoke completed and passed its existing validator. The GUI image built from the exact tested source and booted to desktop-ready. Its serial log reports exactly one each of `M01|BOOT|PASS`, `M01|BOOT|SERIAL_OK`, `GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS` and `GUI|DESKTOP|READY|PASS`. QMP interaction moved Settings, changed the theme, opened Start and launched Counter window `0x100`.

**The initial GUI-CONSOLIDATE-01F consolidated attempt did not pass.** The scripted Counter-button click did not produce the expected value-1 serial marker within 35 seconds, so the verifier terminated QEMU during cleanup (the GUI run's natural exit status was not observed). This paragraph describes only that historical attempt; Section 8 records the resolved harness cause and successful final acceptance. No guest Counter behavior change was needed.

Raw serial logs, stdout/stderr, build provenance, QEMU screenshots, checksums and the complete orchestrator log are committed under `docs/integration/evidence/gui-consolidate-01f-attempt-2732cb5/`. QEMU command details, the dynamic (unpersisted) QMP port limitation, image/kernel/log hashes and actual results are recorded in that directory's `ATTEMPT.md`; the initial failed duplicate-marker attempt remains preserved locally under `%LOCALAPPDATA%\\ProtoOS\\gui-consolidate-01-final\\`.

The test used `pc-i440fx-8.2`, TCG single-thread, `qemu64`, one vCPU and 256 MiB configured guest RAM. Guest memory high-water/resource measurements were not captured because the acceptance verifier stopped at Counter activation. GitHub Actions were not run. `main` remains at `eee34b766e0f0015785f7e4ef7221185b6cafc5a`; no merge was performed and GUI-08 has not begun.

**Historical disposition:** this candidate was blocked at the end of the 01F attempt. That status is superseded by Section 8.

## 8. GUI-CONSOLIDATE-01G diagnosis, correction and final acceptance

**Final tested source SHA:** `14accd5db034bf470b9b2e3e232239f750ac4461` (`codex/gui-consolidate-01`). The final implementation/test source was pushed before this documentation update. Since the GUI-CONSOLIDATE-01F correction baseline, the 01G source changes are limited to the host-side Python verification scripts; no kernel or GUI guest implementation was changed for this diagnosis. The report/evidence update is documentation-only. `origin/main` remains `eee34b766e0f0015785f7e4ef7221185b6cafc5a`; no GitHub Actions were run.

### Diagnosis

**Classification: Harness coordinate defect.** The Counter application received valid pointer input and incremented correctly. The original verifier used a seven-entry menu height although the guest has eight built-in entries. Its computed Counter-row click landed on actual row 6 (`Notes Viewer`) rather than row 5 (`Counter`); the generic `APP|OPENED|0x100` marker did not identify which application occupied that first window. The subsequent pointer events were handled, but of course produced no Counter value marker. The verifier now derives the row from the actual eight-item menu and derives the Increment rectangle from the serial-reported window bounds and selected theme. A standalone native QMP run on the final source proves two genuine left-button clicks produced values exactly `[1, 2]`, with no duplicate activation.

The later full-run failures were further bounded verifier defects, each established from its raw serial transcript:

1. After switching away, the editor received `InputReset`; a taskbar restore did not restore the editor's internal text-field focus. The test now clicks the actual editor field via QMP before typing.
2. A fixed taskbar slot intended for Editor 2 selected Welcome (`WINDOW|FOCUSED|0000000000000001`). The test now uses each window's serial-reported bounds to click its title bar and field, and checks the expected focus marker.
3. The final GUI sample referenced an undefined stale `demo_menu_top`; it now uses the existing layout-derived `start_menu_item_center` helper.
4. The second independent document viewer sent five Down presses from an initial no-selection state, which selected the `PAGINATION` directory. The fixture root contains five directories followed by `README.TXT`; the first Down selects row zero, so six Down presses select the intended sixth entry. The existing document-open, independent-window, and content-hash assertions remain unchanged.

These corrections change only test navigation/focus, not acceptance thresholds or guest behavior. Failed attempts and their raw serial/orchestrator logs are retained under `docs/integration/evidence/gui-consolidate-01g/failed-attempts/`.

### Focused Counter QMP result

The focused command was run from `kernel/scripts` as `py verify_gui_counter_qmp.py --evidence <evidence-directory>` with `PROTOOS_NATIVE_WINDOWS=1` and the build cache set outside the repository. It used the final source SHA and a GUI BIOS image whose SHA-256 is `9f802d13166a33501d305277e7d69772ec7f09e83928f5acf23228f2d710f0ae` (3,638,272 bytes); kernel ELF SHA-256 is `46871074402afd06735bc1c13b62992bc3bec36e1cfcd52aec24fca1334a6476`. QEMU was `11.1.0 (v11.1.0-12130-ge470268ff4)`, `pc-i440fx-8.2`, TCG single-thread, `qemu64`, one vCPU, 256 MiB, no network, snapshot mode.

The PS/2 pointer began at `(640,360)`, clicked Start at `(54,700)`, selected the Counter menu row at `(54,596)`, and clicked the center of the actual Blue-theme Increment rectangle twice. Serial-reported Counter window bounds were `(16,384,380,280)`; Increment bounds were `(118,582,52,30)`; both click centers were `(144,597)`. Raw serial output reports one value-1 marker followed by one value-2 marker. QEMU exited `0` after QMP `quit`. The serial SHA-256 is `e112d4cefa60168663336f34600198395692e1492ed8746d53faeb0d7485dd5c`. Screenshot SHA-256 values: `counter-open.png` `d332f42f1afc5dd2c52df4654d17ef069a57d1f786a72ee39a716f42433f54c2`; `counter-value-1.png` `ac7bfe322902610ba03fd3adc9f1f7477c7b71a70633348fc056ab222f361f2f`; `counter-value-2.png` `78c88f792669d75292bf0099b66a931335eb94b7a9ccba781185cb7004e1c8c0`.

### Consolidated native acceptance

The final acceptance was run on the same source SHA and returned exit code `0`. QEMU version and machine settings matched the focused Counter run. Results are recorded in `docs/integration/evidence/gui-consolidate-01g/aggregate.json`, with raw logs, commands, structured per-verifier results, screenshots and `SHA256SUMS.txt` alongside it.

| Verification | Result | Evidence |
|---|---|---|
| Baseline M-01 boot/isolation | **PASS** — validator accepted exact boot markers, CPL3 private-memory isolation, fault provenance, continuation and all cases. QEMU's expected debug-exit status was 33; no timeout. | `full-desktop/headless.serial.log`, `full-desktop/result.json` |
| Full GUI desktop and application scenario | **PASS** — exact single boot/framebuffer/desktop markers; 472 input events, zero drops; windows, drag, minimize/restore/close, Counter, Calculator (`5 + 7 = 12`), two independent Editors, Calculator focus isolation, Notes navigation/scroll/resize/theme/instances, modal/context menus, desktop shortcuts, and normal final desktop. GUI QMP quit status 0; no timeout. | `full-desktop/gui.serial.log`, `full-desktop/result.json`, 22 screenshots |
| Counter standalone | **PASS** — real QMP values exactly `[1,2]`; no duplicate activation. | `counter-focused/` |
| GUI-07R Scenario A | **PASS** — single click remains selection, late second click does not open, timed double-click opens once, Enter opens once. | `gui07r/scenario-a-double-click/serial.log`, `gui07r/result.json`, screenshots |
| GUI-07R Scenario B | **PASS** — FAT16 large document streamed across three chunks, forward/backward and forward again; source SHA-256 checks matched guest chunk hashes. A second Explorer opened `README.TXT` in a separate viewer without closing the large viewer. | `gui07r/scenario-b-bidirectional-streaming/serial.log`, `gui07r/result.json`, screenshots |
| GUI-CONSOLIDATE-01R pagination/EOF | **PASS** — parent and child pagination, nested navigation, page reset and controlled incomplete-UTF-8-at-EOF error. | `correction/result.json`, `correction/serial.log`, `gui07r/pagination-rendering-and-utf8-eof/` screenshots |

The GUI image was 3,638,272 bytes (SHA-256 above); the baseline image was 2,589,696 bytes (SHA-256 `d3703201e533299b8cb46a6e24fd5de4e13c35883ac2bfefb33d3ee45195dcab`). The external FAT16 fixture was 8 MiB (SHA-256 `8438de9c4b44e95ef81025ad9649a8dbe3b513ae7aeee8f687045ed42ef3814c`). The full GUI result records the final framebuffer at 1280×720, 3 bytes per pixel, 34,248,656 pixels written, 102,880 bytes desktop state, 544 bytes IRQ queue, input queue high-water 66, and zero dropped input events. Configured guest RAM was 256 MiB. No power/energy measurement was performed. Generated disk images, payloads, PPM intermediates and build caches are excluded from the committed evidence package; their hashes and fixture provenance are recorded in result files.

Focused checks on the changed scripts passed: `py -m py_compile kernel/scripts/verify_gui_qemu.py kernel/scripts/verify_gui07r_qemu.py`; `py -m unittest test_verify_gui_qemu` (11 passed); `py -m unittest test_verify_gui07r` (7 passed); and `git diff --check`. The GUI library test run passed 100 tests, 0 failed. No full historical M-01–M-04, S-01, Retro or DISP-01 matrices were repeated. GitHub Actions were not run.

**Disposition:** GUI-CONSOLIDATE-01G acceptance passes and the staging candidate is ready for the owner's explicit integration decision. No merge was performed, `main` was not modified, PR #26 and unrelated Retro branches were not changed, and GUI-08 was not started.
