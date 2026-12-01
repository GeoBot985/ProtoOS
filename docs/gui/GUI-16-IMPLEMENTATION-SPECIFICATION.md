# ProtoOS — GUI-16
## LE Fixup Decoding and Relocation Feasibility

**Status:** Approved for implementation  
**Baseline:** `cd33ed04da7fa330d15698a455fb1c4ad2ab3c88`  
**Branch:** `codex/gui-16-le-fixups`  
**Milestone type:** Host-only executable-format feasibility  
**Target format:** 386 Linear Executable (LE)  
**Language:** Python, reusing GUI-15 infrastructure  
**Integration:** Draft PR; independent review; owner-controlled merge

---

## 1. Objective

Implement a bounded LE fixup-record decoder and demonstrate correct relocation application against a small, independently verified synthetic executable image.

The milestone must answer:

1. How are LE fixup records encoded?
2. Which source and target forms can be safely decoded?
3. How are internal object references resolved?
4. How are relocation values calculated?
5. How do fixups interact with LE page boundaries?
6. Which fixup types are actually present in Psycho Pinball?
7. Which relocation requirements remain unsupported?

**Primary deliverable:** A verified relocation model operating entirely on host-managed, non-executable byte buffers.

GUI-16 must not introduce a ProtoOS executable loader.

## 2. Governance and repository preparation

Before implementation:

1. Verify remote `main` equals the approved GUI-15 baseline.
2. Create an isolated worktree and branch.
3. Commit this specification first.
4. Preserve the original checkout and unrelated untracked artifacts.
5. Keep GitHub Actions disabled, including all 11 existing workflows.
6. Do not modify the kernel, GUI, DOS16 interpreter or runtime process model.
7. Do not modify existing architecture contracts.

Applicable decisions include AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011.

OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open.

No permanent executable ABI, relocation service interface, memory ownership contract or component placement is authorized.

## 3. Existing implementation

Reuse:

`tools/dos_executable_inspector.py`

`tools/le_image_layout.py`

The GUI-15 validator already provides:

- LE header validation.
- Object metadata.
- Physical and logical page mappings.
- File-backed and zero-filled ranges.
- Entry and stack references.
- Fixup section boundaries.
- Per-page fixup record ranges.
- Input and metadata size limits.

Do not reproduce this parsing logic in a separate incompatible implementation.

Create:

`tools/le_fixup_decoder.py`

Optionally create a separate, narrowly scoped module:

`tools/le_relocation_experiment.py`

Prefer separating fixup decoding from relocation application so each can be verified independently.

Preserve existing inspector and GUI-15 JSON contracts.

## 4. Format semantics

Use published format documentation and Open Watcom declarations.

Primary references:

- Open Watcom `exeflat.h`.
- Open Watcom LE dump/inspection implementation.
- IBM OS/2 Linear Executable format specification.
- Existing GUI-15 source and reports.

Document the exact specification section or source declaration used for every supported record form.

Distinguish:

- Fixup source type.
- Source flags.
- Target type.
- Target flags.
- Source offset or source-offset list.
- Target object/module.
- Target offset or ordinal.
- Additive values.
- Internal chaining.
- Cross-page relocation semantics.

LE and LX must not share record assumptions without explicit verification.

### Critical requirement

Record-length parsing must be correct even where the actual relocation operation is unsupported.

If a record cannot be safely decoded or its length determined, stop decoding the affected page, report its exact offset and reason, and mark coverage incomplete.

Never resynchronize by blindly scanning for plausible record headers.

## 5. Decoder implementation

Implement a deterministic fixup decoder.

It should accept a previously validated LE load plan and the original bounded input bytes.

### Initial supported decode forms

Prioritize:

- Internal reference target type.
- 16-bit target offsets.
- 32-bit target offsets.
- 32-bit source offsets.
- 16-bit source offsets.
- 32-bit self-relative source offsets, if the semantics are independently established.
- Source-offset lists.
- Additive records.

