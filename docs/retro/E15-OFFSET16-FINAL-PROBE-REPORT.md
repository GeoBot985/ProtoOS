# ProtoOS E15 — DOS/4GW OFFSET16 Generation and Execution-Selector Probe

**Result: PARTIAL.** E15 reproduced the final copy of `0xE0` into LE record 10969's runtime destination and added one narrowly instrumented DOSBox-X run. The run confirmed that the source byte address was `0x00187CDB`, captured an earlier `00→EC` write there, and later read `E0` from that same address. The instrumentation did not capture the intervening `E0` producer, so no relocation formula is established. The object-2 execution breakpoint was not reached in the bounded selector observation.

## Scope, governance and source

E15 is a host-only diagnostic experiment based on accepted E14 commit `b3409dc94d16b19604479b6d674cb0230455768a`. It changes no kernel, boot path, permanent interface, architecture contract, `main`, or GitHub Actions. No E12 correction was justified or made.

Applicable decisions are AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. The DOSBox-X CPL0 observation is not ProtoOS CPL3 evidence. No architecture decision was changed or extended.

The external Doom 1.9 shareware specimen remained outside Git: 709,905 bytes, SHA-256 `b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27`. DOSBox-X release 2026.10.01 was pinned by the previously validated source revision `b6abbd5980a885f5f310a4088c59a8688d1b116c`; host and binary provenance is in [`environment.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/environment.json).

## Established relocation context

Record 10969 is at file offset `0x3F7D1`, raw bytes `05 00 0F 00 02 02 00`: object 2, source offset `0x0F`, OFFSET16, target object 2 offset `0x0002`. E12's preferred-image result remains `02 00`. The record was independently re-identified in this run's specimen analysis; [`offset16-record.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/offset16-record.json) records the identity and competing arithmetic values.

The runtime object base observed by E13/E14 is `0x001FE000`. The expression `(0x001FE000 + 2) & 0xFFFF` is the E14/E15 **H2 runtime-linear hypothesis**, yielding candidate `0xE002`; it is not E12's OFFSET16 calculation. E12 calculates the object-relative result `0x0002`. Neither expression is established as the runtime producer semantics; E15 remains unresolved.

## G0 — Environment and instrumentation: PASS

The pinned DOSBox-X release, source revision and specimen hashes were checked. The isolated run used 16 MiB emulated memory, disabled sound and networking, and mounted the specimen directory read-only. The existing E10 loopback debugger controller was reused. Its memory-change `BPLM` facility is a polling breakpoint, not a write-provenance watchpoint. Source inspection confirmed that `MEM_BlockWrite` can copy directly into a TLB-backed host pointer with `memcpy`, which can bypass instruction-level write polling.

For the one permitted escalation, a disposable external checkout at the pinned DOSBox-X revision was patched only to log writes to the candidate byte address `0x00187CDB` through `mem_write*_inline` and `MEM_BlockWrite`. The complete small patch is [`dosbox-x-e15-diagnostic.patch`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/dosbox-x-e15-diagnostic.patch). The source was built with the installed VS2022 Build Tools. The first `Agent Debug SDL2` build succeeded but its bridge configuration did not service the debugger request before timeout. The ordinary `Debug SDL2` configuration first failed because its project default requests missing VS2019 toolset v142; rebuilding with command-line override `PlatformToolset=v143` succeeded without changing upstream project files.

The debug build displayed an MSVC runtime check warning during SDL initialization (`obtained` used uninitialized). Sound was disabled; the warning was dismissed to continue this bounded diagnostic. This is retained as an environment limitation. The instrumented emulator reports version `2026.10.01`, SHA-256 `99d7ebc9be80bc2e8b500d5bb3f8a4507c5509f83196b92aab5fbe3efed7ba40`.

## G1 — Final-copy event: PASS

The instrumented run set `BPLM 1FE010` and `BPLM 187CDB` before resuming. DOSBox-X observed the destination transition `00→E0` at `0x001FE010`. At the stop, `EV CS EIP AX BX CX DX SI DI DS ES SS` returned `88 601b e0 10 e000 1d0 0 1fac a0 1d0 b8`; `SELINFO` reported DS base `0x00186330` and ES base `0x001FE000`. Thus `DS:1FAB` resolves in this run to `0x00187CDB`, the same source address used by the instrumentation target, and `ES:0010` resolves to `0x001FE010`.

