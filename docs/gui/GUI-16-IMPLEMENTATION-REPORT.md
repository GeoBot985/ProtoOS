# GUI-16 — LE Fixup Decoding and Relocation Feasibility

**Outcome:** PASS for the corrected bounded decoder and synthetic relocation subset. GUI-16R found and fixed one real-file record-boundary error. The corrected decoder now matches an independent DOS LE parser on all records in `_P_.EXE`. No commercial relocation or execution was attempted.

## Commit pins

- Approved `main` baseline: `cd33ed04da7fa330d15698a455fb1c4ad2ab3c88`.
- Specification-first commit: `1f25de16e0c8b4abd24c4fd6139573aa53c19d2d`.
- Initial implementation: `0b76f7710efcc649f8b2934768dbd713eb61d08f`.
- Boundary-cap hardening: `5f794af2b6030e853d8dda09bf93bb4fb33182a4`.
- GUI-16R selector-boundary correction: `3f7821337dfba26c40a76cca9f6956840bd6e07e`.
- **Final tested source SHA:** `3f7821337dfba26c40a76cca9f6956840bd6e07e`.
- Later commits update only reports and evidence.

## Correction found by independent validation

GUI-16R compared the decoder with the pinned `sp00nznet/pcrecomp` DOS LE parser (`tools/le/le_parse.py`, commit `c15bbe6280b61a04baa62157c71962578f8f2827`, SHA-256 `4fd5e119881e0502179b7dc6b040a4fac277a532e9ef0c110412d530b9b470d8`). That implementation treats an internal selector16 fixup as containing a target object but no target offset. GUI-16 had incorrectly consumed a target offset, shifting following records on the affected page. The decoder now records `target_offset: null` for this form, and focused tests assert the five-byte record boundary, following record start, and exact truncation failure.

The prior report's 29 out-of-table references were all false record starts inside independently parsed records. They were caused by that one selector-length error, affecting pages 44, 46 and 50. Corrected and independent parsers agree on 15,700 records and every compared start, length, flags, source offsets, target kind/object/offset and next boundary. The independent parser reports no import or entry-target records, no source lists, additive values, chaining or unknown/undefined source types in this file. This is a DOS LE implementation used as independent corroboration, not a normative LE specification; its own code cites IBM's LX document.

## Corrected real image findings

All 88 page ranges and all 117,860 record bytes are consumed. The stream contains 15,693 OFFSET32 source records and seven internal selector16 records. All 15,700 targets are internal references to the two declared objects. Target flags are `0x00` (11,713) and `0x10` (3,987). The independent parser identifies 26 cross-page OFFSET32 records, including signed continuation offsets; they remain outside the synthetic relocation application subset. The corrected candidate count is 15,667 records/rows. No commercial-image relocation is claimed.

The checked-in synthetic specimen and two-placement byte-level experiment are unchanged in purpose. It still applies only records 0 and 2 to inert buffers and reports `RELOCATED_PARTIAL` at both placements.

## Evidence classifications

| Class | Result |
|---|---|
| Structurally parsed | 15,700 records / 117,860 bytes / 88 page ranges; no malformed record. |
| Independently verified interpretations | 15,700 rows agree with the pinned DOS LE parser, including exact next boundaries. |
| Unsupported but unambiguously decoded | Seven selector16 records and 26 cross-page records; no real-image writes are made. |
| Unresolved or absent forms | Source lists, additive records, chaining, imports, entry targets, aliases and undefined/unknown source types are absent from this image; general LE support is not inferred. |
| Eligible for experimental relocation | 15,667 candidates under the narrow existing OFFSET32/internal-object subset; not applied to the commercial image. |

## Verification at the final tested source SHA

- `py -m unittest discover -s tools -p 'test_le_fixup_decoder.py' -v` — 26 tests, PASS.
- `py -m unittest discover -s tools -p 'test_le_image_layout.py' -v` — 17 tests, PASS.
- `py -m unittest discover -s tools -p 'test_dos_executable_inspector.py' -v` — 13 tests, PASS.
- `py tools/fixtures/generate_gui16_le_specimen.py` — generated the 17,408-byte inert fixture.
- `py tools/le_image_layout.py <outside-Git>/_P_.EXE --output docs/gui/evidence/gui-16/psycho-pinball-load-plan.json` — exit 0; `VALID_WITH_UNSUPPORTED_FEATURES`.
- `py tools/le_fixup_decoder.py <outside-Git>/_P_.EXE --output docs/gui/evidence/gui-16/psycho-pinball-fixups.json` — exit 0; `DECODE_COMPLETE_WITH_UNSUPPORTED_TYPES`; 15,700 records, 117,860 bytes.
- `py docs/gui/evidence/gui-16/reference_parser_capture.py <outside-Git>/_P_.EXE <pinned-pcrecomp>/tools/le/le_parse.py ...` — PASS; all 88 page ends consumed, all 15,700 records match, zero target objects outside table; previous 29 false starts reconciled.
- `git diff --check` — PASS.
- No QEMU, game execution or GitHub Actions workflow was run.

Raw focused test output, parser comparison and deterministic JSON are in `docs/gui/evidence/gui-16/`.

## Decisions, open questions and limits

This follows AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. No permanent executable ABI, relocation service, loader placement, ownership model, selector model or component placement was selected.

The decoder input inherits the existing 64 MiB cap; record/list/JSON output, relocation writes, page-boundary planning and synthetic buffers have fixed caps. No guest image allocation or runtime, RAM, power or performance measurement occurred. Commercial executable/archive bytes remain outside Git. **NOT APPLICABLE — no kernel/boot path is in scope.**