These are target capabilities, not permission to approximate unspecified semantics.

Other record forms may be decoded to structured unsupported records when their complete length is known.

### Unsupported forms

Explicitly classify, as applicable:

- Imported references by ordinal.
- Imported references by name.
- Internal references through entry tables.
- Internal chaining.
- Selector and far-pointer forms not yet implemented.
- Alias-dependent references.
- Unknown or reserved source/target flags.

An unsupported record must not accidentally be treated as an ordinary internal fixup.

## 6. Decoder output

Introduce a versioned JSON schema:

`protoos-le-fixup-analysis-v1`

Suggested structure:

```json
{
  "schema": "protoos-le-fixup-analysis-v1",
  "execution_performed": false,
  "relocations_applied_to_input": false,
  "status": "DECODE_COMPLETE",
  "pages": [],
  "records": [],
  "counts_by_source_type": {},
  "counts_by_target_type": {},
  "unsupported_features": [],
  "errors": []
}
```

Statuses should distinguish:

- `DECODE_COMPLETE`
- `DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES`
- `DECODE_PARTIAL`
- `MALFORMED_FIXUP_STREAM`
- `UNSUPPORTED_IMAGE_LAYOUT`

For every decoded record, retain:

- Record file offset.
- Record length.
- Associated logical page.
- Source type and flags.
- Source offset or offsets.
- Target type and flags.
- Target object reference.
- Target offset, if applicable.
- Additive value, if applicable.
- Whether the record is supported for relocation.
- Any uncertainty or unsupported feature.

Do not emit original code or commercial data bytes.

## 7. Page-boundary handling

Fixups are associated with LE logical pages, but a relocation source may straddle a page boundary.

Correctly distinguish:

- Page-relative offsets.
- Signed source-offset representations, where required.
- Source lists.
- Fixup width.
- Destination object offset.
- The actual bytes being modified.

Do not assume a relocation always lies entirely within its associated page.

The decoder must validate that each source resolves to a legitimate destination byte range.

For the relocation experiment, either implement a documented cross-page case correctly or classify it as unsupported.

Never truncate a fixup to fit within one page.

## 8. Internal target resolution

For a supported internal reference, resolve the target against the LE object layout.

Inputs:

- Target object index.
- Target offset.
- Object relocation base.
- Chosen synthetic load base or explicitly supplied object placement.

Outputs:

- Target object/offset.
- Computed target address.
- Required relocation width.
- Overflow status.
- Required value encoding.

Do not assume the preferred LE object bases are necessarily the eventual ProtoOS load addresses.

Use an explicit, deterministic address-placement model for the experiment.

Validate that:

1. Target object exists.
2. Target offset is legal.
3. Address computation does not overflow.
4. The requested source width can represent the result.
5. Unsupported selectors, aliases and chaining are rejected or identified.

No real selectors or protected-mode address-space objects may be created.

## 9. Synthetic relocation experiment

Construct a small, host-only image using the GUI-15 validated layout mechanism.

Use a self-authored LE fixture containing known relocation sites.

The fixture should include:

- Two logical objects.
- At least two ordinary file-backed pages.
- Known original placeholder bytes.
- At least one internal reference.
- A 16-bit and a 32-bit target-offset form where valid.
- A relocation within one page.
- A relocation requiring page-boundary handling or explicit unsupported classification.
- An additive or source-list variant where supported.

The synthetic payload must consist of inert test data.

### Required demonstration

1. Validate the LE image layout.
2. Decode its fixup records.
3. Construct bounded host-side byte buffers for the selected objects.
4. Apply only supported relocation forms.
5. Compare the modified bytes against independently calculated expected results.
6. Verify all untouched bytes remain unchanged.
7. Verify the original input file remains unchanged.
8. Record exactly which fixups were applied.

Use a non-executable data buffer.

No operating-system executable mapping or guest memory allocation.

