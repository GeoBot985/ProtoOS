# LE Fixup Decoding Feasibility — GUI-16R

**Corrected tested source:** `3f7821337dfba26c40a76cca9f6956840bd6e07e`
**Implementation:** `tools/le_fixup_decoder.py`
**Schema:** `protoos-le-fixup-analysis-v1`

## Independent reference and limits

The record stream was captured using the separately implemented DOS LE parser [`tools/le/le_parse.py`](https://github.com/sp00nznet/pcrecomp/blob/c15bbe6280b61a04baa62157c71962578f8f2827/tools/le/le_parse.py) from `sp00nznet/pcrecomp`, pinned to commit `c15bbe6280b61a04baa62157c71962578f8f2827`, SHA-256 `4fd5e119881e0502179b7dc6b040a4fac277a532e9ef0c110412d530b9b470d8`. Its parser iterates real DOS LE page records, decodes their internal object fields, source offsets and target widths, and exposes its own consumed cursor. The capture harness checks that cursor against every page's declared record end and records exact starts, lengths and next boundaries. The reference parser's own source says it uses IBM's LX description. It is independent corroboration for this DOS LE specimen, not a normative LE specification.

The [IBM Revision 10 document](https://openwatcom.org/ftp/devel/docs/lxomf.pdf) describes LX. It is used as a cross-check only. Open Watcom's [LE/NE/LX fixup dumper](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/exedump/c/wdfix.c) is also useful format context, but GUI-16R's independent comparison is against the separate DOS LE parser above. No LX-only rule is silently asserted as normative LE behavior.

## Corrected selector interpretation

For an internal target, the 16-bit selector source type (`SRC=0x02`) carries the source offset and target object, but no target offset. The pinned DOS LE parser skips the target-offset field for this type. The GUI-16 decoder had been consuming a target offset anyway. Starting at the first selector record on a page, that two-byte over-read shifted subsequent interpretations through the remainder of the page's declared stream.

The independent parser found seven selector records on pages 44, 46 and 50. All have target type internal, target flags `0x00`, object 2, and no target offset. Once the decoder stopped consuming nonexistent target-offset bytes, the two parsers agreed on all 15,700 record starts, lengths, source/target fields, and next-record boundaries.

The prior GUI-16 report's 29 out-of-table object references were artifacts of those shifted boundaries. Independent reconciliation found all 29 alleged starts were inside a reference parser record, with none at an actual record boundary. They cluster on pages 44 (1), 46 (9), and 50 (19), the pages where the old decoder first over-read selector records. The corrected parse has zero target object references outside the declared two-object table. See the per-row reconciliation in `docs/gui/evidence/gui-16/independent-reference-audit.json`.

## Interpretation classes

| Class | Result for `_P_.EXE` |
|---|---|
| Structurally parsed by independent reference | 15,700 records; all 88 page ranges end exactly at their declared boundary; 117,860 record bytes consumed. |
| Independently verified record interpretation | All 15,700 rows match the corrected decoder on page, start, length, flags, source offsets, target kind/object/offset and next boundary. No commercial bytes are included in the evidence. |
| Unsupported but unambiguously decoded | Seven internal selector records and 26 page-crossing OFFSET32 records. These are not applied by the synthetic relocation experiment. |
| Unresolved forms in the real stream | None of the records use source lists, internal chaining, additive values, imported target types, entry-table targets, unknown/undefined source types, aliases, or reserved target flags. Their general LE semantics remain outside this validation. |
| Eligible for the experimental relocation subset | 15,667 OFFSET32/internal-object source rows after excluding the seven selector and 26 cross-page rows. This is a candidate count, not a real-image relocation result. |

The stream's source types are OFFSET32 `15,693` and selector16 `7`. Target types are all internal object (`15,700`). Target flags are `0x00` (`11,713`) and `0x10` (`3,987`); `0x10` selects a 32-bit target offset. Target object references are object 1 (`1,144`) and object 2 (`14,556`), with zero outside-table references. The LE header declares no import modules and no import or entry-table target records were observed.

## Cross-page sample

The independent parser identifies a page-3 OFFSET32 record at file range `[15408,15415)`, with signed source offset `4095`, target object 2 and target offset `10926`. Page 4 contains its matching continuation at `[19123,19130)`, source offset `-1`, with the same target. The reference parser documents signed negative offsets for page-straddling sources. The decoder reports these structurally; the experimental relocation path still excludes them, so no commercial or cross-page relocation is claimed.

## Synthetic and resource limits

The two-object inert fixture still validates with five records. Two supported OFFSET32/internal rows (record indices 0 and 2) are applied under two placements, checked against separately written literal bytes, and reported `RELOCATED_PARTIAL`. Selector16 now has a dedicated exact-boundary regression: its record is five bytes, the following record begins immediately at byte five, and truncating before the target object produces a malformed-stream error at that record's start. Existing malformed and unsupported tests remain.

Limits remain fixed: 64 MiB input, 32,768 records, 128 source offsets per list, 32,768 writes, 8 MiB total synthetic buffers, 256 page-boundary operations, and 32,768 JSON rows.

## Confidence

Confidence is high that this corrected decoder agrees with the pinned independent DOS LE implementation for every record in this particular file. The external parser is not a standards authority and follows an LX-based account. No game execution, full image relocation, selector construction, import resolution, or protected-mode mapping was performed. This result supports record-boundary and field interpretation claims for the inspected file only.
