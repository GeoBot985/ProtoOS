# ProtoOS Retro R4 — Win32 Import and Call Execution Report

**Status: Native technical gates PASS — ready for independent review**

- **Branch:** `codex/retro-r4-win32-imports`
- **Review PR:** [#16](https://github.com/GeoBot985/ProtoOS/pull/16), draft, targeting `goal/retro-r2-compat32`
- **Authorized base:** `20ed4b7b0daba9fb9cb4ea7210a332edcf0a8a20`
- **Final implementation/test source SHA:** `d1a5e1cb2b072ac4576e3d09aa83033c4e94017e`
- **Documentation update:** documentation-only; no source code changes after the tested SHA.

The owner-authorized ER-03 superseded hosted Ubuntu acceptance for this bounded experiment. Native Windows/QEMU 11.1 technical gates pass. The result is experimental acceptance evidence for this host only, not a claim of equivalent Ubuntu/QEMU 8.2.2 behavior. GitHub Actions were not triggered, no push was made, `main` remains untouched, and no R5 work is included.

## Scope and architecture

R4 is a disposable PE32 experiment for exactly `KERNEL32.DLL!GetTickCount` and `KERNEL32.DLL!ExitProcess`. The separate `parse_r4()` path preserves the strict R3 import policy. A private user RX thunk page implements the deterministic tick result and exits through the existing private completion trap. The experiment adds no general DLL loader, permanent Win32 ABI, general syscall, or service-return path.

The implementation stayed within the owner-issued R4 specification and respected AD-003, AD-005 through AD-009, and AD-011, together with the existing R2/R3 boundaries. No charter, architecture decision, open question, or permanent contract was changed. `main` is untouched. QEMU evidence below is hosted experimental evidence; it does not demonstrate a general Windows compatibility layer or any power/performance improvement.

## Native Windows / QEMU 11.1 experimental acceptance evidence

The full repeatable verifier was run from a clean worktree with:

```powershell
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
& .\tools\verify-r4-windows.ps1
```

It completed with exit code 0 at source `d1a5e1cb2b072ac4576e3d09aa83033c4e94017e`. The verifier's exact command/output logs, toolchain paths and SHA-256 hashes are retained outside the source tree at:

```text
C:\Users\Geo\AppData\Local\ProtoOS\evidence\r4-windows\d1a5e1cb2b072ac4576e3d09aa83033c4e94017e\
```

The raw QEMU serial transcripts and structured records are in the corresponding external cache directories, principally `...\r4-qemu\`, `...\kernel\r2-evidence\`, `...\kernel\r3-evidence\`, `...\kernel\m03-evidence\`, `...\m04\evidence\`, and `...\kernel\evidence\` under `%LOCALAPPDATA%\ProtoOS\cache\r4-windows`. These files are local evidence and are not included in the Git commit. Their source SHA, commands, tool identities, QEMU exit values, timeouts, serial output and hashes are recorded in the structured run JSON and per-command logs.

### Host and pinned toolchain

| Tool | Verified version | Executable | SHA-256 |
|---|---|---|---|
| Host | Windows 11 Pro build 26300, x64 | Native Windows | — |
| Rust | `nightly-2026-11-08`; rustc `1.102.0-nightly` (`f5cedb83a788ea9581097abc36a2a8503a7f541c`) | `C:\Users\Geo\.cargo\bin\rustc.exe` | `38027D51D69A5D05493627A0634DBEA52D6CD793C8F072D2373D3F4163EEC7DB` |
| Cargo | `1.102.0-nightly` | `C:\Users\Geo\.cargo\bin\cargo.exe` | `38027D51D69A5D05493627A0634DBEA52D6CD793C8F072D2373D3F4163EEC7DB` |
| Clang | `23.1.5` (LLVM commit `392dfff97d29b59d77e5cac6d4b6ef2585fe7117`) | `%LOCALAPPDATA%\Programs\LLVM\bin\clang.exe` | `B25538BFA8868CA51D99B0A6B90E21C2052BD14F42CC374D47AD2C10038B83E8` |
| LLD | `23.1.5` | `%LOCALAPPDATA%\Programs\LLVM\bin\ld.lld.exe` | `EFA3313117AD50954F2545FA00883237B3AFF7741A82DD4285F065F46C66D75F` |
| NASM | `2.16.01` | `%LOCALAPPDATA%\ProtoOS\tools\nasm-2.16.01\nasm.exe` | `EDD81D22451246758450F1D5BD7F4C64937ED6CEE06F3C2BBBBA82401B32C6D4` |
| QEMU x86-64 | `11.1.0 (v11.1.0-12130-ge470268ff4)` | `C:\Program Files\qemu\qemu-system-x86_64.exe` | `47D57A6072E0BB3BD98F87926EB129EB1736DFE818C67B3B81EF7CE4EDD0B3CD` |
| Python | `3.13.17` | `%LOCALAPPDATA%\Programs\Python\Python313\python.exe` | `7C2FC2B303A4EE3CC14CC17B47BC6E8BCA98C78792EDD123B846A560DA44B203` |
| dosfstools | `4.2-1` | `%LOCALAPPDATA%\ProtoOS\tools\msys64\usr\bin\mkfs.fat.exe` | `E790B0C5FE1A82333D3BCBC90B60E11AAE2BA43EA4CABEB69CCAAB94CB768F1B` |
| mtools | `4.0.50-1` | `%LOCALAPPDATA%\ProtoOS\tools\msys64\ucrt64\bin\mcopy.exe` | `BD1480864AF797B96EAE6C8A20040AB9E52628ED187CCB4E8B9ACA52B6EE8B72` |

The Rust target `x86_64-unknown-none`, `rust-src`, `llvm-tools-preview` and `rustfmt` were verified. Native Clang/LLD built the independent PE32 specimen and M-04 app fixtures. MSYS2 was installed user-scoped for the pinned FAT fixture utilities. No WSL/Hyper-V/virtualization setting, host boot setting, or global `PATH` was changed. No Vulkan, Proton, ARM-specific dependency, IDE or additional Rust target was installed.

### Final gate and regression results

| Activity | Result at `d1a5e1c` | Evidence |
|---|---:|---|
| Native Rust PE32 host tests | **PASS** — 17 passed | `pe32-host-tests.log` |
| PE32 `x86_64-unknown-none` no-std check | **PASS** | `pe32-no-std-check.log` |
| Rust formatting and Python syntax | **PASS** | `rustfmt.log`, `python-syntax.log` |
| R4 validator negative controls | **PASS** — 11 tests | `r4-validator-controls.log` |
| Independently compiled R4 PE32 specimen | **PASS** — 2,560 bytes; I386; only `KERNEL32.DLL!GetTickCount` and `KERNEL32.DLL!ExitProcess`; indirect IAT calls independently visible in LLVM disassembly | `r4-fixture-*.log`, specimen reports under `r4-qemu\specimens\` |
| R4 QEMU acceptance | **PASS** — 36/36 cold boots, 12 modes × 3; every guest returned expected QEMU debug exit 33, with no timeout | `r4-qemu\suite-result.json`, `r4-qemu\runs\*.json`, serial logs |
| R2 | **PASS** — all 6 modes × 3 cold boots = 18 | `r2-*-qemu.log`, `kernel\r2-evidence\` |
| R3 | **PASS** — 9 modes × 3 = 27 boots | `r3-qemu-suite.log`, `r3-evidence\` |
| R3 entry-page boundary | **PASS** — 3 cold boots; following gap page stayed unmapped | `r3-entry-boundary-suite.log`, `r3-entry-boundary\` |
| M-01 baseline | **PASS** — 3 QEMU boots, all 12 privilege/isolation probes accepted | `m01-qemu.log` |
| M-02 | **PASS** — 3 source-attributed QEMU runs; 8 native frame tests | `m02-validation.log`, `m02-host-tests.log` |
| M-03 | **PASS** — standard, idle and fault modes × 3 = 9 boots | `m03-validation.log`, `kernel\m03-evidence\` |
| M-04 applications | **PASS** — A1, A2, invalid-image and fault modes × 3 = 12 cold boots | `m04-native.log`, `%LOCALAPPDATA%\ProtoOS\cache\r4-windows\m04\evidence\m04-native-runs.json` |
| M-04 rollback | **PASS** — 6/6 injected lifecycle failures, QEMU exit 33 | `m04-rollback.log`, `m04\evidence\rollback\rollback-results.json` |
| Python evidence validators | **PASS** — 34 tests | `python-validator-tests.log` |
| S-01 G0 | **PASS** — 3 cold boots; strict post-CR3, aliases, permissions, CPL3 and allocator assertions | `s01-g0.log`, `kernel\evidence\g0-results.json` |
| S-01 validator controls | **PASS** — 9 tests | `s01-validator-controls.log` |
| S-01 FAT read/corruption suite | **PASS** — 21 cases × 3 independent cold boots = 63/63 | `s01-qemu.log`, `kernel\evidence\s01-qemu-results.json` |
| S-01 host parser tests | **PASS** — 8 tests total (2 bounded-mutation and 6 storage integration) | `s01-host-tests.log` |
| S-01 `x86_64-unknown-none` no-std check | **PASS** | `s01-no-std-check.log` |
| Documentation integrity and clean-source check | **PASS** — required documents present, no conflict markers, final worktree clean | final output of `verify-r4-windows.ps1` |

The R4 QEMU suite used `pc-i440fx-8.2`, `qemu64`, TCG single-thread mode, one vCPU and 256 MiB per guest. The accepted PE has four image pages; during positive execution six frames/pages were owned and mapped (four image, one stack, one thunk), returning to zero owned/mapped after cleanup. Positive R4 boots measured 1.400–1.621 seconds of host wall time per boot across this run. The BIOS image was 2,589,696 bytes. These are native QEMU experiment measurements only; they are not bare-metal performance, power or energy measurements.

### Native build adapters and corrections

The native setup is implemented by `kernel/scripts/protoos_native_toolchain.py`, the Windows adapters for M-04 app builds and FAT fixtures, and `tools/verify-r4-windows.ps1`. The Linux scripts retain their existing path. The verifier uses user-local caches and writes raw evidence outside the tracked tree.

Two real harness defects were found and corrected before the final passing run:

1. The first native M-04 run built successfully but the verifier searched `M04_CACHE_DIR\kernel-build\artifacts` while the build adapter wrote under the general kernel cache. The repeatable PowerShell verifier now routes M-04 builds and rollback builds to the verifier's expected cache. The unchanged strict M-04 verifier then passed all 12 application boots and all six rollback stages.
2. A later R4 rerun, performed after S-01 had run, was rejected because native build modes shared a BIOS image output path: Cargo reused the correctly cached R4 kernel, but the shared path still contained an S-01 ramdisk image. The R4 validator saw no R4 guest markers and rejected the run. Native `build.py` now isolates both Cargo targets and BIOS/ELF artifacts by mode, then stages only the requested artifact to the existing verifier path. An explicit S-01-G0-then-R4 build sequence verified distinct mode images; the final 36-boot R4 suite passed. The failed R4 attempt remains in the external `e6e36bf...\r4-qemu\` evidence directory and is not counted as acceptance.

The tests and validators were not weakened or altered to turn either failure into a pass. The final suite uses the original R4 acceptance scripts, all existing R2 and R3 validators, unchanged M-01–M-04/S-01 acceptance thresholds, and strict negative controls.

## Historical hosted runs (pre-ER-03 native authorization)

These records explain why ER-03 selected native Windows. They are retained as history and do not describe the final tested source.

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

## Historical hosted gate assessment at the earlier PR head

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

## Review and integration boundary

The native technical gates are complete and ready for independent review. GitHub Actions remain unavailable under the owner's free-tier decision; ER-03 expressly prohibited triggering them. The local implementation/evidence commits were not pushed because ER-03 prohibited pushes that might start automatic workflows. Consequently PR #16 remains a stale draft at its earlier remote revision; the exact tested commit and evidence are available in this local worktree/cache for review. No merge was performed, `main` was not modified, and R5 was not started. A later push/review handoff must first avoid consuming hosted minutes, for example by keeping Actions disabled for that push or using an owner-provided source snapshot.

The acceptance label is limited to **Native Windows / QEMU 11.1 experimental acceptance evidence**. It does not claim parity with Ubuntu/QEMU 8.2.2, bare-metal execution, generalized PE/Win32 compatibility, or measured power efficiency.
