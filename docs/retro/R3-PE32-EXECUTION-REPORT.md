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

## Earlier hosted runs and raw artifacts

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

## Independent review correction R3-F01

Review thread [#4705217762](https://github.com/GeoBot985/ProtoOS/pull/15#discussion_r4705217762) identified that the prior mapped-entry check always read eight virtual bytes. A valid executable entry may have fewer file-backed bytes left in its section, so that read could cross into an absent page and fault at supervisor privilege.

The correction bounds the entry comparison to the validated file-backed executable range containing the entry point, with a maximum of eight bytes. Before switching to the private R3 root or dereferencing either address, the loader now verifies every covered page is present in the plan and run mapping, executable, backed by file bytes for the full comparison, mapped at user privilege, read-only and executable (NX clear), and attached to the expected leased frame. The completion trap remains independently required to match source `CD 84` bytes and mapped bytes. No page was added, and the PE parser's acceptance rules were not relaxed.

Parser regressions now establish the three relevant lengths: a normal entry has eight bytes available (`Some((0x400, 8))`); an entry at the final file-backed section byte has one (`Some((0x11ff, 1))`); and an entry at RVA `0x1ffe` has two (`Some((0x11fe, 2))`). A truncated executable input is rejected with `Error::Bounds`. The no-std parser suite passes 10 tests. The boundary host controls validate the specimen structure and reject seven mutated QEMU transcripts.

The hosted boundary specimen is PE32/I386, 5,120 bytes, SHA-256 `a1aa2a479dc8d5de758c3a4c238f3790f103042b8d213efc790bac572fa01735`. Its entry is RVA `0x1ffe` / VA `0x40001ffe`, source bytes `EB F0`, with exactly two file-backed bytes remaining in `.text`. The file still has eight contiguous source bytes at that offset, reproducing the old source-bounds-valid overread. The jump returns backward to a trampoline in the final mapped text page, which reaches the completion routine in the later `.entry` page. RVA/VA page `0x2000` / `0x40002000` is absent. The observed user mappings were image header `0x40000000`, text `0x40001000`, `.entry` `0x40003000`, and stack `0x40020000`.

### Final hosted evidence

The passing run used PR head `156dbaba2bf6775cd17249f8e71d60e43baf8b4c` and checked out PR merge source `af670442367c9a9f6617d6e34d7a757b3c254d70`. The pinned runner used QEMU `8.2.2` (`1:8.2.2+ds-0ubuntu1.18`), Rust `nightly-2026-11-08`, and LLVM `18.1.3`. The R3 workflow passed the unchanged six-mode R2 matrix (18 cold boots), all nine R3 modes (27 cold boots), and the boundary case (three additional cold boots). The boundary workflow step exited 0. Each guest QEMU process returned the expected `isa-debug-exit` status 33 without timeout.

The boundary QEMU command was:

```sh
qemu-system-x86_64 -machine pc-i440fx-8.2 -accel tcg,thread=single -cpu qemu64 \
  -smp 1,maxcpus=1 -m 256M -display none -monitor none -nic none -no-reboot \
  -device isa-debug-exit,iobase=0xf4,iosize=0x04 \
  -drive format=raw,file="$RUNNER_TEMP/protoos-r3/artifacts/m01-bios.img",if=ide \
  -fw_cfg name=opt/org.protoos/application,file="$RUNNER_TEMP/protoos-r3/r3-evidence/entry-boundary/fixture/entry-page-boundary.exe" \
  -serial file="$RUNNER_TEMP/protoos-r3/r3-evidence/entry-boundary/boundary-1.serial.log"
```

| Cold boot | QEMU exit | Timeout | Entry bytes compared | Result / return EIP | Serial SHA-256 |
|---|---:|---|---:|---|---|
| 1 | 33 | No | 2 | `0x07f9afd5` / `0x40003007` | `8404d919b947ec5db77d090955478bce04f629c8b055d4c5b455a498e494437e` |
| 2 | 33 | No | 2 | `0x07f9afd5` / `0x40003007` | `e439dd2c746b984588b35d13101d015970876aa3b357dbedbad37e9835d51d1c` |
| 3 | 33 | No | 2 | `0x07f9afd5` / `0x40003007` | `1efd85a3670a70dd990eaa0b8d191bb16f33f3fd417164ba07017416f6f8107b` |

All three structured verdicts were PASS. Each recorded entry `0x40001ffe`, the two-byte comparison marker, completion trap `0x40003005`, G3 execution, result `0x07f9afd5`, return EIP `0x40003007`, four leased/mapped frames during execution and zero afterward. No fault, rejection, failure or panic marker appeared. The unmapped page `0x40002000` was absent in each serial transcript. The positive boundary kernel ELF SHA-256 was `6cc12e18e96bc07359b3089a142bf08e23f4c8e9c11f53c35359bb899a12120b`; the BIOS image was 2,589,696 bytes with SHA-256 `f3588911347d3e29474daeab4d3d3c198df52f84e779321385dea0603fca36e2`.

Raw evidence, including all three serial transcripts and JSON verdicts, fixture/compiler outputs, kernel and BIOS hashes, is attached to [hosted run 45830121124](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121124), [artifact 15121558220](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121124/artifacts/15121558220). Other final-head regression runs: [R2 45830121001](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121001), [M-01 45830121009](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121009), [M-02 45830121127](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121127), [M-03 45830121130](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121130), [M-04 45830121735](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121735).

The combined [S-01 and M-01–M-04 regression run 45830121210](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121210) also passed at source head `156dbaba2bf6775cd17249f8e71d60e43baf8b4c` (workflow checkout `af670442367c9a9f6617d6e34d7a757b3c254d70`). It completed the G0 mapping/ownership/isolation gate, host parser and validator mutation controls, the full FAT16/FAT32/MBR/corruption matrix, and unchanged M-01, M-02, M-03 and M-04 regression steps. All 21 storage cases completed three cold QEMU boots each; all M-04 acceptance boots and six rollback-injection boots passed. The job completed successfully in 28m15s. Its [raw evidence artifact 15124351965](https://github.com/GeoBot985/ProtoOS/actions/runs/45830121210/artifacts/15124351965) is 1,776,241 bytes (SHA-256 `2c1355c75bd3f69ed0d0180a3e8e6b3136a3a0aa06d468187dc764deb82e4024`) and contains 390 evidence files, including source-attributed build, fixture, and raw guest outputs.

### Failed attempts retained

- [Run 45825420613](https://github.com/GeoBot985/ProtoOS/actions/runs/45825420613) stopped at the repository's pinned rustfmt check before guest execution; the source was reformatted with the pinned nightly.
- [Run 45825788265](https://github.com/GeoBot985/ProtoOS/actions/runs/45825788265) exposed an inverted fixture guard before QEMU started; the guard and host assertion were corrected.
- [Runs 45826625049](https://github.com/GeoBot985/ProtoOS/actions/runs/45826625049) and [45827902487](https://github.com/GeoBot985/ProtoOS/actions/runs/45827902487) revealed the boundary runner reusing the preceding `r3-fail-mapping` Cargo artifact. The boundary build now uses a dedicated target directory.
- [Run 45828974896](https://github.com/GeoBot985/ProtoOS/actions/runs/45828974896) executed the boundary guest successfully but its validator expected the result/G3 markers in the wrong order. The order was aligned with the guest's existing serial protocol and standard R3 validator; no checks were removed.

The P2 review thread was resolved after run 45830121124 passed the three cold-boot boundary test.

## Changes and limits

The implementation adds the standalone parser, specimen/build/inspection scripts, feature-gated R3 loader/mapping/trap path, strict QEMU runner and mutation controls, hosted workflow, and the R3 design/dossier/report records. It reuses the existing R2 compatibility transition, M-02 frame leasing and M-04 named `fw_cfg` transport. It adds no permanent ABI or architecture contract and changes no approved decision.

Limits: PE32/I386 only; fixed base and bounded image/stack windows; at most four sections and 64 KiB input/image; no imports/DLLs, relocations, TLS, CLR, CRT, PEB/TEB, Windows startup state, system calls, handles, graphics, or Windows application compatibility. CPU behavior is for the existing QEMU x86 target; this is not a portability claim.

**Review state:** implementation PR [#15](https://github.com/GeoBot985/ProtoOS/pull/15) is open against `goal/retro-r2-compat32`. The R3-F01 P2 thread is resolved after its boundary QEMU evidence passed. The reviewed code head is `156dbaba2bf6775cd17249f8e71d60e43baf8b4c`; this report addendum is a documentation-only follow-up. Keep the PR open for independent re-review. Do not merge automatically. `main` remains untouched. No permanent Win32 loader/service/ABI or R4 is authorized.
