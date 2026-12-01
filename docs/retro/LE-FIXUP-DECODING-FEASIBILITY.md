# LE Fixup Decoding Feasibility — GUI-16

**Tested source:** `5f794af2b6030e853d8dda09bf93bb4fb33182a4`
**Implementation:** `tools/le_fixup_decoder.py`
**Schema:** `protoos-le-fixup-analysis-v1`

## Record model and evidence

The decoder follows Open Watcom's `bld/exedump/c/wdfix.c`, whose fixup dump routines identify NE/LE/LX and read source flags, target flags, source-list count, target payload, then source-list offsets. Open Watcom's `bld/watcom/h/exeflat.h` supplies the flag/type declarations. These are used as the LE wire-format basis; references: [Open Watcom fixup dump](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/exedump/c/wdfix.c) and [Open Watcom executable declarations](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/watcom/h/exeflat.h).

The [IBM Revision 10 document](https://openwatcom.org/ftp/devel/docs/lxomf.pdf) is explicitly an LX format document. It is not treated as proof that any LE-only behavior matches LX. In particular, this work does not promote additive internal relocation or page-crossing application to supported LE behavior solely from that document.

The decoder consumes only GUI-15's validated LE fixup section and page ranges. Source records are decoded in declared order; an unknown target kind whose payload length cannot be determined or a truncated field stops that page at the exact file offset. The parser never scans forward for another plausible record. All page stream bytes must be accounted for before a complete decode status is emitted.

## Supported decode versus supported relocation

| Feature | Decoded | Relocation applied | Basis / limit |
|---|---:|---:|---|
| Internal object target, 8-bit object index | Yes | Yes for selected OFFSET32 fixture records | Object existence, target range and explicit placement checked. |
| Internal target offset width 16/32 | Yes | 32-bit address form exercised; OFFSET16 form parsed but not applied | OFFSET16 arithmetic awaits independent LE-specific verification. |
| Source OFFSET16/OFFSET32 | Yes | OFFSET32 exercised; OFFSET16 width/overflow checks exercised in a deliberately constructed planner case | No real game relocation is attempted. |
| Source-offset list | Yes | Yes for a two-site synthetic record | Source rows follow target payload per Open Watcom's dumper. |
| Additive payload | Yes, where its width flag is known | No for internal object references | Open Watcom's internal-reference dumper does not consume/apply additive data; LE application semantics remain unresolved. |
| Signed page-boundary source representation | Yes | No | Cross-page application is classified unsupported; source bytes are never truncated to page bounds. |
| Imported ordinal/name, internal entry ordinal | Bounded payload decoding | No | Module/import/entry resolution is outside the subset. |
| Alias, chain, selector/pointer, reserved/unknown source kinds | Classified or structurally decoded when record size is known | No | No fallback to ordinary internal OFFSET32. |

Limits are fixed: existing 64 MiB input limit, 32,768 records, 128 offsets per source list, 32,768 writes, 8 MiB aggregate synthetic object buffers, 256 page-boundary operations, and 32,768 JSON record rows.

## Real image result

For archive executable `_P_.EXE` (SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`), all 88 page ranges and all 117,860 fixup bytes decoded into 15,697 records and 15,719 source rows. No malformed or undecodable record stopped the stream. The decoder marked 15,596 records/source rows as candidates for the experimental relocation subset and classified 101 records as not suitable for that subset. This count does not mean they have been applied or that the image is loadable.

The full counts by source type, target type, target flags, logical page and referenced object are in `docs/gui/evidence/gui-16/psycho-pinball-fixups.json`. A concise summary is in `docs/gui/evidence/gui-16/supported-unsupported-summary.json`.

## Confidence and limits

Confidence is high that the bounded decoder consumes the specific page record ranges consistently with the Open Watcom dump routine and that its synthetic supported subset produces the checked bytes. Confidence is intentionally lower for any broad runtime interpretation: this is not a normative LE specification, IBM's supplied reference covers LX, and no full commercial-image relocation was performed. No entry point, selector, protected-mode mapping, or game code was executed.
