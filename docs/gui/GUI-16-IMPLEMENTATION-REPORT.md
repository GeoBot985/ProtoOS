# GUI-16 — LE Fixup Decoding and Relocation Feasibility

**Outcome:** PASS for a bounded, documented LE fixup subset. The synthetic relocation experiment passed with a deliberately partial result. The complete Psycho Pinball fixup stream was decoded but contains numerous unsupported forms and invalid references; no commercial relocation or execution was attempted.

## Commit pins

- Approved `main` baseline: `cd33ed04da7fa330d15698a455fb1c4ad2ab3c88`.
- Specification-first commit: `1f25de16e0c8b4abd24c4fd6139573aa53c19d2d`.
- Initial implementation and focused tests: `0b76f7710efcc649f8b2934768dbd713eb61d08f`.
- Boundary-cap hardening and focused test: `5f794af2b6030e853d8dda09bf93bb4fb33182a4`.
- **Final tested source SHA:** `5f794af2b6030e853d8dda09bf93bb4fb33182a4`.
- Evidence/report commits follow this tested source and contain no parser, relocation or test implementation changes.

## What changed

Added `tools/le_fixup_decoder.py`, which consumes the GUI-15 validated LE plan and bounded original bytes. It decodes all page-scoped record extents in order, stops on an unknown record layout or truncation without resynchronizing, emits no executable bytes, and classifies relocation suitability separately from successful record decoding. The parser follows Open Watcom's LE/NE/LX dump routine for record ordering and field widths; only the documented and independently exercised subset is marked relocation-capable. IBM's cited document describes LX, so it is used only as a cross-check and does not establish LE semantics.

Added `tools/le_relocation_experiment.py`. It validates the selected record set, object placement, target and source ranges, width, overlaps, and output cap before writing to private Python `bytearray` buffers. No guest memory or executable mapping is created. The two-object synthetic fixture contains five records, including OFFSET16 with an additive value and a page-crossing pair. Those are decoded but excluded from the applied subset because those LE application semantics are not independently established here. The experiment applies records 0 and 2 only and is labelled `RELOCATED_PARTIAL` for both placements.

The real `_P_.EXE` analysis decodes 15,697 records over all 117,860 record bytes and all 88 page ranges. It reports 15,596 records/rows as candidates for the narrow experimental subset; the remaining 101 records are not candidates. This is not a claim that the game is loadable: target references outside the two-object table, cross-page cases, internal-additive arithmetic, alias/chaining, imports, entry references and non-offset source forms remain unsupported. No commercial bytes were modified or executed.

## Acceptance gates

| Gate | Result | Evidence |
|---|---|---|
| G0 baseline/spec/governance | PASS | Exact GUI-15 baseline; spec was committed first; isolated worktree; architecture documents unchanged. |
| G1 decoder | PASS for bounded subset | Complete page-range decoding; no blind resynchronization; unsupported types and semantic issues remain explicit. |
| G2 synthetic relocation | PASS, partial by design | Selected records 0 and 2 applied to bounded inert buffers under two placements; literal expected bytes independently checked. |
| G3 malformed and safety cases | PASS | Truncation, counts, flags, invalid references, bounds, overflow, conflicts, unsupported cross-page and size caps covered. |
| G4 Psycho Pinball | PASS static analysis | Archive/executable hashes verified; 15,697 records and 117,860 bytes decoded; no binary execution or mutation. |
| G5 compatibility | PASS | 24 GUI-16 tests, 17 GUI-15 layout tests and 13 DOS inspector tests pass. |
| G6 evidence | PASS | Source-pinned JSON, host output, environment, verification notes and evidence manifest. |
| G7 architecture discipline | PASS | Host-only parsing and inert buffers; no kernel, GUI, DOS/4GW, ABI, process-model or contract changes; no Actions runs. |

## Verification at the tested source SHA

- `py -m unittest discover -s tools -p 'test_le_fixup_decoder.py' -v` — 25 tests, PASS.
- `py -m unittest discover -s tools -p 'test_le_image_layout.py' -v` — 17 tests, PASS.
- `py -m unittest discover -s tools -p 'test_dos_executable_inspector.py' -v` — 13 tests, PASS.
- `py tools/fixtures/generate_gui16_le_specimen.py` — generated the 17,408-byte inert fixture.
- `py tools/le_image_layout.py <outside-Git>/_P_.EXE --output docs/gui/evidence/gui-16/psycho-pinball-load-plan.json` — exit 0; `VALID_WITH_UNSUPPORTED_FEATURES`.
- `py tools/le_fixup_decoder.py <outside-Git>/_P_.EXE --output docs/gui/evidence/gui-16/psycho-pinball-fixups.json` — exit 0; `DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES`; no undecodable records.
- `git diff --check` — PASS before source commit and again before evidence commit.
- No QEMU, guest execution or GitHub Actions run was performed or required.

Raw focused test output and complete deterministic JSON are in `docs/gui/evidence/gui-16/`.

## Decisions, open questions and limits

This follows AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. No permanent executable ABI, relocation service, loader placement, ownership model, selector model or component placement was selected.

RAM/power/performance: decoder input inherits the existing 64 MiB cap; record/list/JSON output, relocation writes and synthetic buffers have fixed caps. No guest image allocation or runtime/performance measurement occurred. Commercial executable and archive remain outside Git. **NOT APPLICABLE — no kernel/boot path is in scope.**

## Next evidence-driven questions

1. Establish LE-specific source-list and additive behavior from an authoritative LE implementation or specification before broadening relocation application.
2. Resolve target-object range failures and entry/import semantics before any whole-image relocation claim.
3. If later authorization permits runtime work, separately assess execution provenance and a bounded reference environment; this milestone did not execute the game.

No DOS/4GW implementation or additional compatibility functionality is authorized by this feasibility result.
