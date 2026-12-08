# GUI-07 — Read-Only FAT Integration

## Integration boundary

`kernel/core/src/arch/x86_64/s01_fs.rs` retains the existing S-01 `BlockRead`/`Volume` implementation and adds feature-gated GUI entry points. The existing S-01 test modes do not depend on `protoos-gui`; this is enforced with `#[cfg(feature = "gui")]` around GUI-only imports, counters and adapters. This small feature-isolation correction was required after the first S-01 regression build found an unconditional optional-crate import.

The GUI path uses the same supervisor-only read-only ramdisk alias and reserved-frame rules validated by S-01 G0 after the CR3 transition. The adapter validates ramdisk length and sector bounds before mounting, uses `Selection::Raw`, enumerates a directory into a bounded page, and opens/seeks/reads files through the shared parser. It does not implement a second FAT parser or alter S-01's frame ownership.

## Request and result limits

| Request/result | Limit or behavior |
| --- | --- |
| Directory page | 8 entries per GUI page; parser enumeration uses the existing bounded name scratch buffer |
| Display name | Up to 260 UTF-16 code units in the GUI model |
| Request path | Up to 260 ASCII bytes; non-ASCII path bytes are rejected |
| Document contents | Up to 4096 UTF-8 bytes resident per viewer chunk |
| Larger file | Viewer scroll requests another chunk with an explicit 64-bit offset; file length and source path stay associated with that viewer |
| Volume | Read-only FAT16/FAT32 parser; GUI demo fixture is FAT16 |
| Disk mutation | Not exposed; writes, creates, deletes, renames and format operations are absent |

The adapter's persistent directory cache is zero bytes: pages are returned into the requesting Explorer's own `Page` model. Per Explorer, that page occupies 4232 bytes; the whole Explorer model occupies 4516 bytes. A DocumentViewer model occupies 4464 bytes, including its 4096-byte text buffer.

The adapter maintains two 64-bit read counters (16 bytes total) for the finite test evidence. Its bounded operations use 260 `u16` scratch entries (520 bytes) and a caller-provided 4096-byte file buffer. Peak kernel stack usage was not instrumented.

## Failure behavior

- No ramdisk: the Explorer remains available and reports filesystem unavailable.
- Invalid FAT boot sector: mount returns a controlled error, the desktop remains responsive, and the user sees an unavailable/error view.
- Missing paths, non-directory paths, unsupported encodings, invalid UTF-8, and unsupported binary content produce bounded errors rather than indexing outside model capacity.
- An exhausted runtime rejects a document open without removing or changing already-open Explorer instances. Releasing a slot permits a later open.

## Verification evidence

The native fixture is an 8 MiB deterministic FAT16 image with SHA-256 `8ed090119889aeebe903cc02381522d07c5afbba985bee99218f08d1918087a6`. The primary document is sourced from the image (`DOCUMENTS/PROJECTS/PROTOOS.TXT`, 3480 bytes, SHA-256 `f652cc6ed35e2239515ac805c7f053026906d3ce45edb5ce184f0586b3104271`). A second specimen (`EXAMPLES/LARGE.TXT`, 13320 bytes, SHA-256 `9faf6deedc8f08a8e873f1987469cabddce85f3958a0695b86225c250a6d22a8`) proves that the viewer reads beyond its first chunk.

The combined QEMU run reported 127 filesystem read operations and 65,024 bytes read, with the read-only marker present. Separate no-ramdisk and invalid-volume runs passed. The large-file guest run verified bytes 0–4095 and the next chunk at offset 4096 against the source file. The raw serial outputs, fixture manifest, screenshots, source/build hashes, and per-run JSON are in [`evidence/gui-07/`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/gui/evidence/gui-07/README.md).

These are native Windows/QEMU 11.1 experimental results. They do not imply operation with physical storage hardware or other QEMU versions.
