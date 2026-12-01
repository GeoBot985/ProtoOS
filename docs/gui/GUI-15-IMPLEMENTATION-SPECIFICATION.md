# ProtoOS — GUI-15
## LE Image Layout and Loading Feasibility

**Status:** Approved for implementation  
**Starting baseline:** `b61d18d2a364b940232b097e29bc33baf3f4325b`  
**Branch:** `codex/gui-15-le-layout`  
**Milestone type:** Bounded host-side executable-format feasibility  
**Target format:** 386 Linear Executable (LE)  
**Implementation language:** Python, reusing existing inspector infrastructure  
**Integration:** Draft PR; independent review; owner-controlled merge

---

## 1. Objective

Demonstrate that ProtoOS tooling can interpret and validate the structural information necessary to prepare a 386-targeted LE executable image for loading.

The implementation must produce a deterministic, bounded, non-executing **image load plan**.

A valid load plan describes:

- Executable identity.
- Logical objects.
- Object sizes and attributes.
- Object page assignments.
- Logical-to-file page relationships.
- File-backed and uninitialized data regions.
- Entry-object and entry-offset references.
- Stack-object and stack-offset references.
- Fixup table locations and bounds.
- Unsupported features requiring future implementation.

The milestone must establish whether the parsed executable is structurally valid within the supported subset.

**No guest memory allocation, executable mapping or instruction execution is permitted.**

GUI-15 is a feasibility experiment, not the production ProtoOS loader.

## 2. Governance and development constraints

Before development:

1. Confirm remote `main` matches the approved baseline.
2. Create an isolated branch/worktree.
3. Commit this specification before implementation.
4. Preserve unrelated worktrees and untracked artifacts.
5. Leave GitHub Actions and all 11 workflows disabled.
6. Avoid changes to kernel, GUI, DOS16 execution or architecture contracts.

Existing architectural decisions remain authoritative, particularly:

- AD-003 — Isolation.
- AD-005/AD-009 — Bounded evidence-led development.
- AD-006 — Selective compatibility.
- AD-008 — Core/auxiliary separation.
- AD-011 — Claim-specific evidence.

OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open.

No permanent decision concerning executable loading, protected-mode execution, process memory or service placement is authorized.

## 3. Existing implementation

The repository already contains:

`tools/dos_executable_inspector.py`

It currently supports:

- DOS MZ recognition.
- MZ header and relocation-table checks.
- LE/LX signature identification.
- Basic LE/LX header fields.
- Object-table extent validation.
- Page-map extent validation.
- Input-size limits.
- JSON reporting.

Reuse this implementation where appropriate.

Do not duplicate its MZ detection and basic header parsing in an independent competing parser.

Prefer adding a narrowly scoped module:

`tools/le_image_layout.py`

The existing inspector may call the new module or expose its results through a controlled option.

Keep existing JSON consumers backward compatible. Version any changed output schema explicitly.

## 4. Format reference

Use authoritative format declarations and published documentation to identify LE field offsets and structures.

Primary implementation references:

- Open Watcom `exeflat.h`.
- IBM OS/2 16/32-bit object-module format documentation.
- Existing ProtoOS GUI-12R and GUI-14 format observations.

Important distinctions:

- LE and LX share related headers but differ in page-map interpretation.
- Object-table entries are 24 bytes.
- LE page-map entries are four bytes.
- Relocation/fixup information is not the same as ordinary MZ relocations.
- Table offsets may be relative to the LE header, while some data-related offsets follow different rules.

**Verify the reference base of every field before implementing its arithmetic.**

Do not reuse LE offset calculations for LX without explicit format-specific handling.

GUI-15 targets LE. LX must remain unchanged and outside the new load-plan implementation unless a small shared correction is necessary.

## 5. Synthetic LE specimen

Create a small, self-authored or permissively licensed LE test specimen.

The preferred fixture contains:

- Valid MZ wrapper.
- Structurally valid LE header.
- 386 CPU declaration.
- At least two logical objects.
- Code/data-style object attributes.
- Multiple logical pages.
- Valid page-map references.
- A partial final page or equivalent supported boundary case.
- Valid entry and stack references.
- A minimal, well-formed fixup structure or explicitly empty fixup data.

The fixture must be independently verifiable against the LE format reference.

Do not merely create bytes that the current parser accepts.

Prefer either:

1. Generating a valid LE file with a documented linker/toolchain; or
2. Constructing an independently checked binary fixture from the published specification.

Any fixture generator should validate its own declared lengths and offsets independently of the production parser.

Record the format assumptions.

Synthetic machine-code bytes may be present but must never execute.

Do not copy commercial executable content into test fixtures.

## 6. Object table validation

Read the LE object table and validate each object's structural fields.

At minimum:

- Virtual size.
- Relocation base address.
- Object flags.
- Page-map starting index.
- Number of assigned pages.
- Reserved fields, where applicable.

For each object:

1. Validate its table-entry bounds.
2. Validate its page-index range.
3. Check that declared page references are representable.
4. Check for invalid or unsupported object attributes.
5. Check arithmetic for overflow.
6. Validate relationships between virtual size and page coverage.
7. Record image-layout inconsistencies.

