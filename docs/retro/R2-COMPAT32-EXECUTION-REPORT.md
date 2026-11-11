# ProtoOS Retro R2 — 32-bit CPL3 Compatibility-Mode Execution Proof

**Status:** G0–G3 implementation and corrected-source hosted verification are complete. The independent-review correction is validated locally and on GitHub Actions. Independent technical review is requested on PR #13. **Not integrated into `main`.**

## Scope and authority

This is the temporary, owner-authorized R2 experiment from [`R2-COMPAT32-EXECUTION-GOAL.md`](R2-COMPAT32-EXECUTION-GOAL.md), based on goal commit `d5da0e803432d1892558d724d39e84ebb1c8ef31`. It adds no permanent 32-bit ABI, loader, syscall, service, or compatibility architecture. It does not implement DOS, Win16, Windows, PE32, Wine, virtualization, or real-mode execution.

Applicable governance includes AD-003, AD-005, AD-007, AD-009–AD-011 and the bounded scope of AD-014–AD-020. OQ-3, OQ-7, OQ-9, OQ-23, OQ-25–OQ-27 and OQ-30 remain open. No decision was changed or inferred. The experiment remains isolated from production `main` and the approved M-01–M-04 and S-01 paths.

## Implementation

The final implementation source is `147328cd47f352127a55ea7ab4ed71e6d00cabf7` (branch `codex/retro-r2-compat32`, based directly on the requested goal commit). The original implementation was introduced at `def077725242f37141cbbfadfc116fcc93f80c7e`; the final source includes the independent-review correction described below. The implementation is feature-gated; R2-specific global assembly is excluded from builds without the `r2` feature. The first implementation commit `0a0751c1f57edeeb1cdcbb396a39ef8c9c5bfdf7` exposed an M-01 regression because R2 assembly was linked unconditionally. That regression was fixed by gating R2 assembly and M-01 was rerun successfully.

R2 adds a temporary GDT compatibility code descriptor at selector `0x3b` (`DPL=3`, `L=0`, `D=1`) and uses the existing ring-3 data selector `0x1b`. `iretq` enters the 32-bit compatibility submode of IA-32e; it does not switch the kernel out of long mode. The independent NASM flat-binary fixture is 104 bytes with SHA-256 `cf31a70bbb87279e624e7f5108069fb98c186d1828df6c5f1bd65b60802698cb`.

R2 owns a private root, PDPT, PD and PT, plus one code, data and stack page: 7 page-aligned 4 KiB objects (28 KiB total). User mappings occupy a distinct PDPT[1] subtree below 4 GiB. The kernel's low identity mapping is copied unchanged as supervisor-only under PDPT[0]; the physical-offset alias and other kernel roots remain supervisor-only. Code is read-only/executable, data and stack are writable/NX, and an adjacent guard is absent. This keeps the feature-local experiment separate from ROOT_A/ROOT_B and avoids changing the general allocator or shared mapping layout.

The compatibility specimen performs real 32-bit arithmetic and memory operations and returns a 32-bit result through private `int 0x84` (vector 132). A temporary vector-14 gate captures expected protection faults. The 64-bit handler validates CPL3 selector, frame, RFLAGS, SS, stack and instruction bounds; saves result/fault state; restores the original IDT and kernel CR3; then resumes the privileged continuation without returning to the specimen. Kernel, sibling and supervisor sentinels plus CPU selector/long-mode state are checked afterward. The unchanged 64-bit CPL3 probe then runs again.

## Verification results

Pinned local environment: WSL2 Ubuntu 24.04, Linux x86-64; Rust/Cargo nightly `2026-11-08` (`rustc 1.102.0-nightly`, `cargo 1.102.0-nightly`); NASM 2.16.01; QEMU 8.2.2 (`1:8.2.2+ds-0ubuntu1.18`). QEMU used `pc-i440fx-8.2`, TCG single-thread, `qemu64`, one vCPU, 256 MiB, no network. The complete QEMU command, exit code, source SHA, fixture hash and raw serial/stdout/stderr are retained in the per-run JSON and logs under `docs/retro/evidence/r2-def077725242f37141cbbfadfc116fcc93f80c7e/`.

For a same-toolchain comparison, `size -A` on the unmodified G0 baseline kernel ELF (`787,406` summed section bytes) and the R2-positive kernel ELF (`830,858`) measured a `+8,816` byte `.text`, `+1,852` byte `.rodata` and `+31,168` byte `.bss` delta. The private R2 page/table objects account for 28 KiB of the `.bss` delta; the remaining difference includes the R2 result state and linked code/data. This is a static artifact comparison, not runtime RAM or performance evidence.

