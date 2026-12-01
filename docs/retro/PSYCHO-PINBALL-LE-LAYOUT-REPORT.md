# Psycho Pinball `_P_.EXE` LE Layout — GUI-15

**Tested validator source:** `a09e873be3ff5a14ead7f7c991b93e8e9267aff1`
**Archive:** `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`, 6,376,670 bytes, SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`; provenance remains unverified.
**Executable:** `_P_.EXE`, 487,871 bytes, SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`.

The archive hash was checked before bounded extraction and again afterward. A temporary Python `zipfile` pass CRC-tested the archive, capped entry count and total expansion, rejected traversal paths, duplicate normalized names and symlinks, and extracted only `_P_.EXE` outside Git. The executable was not altered or run. No commercial bytes are committed.

## Validated structure

| Field | Result |
|---|---|
| LE header offset | `0x2A50` (10,832) |
| Format / CPU / OS | LE level 0 / 386 / OS type 1 |
| Page size / logical pages | 4096 / 88 |
| Data pages offset | Absolute file offset `0x1FC00` (130,048) |
| Final physical page bytes | `0x5BF` (1,471); final data range ends exactly at EOF |
| Object table | File range `[11028, 11076)`, two 24-byte entries |
| Page map | File range `[11076, 11428)`, 88 four-byte entries; all 88 entries file-backed type 0 with dense page IDs 1–88 |
| Fixup section | `[11440, 129657)`, within file and separate from data pages |
| Fixup page table | `[11440,11796)`, 89 offsets; starts at 0, monotone, ends at 117,860 record bytes |
| Fixup record range | `[11796,129656)`; one trailing section byte |

### Objects

1. **Object 1:** virtual size 248,611 (`0x3CB23`), preferred base `0x10000`, flags `0x2045` (readable, executable, preload, big/default), page map index 1/count 61. All 61 needed logical pages are mapped.
2. **Object 2:** virtual size 177,152 (`0x2B400`), preferred base `0x50000`, flags `0x2043` (readable, writable, preload, big/default), page map index 62/count 27. It needs 44 logical pages; the remaining virtual tail is zero-filled under the supported LE object-tail convention.

The object linear ranges do not overlap and are not contiguous. The sum of object virtual sizes is 425,763 bytes; the span from the lowest to highest preferred address is 439,296 bytes. Those values are distinct and neither is a physical-memory allocation measurement.

**Entry:** object 1 offset 213,668 (`0x342A4`), within an executable object; candidate preferred linear address `0x442A4` (279,204).
**Stack:** object 2 offset 177,152 (`0x2B400`), exactly one-past its declared size; accepted as a stack top boundary; candidate preferred linear address `0x7B400` (504,832), within the writable object boundary.

Plan accounting: 105 object logical-page mappings; 356,578 file-backed bytes; 69,185 zero-filled/uninitialized bytes. The tool creates no object buffers and no process address space.

## Status and unsupported work

The load-plan status is `VALID_WITH_UNSUPPORTED_FEATURES`. The only reported unsupported feature for this file is that its **117,860 bytes of non-empty fixup records are bounded but not semantically decoded or applied**. Import-module count is zero. The one trailing fixup-section byte is retained as trailing metadata; it is not interpreted.

| Capability | Status |
|---|---|
| MZ and LE identification | Existing inspector, reused |
| Object/page/entry/stack layout | Validated for the stated subset |
| Fixup table extent and per-page offset ranges | Validated |
| Fixup-record semantic validity | Not established |
| Relocation application | Not implemented |
| Guest allocation/mapping or page permissions | Not implemented |
| Protected-mode or DOS/4GW execution | Not implemented |
| DOS files, devices, graphics or runtime services | Outside scope |

This is a static format assessment, not an executable compatibility result. The full deterministic plan and its source pin are in `docs/gui/evidence/gui-15/psycho-pinball-le-layout.json`.