Do not assume objects are contiguous or ordered by virtual address.

Do not reject legitimate sparse virtual-address layouts solely because they contain gaps.

Where overlapping virtual ranges would be unsafe or unsupported, reject the load plan or mark it unsupported with an explicit reason.

Differentiate structural corruption from valid-but-unsupported object features.

## 7. LE page-map validation

Parse the four-byte LE page-map entries using the correct field semantics.

Validate:

- Page-map table bounds.
- Referenced file-page identifiers.
- Legal special/uninitialized page representations.
- Page count consistency.
- Actual file-backed data range.
- Data-pages offset.
- Partial final-page handling.
- Unsupported page encodings or representations.

Generate a per-object logical page map.

Each record should identify:

- Object index.
- Logical page index.
- Virtual offset within the object.
- File-backed source range, if applicable.
- Valid byte length.
- Uninitialized or zero-filled region, where applicable.
- Any unsupported mapping semantics.

Do not treat every page as a complete, ordinary 4 KiB disk page.

Do not claim a page is loadable unless the referenced file bytes exist and the mapping semantics are supported.

## 8. Entry point and stack validation

Resolve:

- Entry object number.
- Entry offset.
- Stack object number.
- Stack offset.

Validate the object references against the object table.

Ensure the entry point is within a valid logical object and has an appropriate supported relationship to executable object attributes.

Validate the stack reference against its declared object's virtual bounds, accounting for valid stack-boundary conventions.

Report:

- Entry object and offset.
- Candidate linear address using declared object bases.
- Stack object and offset.
- Candidate stack address.
- Validation result.

The reported addresses are **declared-layout calculations**, not actual ProtoOS process addresses.

Do not invent final segment selectors, page-table mappings, physical addresses or process ownership.

## 9. Fixup metadata

Read and validate the extent and relationship of relevant LE fixup structures, including:

- Fixup section bounds.
- Fixup page table.
- Fixup record table.
- Per-page fixup-record ranges where supported.

Verify table offsets and monotonic/bounded page-record ranges according to the format specification.

A valid page table must not be accepted if it references bytes outside the declared fixup section.

Do not silently assume that in-bounds fixup records are semantically valid.

### Explicit boundary

GUI-15 does **not** apply relocations.

Full import resolution, chained fixups, internal reference rewriting, selector creation and protected-mode relocation are outside scope.

Where the validator cannot interpret a record type, classify it as unsupported.

Use a report status such as:

- `VALID_SUPPORTED_LAYOUT`
- `VALID_WITH_UNSUPPORTED_FEATURES`
- `MALFORMED_LAYOUT`
- `UNSUPPORTED_FORMAT`

A format can be structurally valid while not yet being loadable by the supported experimental subset.

## 10. Load-plan output

Produce deterministic JSON with a versioned schema.

Suggested structure:

```json
{
  "schema": "protoos-le-load-plan-v1",
  "format": "LE",
  "execution_performed": false,
  "guest_memory_allocated": false,
  "status": "VALID_SUPPORTED_LAYOUT",
  "objects": [],
  "page_mappings": [],
  "entry": {},
  "stack": {},
  "fixups": {
    "metadata_validated": true,
    "relocations_applied": false
  },
  "unsupported_features": [],
  "errors": []
}
```

Include:

- Input SHA-256.
- Input size.
- Source file identity.
- Inspector version.
- Exact supported-subset description.
- All arithmetic and bounds errors.
- Per-object mapping summary.
- Total declared virtual image size.
- Total file-backed bytes.
- Total uninitialized/zero-fill bytes.

Do not confuse total virtual-address span with total physically committed memory.

No executable code or original commercial content should appear in the JSON.

## 11. Security and resource limits

Treat every executable as untrusted input.

Maintain the existing input-size limit.

Add appropriate bounds for:

- Object count.
- Page count.
- Per-object declared virtual size.
- Aggregate declared virtual size.
- Fixup metadata size.
- JSON output size or record count.

Requirements:

- No unchecked integer arithmetic.
- No out-of-bounds reads.
- No file-driven unbounded allocation.
- No speculative allocation of the declared virtual image.
- No runtime dynamic linking.
- No execution.
- No privileged operations.
- No modification of input files.

Use validated integer arithmetic before computing page-index, table-size and file-offset expressions.

Malformed input must terminate with a controlled diagnostic.

## 12. Test matrix

Use focused tests, not the complete OS regression suite.

### Positive tests

- Valid single-object LE image.
- Valid two-object LE image.
- Noncontiguous object addresses.
- Multiple logical pages.
- Valid partial final page.
- Valid uninitialized/zero-fill representation.
- Valid entry and stack references.
- Valid bounded fixup metadata.

### Negative tests

- Truncated LE header.
- Truncated object table.
- Truncated page map.
- Invalid object page range.
- File page pointing beyond available data.
- Invalid entry object.
- Invalid entry offset.
- Invalid stack object.
- Invalid stack offset.
- Inconsistent fixup offsets.
- Invalid fixup-page ordering.
- Overflow-sized object/page declarations.
- Overlapping unsupported virtual ranges.
- Unsupported page or fixup type.