### Relocation safety

Use an all-or-nothing policy for the initial experiment.

Before applying changes:

- Validate every selected relocation.
- Validate source ranges.
- Validate target addresses.
- Validate widths and value encodings.
- Detect conflicting writes.
- Confirm output allocation limits.

If any required relocation is malformed or unsupported, do not publish a successful relocation result for that image.

An explicit subset-only experiment may skip unsupported records, but its result must be marked **partial**, never `RELOCATED_COMPLETE`.

## 10. Correctness and independent verification

The test fixture's expected relocation values must not be produced using the production relocation code.

Use independent arithmetic and explicit expected byte values.

Verify:

- Original bytes.
- Relocation target.
- Resulting encoded value.
- Modified destination range.
- All unchanged regions.

The verifier should detect both incorrect writes and missing writes.

Include a second load-placement configuration that changes the computed result where the relocation form permits.

This demonstrates that the relocation model is actually applying address adjustments rather than merely copying fixture constants.

Do not claim support for base relocation behaviour that has not been demonstrated.

## 11. Malformed and unsupported cases

Test at least:

- Truncated fixup record.
- Invalid source type.
- Unsupported target type.
- Invalid target object.
- Invalid source offset.
- Source extending beyond permitted object bytes.
- Target-offset overflow.
- Output-width overflow.
- Invalid source-list count.
- Truncated source list.
- Unsupported internal chaining.
- Cross-page source.
- Overlapping/conflicting writes.
- Fixup record not fully consumed within its declared page-record range.
- Duplicate relocation attempts.
- Unsupported alias or selector requirements.
- Excessive record count.
- Input-size limit.

Keep the test suite focused.

Aim for approximately 15–22 tests, adding further cases only where they cover genuinely different parser or relocation risks.

Retain the existing GUI-15 and DOS inspector test coverage.

Do not run the complete OS regression matrix.

## 12. Psycho Pinball fixup analysis

Use the existing archived specimen:

`Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`

Archive SHA-256:

`fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`

Main executable:

`_P_.EXE`

SHA-256:

`a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`

Verify both hashes before analysis.

GUI-15 established:

- Two LE objects.
- 88 file-backed pages.
- 105 logical object-page mappings.
- Fixup records spanning 117,860 bytes.
- Validated table and page boundaries.
- No import modules declared.

### Required observations

Produce:

1. Total decoded record count.
2. Counts by source type.
3. Counts by target type.
4. Counts by target flags.
5. Counts by logical page.
6. Counts by referenced object.
7. Unsupported record forms.
8. Malformed or undecodable records, if any.
9. Decode coverage in bytes and records.
10. Number of records potentially applicable using the experimental relocation subset.

Keep the commercial executable read-only.

Do not relocate its bytes in place.

A temporary, non-executable host-side relocation experiment against the real image is **not required** and should not be added merely to produce a success metric.

If complete decoding is not possible, report exact verified coverage and the first blocking record.

Do not claim that all fixups are supported because the stream's bounds are valid.

## 13. Resource constraints

Reuse GUI-15's existing 64 MiB input limit and appropriate image-layout bounds.

Add fixed caps for:

- Fixup record count.
- Source-list length.
- Relocation write count.
- Total synthetic output buffer size.
- Number of page-boundary operations.
- JSON record output.

Avoid allocations proportional to untrusted target address values.

Never allocate a full multi-gigabyte image merely because the LE header declares a large relocation base.

Use validated arithmetic for all source/destination offsets.

Malformed inputs must produce controlled failure without partial output being classified as successful.

## 14. ProtoOS implications

Update the compatibility matrix with:

