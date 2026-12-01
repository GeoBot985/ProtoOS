# ProtoOS — GUI-17
## Complete LE Relocation Feasibility

**Status:** Authorized for Codex implementation  
**Baseline:** `4aa49d94aabad87ae7f674edbde79fe638567265`  
**Branch:** `codex/gui-17-complete-le-relocation`  
**Type:** Bounded host-side executable-format feasibility  
**Primary target:** Psycho Pinball `_P_.EXE`  
**Implementation:** Python, extending GUI-15/16 tooling  
**Integration:** Draft PR, independent review, owner-controlled merge

---

## 1. Objective

Determine whether the entire Psycho Pinball LE image can be reconstructed and relocated correctly in non-executable host memory.

GUI-16R established:

- 2 LE objects.
- 88 file-backed pages.
- 105 logical object-page mappings.
- 15,700 independently matched fixup records.
- 15,693 `OFFSET32` records.
- 7 `selector16` records.
- 26 records requiring cross-page treatment.
- All targets referencing objects 1 or 2.
- No identified imports, source lists, additive records, internal chaining or unknown record types in this executable.

The existing experimental subset covers 15,667 records.

GUI-17 must investigate the remaining 33 records and determine whether a complete relocation is feasible.

**Success means obtaining a verified, fully relocated host-side image. It does not mean the executable can run under ProtoOS.**

## 2. Governance

Before beginning:

1. Verify the exact remote `main` baseline.
2. Create an isolated worktree and branch.
3. Commit this specification first.
4. Preserve GUI-16R code and evidence history.
5. Keep all 11 GitHub Actions workflows disabled.
6. Leave unrelated worktrees, caches and untracked artifacts untouched.
7. Do not change kernel, GUI, DOS16 execution or architectural contracts.

Applicable decisions: AD-003, AD-005/009, AD-006, AD-008 and AD-011.

OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open.

No permanent loader, selector allocator, GDT layout, process memory model, ABI or DOS/4GW compatibility architecture is approved.

## 3. Existing implementation

Reuse and extend:

- `tools/dos_executable_inspector.py`
- `tools/le_image_layout.py`
- `tools/le_fixup_decoder.py`
- `tools/le_relocation_experiment.py`

The GUI-16R decoder is authoritative for the currently verified specimen interpretation, subject to continuing verification against external format references.

Do not introduce competing LE parsers.

Separate three operations:

1. Decode relocation records.
2. Construct and validate a relocation plan.
3. Apply the plan to private inert buffers.

All three must be independently testable.

Preserve existing JSON schemas and test behaviour where possible. Version new output structures explicitly.

## 4. Experiment A — Cross-page relocations

Investigate the 26 cross-page `OFFSET32` records in Psycho Pinball.

GUI-16R identified repeated fixup records associated with neighboring logical pages, including a positive offset near the end of one page and a negative offset in the following page.

### Required investigation

For each relevant record:

- Identify the owning object.
- Identify the associated logical page.
- Decode the signed page-relative source offset.
- Determine the actual four-byte destination range.
- Identify any corresponding record on the adjacent page.
- Compare target object, target offset and flags.
- Determine whether the pair describes one logical relocation.
- Identify whether the target bytes cross a physical file-page or logical object boundary.

Do not assume all 26 records form 13 pairs until independently verified.

### Correctness requirements

A cross-page fixup must be applied as **one logical write** if the two records are confirmed to represent the same destination relocation.

Avoid writing the same destination twice.

Reject:

- Conflicting duplicate records.
- Mismatched target values.
- Invalid continuation offsets.
- Cross-object destination ranges.
- Missing or inconsistent continuation records where required.
- Destination bytes outside the owning object's virtual size.
- Unsupported page representations.
- Unsupported source/target flag combinations.

If the records are not genuinely paired, use the format's verified semantics rather than forcing a pairing model.

### Independent verification

Construct an inert synthetic fixture containing a four-byte relocation spanning two pages.

