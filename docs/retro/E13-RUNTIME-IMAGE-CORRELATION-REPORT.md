# ProtoOS E13 — Doom Runtime LE Image Correlation

**Result: PARTIAL.** DOSBox-X runtime memory positively correlates all three LE objects, the entry-region bytes, and five OFFSET32 relocation destinations. The unique OFFSET16 destination is reproducibly different from E12's preferred-image output. Its runtime selector/segment rule and cause are not established, so E12 was not changed and the experiment does not validate the full LE image model.

**Branch:** `codex/retro-e13-runtime-image-correlation`
**Base / tested input revision:** accepted E12 `260eb57bc4bda9b4940765aa8046675e2ec17ce1`
**Host:** Windows 11 Pro build 26300, Python 3.13.17, DOSBox-X 2026.10.01. Exact provenance and hashes are in [`environment.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e13-runtime-image/environment.json).

## Scope and governing decisions

E13 is a host-only, diagnostic experiment. It does not implement a ProtoOS loader, DOS4GW/DPMI, a kernel interface, or any permanent ABI. It did not modify the kernel, E11/E12, `main`, architecture contracts, or GitHub Actions. No QEMU or kernel path is in scope: **NOT APPLICABLE — no kernel/boot path is in scope.**

Applicable decisions are AD-003 (process isolation remains a requirement), AD-005/AD-009 (independent bounded prototypes and evidence before architecture decisions), AD-006 (selective compatibility; no Linux application ABI), AD-008 (core/auxiliary boundary does not dictate placement), AD-011 (claim-specific evidence), and AD-014/AD-015 (broad kernel/service and resource-authority policies do not settle this loader). OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. DOSBox-X CPL0 execution is not evidence of ProtoOS CPL3 isolation. No approved decision was changed or extended.

## G0 — Baseline: PASS

The external original Doom 1.9 shareware specimen was 709,905 bytes with SHA-256 `b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27`. The file remains outside Git.

The accepted E12 command was rerun against that file. It exited 0, decoded and verified 12,104 fixup records (12,103 OFFSET32 and one OFFSET16), and reproduced all three unrelocated and relocated object hashes from the accepted E12 evidence. The hash values are in `environment.json`; command and result are in [`verification-results.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e13-runtime-image/verification-results.txt). E12 source and its evidence were not edited.

## G1–G2 — Runtime mapping and bounded captures: PASS with timing limitation

Two DOSBox-X debugger sessions were used. The game directory was mounted read-only; sound and networking were disabled. Only short binary reads were taken. The full emulator/debugger logs and binary dumps remain outside the repository. The committed [`debugger-transcript.jsonl`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e13-runtime-image/debugger-transcript.jsonl) is a small, path-scrubbed selection of actual debugger request/response records.

In run 1, DOSBox-X reported protected-mode state `CR0=0x11`, `CR3=0`, `CPL=0`, `CS=0x170`, `EIP=0x1d7a11`; paging was disabled. `SELINFO CS` reported base zero and limit `0xffffffff`, so the debugger's selector-relative address equalled its linear address in this state. Because paging was disabled, linear also equalled physical for this state only. The selector is a DOSBox-X flat code selector, not an LE object selector.

Runtime object bases were derived from actual bytes and relocation contents, not the LE preferred addresses:

| LE object | Preferred base | Runtime base | Runtime evidence |
|---|---:|---:|---|
| 1 — code | `0x10000` | `0x1b8000` | Captured CS:EIP sample at `0x1d7a11` occurs uniquely at object offset `0x1fa11`; subtraction yields the runtime base. The entry sample at object offset `0x40b48` also matches at `0x1f8b48`. |
| 2 — code | `0x60000` | `0x1fe000` | Record 2285 contains runtime value `0x1fe019` for target offset `0x19`; subtracting yields the base. DOSBox-X LDT output independently shows selector `0x1cc`, base `0x1fe000`, limit `0x19`, DPL 0. |
| 3 — data | `0x70000` | `0x1ff000` | Page-split record 738/1133 contains runtime value `0x22519e` for target offset `0x2619e`; subtracting yields the base. The initialized data sample at the resulting base matches E12. |

An independent run reproduced the entry and object-2/object-3 anchor bytes at the same runtime addresses and captured three ordinary OFFSET32 destinations. This supports repeatability for this DOSBox-X configuration; it is not a broad loader guarantee. Exact mappings and samples are in [`runtime-object-mapping.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e13-runtime-image/runtime-object-mapping.json) and [`runtime-memory-samples.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e13-runtime-image/runtime-memory-samples.json).

The sample point was after Doom had reached its protected-mode run state, not before it could modify initialized data. Matching object-3 bytes show a match at the observed point, but do not establish that the bytes were untouched since load. A second-run 32-byte sample at current EIP did not match the unrelocated object verbatim; it was not normalized for embedded fixups and is deliberately not claimed as a mismatch in E12 reconstruction.

## G3–G5 — Correlation and mismatches: PARTIAL

The host-only tool [`e13_runtime_correlate.py`](../../tools/retro/e13_runtime_correlate.py) reconstructs the input through E11 and the accepted E12 planner, validates object bounds, selector limits and selector-to-linear mapping before comparisons, checks each sample against its declared runtime object, and recomputes OFFSET32 values from the observed target base. It retains preferred-image output for comparison and does not infer an OFFSET16 formula. [`validate_e13_evidence.py`](../../tools/retro/validate_e13_evidence.py) checks JSON/JSONL structure, sample limits, cross-file hashes, comparison counts, relocation coverage and path sanitization.

