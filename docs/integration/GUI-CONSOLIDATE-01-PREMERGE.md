# GUI-CONSOLIDATE-01 Premerge Report

**Verdict: PREPARED / AWAITING OWNER APPROVAL**
**Review date:** 2026-11-30
**Repository:** `GeoBot985/ProtoOS`
**Original `origin/main`:** `eee34b766e0f0015785f7e4ef7221185b6cafc5a`
**Staging branch:** `codex/gui-consolidate-01`
**Initial staging merge:** `4d2de8b5a00d1281e404027f8b6a717614400ef0`
**Corrected GUI-07 source branch/head:** `origin/codex/gui-07-file-explorer` / `2f158375d0c045cc9311c953ac9f4feb038b4b0c`
**Tested implementation source:** `33552fba87633949dd2f04c38fac734a3fe2b0fa`
**Refreshed source merge:** `95c8fc6d19b50a2ecec427687bd24193c457a2ae` (tree `fc124d7380a60ea95194d329f624f87291307e09`)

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
| GUI-07/07R | `2f158375d0c045cc9311c953ac9f4feb038b4b0c` | #27 open | Terminal GUI branch | GUI-CONSOLIDATE-01R corrections and focused evidence are pushed; three relevant review threads are resolved. |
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

Every GUI branch has `origin/main` as merge base and zero main-only commits. Branch-only counts relative to main: GUI foundation 117; GUI-03 148; GUI-03R consolidation 141; GUI-03R finalization 147; GUI-04A 151; GUI-04B 163; GUI-04C 180; GUI-04D 182; GUI-05 196; GUI-06 207; GUI-07 251. `git cherry` found no GUI-07 implementation patch equivalence already applied to main. Parent-only/child-only counts were respectively 0/31, 0/7, 0/1, 0/3, 0/12, 0/17, 0/2, 0/14, 0/11 and 0/38 along the displayed parent chain; no divergence was found.

The GUI-03 first-parent history includes Retro R2–R4 integration commits #13–#16, which are also ancestors of GUI-07. Retro R5–R11 branches are not ancestors of the candidate. DISP-01 and the engineer-overlay branch are also not ancestors. The R2–R4 ancestry is retained as part of the existing kernel/compatibility foundation; this consolidation does not add those isolated R5–R11 experiments.

## 3. Strategy and candidate construction

**Chosen strategy: prepared integration branch.** The ordered-PR strategy would require retargeting and merging a long open stack before an integrated baseline could be validated, and would mutate multiple PR bases. The isolated branch instead preserves all original branches, records ancestry through non-fast-forward merges, and permits review without touching main.

A worktree was created at `C:\Users\Geo\Documents\Codex\ProtoOS.worktrees\gui-consolidate-01`, based on the exact fetched main SHA. `origin/codex/gui-07-file-explorer` was merged with `--no-ff`; it completed without conflicts or manual resolution. The merge commit is `4d2de8b5a00d1281e404027f8b6a717614400ef0`, with parents `eee34b766e0f0015785f7e4ef7221185b6cafc5a` and `c72505d08a0b05906ad808d94543084e356538e1`.

The candidate was refreshed additively by merging the pushed corrected GUI-07 branch at `2f158375d0c045cc9311c953ac9f4feb038b4b0c`; no history was rewritten. The refreshed merge tree is `fc124d7380a60ea95194d329f624f87291307e09`. Comparing it with the corrected GUI-07 tree shows exactly one extra path: this staging-only premerge report. All implementation, source documentation, and source evidence files match. No conflict resolutions, dependency changes, or architecture changes were introduced. The candidate does not include the DISP-01 temporary bootloader override.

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

The focused run used pinned Rust nightly `1.102.0-nightly` / LLVM `23.1.5`, QEMU `11.1.0`, and an external 8 MiB FAT16 guest-data fixture. BIOS image SHA-256: `065eb505dd5bfdc5f7ef5ac7876acadc7427782210f32d19bfe196a3a7dd437e`; kernel ELF SHA-256: `8eaaba70844828c6c60a5078f761ea63e7a968b2bb3fba1a0aade14e0dde5292`; FAT16 fixture SHA-256: `ff3600cc288327fd81b7e50863fac36159fdfed9f0108691cd7cbc0658003b3e`. The verifier terminated the interactive guest after assertions, so QEMU process exit 1 is recorded as harness termination rather than guest shutdown status. Evidence files include the exact QEMU command, source SHA, serial output, screenshots, build/fixture provenance, and 39-entry SHA-256 manifest.

## 6. Main change, exclusions, rollback, and next gate

The candidate is based on `origin/main` at `eee34b766e0f0015785f7e4ef7221185b6cafc5a`. If approved, integration would add the GUI-03 through corrected GUI-07R history and this report; it excludes DISP-01 and R5–R11. `main` remains at its original SHA and has not been modified.

Before any eventual integration, fetch `main`, reconfirm the approved base and candidate provenance, and obtain owner approval for the exact operation. If fast-forwarded, rollback must use a revert commit rather than rewriting published history.

**Current disposition:** corrected GUI-07 source is pushed; the three relevant PR #27 threads are resolved; focused host checks and the native GUI scenario pass; and the refreshed staging tree matches corrected GUI-07 source except for this staging-only report. The candidate is **prepared and awaiting explicit owner approval**. No architecture decisions changed. `main` remains untouched, GitHub Actions were not run, and GUI-08 has not begun.

