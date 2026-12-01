# LE Image Layout Feasibility — GUI-15

**Tested source SHA:** `a09e873be3ff5a14ead7f7c991b93e8e9267aff1`
**Scope:** bounded host parsing and deterministic metadata output only; no image allocation, executable mapping or instruction execution.

## Result

The new validator can produce a bounded image load plan for a synthetic 386 LE specimen and reject malformed structures safely. It reuses `tools/dos_executable_inspector.py` for MZ recognition, LE identification, base header checks and the existing 64 MiB input cap. It does not duplicate the inspector or alter its JSON contract. The new module is `tools/le_image_layout.py`; LX layout logic remains unchanged.

Supported subset is little-endian, format-level-0, CPU type 386. It accepts ordinary file-backed LE page type 0 and zero-filled page type 3, including the object-table convention where an object's virtual tail exceeds its explicitly mapped page count and is zero-filled. It reports iterated and invalid pages, sparse file-page numbering, overlap, unsupported attributes, and non-empty fixup records as unsupported rather than claiming a complete load. Malformed offsets and ranges produce `MALFORMED_LAYOUT`; non-LE/other formats produce `UNSUPPORTED_FORMAT`.

## Fixture and evidence

The checked-in synthetic fixture has a 64-byte MZ wrapper, two LE objects with a gap in preferred address space, three logical page-map entries, two physical data pages, a 256-byte final physical page, one explicit zero page, a virtual zero-fill tail, valid executable entry and one-past stack boundary, and an empty fixup offset table. Payload bytes are ASCII test data. The generator and independent verifier do not use the production parser for their offset/extent assertions. Fixture SHA-256: `4f72ce7f2d277cd6bf09a3f832edc879b347f700356e30eb39f3fbe7e2c88040`.

## Format-base decisions

- `exeflat.h` supplies the packed LE header, 24-byte object record and LE-specific four-byte map entry (three-byte page number plus one-byte flags). The same declarations distinguish the separate eight-byte LX entry. [Open Watcom `exeflat.h`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/watcom/h/exeflat.h)
- Open Watcom's LE dump path decodes the three page-number bytes and computes each physical page file offset as `page_off + (page_number - 1) * page_size`. This makes `page_off` file-relative; the implementation does not add the LE header offset. [Open Watcom `os2exe.c`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/exedump/c/os2exe.c)
- The Windows VxD LE loader analysis describes physical page numbers as one-based, zero as no physical counterpart, page type 0 as file-backed and type 3 as zero-filled, and virtual object tail bytes beyond the page list as zero-filled. This is implementation evidence for the LE subset, not a claim that every LE consumer has identical policy. [Geoff Chappell, Dynamic VxD Loading](https://www.geoffchappell.com/notes/windows/archive/vxdldr.htm)
- IBM's Revision 8 object/fixup layout documentation corroborates shared object and fixup page-offset table structure. Its detailed 8-byte page-map semantics are LX-specific and are **not** used for LE. [IBM OS/2 OMF/LX Revision 8](https://bitsavers.org/pdf/ibm/pc/os2/OS2_OMF_and_LX_Object_Formats_Revision_8_199406.pdf)

For `_P_.EXE`, the declared data-page offset is `0x1FC00` (130,048), page size 4096, 88 physical page IDs and final-page length `0x5BF` (1,471). `130048 + 87 * 4096 + 1471 = 487871`, exactly the specimen EOF. This real-file consistency is an additional cross-check of the absolute file offset convention.

## Limits and remaining work

Limits include 4096 objects, 32768 logical pages/plan records, page sizes up to 65536, 64 MiB per object, 128 MiB aggregate virtual size, and an 8 MiB fixup section. No allocation scales to declared virtual size; output expansion is capped by the plan-record limit.

A valid layout still needs semantic fixup decoding and independent relocation verification, import handling, safe object allocation, page permission enforcement, protected-mode setup, cleanup/rollback, and controlled execution. DOS/4GW and DOS service compatibility are further separate problems. A valid plan does not make the image executable under ProtoOS.

See source-pinned test output and JSON in `docs/gui/evidence/gui-15/`. Focused LE tests: 17 PASS. Existing DOS inspector tests: 13 PASS. No QEMU/kernel test was required or run.