The writer is the previously established copy instruction at `CS:6018`, `mov byte ptr es:[bx], al`, with `AL=E0`. A debugger memory dump at the final-copy stop read `E0` from both source and destination. The one-byte raw captures are [`source-at-final-copy.bin`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/source-at-final-copy.bin) and [`destination-at-final-copy.bin`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/destination-at-final-copy.bin); the bounded log excerpt is [`instrumented-write-events.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/instrumented-write-events.txt).

## G2 — Staging-byte producer: PARTIAL

The instrumentation directly captured an earlier inline write `0x00187CDB: 00→EC`. This event is distinct from the later final-copy read: when the final-copy breakpoint fired, the same address contained `E0`, while `BPLM` still listed its last observed value as `EC`. The instrumented log contains no `E0` write at the candidate address. Therefore the E0-producing operation either uses a write route outside the two instrumented paths or otherwise escaped these hooks. This single escalation did not identify that route or associate a value-generation operation with record 10969.

The final copy is confirmed; its immediate source byte is confirmed; the operation that creates `E0`, its inputs and its relationship to the fixup record remain unobserved. The source watch address was accepted only after it matched the final source address in this same run; it was not presumed stable across runs.

## G3/G5 — Hypotheses and E12 disposition: UNRESOLVED

- **H1, object-relative:** predicts `0x0002`; not supported by a captured producer.
- **H2, truncated relocated linear address:** predicts `0xE002`; its low bytes match the observed runtime field, but no calculation producing them was observed.
- **H3, other loader/selector transformation:** remains viable.

Disposition is D: insufficient producer evidence. E12 remains unchanged. No E12 fixup behavior is claimed for a relocated runtime base.

## G4 — Object-2 execution selector: INCONCLUSIVE

The single bounded selector attempt installed `BP 01CC:000C` and `BP 0170:1FE00C`, then resumed the game. DOSBox-X continued into `DOOM1.WAD` reads; neither breakpoint fired before the run was manually interrupted. At interruption the state was CS `0x0170`, EIP `0x001ECC0B`, CPL 0, CR0 `0x11`, CR3 `0`. The captured breakpoint list still contained both addresses; see [`selector-attempt-events.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/selector-attempt-events.txt) and [`selector-execution-observation.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/selector-execution-observation.json).

This bounded non-hit does not prove the object-2 instruction unreachable. No active selector, effective CS-relative address or fault behavior for that instruction was observed.

## G7 — Verification

The focused host regressions all passed from the E15 source tree:

| Suite | Command | Result |
|---|---|---|
| E11 | `python -m unittest test_e11_le_probe -v` | PASS, 4 tests |
| E12 | `python -m unittest test_e12_le_relocate -v` | PASS, 12 tests |
| E13 | `python -m unittest test_e13_runtime_correlate -v` | PASS, 8 tests |
| E14 | `python -m unittest test_e14_offset16 -v` | PASS, 3 tests |

The original specimen hash/size and record identity were rechecked. E12's actual specimen replay exited 0 and accounted for 12,104 records (12,103 OFFSET32 and one OFFSET16), with no unsupported records. E14's record-analysis command exited 0 and reproduced record 10969; it does not execute a loader. Raw focused test outputs are retained in `e11-tests.txt`, `e12-tests.txt`, `e13-tests.txt` and `e14-tests.txt`.

`python -m py_compile` is run for the E11–E14 tools and tests; JSON/JSONL parse, evidence cross-checks, SHA-256 verification and `git diff --check` results are recorded in [`verification-results.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/verification-results.txt) and [`SHA256SUMS.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e15-offset16-final/SHA256SUMS.txt).

No E15 behavioral test was added because the instrumentation did not establish new producer semantics. No kernel or QEMU regression was run: **NOT APPLICABLE — host-only experiment; no kernel or boot path is in scope.** The emulator process was stopped after capture; no game exit code is asserted.

## G8 — Recommended next milestone

The next proposed milestone is a bounded LE image-mapping experiment, subject to separate owner approval. It should parse the verified Doom LE subset, allocate private object memory, copy initialized pages, apply only the verified relocation subset, establish final permissions, validate the entry point, and stop before executing Doom code. The unresolved OFFSET16 fixup must be rejected with a precise diagnostic by default. An explicitly experimental compatibility rule may be isolated and tested separately, but must not be described as general LE correctness.

This recommendation does not authorize a loader, permanent executable ABI, kernel-wide DOS compatibility, unrestricted CPL0 application execution, or general DOS4GW/DPMI support.

## Final status

E15 is **PARTIAL**. Final-copy evidence is repeatable and record 10969 remains identified, but neither the producer of `E0` nor the object instruction's active selector was established. E12 is unchanged. Evidence and test results are committed on the isolated branch for independent review. No pull request, GitHub Actions run, merge, E16 or R10 is part of this task.
