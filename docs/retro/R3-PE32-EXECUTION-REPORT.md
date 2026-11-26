# ProtoOS Retro R3 — PE32 Execution Report

**Status:** Technical gates G0–G5 passed in hosted CI; implementation is awaiting independent review.  
**Implementation branch:** `codex/retro-r3-pe32-implementation`  
**Authorized base:** `goal/retro-r2-compat32` at `20e3666cddec306bdb5e61a97ec37ed7838d39a8`  
**R3 execution evidence SHA:** `7a5551af8804679018a19e5eaa7273836bfeb19a`  
**Affected regression evidence SHA:** `8c1a699798328650437cb3d0e8674c10a8f6d17d` (ancestor of the R3 execution SHA; kernel changes were the same)  
**Production `main`:** not changed.

## Result

A separately compiled 2,048-byte PE32/I386 executable was delivered to ProtoOS through the existing named `fw_cfg` transport. ProtoOS parsed its PE metadata, derived entry `0x40001000`, mapped its four planned image pages, verified its actual mapped entry and trap bytes, and executed its own 32-bit instructions at CPL3 in compatibility mode. The test specimen read initialized data, modified initialized and zero-filled data, computed `0x07f9afd5`, and completed through the private `int 0x84` trap. The existing 64-bit kernel continuation validated the result and context, checked sentinels, and reclaimed all five leased frames.

No PE32 CPU emulation, instruction translation, Windows API, CRT, DLL resolver, Windows process environment or permanent ABI was added. This is an experimental execution proof, not a general Windows compatibility layer.

## Gate results