Verify:

- Source bytes before relocation.
- Logical destination offset.
- Target address calculation.
- Correct four replacement bytes.
- Unchanged surrounding bytes.
- Exact number of logical writes.
- Correct interpretation under two distinct object placements.

Verify against an independently implemented reference or externally calculated expected bytes.

## 5. Experiment B — Selector16 relocations

Psycho Pinball contains seven internal `selector16` fixups.

GUI-16R established that these records contain a target object reference without a target-offset field.

GUI-17 must investigate the meaning of the 16-bit selector value to be written.

### Experimental selector model

Use an explicit synthetic selector mapping supplied by the test harness.

For example, the harness may provide:

```text
Object 1 → selector 0x28
Object 2 → selector 0x30
```

These are arbitrary test values, not proposed ProtoOS GDT entries or actual DOS/4GW selectors.

Requirements:

1. Establish the applicable LE selector-fixup semantics from documented implementations.
2. Resolve target objects through the supplied selector mapping.
3. Validate selector width and encoding.
4. Apply a two-byte selector relocation to a synthetic destination.
5. Repeat under an alternate selector mapping.
6. Verify resulting bytes independently.
7. Reject missing, invalid and out-of-range selector assignments.

Do not infer a selector's correct runtime value from its object number.

Do not implement a GDT, LDT, segment descriptor or privilege model.

### Commercial-image interpretation

Determine whether all seven Psycho Pinball selector relocations can be represented by the experimental selector model.

If so, their application may proceed in the private host-side image using clearly labeled hypothetical selector values.

**The resulting image would be fully relocated under that model, not proven equivalent to DOS/4GW's actual selector assignments.**

## 6. Experiment C — Complete synthetic relocation

Extend the self-authored GUI-16 specimen.

It must exercise:

- Ordinary internal `OFFSET32` relocation.
- 16-bit selector relocation.
- Verified cross-page relocation.
- At least two object placements.
- At least two selector mappings.
- Object zero-fill.
- Correct entry and stack metadata retention.

Use independently calculated expected bytes.

The experiment must validate every relocation before applying any write.

### Atomicity

Use an all-or-nothing approach:

1. Validate image layout.
2. Decode complete fixup stream.
3. Resolve every required target.
4. Resolve selectors.
5. Validate source ranges.
6. Resolve cross-page duplicates.
7. Detect conflicts.
8. Validate resulting values.
9. Allocate bounded inert buffers.
10. Materialize pages and zero-fill.
11. Apply relocations.
12. Verify final buffers.

If any required relocation is unsupported or ambiguous, do not report `RELOCATED_COMPLETE`.

No partial buffer mutation may be presented as successful complete relocation.

## 7. Experiment D — Psycho Pinball image relocation

Use the existing local archive.

Archive SHA-256:

`fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`

Executable `_P_.EXE` SHA-256:

`a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`

Verify both before use.

The executable must remain outside Git and must not be modified on disk.

### Permitted operation

A **temporary host-side relocation of the commercial image into private, non-executable bytearrays is authorized** for this controlled experiment.

No relocated commercial-image bytes may be committed.

Use explicit test placements and selector values.

The tool must record:

- Source hash.
- Object placement addresses.
- Synthetic selector assignments.
- Number of decoded records.
- Number of logical relocation operations.
- Number of merged cross-page representations.
- Number of selector writes.
- Number of unsupported or unresolved records.
- Number of conflicts.
- Number of successful writes.
- Aggregate verification status.
- Before/after object SHA-256 hashes.

Object hashes are permitted evidence; object contents are not.

### Success criteria

Report `RELOCATED_COMPLETE` only if:

- All 15,700 records have been accounted for.
- Every required logical relocation has a verified interpretation.
- Cross-page representations are correctly consolidated.
- All selector values are explicitly supplied and valid.
- Every required write is applied.
- No relocation conflicts remain.
- The resulting private buffers pass independent byte-level checks.
- No bytes outside intended relocation destinations change.
- The original executable is unchanged.

