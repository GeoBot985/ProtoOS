# GUI-17 — LE Cross-Page Relocation Analysis

**Tested source:** `46949aab2377226238f7c991a8ffa12dcae7f794`  
**Input:** Psycho Pinball `_P_.EXE`, SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`  
**Result:** 26 boundary records form 13 verified pairs and 13 logical `OFFSET32` writes.

## Semantic basis and limit

The independent DOS LE parser at pinned commit `c15bbe6280b61a04baa62157c71962578f8f2827` documents signed page-relative source offsets and notes that a source crossing a page is represented again on the next page. Its builder resolves both to the same object-relative address, applies only the record whose entire source field fits the object buffer, and suppresses the repeated write by the same address/type key. GUI-17 independently checks exact neighboring pages, normalized destination, source type/width, target object/offset, target flags and field value before consolidating a pair.

IBM Revision 10 §3.13 explicitly describes per-page records and negative continuation offsets for **LX**. This is useful format-level cross-check, but the document is LX-specific; the DOS LE parser supplies the independent LE implementation evidence. Neither source is represented here as a normative LE specification. See the [pinned external parser](https://github.com/sp00nznet/pcrecomp/blob/c15bbe6280b61a04baa62157c71962578f8f2827/tools/le/le_parse.py) and [IBM's LX format document, §3.13](https://openwatcom.org/ftp/devel/docs/lxomf.pdf#page=89).

## Verified pair inventory

All records are 7 bytes, source type `OFFSET32` (`0x07`), source flags `0x07`, and target object 2. File offsets below are the record starts in `_P_.EXE`. Destination is object 1 relative. Each pair has the same target and target flags; the second source offset normalizes to the same four-byte span as the first. Physical file pages are adjacent and the relevant file-backed ranges abut. Neither destination crosses the object boundary.

| Destination | First record: page / file / source | Continuation: page / file / source | Target | Target flags | Physical pages |
|---:|---|---|---|---:|---|
| 12,287 | 3 / 15,408 / +4,095 | 4 / 19,123 / −1 | object 2 + 10,926 | `0x00` | 3 → 4 |
| 16,381 | 4 / 17,073 / +4,093 | 5 / 19,731 / −3 | object 2 + 10,934 | `0x00` | 4 → 5 |
| 36,861 | 9 / 25,427 / +4,093 | 10 / 28,069 / −3 | object 2 + 10,582 | `0x00` | 9 → 10 |
| 45,054 | 11 / 28,313 / +4,094 | 12 / 32,698 / −2 | object 2 + 8,546 | `0x00` | 11 → 12 |
| 90,109 | 22 / 53,859 / +4,093 | 23 / 57,067 / −3 | object 2 + 43,534 | `0x00` | 22 → 23 |
| 118,782 | 29 / 67,853 / +4,094 | 30 / 71,560 / −2 | object 2 + 38,002 | `0x00` | 29 → 30 |
| 135,167 | 33 / 75,960 / +4,095 | 34 / 79,201 / −1 | object 2 + 10,718 | `0x00` | 33 → 34 |
| 151,550 | 37 / 83,703 / +4,094 | 38 / 87,891 / −2 | object 2 + 8,432 | `0x00` | 37 → 38 |
| 167,935 | 41 / 92,377 / +4,095 | 42 / 96,744 / −1 | object 2 + 11,228 | `0x00` | 41 → 42 |
| 172,029 | 42 / 95,377 / +4,093 | 43 / 98,816 / −3 | object 2 + 10,764 | `0x00` | 42 → 43 |
| 180,221 | 44 / 99,262 / +4,093 | 45 / 101,239 / −3 | object 2 + 98,876 | `0x10` | 44 → 45 |
| 192,511 | 47 / 103,577 / +4,095 | 48 / 106,520 / −1 | object 2 + 139,252 | `0x10` | 47 → 48 |
| 204,798 | 50 / 108,848 / +4,094 | 51 / 111,260 / −2 | object 2 + 156,086 | `0x10` | 50 → 51 |

For example, page 3 source `+4095` and page 4 source `−1` both address object 1 byte 12,287. Their four-byte values cover bytes 12,287–12,290, entirely inside object 1. One write replaces both record representations. The other pairs follow the same normalization; the exact per-record file-backed ranges, source bytes' page identities, flags and target values are preserved in `docs/gui/evidence/gui-17/commercial-relocation.json`.

## Decision and boundary handling

- Exactly 26 cross-page rows were found; they form 13 pairs, not an assumed pairing count.
- Pair validation requires the same object-relative destination and width; neighboring logical pages; a positive upper-page source and a negative continuation source; identical target object, target offset, target flags and resolved value; and contiguous object-page offsets.
- Missing, extra, mismatched, out-of-object or overlapping records fail planning before object buffers are created.
- Page file order is not used to compute object offsets. The experiment independently records that all 13 pairs happen to bridge adjacent file-backed physical pages in this specimen.
- The 26 records account for 13 of 15,680 logical `OFFSET32` writes; the remaining 15,667 `OFFSET32` records are page-local.

No game or extender code was run. This establishes the bounded image-write behavior under the modeled LE interpretation, not DOS/4GW runtime behavior.