| Gate | Result | Evidence |
|---|---|---|
| G0 — base, isolation and design | **PASS** | Started from exact goal SHA `20e3666…`; clean separate implementation worktree; preserved scaffold worktree. The unchanged six-mode R2 baseline passed 18/18 cold boots at the authorized base in [run 45765331491](https://github.com/GeoBot985/ProtoOS/actions/runs/45765331491), [artifact 15092245066](https://github.com/GeoBot985/ProtoOS/actions/runs/45765331491/artifacts/15092245066). Layout and mechanism trace are in [R3-PE32-G0-DESIGN.md](R3-PE32-G0-DESIGN.md). |
| G1 — parser and specimen | **PASS** | The independent `no_std` parser passed 8 host tests and `x86_64-unknown-none` check. Pinned LLVM tools independently identified PE32/I386 (`Machine 0x14c`, optional magic `0x10b`), no imports in the positive specimen, 3 sections, four pages in the load plan, entry `0x40001000`, and 4 bytes of virtual-only BSS. Positive PE SHA-256: `051420c956c68bb21aa4b3a0ab662c0dbc3d48e9dd4d1b5bf84c879bc9d56779`. |
| G2 — delivery and mapping | **PASS** | The QEMU guest loaded the external PE payload, validated it before exposing user PTEs, copied/zero-filled pages, checked permissions, stack and guard, and compared mapped entry/trap bytes with the PE file. Headers were RO/NX, text RX, data/BSS and stack RW/NX; supervisor and sibling mappings remained protected. |
| G3 — execution and return | **PASS** | Positive specimen passed three independent cold QEMU boots. Evidence validates CS `0x3b`, CPL 3, SS `0x1b`, bounded EIP/ESP, PE-derived entry, computed result, expected completion origin, kernel continuation and intact sentinel. QEMU exit 33 and no timeout for each accepted harness run. |
| G4 — rejection and rollback | **PASS** | Each of the eight negative/recovery modes passed three cold boots: protected supervisor read, protected supervisor write, wrong result, valid-but-unsupported import directory, malformed W+X section, injected frame-acquisition failure, image-copy failure and mapping-validation failure. Expected faults/rejections were distinguished from successful execution; parser rejects and injected rollback cases left no user PTEs and returned owned/mapped resources to baseline. |
| G5 — regressions and evidence | **PASS** | R3's strict evidence validator passed 63 positive/negative control assertions. All six unchanged R2 modes passed three cold boots each (18 boots) in the R3 workflow. The affected regression workflow then passed S-01 G0, 21 FAT16/FAT32/MBR/corruption cases × 3 boots (63), M-01 three runs, M-02 three QEMU runs and host tests, all 9 M-03 modes, M-04 12 native boots plus all six rollback injections. The final PR-head workflow is also required to pass before merge; no merge is performed here. |

## Hosted toolchain and reproducible commands

Evidence was produced on the GitHub-hosted Ubuntu 24.04 runner, not local WSL. Versions recorded by the workflow:

- Rust `nightly-2026-11-08`: rustc `1.102.0-nightly (f5cedb83a 2026-11-07)`, Cargo `1.102.0-nightly`.
- QEMU x86-64 `8.2.2` (`1:8.2.2+ds-0ubuntu1.18`); NASM `2.16.01`.
- Clang `18.1.3`, LLD `18.1.3`, LLVM `llvm-readobj`/`llvm-objdump` `18.1.3` (Ubuntu package `1:18.1.3-1ubuntu1`).
- Python `3.12.3` from Ubuntu 24.04.

The workflow executes these reproducible checks at the checked-out source SHA:

```sh
cargo test --manifest-path pe32/Cargo.toml
cargo check --manifest-path pe32/Cargo.toml --target x86_64-unknown-none --no-default-features
python3 kernel/scripts/build_r3_fixture.py
python3 kernel/scripts/test_verify_r3_qemu.py
for mode in r2-positive r2-fault-read r2-fault-write r2-invalid-selector r2-invalid-entry r2-wrong-result; do
  python3 kernel/scripts/build.py --mode "$mode"
  python3 kernel/scripts/verify_r2_qemu.py --mode "$mode"
done
python3 kernel/scripts/verify_r3_qemu.py --suite all --runs-per-mode 3 --timeout 30 --evidence-dir "$R3_EVIDENCE_DIR"
```

The R3 suite strictly requires exactly three boots per mode, QEMU 8.2.2 and the pinned Linux runner. It records the source SHA, QEMU command/version, PE/kernel/boot hashes and lengths, serial/stdout/stderr hashes and contents, exit status, timeout, parsed CPU/result/resource fields and validator verdict for every boot.

## Hosted runs and raw artifacts

- **Final implementation PR head:** `34a9334ce9dd0d59e515524be22979e038cc23b8`, based on the authorized goal-branch head `20e3666cddec306bdb5e61a97ec37ed7838d39a8`. GitHub's `pull_request` workflow checked out the synthetic merge commit `3eb4c4b40837e472808306e8ac49fab21e374409` (parents: the authorized base and PR head); `github.sha`, the recorded `source_sha`, and the raw artifacts consistently identify this tested integration tree.
- **Final PR-head R3 run:** [run 45777277424](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277424), success; [raw artifact 15097156006](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277424/artifacts/15097156006), 185,494,969 bytes, SHA-256 `71accca5176e0d7ed14bfbc8bd497476a3f4e4603806df17047a8395813f5c4c`. It passed the parser, pinned toolchain, specimen inspection, all six R2 modes (18 cold boots), and all nine R3 modes (27 cold boots), with 63 strict R3 validator assertions.
- **Final PR-head S-01/regression run:** [run 45777277440](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277440), success; [raw artifact 15098528054](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277440/artifacts/15098528054), 1,777,951 bytes, SHA-256 `f9a68e71af2883f19ea24df23780f685f97294d4c22532697518e57f41974dbd`. It passed G0, all 21 FAT16/FAT32/MBR/corruption cases × 3 cold boots, and unchanged M-01–M-04 regressions. The QEMU case matrix took 24 minutes; the complete job took 35m25s. Its artifact contains raw per-boot serial, stdout and stderr logs, build and fixture hashes, exit statuses, and structured validation results.
- **Other final PR-head workflows:** documentation integrity [45777277393](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277393), M-01 [45777277420](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277420), M-02 [45777277307](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277307), M-03 [45777277303](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277303), M-04 [45777277352](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277352), and R2 [45777277451](https://github.com/GeoBot985/ProtoOS/actions/runs/45777277451) all succeeded. PR #15 remained open and unmerged.

- **R3 full suite:** [GitHub Actions run 45774875484](https://github.com/GeoBot985/ProtoOS/actions/runs/45774875484), source `7a5551af8804679018a19e5eaa7273836bfeb19a`, result `success`; [raw artifact 15096420661](https://github.com/GeoBot985/ProtoOS/actions/runs/45774875484/artifacts/15096420661). The artifact includes the specimen, independent inspection/load-plan JSON, build outputs, all 18 R2 transcripts, all 27 R3 serial/stdout/stderr logs and per-run JSON.
- **G0 R2 baseline:** [run 45765331491](https://github.com/GeoBot985/ProtoOS/actions/runs/45765331491), artifact [15092245066](https://github.com/GeoBot985/ProtoOS/actions/runs/45765331491/artifacts/15092245066).
- **S-01 and M-01–M-04 regressions:** [run 45773626148](https://github.com/GeoBot985/ProtoOS/actions/runs/45773626148), source `8c1a699798328650437cb3d0e8674c10a8f6d17d`, result `success`; [raw artifact 15095918700](https://github.com/GeoBot985/ProtoOS/actions/runs/45773626148/artifacts/15095918700). It records S-01's 63 cold QEMU executions and the unchanged milestone regression evidence. This SHA is an ancestor of `7a5551a`; R3 kernel sources were unchanged between them. The PR workflow reruns regressions at the final head.

## Resource measurements

- R3 staging buffer: 65,536 bytes; maximum accepted PE input: 65,536 bytes.
- Each successful PE mode owns and maps five M-02 frames at peak (four image pages plus one stack); after return/rejection, owned and mapped counts return to zero. Failed parser/import/W+X validation establishes no user mappings. Per-boot structured results include the exact before/during/after counts.
- The QEMU BIOS image remained 2,589,696 bytes in baseline and R3 builds. The workflow's structured `suite.json` and per-build records include exact kernel ELF byte counts, hashes and baseline-to-R3 size deltas; these are retained in the linked R3 artifact. No power or performance claim is made.

## Corrections made during hosted validation

The initial full run exposed that the fault variants embedded two `int 0x84` sites, so the kernel correctly rejected the image as lacking a unique completion origin. The specimen was corrected to have a single common completion trap; protected accesses still fault before reaching it. A later run exposed an invalid import fixture: LLVM correctly rejected the malformed directory before the guest test. The fixture now contains a valid import descriptor, thunk, DLL name and symbol name, with section virtual bounds covering those records; the parser rejects it as `Unsupported`. The W+X malformed fixture is rejected as a permission conflict before entry. These were test-fixture defects; no kernel acceptance requirement was weakened.

Earlier failed runs are retained for audit: [45772490723](https://github.com/GeoBot985/ProtoOS/actions/runs/45772490723) caught the duplicate trap; [45773446434](https://github.com/GeoBot985/ProtoOS/actions/runs/45773446434) caught the malformed import fixture; [45774323130](https://github.com/GeoBot985/ProtoOS/actions/runs/45774323130) caught its unresolved section virtual range. They are superseded by the passing run above.

## Changes and limits

The implementation adds the standalone parser, specimen/build/inspection scripts, feature-gated R3 loader/mapping/trap path, strict QEMU runner and mutation controls, hosted workflow, and the R3 design/dossier/report records. It reuses the existing R2 compatibility transition, M-02 frame leasing and M-04 named `fw_cfg` transport. It adds no permanent ABI or architecture contract and changes no approved decision.

Limits: PE32/I386 only; fixed base and bounded image/stack windows; at most four sections and 64 KiB input/image; no imports/DLLs, relocations, TLS, CLR, CRT, PEB/TEB, Windows startup state, system calls, handles, graphics, or Windows application compatibility. CPU behavior is for the existing QEMU x86 target; this is not a portability claim.

**Review state:** implementation PR [#15](https://github.com/GeoBot985/ProtoOS/pull/15) is open against `goal/retro-r2-compat32` and requests independent technical review. All checks on the recorded PR head passed. Do not merge automatically. `main` remains untouched. No permanent Win32 loader/service/ABI or R4 is authorized.