Do not assume the number of applied writes equals the number of records. Cross-page duplicate representations may change that relationship.

### Failure criteria

If the attempt cannot safely complete:

- Return `RELOCATED_PARTIAL` or `RELOCATION_BLOCKED`.
- Identify the exact unresolved records.
- Report the supported proportion.
- Preserve all previous validated findings.
- Do not invent semantics to achieve a complete result.

## 8. Independent relocation verification

This is the most important acceptance requirement.

Do not calculate expected results solely by calling the production relocation implementation a second time.

Use one or more independent methods:

- A separately implemented reference LE relocation algorithm.
- Published LE/DOS extender relocation behaviour.
- Independent arithmetic and byte-level fixture expectations.
- A small, independent verifier with its own write-resolution logic.

The verifier must not merely compare hashes produced by the same algorithm.

For the commercial-image experiment, independently reconstruct the expected relocation write set from the validated record stream and compare it with the actual write set.

If a fully independent commercial-image verifier is unavailable, clearly limit the acceptance claim.

Retain source-version and executable-hash pins for every analysis.

## 9. Address and selector separation

Treat object placement and selector assignment as independent experiment parameters.

A loader may need both:

- An object's base linear address.
- A selector referring to a descriptor for that object.

These are not interchangeable.

The test harness must not derive selectors automatically from addresses unless that relationship is explicitly specified as a synthetic test convention.

Validate:

- 32-bit target address overflow.
- Selector width overflow.
- Object-placement overlaps.
- Invalid target-object references.
- Source and target range violations.
- Inconsistent placement models.

No permanent ProtoOS memory or segmentation architecture is established.

## 10. Resource and isolation limits

Retain:

- Existing 64 MiB file input cap.
- GUI-15 object and page bounds.
- Fixup record count limits.
- Source-list limits.
- Synthetic buffer limits where applicable.

The real Psycho Pinball image is small enough to test using bounded host buffers.

Do not increase allocation limits indiscriminately.

Use a separate explicit cap for total materialized object bytes and preflight it before allocation.

Prohibited:

- Executable host mappings.
- Native execution of image contents.
- Guest instruction execution.
- Running DOS4GW.
- Host dynamic loading of commercial code.
- Modified commercial executable files.
- Writing relocated image files to the repository.
- Arbitrary memory allocation based on untrusted preferred-base addresses.

Host-side Python data buffers are permitted.

## 11. Testing

Keep testing proportionate to the scope.

### Focused positive cases

- Normal `OFFSET32`.
- Selector16 with two mappings.
- Cross-page relocation spanning exactly two pages.
- Correct duplicate-record consolidation.
- Alternate object placements.
- Alternate selector assignments.
- Complete synthetic relocation.
- Original input preserved.
- Untouched bytes unchanged.

### Focused negative cases

- Missing selector.
- Invalid selector value.
- Incorrect cross-page pairing.
- Conflicting overlapping writes.
- Source outside object.
- Target outside object.
- Unsupported fixup type.
- Placement overflow.
- Selector overflow.
- Partial or truncated record.
- Materialization limit exceeded.
- Unsupported page source.
- Inconsistent decoded record count.

Reuse all existing GUI-16R, GUI-15 and DOS-inspector tests.

Add only the necessary focused GUI-17 tests, approximately 12–18.

No full kernel, QEMU, GUI or historical regression matrix is required.

## 12. Result classification

Use explicit outcome statuses:

- `RELOCATED_COMPLETE`
- `RELOCATED_COMPLETE_SYNTHETIC_SELECTORS`
- `RELOCATED_PARTIAL`
- `RELOCATION_BLOCKED`
- `MALFORMED_IMAGE`
- `UNSUPPORTED_FIXUP_SEMANTICS`

For the real commercial image, prefer `RELOCATED_COMPLETE_SYNTHETIC_SELECTORS` when all records are successfully applied using hypothetical selector assignments.

