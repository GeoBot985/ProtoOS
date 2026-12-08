# ProtoOS E12 — Bounded LE Relocation Application and Verification

**Result: PASS for the bounded relocation subset in the selected specimen.** All 12,104 decoded records were validated, applied to private host arrays, and independently verified. Seven page-crossing fixups are each represented by two format-required records, so 12,097 unique destinations were written. No code was executed, no executable host memory was created, and the source executable remained unchanged. This is not a runnable loader or ProtoOS compatibility demonstration.

**Branch:** `codex/retro-e12-le-relocation-validation`

**Base:** E11 `eced56439d48af427ca853d1b2192857b9c0c557`

**Specimen:** Original Doom 1.9 shareware `DOOM.EXE`, 709,905 bytes, SHA-256 `b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27`. Game files stayed outside Git.

## Scope and governance

This was a host-only executable-format experiment authorized by E12. It adds no kernel code, production loader, DOS4GW/DPMI implementation, ABI, filesystem writing, or permanent memory-management decision. AD-003/005/006/008/009/011/014/015 and the unresolved native loading, resource, isolation, capability and auxiliary service questions remain unchanged. No QEMU, kernel tests, GitHub Actions, or game execution were part of E12. No new architecture choice is made.

The E11 report contained an internally contradictory page-data paragraph. E12 corrected that paragraph only: the page-data offset is nested-MZ-relative at file offset `0x25214`, consistent with the following E11 paragraph, the checked page map, the existing JSON and hashes, and E11's recorded verification command. E11 specimen analysis and binary results were not changed.

## G0 — Inputs and E11 baseline: PASS

The executable matched the required size and SHA-256. E11's analyzer reproduced the 3-object, 108-page image and 12,104-record table (12,103 OFFSET32 and one OFFSET16). Its four focused parser tests pass unchanged. The three reconstructed input buffers total 830,874 bytes and matched E11's recorded unrelocated object SHA-256 values. The source executable's hash matched before and after the E12 operation.

## G1 — Semantics established for encountered records

The IBM OS/2 OMF/LX Revision 8 format description defines source types `05h` as 16-bit offset and `07h` as 32-bit offset, source offsets relative to the beginning of the logical page, and separate records for a cross-page fixup. The second-page source offset is negative; for example, a four-byte field with only its final byte on the following page uses offset `-3`. Open Watcom's [`exeflat.h`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/watcom/h/exeflat.h) independently defines these source types and the internal target flags. E12 sign-extends the 16-bit source field, adds it to the page's object-local base, and validates the entire write range.

For the encountered OFFSET32 internal records, the written 32-bit little-endian value is the target object's preferred linear base plus its target offset. For OFFSET16 the written value is the target object-relative offset (not a selector and not the preferred linear address). The unique record targets object 2 offset `2`; its preferred linear address would be `0x60002`, which cannot fit in 16 bits. The observed source type is OFFSET16 and its bounded target offset is `2`, yielding `02 00`. This identifies the necessary semantics for this specimen; it does not claim a general LE loader's segmentation policy.

One OFFSET32 record targets object 2 offset `0x19`, exactly the object size. The object-relative target field permits this value and the relocation operation computes the representable address `0x60019`; E12 records the one-past target as an address value and never dereferences it. The loader's runtime treatment of such a pointer is not tested. Source destinations, in contrast, must always fit wholly inside their allocated source object.

Seven fixups cross page boundaries. Each has the expected pair of records: a positive source at the preceding page's end and a negative signed source on the next page. Both resolve to exactly the same source object/offset, width, target and encoded value. The record pairs are retained as separate validated/verified rows, while the destination is written once. Any overlap not matching this exact adjacent-page, identical-target pair is rejected. No conflicting destinations were found.

## G2–G4 — Decode, prevalidate, apply and independent verification: PASS

