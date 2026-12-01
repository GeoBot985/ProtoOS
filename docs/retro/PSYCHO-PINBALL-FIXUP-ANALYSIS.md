# Psycho Pinball LE Fixup Analysis — GUI-16R

**Corrected decoder source:** `3f7821337dfba26c40a76cca9f6956840bd6e07e`
**Archive:** `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`, 6,376,670 bytes, SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`.
**Executable:** `_P_.EXE`, 487,871 bytes, SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`.

The archive and executable hashes were rechecked. The game was not run, patched, or relocated. Its isolated copy remains outside Git; no commercial binary or code bytes are committed.

## Independent check

Record-level comparison used the pinned independent DOS LE implementation `sp00nznet/pcrecomp` `tools/le/le_parse.py`, commit `c15bbe6280b61a04baa62157c71962578f8f2827`, SHA-256 `4fd5e119881e0502179b7dc6b040a4fac277a532e9ef0c110412d530b9b470d8`. The reference and corrected GUI-16 decoder agree on every record's logical page, start offset, length, source flags/type/offsets, target flags/type/object/offset, and next boundary. The reference parser exhausted each of the 88 page ranges exactly. Its LE behavior is independent corroboration, not a normative LE specification; its own documentation cites IBM's LX format account.

## Evidence classes and counts

| Measure | Independently checked result |
|---|---:|
| Logical page ranges consumed | 88 / 88 |
| Fixup record bytes consumed | 117,860 / 117,860 |
| Structurally parsed records | 15,700 |
| Record interpretations matching the independent parser | 15,700 / 15,700 |
| Malformed or undecodable records | 0 |
| Candidate records for the narrow experimental relocation subset | 15,667 |
| Decoded but excluded from that subset | 33: 7 selector16 + 26 cross-page OFFSET32 |

Source types are OFFSET32 `15,693` and selector16 `7`. Target type is internal-object for all `15,700` records. Target flags are `0x00` `11,713` and `0x10` `3,987`; `0x10` selects 32-bit target offsets. Referenced objects are object 1 `1,144` and object 2 `14,556`. No target object values are outside the declared object table. No import or entry-table target types, source lists, internal chaining, additive records, alias/reserved target flags, or undefined/unknown source types occur in the corrected real stream. Absence in this file does not establish general LE support.

## Representative independently checked records

Offsets and next boundaries below come from the independent parser cursor, not from the GUI-16 decoder.

| Form | Page | File range | Source flags/type/offset | Target flags/type and target | Result |
|---|---:|---|---|---|---|
| Normal OFFSET32 internal | 1 | `[11796,11803)`, length 7 | `0x07` / OFFSET32 / `2274` | `0x00` / internal / object 2 + `8308` | Exact next record begins at `11803`. |
| 32-bit target-offset flag | 1 | `[12237,12246)`, length 9 | `0x07` / OFFSET32 / `4091` | `0x10` / internal / object 2 + `107992` | Exact next record begins at `12246`. |
| Internal selector, no target offset | 44 | `[99152,99157)`, length 5 | `0x02` / selector16 / `2809` | `0x00` / internal / object 2; no target offset field | Next record begins at `99157`. |
| Cross-page first-page half | 3 | `[15408,15415)`, length 7 | `0x07` / OFFSET32 / `4095` | `0x00` / internal / object 2 + `10926` | Exact next record begins at `15415`. |
| Cross-page continuation | 4 | `[19123,19130)`, length 7 | `0x07` / OFFSET32 / `-1` | `0x00` / internal / object 2 + `10926` | Exact next record begins at `19130`. |

All seven selector records and all 26 cross-page records, including signed offsets, are listed in `docs/gui/evidence/gui-16/independent-reference-audit.json`. No actual source-list, chained, ordinal/import, or out-of-table target record was available to select; each is explicitly reported absent rather than represented by a fabricated example.

## Resolution of the 29 former out-of-table references

The prior GUI-16 parse reported 29 target object numbers outside objects 1–2. The independent record boundaries show those 29 alleged record starts all land strictly inside a correctly parsed record; zero are actual starts. They cluster on page 44 (1), page 46 (9), and page 50 (19). The cause is the same field-width error: the old decoder consumed a nonexistent target offset after internal selector16 records, shifting subsequent parsing within those page ranges. The three pages contain seven actual selector16 records: one on page 44, three on page 46 and three on page 50. Correcting the selector record length removes the spurious source/target types and all 29 out-of-table values.

## Compatibility implications

| Capability | GUI-16R finding |
|---|---|
| MZ/LE identification, object/page validation, fixup metadata bounds | GUI-15, preserved. |
| Fixup record decoding | Corrected decoder and independent DOS LE parser agree on all 15,700 records / 117,860 bytes. |
| Selector16 interpretation | Target object is present; target offset is absent. Decoded, not applied. |
| OFFSET32/internal arithmetic | Exercised only on inert synthetic data with explicit placements. |
| Cross-page representation | Signed, repeated per-page records independently observed; application remains outside the experiment. |
| Source lists, additive, chaining, imports, entry ordinals | Not present in this image; not established by absence. |
| Commercial executable relocation, guest mapping, protected-mode execution | Not performed. |
| DOS/4GW services or full game compatibility | Not established. |

See the corrected decoder output, independent record audit, prior-error reconciliation, and synthetic relocation output in `docs/gui/evidence/gui-16/`.