Consolidate related cases where efficient.

**Target approximately 12–18 focused tests**, with additional tests only when needed to cover distinct high-risk parsing logic.

Maintain the existing 13 DOS inspector tests.

No QEMU boot test is required.

## 13. Real-world comparison

Use the already identified Psycho Pinball executable:

`_P_.EXE`

Previously recorded SHA-256:

`a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`

The user has the original game archive in Downloads.

A static, read-only analysis pass is authorized.

Required rules:

- Verify the archive hash.
- Use the existing bounded extraction procedure.
- Keep commercial executables outside Git.
- Run the LE load-plan validator against `_P_.EXE`.
- Record validated object, page, entry and stack metadata.
- Record unsupported features precisely.
- Do not alter or execute the game.

A valid synthetic test fixture does not establish compatibility with this real executable.

Likewise, the real executable must not be used to weaken the validator until it accepts malformed structures.

If `_P_.EXE` exposes unsupported but structurally valid features, report them as such.

## 14. Comparison with ProtoOS

Update the compatibility analysis with these distinctions:

| Capability | Status to establish |
|---|---|
| MZ header recognition | Existing |
| LE header recognition | Existing |
| Object layout validation | GUI-15 |
| Page-map validation | GUI-15 |
| Entry/stack validation | GUI-15 |
| Fixup metadata validation | GUI-15 |
| Relocation application | Not implemented |
| Guest image allocation | Not implemented |
| Protected-mode CPU execution | Not implemented |
| DOS/4GW runtime services | Not implemented |
| DOS file and hardware compatibility | Outside scope |

Explain the remaining work between a valid load plan and executable guest code.

Do not equate successful static validation with a bootable or executable LE program.

## 15. Deliverables

Create:

`docs/gui/GUI-15-IMPLEMENTATION-SPECIFICATION.md`

`docs/gui/GUI-15-IMPLEMENTATION-REPORT.md`

`docs/retro/LE-IMAGE-LAYOUT-FEASIBILITY.md`

`docs/retro/PSYCHO-PINBALL-LE-LAYOUT-REPORT.md`

`docs/gui/evidence/gui-15/`

The evidence directory must contain:

- Source-pinned environment information.
- Synthetic specimen provenance.
- Synthetic validation JSON.
- Malformed-fixture test results.
- Psycho Pinball LE layout JSON.
- Supported/unsupported feature summary.
- Host test output.
- SHA-256 manifest.

Use exact commit SHAs for the tested source and subsequent evidence-only commits.

## 16. Acceptance gates

### G0 — Baseline and design

- Correct GUI-14 baseline.
- Specification committed first.
- Isolated development branch.
- No architectural contract changes.

### G1 — Valid synthetic LE

- Independent valid fixture.
- Correct object interpretation.
- Correct page map.
- Correct entry/stack resolution.

### G2 — Malformed inputs

- All required bounds checks.
- Controlled rejection.
- No excessive allocation.
- Unsupported features distinguished from corruption.

### G3 — Fixup structures

- Fixup metadata correctly located.
- Bounds and page-record relationships validated.
- No relocation application.

### G4 — Real executable

- Psycho Pinball `_P_.EXE` statically inspected.
- Hash matches the established specimen.
- Actual supported/unsupported layout findings recorded.
- No commercial bytes committed.

### G5 — Existing compatibility

- Existing inspector tests pass.
- Existing public inspector behaviour remains compatible.
- No changes to DOS16 or GUI execution.

### G6 — Evidence

- Reproducible command lines.
- Source-pinned JSON.
- Evidence hashes.
- No unsupported loadability claims.
- No GitHub Actions execution.

### G7 — Architecture discipline

- No guest execution.
- No actual memory mapping.
- No loader contract established.
- No protected-mode or DOS/4GW implementation.
- Open architectural questions preserved.

## 17. Stop conditions

Stop and report if:

- The available references are insufficient to determine a field's actual semantics.
- The fixture cannot be independently validated.
- A required fixup type would force extensive relocation implementation.
- Real executable analysis requires changing commercial game files.
- A permanent ABI or memory model must be selected.
- The scope expands into kernel or protected-mode execution.
- The existing parser's behaviour would be broken without a bounded migration.

Do not invent format semantics to satisfy tests.

A partially supported but correctly identified LE image is preferable to a misleading claim of full validity.

## 18. Completion

GUI-15 succeeds when Codex can demonstrate that:

1. A small, independently valid 386 LE specimen produces a correct, bounded image load plan.
2. Malformed layouts are rejected safely.
3. Psycho Pinball's actual LE executable can be statically assessed against that supported subset.
4. Remaining loader, relocation and execution requirements are explicitly identified.

Push the branch and open a draft PR.

Do not merge without independent review or begin implementing guest execution.

**No QEMU execution, GUI changes, DOS4GW implementation or full historical regression matrix is authorized.**