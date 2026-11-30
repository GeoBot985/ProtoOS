# GUI-CONSOLIDATE-01 Premerge Report

**Verdict: PREPARED / BLOCKED ON TWO OPEN GUI-07 CORRECTIONS**  
**Review date:** 2026-11-30  
**Repository:** `GeoBot985/ProtoOS`  
**Original `origin/main`:** `eee34b766e0f0015785f7e4ef7221185b6cafc5a`  
**Staging branch:** `codex/gui-consolidate-01`  
**Staging merge commit:** `4d2de8b5a00d1281e404027f8b6a717614400ef0`  
**Staging merge tree:** `d0d1f18dba494c82677ad7d251d00ef8c51db75e`  
**GUI-07R source branch/head:** `origin/codex/gui-07-file-explorer` / `c72505d08a0b05906ad808d94543084e356538e1`  
**GUI-07R accepted implementation source:** `76c414963419c5fb12ddbe69c268ca69570775ed`

This is a source consolidation candidate only. `main` has not been changed. GitHub Actions were not run. The candidate is not ready for an owner-approved integration while the two active correctness findings below remain unresolved.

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
| GUI-07/07R | `c72505d08a0b05906ad808d94543084e356538e1` | #27 open | Terminal GUI branch | Two active source correctness findings remain, detailed below. |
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
                                  └─ GUI-07/07R c72505d
