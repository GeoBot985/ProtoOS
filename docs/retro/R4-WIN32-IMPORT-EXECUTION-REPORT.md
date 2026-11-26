# ProtoOS Retro R4 — Win32 Import and Call Execution Report

**Status: IN PROGRESS — NOT ACCEPTED**  
**Branch:** `codex/retro-r4-win32-imports`  
**Review PR:** [#16](https://github.com/GeoBot985/ProtoOS/pull/16), draft, targeting `goal/retro-r2-compat32`  
**Authorized base:** `20ed4b7b0daba9fb9cb4ea7210a332edcf0a8a20`  
**Head whose final workflow was blocked:** `17310fe5296af70c34afdc2ed0e5a9a54fc87c28`

This report records partial evidence and the remaining external blocker. R4 has not passed its final hosted matrix. No R5 work is authorized or included.

## Scope and architecture

R4 is a disposable PE32 experiment for exactly `KERNEL32.DLL!GetTickCount` and `KERNEL32.DLL!ExitProcess`. The separate `parse_r4()` path preserves the strict R3 import policy. A private user RX thunk page implements the deterministic tick result and exits through the existing private completion trap. The experiment adds no general DLL loader, permanent Win32 ABI, general syscall, or service-return path.

The implementation stayed within the owner-issued R4 specification and respected AD-003, AD-005 through AD-009, and AD-011, together with the existing R2/R3 boundaries. No charter, architecture decision, open question, or permanent contract was changed. `main` is untouched. QEMU evidence below is hosted experimental evidence; it does not demonstrate a general Windows compatibility layer or any power/performance improvement.

## Source revisions and hosted runs

The pinned workflow is `.github/workflows/retro-r4-win32-imports.yml`, using Ubuntu 24.04, Rust `nightly-2026-11-08`, QEMU 8.2.2, NASM 2.16.01, and Clang/LLD/LLVM 18.1.3. Its full command is:

```text
python3 kernel/scripts/verify_r4_qemu.py --suite all --runs-per-mode 3 --timeout 30 --evidence-dir "$R4_CACHE_DIR/evidence/r4-qemu"
```

| Run / source | Result | Meaning |
|---|---|---|
| [R4 run 45879933052](https://github.com/GeoBot985/ProtoOS/actions/runs/45879933052), PR head `b0f1426bc98166634b8f45c20fd60432b2dd52ec`, checked source SHA `253c49a5f73c292d3a6be81426409fbd2efe44f1` | **Failure at first rollback validation** | P01–P03, wrong-result, invalid-origin, supervisor-read, and unsupported-DLL each completed 3/3 QEMU runs. Rollback-acquisition boot 1 executed, but the then-current validator expected cleanup markers in the wrong order and rejected the otherwise clean transcript. The workflow stopped before remaining rollback cases and its embedded final R2/R3/M/S regression stages. |
| [R2, R3, M-01, M-02, M-03, M-04, and documentation checks at PR head b0f1426](https://github.com/GeoBot985/ProtoOS/actions) | **PASS** | Independent workflows passed at that earlier PR head: R2 `45879933114`; R3 `45879933254`; M-01 `45879933186`; M-02 `45879933355`; M-03 `45879933078`; M-04 `45879933213`; documentation integrity `45879933038`. These are not final-head runs. |
| [S-01 regression run 45879933097](https://github.com/GeoBot985/ProtoOS/actions/runs/45879933097) | **IN PROGRESS at report time** | It had passed its G0 gate, host/parser tests, and validator controls; FAT QEMU matrix was still running. |
| [Latest R4 run 45880489108](https://github.com/GeoBot985/ProtoOS/actions/runs/45880489108), branch head `17310fe5296af70c34afdc2ed0e5a9a54fc87c28` | **NOT STARTED — external blocker** | GitHub created the job but did not allocate a runner. The check annotation states: “The job was not started because recent account payments have failed or your spending limit needs to be increased. Please check the 'Billing & plans' section in your settings.” This is not a build or test failure. All required checks for this head were similarly blocked. |

The R4 artifact for run 45879933052 is [available here](https://github.com/GeoBot985/ProtoOS/actions/runs/45879933052/artifacts/15145553807). It contains the raw QEMU transcripts, specimen reports, build outputs, commands, package versions and structured verdicts for the completed work. The earlier failed artifact is preserved as evidence; it is not represented as a passing full run.

## Gate status

| Gate / activity | Status | Evidence and limits |
|---|---|---|
| G0 — exact base, isolation, thunk placement, calling convention, and R3 baseline | **PASS** | `R4-G0-DESIGN.md`; exact base and passing hosted baseline are recorded there. The R4 worktree/branch is separate. |
| G1 — bounded import parser, R3 strictness, host tests, no-std | **PASS** | Hosted parser and no-std steps passed at R4 PR head `b0f1426`. `pe32` tests cover DLL/function identity, order variation, ordinal/duplicate/unknown imports, truncation, termination, file-backed metadata, IAT alignment/permissions/overlap and directories. Current local R4 validator controls pass 11/11. |
| G2 — actual PE specimen, independent import/disassembly inspection, thunks and mappings | **PASS for the tested specimen** | Pinned Clang/LLD produced a 2,560-byte PE32/I386 image with one `KERNEL32.DLL` import descriptor and the two named imports. LLVM showed indirect calls through `0x40002038` and `0x40002034`; the runner's Rust parser accepted the plan. A benign LLD warning says `/align` was specified without `/driver`; the resulting PE reports the required 4096 section alignment and executed in ProtoOS's custom loader. |
| G3 — P01 valid imports, P02 import order, P03 IAT location | **PASS on PR head b0f1426** | Each mode passed three cold QEMU boots (9/9). Positive output included result `0x482396A6`, tick return `0x12345678`, CPL3 selectors `CS=0x3B`, `SS=0x1B`, completion at `0x40010016`, QEMU exit status 33, and zero owned/mapped experiment frames after cleanup. |
| G4 — selected rejection and rollback cases | **PARTIAL** | Wrong result, invalid completion origin, supervisor-only read, and unsupported DLL each passed 3/3. Rollback-acquisition boot 1 returned expected QEMU status 33, emitted the expected `FRAME_ACQUIRE` reason, had zero owned/mapped frames and no user PTEs, but failed only the old marker-order assertion. The captured positive and rollback-acquisition serial transcripts were replayed through the corrected local validator and both now pass. The other four rollback injection modes were not run. |
| G5 — final source full regression and evidence | **NOT COMPLETE** | Earlier separate R2/R3/M-01–M-04 workflows passed on `b0f1426`; the S-01 workflow was still in progress. No complete R4 workflow or regression matrix ran at current head `17310fe`. GitHub Actions account billing/spending policy prevented runner allocation. |

## Specimen, mappings and measured resources

- The compiler specimen declares the imports with i386 `stdcall`; the `.def` uses decorated linker names and `llvm-dlltool -k`, preserving the undecorated PE export names.
- The inspected disassembly contains genuine indirect calls through the PE IAT. The `GetTickCount` thunk is `mov eax, 0x12345678; ret`. `ExitProcess` reads the 32-bit argument from `[esp+4]` and issues the existing `int 0x84` completion trap; it does not return.
- The observed valid image had four mapped image pages, plus one stack page and one thunk page: six leased/mapped frames during execution and zero after cleanup. The stack is RW/NX, the thunk is user RX, no page is W+X, the guard page is absent, and the supervisor sentinel remained intact.
- Captured bounds included a 65,536-byte PE staging limit, a 400-byte R4 plan, a 68-byte import structure, and 12 bytes of thunk code. QEMU TCG is not evidence for real-time latency or energy use.
- The tick value is simulated and deterministic. No parameterized returning API, real clock, runtime library, general process environment, arbitrary DLL, relocation, or general PE/Win32 compatibility is demonstrated.

## Corrections already made

1. Removed an invalid `llvm-dlltool --version` probe; the pinned LLVM package version is verified through `dpkg-query`.
2. Corrected the i386 stdcall import-library decoration so the real specimen links while retaining `GetTickCount` and `ExitProcess` PE names.
3. Fixed a `u32`/`u64` page-bound comparison found by the pinned target build.
4. Corrected validator assumptions about valid import-function ordering and cleanup-marker ordering. Added order-variation, missing/duplicate identity, expected rollback reason, and clean-state controls.

Local checks after these corrections: `python kernel/scripts/test_verify_r4_qemu.py` — **11/11 PASS**; Python compilation — **PASS**; `git diff --check` — **PASS**. The actual captured positive and rollback-acquisition serial transcripts passed the corrected local validator. These local checks do not replace the required hosted final matrix.

## Remaining work / stop boundary

GitHub Actions must be restored by the repository/account owner in **Settings → Billing & plans** (resolve the failed payment or raise the applicable spending limit). Then rerun the R4 PR workflow at the then-current branch head and require all 12 configured R4 modes × three cold boots (36 runs, including all five rollback modes × three boots), final R2/R3/M-01–M-04/S-01 regressions, final docs/format checks, and a downloadable artifact. Preserve the earlier failed and partial artifacts. Update this report with exact final source SHA and raw evidence, then mark PR #16 ready for independent review.

Until that happens, this is a partial experiment, not an accepted R4 result. Do not merge PR #16, modify `main`, or begin R5.