`tools/retro/e12_le_relocate.py` independently decodes every record with per-page and section bounds, rejects unsupported forms, computes source and target addresses with explicit object-relative/linear distinctions, then builds the complete plan. It checks object references, source bounds, target bounds, representable width and overlap before any copy is modified. Application uses disposable copies of the reconstructed bytearrays. A separate verifier recomputes each expected value from the decoded record and object table and compares actual bytes, including both rows of each page-split pair. The baseline arrays and executable bytes remained unchanged.

| Measure | Result |
|---|---:|
| Records encountered / supported / planned | 12,104 / 12,104 / 12,104 |
| OFFSET32 / OFFSET16 | 12,103 / 1 |
| Records accounted for by application / independently verified | 12,104 / 12,104 |
| Unique destinations written | 12,097 |
| Cross-page records / page-split relocation pairs | 14 / 7 |
| Unsupported / invalid records | 0 / 0 |
| Conflicting destination overlaps | 0 |
| One-past target address values encoded (not dereferenced) | 1 |
| Executable input changed / original arrays changed | No / No |
| Specimen or reconstructed code executed | No |

Unrelocated and relocated object hashes and representative records, including the only OFFSET16 and both sides of cross-page pairs, are in [`relocation-summary.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e12-le-relocation/relocation-summary.json). Reconstructed content itself is not committed. The unrelocated arrays total 830,874 bytes; the relocated private copies add another 830,874 bytes of byte payload (not a process RSS measurement).

## G5 — Focused negative/boundary tests: PASS

Twelve synthetic tests cover invalid source and target objects; negative and out-of-range effective source locations; truncated records; signed cross-page records; unsupported source encoding; overlapping destinations; 16-bit value overflow; the final legal four-byte destination range; a legal one-past target encoded without dereference; and a late invalid record that rejects planning before original buffers are changed. No general-purpose fixture framework was introduced.

## G6 — Genuine specimen: PASS

The complete relocation run passed with exact counts above. Every unique destination was written once after all rows had passed validation; every record row was then independently verified against the result. The unique 16-bit relocation and all seven cross-page pairs are included in the examples artifact. Full source arrays and relocated bytes remain local and were not committed.

## G7 — Compatibility implications

Reusable evidence from E11 is the bounded LE page/object parser and deterministic unrelocated image reconstruction. E12 contributes a strict subset-specific fixup decoder, two-phase plan/apply behavior, and independent byte verification. A production loader would additionally need address-space ownership, allocation and cleanup, final page permissions, safe temporary write access while relocations are applied, validation against integer and page-table limits, robust error rollback, and protection restoration before CPL3 exposure. Executable pages must not remain writable to the application. Those mechanisms and placement are outside this experiment and require their own authorized design/implementation work.

## G8 — Recommended next experiment (not started)

Recommend **B — Runtime image correlation**. Use the existing DOSBox-X debugger to compare a small bounded set of relocated object bytes with the actual loaded image at known runtime addresses. This addresses the remaining uncertainty that preferred object bases and the nested-MZ page-data interpretation match the real extender's mapping. It would not prove ProtoOS loading, isolation, full game startup under ProtoOS, or DOS4GW replacement. No next milestone was started.

## Reproduction

From the repository root in PowerShell, with the original specimen at the existing private path:

```powershell
py tools/retro/test_e11_le_probe.py -v
py tools/retro/test_e12_le_relocate.py
py tools/retro/e12_le_relocate.py "$env:LOCALAPPDATA\ProtoOS\e10\game\DOOM.EXE" --output "$env:TEMP\e12-relocation-summary.json"
```

The E12 command prints a JSON summary when `--output` is omitted. It reads the executable and writes only the requested summary plus private in-memory arrays; it does not create reconstructed or relocated binaries.

## Evidence and limitations

The focused commands, host/Python versions, output summary, examples and SHA-256 manifest are under [`evidence/e12-le-relocation/`](evidence/e12-le-relocation/). Python syntax validation, JSON parsing, E11 regression, E12 unit tests and `git diff --check` were run. There was no QEMU or kernel verification because this host-only experiment has no kernel path in scope: **NOT APPLICABLE — no kernel/boot path is in scope.**