| Capability | Expected outcome |
|---|---|
| MZ / LE identification | Existing |
| Object and page validation | GUI-15 |
| Fixup metadata bounds | GUI-15 |
| Fixup record decoding | GUI-16 |
| Internal relocation arithmetic | GUI-16 experimental subset |
| Synthetic relocation application | GUI-16 |
| Commercial executable relocation | Not established |
| Imports and unsupported fixup forms | Explicitly reported |
| Guest image mapping | Not implemented |
| Protected-mode CPU execution | Not implemented |
| DOS/4GW services | Not implemented |
| Full DOS/game compatibility | Not established |

The report must distinguish **format capability** from **execution capability**.

No permanent architecture decision is made.

## 15. Deliverables

Create:

`docs/gui/GUI-16-IMPLEMENTATION-SPECIFICATION.md`

`docs/gui/GUI-16-IMPLEMENTATION-REPORT.md`

`docs/retro/LE-FIXUP-DECODING-FEASIBILITY.md`

`docs/retro/PSYCHO-PINBALL-FIXUP-ANALYSIS.md`

`docs/retro/GUI-16-LOADER-IMPLICATIONS.md`

`docs/gui/evidence/gui-16/`

Evidence should include:

- Tested source SHA.
- Host environment.
- Synthetic fixture identity.
- Independent expected relocation results.
- Synthetic fixup-decoding JSON.
- Synthetic before/after relocation summary and hashes.
- Psycho Pinball fixup analysis JSON.
- Supported/unsupported record summary.
- Focused test output.
- SHA-256 evidence manifest.

Keep full commercial binaries, resource data, and full disassembly dumps outside Git.

Avoid unnecessary bulk evidence files.

## 16. Acceptance gates

### G0 — Baseline and governance

- Correct GUI-15 baseline.
- Specification committed first.
- Isolated branch/worktree.
- No architecture contract changes.

### G1 — Fixup decoder

- Correct supported record lengths.
- Correct internal target interpretation.
- Correct page association.
- Explicit unsupported classifications.
- Bounded input handling.

### G2 — Synthetic relocation

- Host-side inert buffers only.
- Correct supported relocation writes.
- Independently checked expected bytes.
- Original file unchanged.

### G3 — Safety and malformed input

- Truncated and malformed records rejected.
- Overflow handled.
- Conflicting writes detected.
- No uncontrolled allocation.
- No partial success reported as complete.

### G4 — Real-world analysis

- Verified Psycho Pinball executable.
- Actual fixup records assessed.
- Counts and coverage reported.
- Unsupported features identified.
- No commercial binary modified or executed.

### G5 — Compatibility

- Existing GUI-15 validator tests pass.
- Existing DOS inspector tests pass.
- Existing public JSON contracts preserved.

### G6 — Evidence

- Deterministic output.
- Source-pinned reports.
- Reproducible commands.
- Verified evidence hashes.
- Explicit confidence and limitations.

### G7 — Architecture discipline

- No guest execution.
- No kernel changes.
- No executable memory mapping.
- No DOS/4GW implementation.
- No process ABI or permanent loader selection.
- No GitHub Actions runs.

## 17. Stop conditions

Stop the affected experiment if:

- Record semantics cannot be established from authoritative format references.
- A record's length cannot be determined safely.
- The synthetic fixture cannot be independently verified.
- Full relocation requires unresolved selector or import semantics.
- Commercial executable analysis requires patching the source file.
- A permanent kernel or process contract would be necessary.
- The work expands into protected-mode execution.
- The output would misrepresent partial decode coverage as complete.

A partially decoded, accurately classified fixup stream is preferable to an incorrectly accepted executable.

## 18. Completion

GUI-16 succeeds when Codex demonstrates:

1. Correct decoding of a documented LE fixup subset.
2. Correct relocation of an independently verifiable synthetic image.
3. Safe rejection or classification of malformed and unsupported records.
4. Evidence-backed identification of the fixup forms present in Psycho Pinball.
5. A clear account of what remains necessary for a future loader.

Push the branch and open a draft PR for independent review.

Do not merge automatically.

**No full DOS/4GW implementation, guest execution, QEMU gameplay testing or historical OS regression matrix is authorized.**