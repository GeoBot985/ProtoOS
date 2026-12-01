# Psycho Pinball LE Fixup Analysis — GUI-16

**Archive:** `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`, 6,376,670 bytes, SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`.
**Executable:** `_P_.EXE`, 487,871 bytes, SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`.
**Source SHA:** `5f794af2b6030e853d8dda09bf93bb4fb33182a4`.

Both hashes were rechecked before the analysis. The executable was read-only and never executed or relocated. Its prior GUI-15 bounded extraction remains outside Git. No commercial binary or full disassembly is committed.

## Decode coverage

| Measure | Result |
|---|---:|
| Logical page ranges | 88 / 88 complete |
| Record bytes | 117,860 / 117,860 decoded |
| Records | 15,697 |
| Source rows | 15,719 |
| Candidate records/source rows for the experimental subset | 15,596 |
| Records classified unsupported or semantically invalid for that subset | 101 |
| Malformed / undecodable records | 0 |
| Imports declared by the LE header | 0 import modules |

There are 15,653 internal-object target records, 21 imported-ordinal records, 17 imported-name records, and 6 internal-entry-ordinal records. The absence of declared import modules does not convert the 38 import target records into valid internal references.

Source type counts: byte 15; offset16 1; offset32 15,621; pointer16:16 3; pointer16:32 3; selector16 22; self-relative32 2; undefined_1 2; undefined_4 6; unknown 22.

The most common target flags are `0x00` (11,723 records) and `0x10` (3,917). All other flag counts remain available in the full evidence JSON; reserved bits, alias behavior, chaining and additive arithmetic cause conservative rejection as applicable.

Referenced object counts include object 2: 14,487; object 1: 1,137; and 29 records referencing values outside the two-object table. The full referenced-object map and page distribution are in the evidence JSON. The out-of-table references are rejected from relocation candidacy and are a direct barrier to claiming whole-image loadability.

Unsupported or unresolved forms include 27 alias-dependent/reserved-source-flag records, 25 cross-page application records, 17 internally chained records, 9 internal additive records, non-offset source kinds, imports, entry-ordinal targets, two zero-location lists, and out-of-object references. These reason counts overlap. “All bytes decoded” means record boundaries were consumed, not that every relocation is understood.

## Evidence-backed compatibility update

| Capability | GUI-16 finding |
|---|---|
| MZ / LE identification | Existing GUI-15 behavior; preserved. |
| Object and page validation | GUI-15 bounded metadata validation; preserved. |
| Fixup metadata bounds | GUI-15 validated page-offset table and section. |
| Fixup record decoding | GUI-16 consumes all 117,860 declared record bytes across 88 pages. |
| Internal relocation arithmetic | Experimental only for selected OFFSET32/internal-object records with explicit placements. |
| Synthetic relocation application | Verified partial subset in host-side inert buffers under two placements. |
| Commercial executable relocation | Not established; game bytes were not relocated. |
| Imports and other unsupported fixups | Explicitly reported; no import modules declared, yet import target records occur and remain unresolved. |
| Guest mapping / protected-mode execution | Not implemented or tested by GUI-16. |
| DOS/4GW services / full game compatibility | Not established. |

See `docs/gui/evidence/gui-16/psycho-pinball-fixups.json` for record-level counts and `docs/retro/LE-FIXUP-DECODING-FEASIBILITY.md` for format semantics and caps.