| Gate / verification | Result | Observed evidence |
|---|---|---|
| G0 exact base and baseline | **PASS** | Goal base SHA verified as `d5da0e803432d1892558d724d39e84ebb1c8ef31`; unmodified M-01 build and strict 3-boot baseline passed, each with all 12 existing CPL3 probes and debug-exit 33. Raw baseline evidence is retained under `evidence/r2-g0-baseline/`. |
| G1 genuine compatibility-mode execution | **PASS** | `r2-positive`: 3/3 cold boots; CS `0x3b`, CPL3, SS `0x1b`, 32-bit EIP/ESP, returned value `0x14599ee3`, private trap to 64-bit supervisor, post-return CPU state and integrity checks, unchanged 64-bit CPL3 continuation; QEMU exit 33. |
| G2 unauthorized read | **PASS** | `r2-fault-read`: 3/3 boots; vector 14, CPL3 CS `0x3b`, CR2 equals the supervisor-alias target, page-fault error code `5`; recovery and integrity checks pass. |
| G2 unauthorized write | **PASS** | `r2-fault-write`: 3/3 boots; vector 14, CPL3 CS `0x3b`, CR2 equals target, error code `7`; recovery and integrity checks pass. |
| G2 invalid selector | **PASS** | On final source, three hosted cold boots; before/after kernel CS/DS/ES/SS, CR0, EFER and CR3 are captured around pre-`iretq` rejection and compared. Actual post-rejection RFLAGS are recorded and checked for reserved bit 1 / IOPL=0. |
| G2 invalid entry | **PASS** | On final source, three hosted cold boots; out-of-bounds EIP is rejected before `iretq`, with the same before/after state checks as invalid-selector. |
| G2 wrong completion result | **PASS** | 3/3 boots; specimen's wrong result `0xdeadbeef` observed and rejected by the kernel validator. |
| R2 validator mutation controls | **PASS** | `python3 kernel/scripts/test_verify_r2_qemu.py`: 10/10 host-side tests passed, including malformed/forged marker evidence and invalid-mode state/marker negative controls. Fixture reproduction with NASM passed and reproduced the exact 104-byte fixture hash. |
| M-01/M-02 unchanged regression | **PASS** | Exact-source M-01: 3/3 cold boots, all 12 CPL3 probes; M-02: 3/3 source-attributed QEMU runs. Existing validator tests: 25/25 passed. |
| M-03 unchanged regression | **PASS** | Exact-source `verify_m03.py --runs-per-mode 3 --timeout 20`: 9/9 boots (standard, idle, fault). |
| M-04 unchanged regression | **PASS** | 12/12 native application boots, 6/6 rollback failure-injection boots, existing ELF64 tests 33/33, fwcfg tests 13/13 and validator controls 18/18. M-04 resource measurement completed; it is regression evidence, not an R2 performance claim. |
| S-01 G0 and FAT regressions | **PASS** | Integrated S-01 G0: 3/3 cold boots. FAT parser host tests: 8/8; no-std target check and formatting check passed; transcript mutation controls: 9/9. The full 21-case × 3-cold-boot matrix passed 63/63 on exact source SHA `def077725242f37141cbbfadfc116fcc93f80c7e`. |
| Hosted R2, milestone regressions, and documentation integrity | **PASS ON FINAL IMPLEMENTATION SOURCE** | On final source `147328cd47f352127a55ea7ab4ed71e6d00cabf7`, all six R2 modes passed three cold QEMU boots each in [run 43032046536](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046536); its raw logs and JSON artifact is [13862430177](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046536/artifacts/13862430177). The full combined S-01 plus unchanged M-01–M-04 regression passed in [run 43032046601](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046601); its raw artifact is [13863229118](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046601/artifacts/13863229118). Separate M-01, M-02, M-03 and documentation-integrity runs passed in [43032046609](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046609), [43032046551](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046551), [43032046632](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046632), and [43032046752](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046752). The standalone M-04 workflow had a transient M-03 event-order failure on attempt 1; retry [43037895525](https://github.com/GeoBot985/ProtoOS/actions/runs/43037895525) was still installing pinned tools when this report was prepared. The combined final-source S-01 regression independently passed M-04, M-03, M-02 and M-01. Earlier pre-correction failures and retries are retained as history; acceptance criteria were not weakened. |
| R2 workflow configuration | **PASS AFTER FIX** | Runs `43016725728` and `43021218205` failed before executing a job because `${{ runner.temp }}` was used in job-level `env`, where that context is unavailable. Pinned actionlint 1.7.12 reproduced the validation error; raw pre-fix and clean final lint outputs are preserved in `evidence/r2-def077725242f37141cbbfadfc116fcc93f80c7e/regressions/ci-workflow-validation/`. Commit `6e09f219386c6c7e2956a1f78d399a8b1666a3a6` moved temp-path setup into a step. The final workflow passed actionlint and hosted R2 execution. A redundant push trigger was removed in `17b6cfc3b6d9a28fea95c7c3c2ed3b2431726951`, leaving pull-request and manual triggers. |
| Independent review / integration | **REVIEW REQUESTED; NOT MERGED** | PR [#13](https://github.com/GeoBot985/ProtoOS/pull/13) targets `goal/retro-r2-compat32`. The P2 correction is included and tested on final implementation source. No changes were merged into `main`; review/acceptance remains with the project owner and independent reviewer. |

## Independent review correction

The PR review identified that invalid-selector and invalid-entry modes read `R2_SAVED_*` / `R2_RESTORED_RFLAGS` fields that are only populated by the compatibility transition. Their zero-initialized values could therefore produce a false `RESTORED|PASS`. The corrected path takes a real kernel-state snapshot before the checked rejection, captures state afterward, compares CS/DS/ES/SS, CR0, EFER and CR3, validates and prints the observed post-rejection RFLAGS, and emits `REJECTED-STATE|PASS`; it no longer emits `RESTORED|PASS` for a transition that never occurred. The validator requires each state field exactly once, checks the observed architectural invariants, and rejects a restoration marker on a rejected-entry mode. Focused local verification: 10/10 validator tests passed; both rejected-entry modes built and each passed one QEMU boot (exit 33), with captured actual state and validator acceptance. Final-source hosted CI then passed three cold boots per rejected-entry mode, as well as all six R2 modes.

The final-source R2 JSON records six modes × three runs, all passing with strict marker counts/order and exit 33. The hosted S-01 artifact from run 43032046601 records 21 cases × three runs; every case passed with debug-exit 33 on the same final implementation source. Development work initially found and corrected compile-time `static mut` access errors, a saved-EAX clobber on SS restoration, incorrect DS/ES test expectations, and unconditionally linked R2 assembly. The M-01 linker regression from commit `0a0751c1f57edeeb1cdcbb396a39ef8c9c5bfdf7` was reproduced on that exact commit and its exit-1 log is preserved under `docs/retro/evidence/r2-def077725242f37141cbbfadfc116fcc93f80c7e/regressions/implementation-failure/`. The feature-gating fix in the final implementation was rerun successfully; no acceptance checks were weakened. Hosted verification exposed intermittent unchanged M-03 timing/order failures: an earlier combined attempt failed and its retry passed; the standalone final-source M-04 workflow also had one such failure. The unchanged M-03 suite passed in the final-source combined S-01 regression. This records scheduling-sensitive test behavior rather than claiming deterministic ordering.

## Reproduction

From the repository root in the pinned Linux environment:

```bash
export RUSTUP_TOOLCHAIN=nightly-2026-11-08
export PROTOOS_M01_SOURCE_SHA="$(git rev-parse HEAD)"
export M01_CACHE_DIR="$HOME/.cache/protoos-retro/r2/m01"
export R2_EVIDENCE_DIR="$HOME/.cache/protoos-retro/r2/evidence"
python3 kernel/scripts/build_r2_fixture.py
python3 kernel/scripts/test_verify_r2_qemu.py
for mode in r2-positive r2-fault-read r2-fault-write r2-invalid-selector r2-invalid-entry r2-wrong-result; do
  python3 kernel/scripts/build.py --mode "$mode"
  python3 kernel/scripts/verify_r2_qemu.py --mode "$mode"
done
```

The S-01 and M-01–M-04 exact-source regression commands and captured outputs are included in the evidence directory. Build products and caches are kept outside tracked source.

## Limitations and next step

This is evidence from QEMU TCG only, not physical hardware or a real AMD processor. It proves one bounded 32-bit instruction stream executing at CPL3 in compatibility mode under a 64-bit kernel, with checked memory protection, traps and return. It does not establish real-mode or virtual-8086 execution, DOS behavior, any Windows execution model, a 32-bit application ABI, portability to ARM64, or performance/power properties.

**Recommendation:** request independent review of the pushed branch and its hosted artifacts. Keep the result experimental; any integration or next compatibility milestone requires a separate owner decision.