The final comparison contains 13 bounded samples: **10 matches and 3 mismatches**. The three mismatches are the 25-byte object-2 sample in each run and its separately recorded OFFSET16 destination; these all represent the same single two-byte difference, not three independent failures.

| Comparison | Result | Finding |
|---|---|---|
| Current object-1 code sample | Match | 32 bytes match E12 unrelocated object 1 at offset `0x1fa11`. |
| Application entry region | Match | 16 bytes at object 1 offset `0x40b48` match E11/E12 in both captures. An instruction-pointer arrival or breakpoint hit at the entry was **not** observed. |
| Object-2 code sample | Mismatch, repeated | 25 bytes differ only at the unique OFFSET16 field. E12 preferred bytes are `02 00`; runtime bytes are `02 e0` (little-endian values `0x0002` and `0xe002`). |
| Object-3 initialized data | Match, repeated | The captured 32 bytes match E12's preferred image. |
| Ordinary OFFSET32 records 0, 1, 2 | Match | Runtime values equal object 1 runtime base `0x1b8000` plus their target offsets. |
| Record 2285, one-past object-2 target | Match | Encoded value is object 2 runtime base plus `0x19`; the one-past address was not dereferenced. |
| Record 738, page-split target | Match | Encoded value is object 3 runtime base plus `0x2619e`; companion record 1133 is retained as the second half of the same destination. |
| Record 10969, unique OFFSET16 | Mismatch | Runtime bytes `02 e0`; E12 preferred result `02 00`. |

Runtime bytes `02 e0` equal the low 16 bits of object 2's runtime base plus target offset (`0x1fe000 + 2`). This is an observation, not proof that OFFSET16 should be changed to that rule. The object-2 LDT descriptor does not establish which selector or code path governs this fixup. Possible causes include selector interpretation, extender initialization, a different runtime fixup convention, observation timing, or a mistaken association. Root cause remains unknown. No accepted E12 semantics were silently overridden.

The machine-readable result is [`correlation-results.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e13-runtime-image/correlation-results.json), generated from the committed mapping and sample inputs. Because it records real mismatches, the tool exits **2 / PARTIAL** by design, not as a failed environment run.

## Required test results

- E11 parser regressions: **PASS**, 4 tests.
- E12 relocation regressions: **PASS**, 12 tests.
- E13 comparison tests: **PASS**, 8 tests covering a valid synthetic mapping/rebase, invalid selector/address, out-of-object sample, mismatch detection, 32-bit wrap, duplicate IDs, and committed JSON/sample bounds.
- E12 genuine specimen reconstruction/relocation and hash reproduction: **PASS**, exit 0.
- E13 genuine specimen correlation: **PARTIAL**, exit 2, 13 samples (10 match, 3 mismatch, one unique underlying OFFSET16 discrepancy).
- Python syntax compilation, the E13 JSON/JSONL evidence validator, and `git diff --check`: **PASS**.
- QEMU, ProtoOS kernel and Actions: **NOT TESTED / NOT APPLICABLE**; none were used or needed for this host-only experiment.

Reproduction commands and observed results are in `verification-results.txt`. `SHA256SUMS.txt` covers the E13 source/report and evidence files. A command initially invoked E11/E13 unittest modules without adding `tools/retro` to `PYTHONPATH` and failed module discovery; the corrected commands were run and all tests passed. No test assertion was weakened.

## G7 — Compatibility assessment

| Feature | Classification | Limit |
|---|---|---|
| Three LE objects have runtime locations different from their preferred bases | **Verified against runtime** | This DOSBox-X/DOS/4GW run and its corroborating run only. |
| Sampled unrelocated code and initialized data | **Verified against runtime** | Bounded samples only; timing was after the game began running. |
| Five representative OFFSET32 destination values | **Verified against runtime** | Selected records only, not all relocation behavior. |
| Unique OFFSET16 behavior | **Contradicted by runtime evidence versus E12 preferred output; semantics unresolved** | Runtime word is `0xe002`; no E12 correction is justified yet. |
| Entry-point bytes | **Verified against runtime as a byte region** | Direct control-flow arrival was not proven. |
| Complete entry transition, selector model, object protections, memory ownership and isolation | **Not yet verified** | DOSBox-X reports CPL0 and no paging; this is not ProtoOS CPL3 evidence. |
| Full LE image reconstruction/runtime equivalence | **Not yet verified** | Partial samples and unresolved OFFSET16 behavior. |

The capture does not establish a safe ProtoOS loading design. Any future executable path still has to enforce AD-003 process isolation and resolve the open loading and memory questions without granting application code unrestricted kernel privilege.

## G8 — Recommended next experiment

Recommend **B — a bounded loader-correction/semantics experiment**, not a ProtoOS loader yet. On a separate authorization, inspect the exact DOS/4GW path governing the unique OFFSET16 record, capture its actual source/target selectors and field before/after the extender fixup, and compare with the 16-bit record semantics and the observed `0xe002`. Acceptance should distinguish a verified E12 defect from a runtime-only initialization or selector rule and retain a regression fixture. This report does not start that experiment or alter E12.

## Limitations and disposition

No complete memory image, game executable, WAD, full host log, or emulator source tree is committed. The committed transcript contains only selected debugger events with local paths removed; raw binary samples remain in the private local evidence cache. E13 is **partial runtime correlation**, not a DOS4GW port, ProtoOS LE loader, CPL3 proof, Doom execution on ProtoOS, or architectural approval.

No RAM/performance/power measurement was part of this question. DOSBox-X's configured 16 MiB is an emulator setting, not ProtoOS resource evidence.