That status must not be shortened to an unqualified claim of DOS/4GW compatibility.

Include both record coverage and logical write coverage.

## 13. Deliverables

Create:

`docs/gui/GUI-17-IMPLEMENTATION-SPECIFICATION.md`

`docs/gui/GUI-17-IMPLEMENTATION-REPORT.md`

`docs/retro/LE-CROSS-PAGE-RELOCATION-ANALYSIS.md`

`docs/retro/LE-SELECTOR-RELOCATION-FEASIBILITY.md`

`docs/retro/PSYCHO-PINBALL-COMPLETE-RELOCATION.md`

`docs/retro/GUI-17-LOADER-READINESS.md`

`docs/gui/evidence/gui-17/`

Evidence must include:

- Tested source SHA.
- Synthetic fixture identity.
- Independent expected relocation results.
- Cross-page pair analysis.
- Selector-model parameters.
- Synthetic relocation outcome.
- Commercial-image relocation summary.
- Record and write counts.
- Object hashes.
- Focused test results.
- Verified SHA-256 manifest.

Do not include relocated commercial buffers or game assets in Git.

## 14. Loader-readiness assessment

Produce a concise readiness matrix.

| Capability | Expected status |
|---|---|
| MZ/LE structural parsing | Existing |
| Object/page validation | Existing |
| Fixup decoding | GUI-16R |
| OFFSET32 relocation | GUI-17 |
| Cross-page relocation | GUI-17 |
| Selector relocation | GUI-17 experimental |
| Complete host-side image relocation | GUI-17 target |
| Guest allocation and protection | Not implemented |
| Actual segment selectors/GDT/LDT | Not implemented |
| Protected-mode CPU execution | Not implemented |
| DOS/4GW runtime | Not implemented |
| DOS/BIOS hardware services | Not implemented |
| Game execution under ProtoOS | Not established |

Distinguish a **relocation-ready image** from an **execution-ready process**.

The report may identify one next feasible implementation experiment, but it must not start it.

## 15. Acceptance gates

### G0 — Governance
Correct baseline, spec-first commit, isolated branch and unchanged architecture contracts.

### G1 — Cross-page semantics
Independently justified record pairing and correct logical destination resolution.

### G2 — Selector semantics
Correct synthetic selector model with independent byte verification.

### G3 — Complete synthetic image
All relocations applied, zero unresolved records and verified output.

### G4 — Psycho Pinball
Entire LE fixup stream accounted for, complete host-side relocation attempted, precise result classification.

### G5 — Safety
No commercial input modification, executable mapping or code execution.

### G6 — Compatibility
All existing relevant tests pass; previous JSON consumers remain compatible.

### G7 — Evidence
Source-pinned reports, verified hashes, reproducible commands and no unsupported completeness claims.

### G8 — Architecture
No permanent loader, memory, segmentation, DOS/4GW or process execution decisions.

## 16. Stop conditions

Stop the affected experiment if:

- Cross-page semantics cannot be independently established.
- Selector behaviour is insufficiently understood for even the synthetic model.
- The independent verifier cannot establish relocation correctness.
- A real game run would be needed to validate a claimed selector value.
- The relocation implementation requires executable memory.
- The test would require unauthorized kernel or process changes.
- The commercial image would need to be modified on disk.
- The fixup stream contains records outside the documented supported subset.

A correct partial result is preferable to an unverified complete result.

## 17. Completion

GUI-17 is complete when it can answer:

**Can we correctly construct and fully relocate Psycho Pinball's LE image in bounded, non-executable host memory using explicitly modeled object placements and selectors?**

If yes, provide reproducible evidence.

If no, identify the exact remaining obstacle.

Push an isolated branch and open a draft PR for independent review.

Do not merge automatically.

Do not begin protected-mode execution, DOS/4GW emulation, native guest loading or kernel integration.

**The next architectural decision belongs to the owner after GUI-17 review.**