```

Every GUI branch has `origin/main` as merge base and zero main-only commits. Branch-only counts relative to main: GUI foundation 117; GUI-03 148; GUI-03R consolidation 141; GUI-03R finalization 147; GUI-04A 151; GUI-04B 163; GUI-04C 180; GUI-04D 182; GUI-05 196; GUI-06 207; GUI-07 245. `git cherry` found no GUI-07 implementation patch equivalence already applied to main. Parent-only/child-only counts were respectively 0/31, 0/7, 0/1, 0/3, 0/12, 0/17, 0/2, 0/14, 0/11 and 0/38 along the displayed parent chain; no divergence was found.

The GUI-03 first-parent history includes Retro R2–R4 integration commits #13–#16, which are also ancestors of GUI-07. Retro R5–R11 branches are not ancestors of the candidate. DISP-01 and the engineer-overlay branch are also not ancestors. The R2–R4 ancestry is retained as part of the existing kernel/compatibility foundation; this consolidation does not add those isolated R5–R11 experiments.

## 3. Strategy and candidate construction

**Chosen strategy: prepared integration branch.** The ordered-PR strategy would require retargeting and merging a long open stack before a single integrated baseline could be validated, and would mutate multiple PR bases. The isolated branch instead preserves all original branches, records ancestry in a single non-fast-forward merge, and permits review without touching main.

A worktree was created at `C:\Users\Geo\Documents\Codex\ProtoOS.worktrees\gui-consolidate-01`, based on the exact fetched main SHA. `origin/codex/gui-07-file-explorer` was merged with `--no-ff`; it completed without conflicts or manual resolution. The merge commit is `4d2de8b5a00d1281e404027f8b6a717614400ef0`, with parents `eee34b766e0f0015785f7e4ef7221185b6cafc5a` and `c72505d08a0b05906ad808d94543084e356538e1`.

The candidate tree SHA `d0d1f18dba494c82677ad7d251d00ef8c51db75e` exactly matches the accepted GUI-07R branch tree. No conflict resolutions, source edits, dependency changes, or architecture changes were made. The terminal GUI-07R corrections and existing no-GUI build modes are present in the identical tree. The S-01 FAT code remains the accepted read-only implementation. The candidate does not include the DISP-01 temporary bootloader override.

## 4. Source review findings that block integration readiness

Review threads on PR #27 were checked against current candidate source. These findings are not merge conflicts, but two are still observable defects and must be corrected on the GUI-07 branch and independently reviewed before consolidation approval:

1. **Active P2 — duplicate content inset.** `desktop::draw_managed_window` supplies the content rectangle to `runtime.render_content`, while both `FileExplorer::render` and `DocumentViewer::render` apply `content_bounds` again. This shifts content a second time relative to hit testing. Relevant locations: `kernel/core/src/arch/x86_64/desktop.rs` (`draw_managed_window`) and `gui/src/file_explorer.rs` (both render implementations; `content_bounds`).
2. **Active P2 — child navigation keeps the parent page.** In `ExplorerApplication::request`, `FsAction::Navigate` updates the path but does not reset `request.page`; only `FsAction::Parent` resets it. Opening a child from a later parent page can request an out-of-range or skipped child page. Relevant location: `gui/src/file_explorer.rs` around request construction and the `FsAction::Parent` branch.
3. **UTF-8 incomplete scalar at physical EOF — code appears corrected.** `gui_read_file_chunk` now defers an incomplete trailing scalar only when `offset + read < file_len`; incomplete data at EOF returns `UnsupportedNameEncoding`. The associated GitHub thread remains marked unresolved, so reviewer should confirm and resolve it after correction review. No new test was run specifically for this finding during consolidation.

These defects predate the consolidation merge and are present identically in the accepted source tree. They are recorded as unresolved correctness findings, not silently changed here. The correct next step is a bounded GUI-07 correction/re-review, followed by refreshing this candidate from the newly accepted GUI-07 head.

## 5. Staging host verification

All commands ran locally on native Windows; no GitHub Actions or consolidated QEMU run was started.

| Check | Command | Result |
|---|---|---|
| GUI library tests | `cargo test --manifest-path gui/Cargo.toml --locked --lib -q` | **PASS** — 95 passed. |
| GUI no-default host check | `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | **PASS**. |
| GUI verifier tests | `python -m unittest discover -s kernel/scripts -p 'test_verify_gui*.py' -v` | **PASS** — 20 tests. |
| S-01 validator tests | `python -m unittest discover -s kernel/scripts -p 'test_verify_s01_qemu.py' -v` | **PASS** — 9 tests. |
| FAT host suite | With `S01_FIXTURE_DIR` and `S01_FAT_TOOLS` set to the existing external fixture/tool cache: `cargo test --manifest-path fat/Cargo.toml --locked` | **PASS** — 8 tests; fixture generation produced 3 positive fixtures and 18 negative cases outside the tracked tree. |
| FAT no-std target | `cargo check --manifest-path fat/Cargo.toml --locked --target x86_64-unknown-none` | **PASS**. |
| Baseline image build | `python kernel/scripts/build.py --mode baseline` with pinned `nightly-2026-11-08` and isolated cache | **PASS** — BIOS image SHA-256 `d3703201e533299b8cb46a6e24fd5de4e13c35883ac2bfefb33d3ee45195dcab`; kernel ELF SHA-256 `2be5bfd94a2bb25fb9f0bc60bf4500c06650a646192201126d8686163cb5bb12`. |
| GUI image build | `python kernel/scripts/build.py --mode gui` with same pinned toolchain and external S-01 RAM disk | **PASS** — BIOS image SHA-256 `80631be58d0335d083b799cef7e4c664744181aad89b9501a03c1068a7efec76`; kernel ELF SHA-256 `69ac5e04a74b10bb7403d9850f33c84b7b5e7072bbc552a9fe7bf5f67932bba0`. |
| GUI Rust formatting | `cargo fmt --manifest-path gui/Cargo.toml -- --check` | **FAIL** — reports formatting differences in `gui/src/runtime.rs` (test imports, function layout, assertion layout). No files were formatted because check mode was used. These differences are already in accepted GUI-07 source. |
| Kernel Rust formatting | `cargo fmt --manifest-path kernel/core/Cargo.toml -- --check` | **NOT TESTED** — workspace metadata parsing fails because `kernel/image/Cargo.toml` uses artifact dependencies requiring `-Z bindeps`; a stable cargo-fmt metadata invocation cannot load this workspace. |
| `git diff --check` | `git diff --check origin/main...HEAD` | **WARNINGS** — reports existing Markdown hard-break trailing spaces and raw Windows CRLF evidence lines across the historical stack, plus blank-at-EOF notices in `kernel/scripts/build_r4_specimen.py` and `pe32/Cargo.toml`. Candidate source is tree-identical to the accepted GUI-07 branch; no whitespace cleanup was applied to raw evidence or unrelated files. Full check output was not committed. |
| Integrated native QEMU scenario | Not run | **NOT TESTED** — per pre-approval staging scope; must run after authorized integration. |
| GitHub Actions | Not run | **NOT RUN** — per standing owner instruction. |

Build logs are outside the repository under `%LOCALAPPDATA%\ProtoOS\gui-consolidate-01\logs\` (`baseline-build.log`, `gui-build.log`). Generated fixtures and build cache are also outside the tracked source tree. No full M-01–M-04 or S-01 QEMU matrices were repeated. Existing historical evidence remains attributed to its original source SHAs.

## 6. Main change, exclusions, rollback, and next gate

If the GUI-07 correctness findings are repaired and accepted, the prepared strategy would fast-forward `main` from `eee34b766e0f0015785f7e4ef7221185b6cafc5a` to the reviewed staging candidate based on that exact commit. That would add the complete GUI-03 through GUI-07R history and this integration report; it would not add DISP-01 or R5–R11. No `main` change has been made and none is authorized by this report.

Before the eventual integration, fetch main and compare its current head to the approved base, confirm candidate provenance and source equality again, and obtain owner approval for the exact integration operation. If main is fast-forwarded, rollback must use a revert commit (preserve published history), not a force-push. Until then the isolated staging branch can be abandoned without changing main.

**Current disposition:** candidate built and host-validated, but **not recommended for integration approval** until the two active GUI-07 P2 findings are corrected/reviewed and the formatting issues are resolved or explicitly accepted with source-attributed evidence. No architectural decision was changed; no architecture approval is requested or implied.

