# ProtoOS E11 — Host-Only Doom LE Image and Startup-Service Probe

**Result:** Bounded LE structure and host-memory reconstruction passed. Runtime page mapping was not directly observed. The DPMI request/return and guest WAD-open gates remain partial. This is not a DOS4GW port and does not demonstrate ProtoOS compatibility.

**Branch:** `codex/retro-e11-le-startup-probe`

**Base:** E10 `664407913643a918b037b3b430768d6d393293fc`

**Specimen:** Doom 1.9 shareware `DOOM.EXE` 709,905 bytes, SHA-256 `b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27`. `DOOM1.WAD` 4,196,020 bytes, SHA-256 `1d7d43be501e67d927e415e0b8f3e29c3bf33075e859721816f652a526cac771`.

## Scope and governance

This host-only probe follows the Prototype Portfolio and AD-005/AD-009 sequence. It does not add a kernel, production executable loader, DOS4GW runtime, application ABI, or service contract. AD-003/AD-006 selective compatibility and reuse boundaries, AD-008 core/auxiliary distinction, AD-011 evidence discipline, and AD-014/AD-015 isolation and authority policies remain unchanged. OQ-3 (native executable ABI/loading), OQ-4 (resource representation), OQ-23 (isolation implementation), OQ-29/OQ-30 (capability and auxiliary execution/IPC mechanisms) remain open. No new architecture choice is made.

The required project governance documents and the R0/R1 reports were read before the experiment. Relevant prior evidence: R0 documents the host setup; R1 documents the narrow existing CPU execution proof; R9 records the earlier metadata-only Doom scan; E10 records DOSBox-X startup and visible gameplay, but not a runtime address-to-file mapping or full DPMI return.

## G0 — Inputs and host environment: PASS

Input hashes match the accepted specimen values above. The files stayed under a redacted `%LOCALAPPDATA%\ProtoOS\e10\game` location and were not staged. Python was 3.13.17. DOSBox-X was 2026.10.01 x64, source commit `b6abbd5980a885f5f310a4088c59a8688d1b116c`, executable SHA-256 `5534a75e0bcb9c725af0f77ce6dec8db422c22552a3d1cacd68ed06badd02110d`. The read-only game mount, disabled network and sound, and `-nosound` argument were retained. See [`environment.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e11-doom-le-startup/environment.json).

## G1 — LE structure and file layout: PASS for the inspected bounded subset

The outer MZ header declares a 62,116-byte DOS image and has an out-of-file `e_lfanew`; it cannot be followed as the LE pointer. A nested MZ header was found at file offset `0x25214` (decimal 152,084). Its `e_lfanew` is `0x28B8` (10,424), pointing exactly to the unique LE header at `0x27ACC` (decimal 162,508). The nested MZ declared image is 10,418 bytes with a 96-byte MZ header; the LE header begins six bytes after that declared MZ extent. This establishes the embedded-header chain without trusting the outer MZ pointer.

The LE declares 386, OS type 1, format level 0, page size 4096, 108 logical pages, final-page size `0x4FD` (1,277 bytes), and three objects. The page-map entries are all valid type 0 and map physical pages 1 through 108 in order. Open Watcom defines the LE map as a 24-bit page number plus a flags byte and computes a LE page file offset as `page_off + (page_num - 1) * page_size` in [`exeflat.h`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/watcom/h/exeflat.h) and [`os2exe.c`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/exedump/c/os2exe.c#L1935-L1957). **Correction recorded by E12:** the page-data field is interpreted relative to the containing nested MZ at `0x25214`, not relative to outer-file offset zero. The following paragraph gives the checked calculation. An earlier contradictory sentence claiming an outer-file origin and a final end at byte 557,821 was stale and incorrect; the JSON, page reconstruction, hashes, and E11 verification output already used the nested-MZ origin and are unchanged.

The data-page offset’s origin was resolved from the actual nested executable structure. The nested MZ at `0x25214` links to the LE header and its data-page field maps from the nested MZ file origin: `0x25214 + 0x1CE00 = 0x42014`. Its final page ends exactly at EOF (`0xAD511`, decimal 709,905), with no overlap against the LE header, object/page maps or fixup section. The entry sample at file offset `0x82B5C` (decimal 535,388) begins `EB 78`, a short jump over the embedded `WATCOM C/C++32` signature. These layout checks distinguish it from two alternatives: treating the page offset as outer-file absolute overlaps metadata for pages 11–38; treating it as relative to the LE header overruns EOF by 10,424 bytes. The selected interpretation is a strong file-structure inference, not a demonstrated runtime mapping.

| Object | Virtual size | Preferred base | Flags | Permissions | Mapped pages | File initialized bytes | Zero-filled bytes |
|---|---:|---:|---:|---|---:|---:|---:|
| 1 | `0x44F71` | `0x10000` | `0x2045` | read, execute | 69 | 282,481 | 0 |
| 2 | `0x19` | `0x60000` | `0x1045` | read, execute | 1 | 25 | 0 |
| 3 | `0x85E10` | `0x70000` | `0x2043` | read, write | 38 | 152,829 | 395,539 total image zero-fill is reported below |

Object 1’s last 143 virtual bytes and object 3’s unmapped virtual tail are zero-filled. The entry is object 1 offset `0x40B48`, preferred linear address `0x50B48`; under the file-relative page map it is at file offset `0x5D948`, with 16 file-backed bytes remaining in that page. The recorded sample is `3d5c9202006683ff0174130fbff75668`. The stack is object 3 offset `0x85E10`, exactly one-past its declared size, with preferred top address `0xF5E10`.

The 109-entry fixup page-offset table is monotone, starts at zero, and ends at 106,552 bytes in the bounded fixup-record table. All 12,104 records decoded within their per-page boundaries: 12,103 `offset32 -> internal` and one `offset16 -> internal`; there are no imported-module references, source lists, or additive records. Target object references are object 1: 1,692; object 2: 6; object 3: 10,406. Target offsets were checked against their target objects. The single trailing byte in the declared fixup section is the zero-length first import-procedure name entry; the import-module count is zero. Fixup semantics are described using the shared LE/LX structures in the [IBM object-format reference](https://archive.decromancer.ca/bitsavers.org/pdf/ibm/pc/os2/OS2_OMF_and_LX_Object_Formats_Revision_8_199406.pdf) and Open Watcom flag definitions. No relocations were applied.

## G2 — Bounded host-memory reconstruction: PASS

The analyzer allocated ordinary zero-initialized host byte arrays of 282,481, 25 and 548,368 bytes, copied only bounds-checked initialized page bytes, retained zero-fill elsewhere, and confirmed the entry sample matched the source-page bytes. It executed no specimen code and applied no relocations. Object-array SHA-256 values are:

- Object 1: `79f9969d5a90213c39f8e22e6ee91a594233ed114effba8bf7a936c98f11ae74`
- Object 2: `53e055d255a1fc77ff9b98a5b68f63e0583ec4e1ed89d3cd3bfd1b76fe606c34`
- Object 3: `9018c96df1eecbbe18f07c6b198c2f6f537445ebf4ca2c84047670a16f344341`

This verifies a deterministic byte-layout reconstruction for the chosen interpretation only; it does not validate relocation results, DOS4GW startup or a runnable process.

## G3 — Runtime loading connection: PARTIAL

E10’s DOSBox-X logs show Doom starting, transitioning from real mode into protected mode, reading the executable, and reaching visible gameplay. The captured E10 protected-mode state was ring 0 at `CS:EIP=0070:00005409`; that is not the declared LE entry. E10 did not tie file offset `0x5D948` to a live memory address or show that DOSBox-X used this exact LE mapping. E11 did not obtain a runtime memory comparison. Therefore the file-offset → reconstructed bytes link is established, but the runtime mapping and application-entry transition remain NOT TESTED.

## G4 — DPMI request/return: PARTIAL; completion not captured

Using the existing E10 DOSBox-X debugger controller, E11 installed `BPINT 31`; the debugger acknowledged the breakpoint and `BPLIST` showed it installed. After `RUN`, the captured CPU/register state was `CR0=00000011`, CPL 0, `CS:EIP=0070:00005409`, `EAX=00000006`, `EBX=00000070`, `ECX=0`, `EDX=0`, `EFLAGS=00000006`, with GDT/IDT and LDT selector `0x68` active. This matches the earlier candidate DPMI function 0006h (Get Segment Base Address) registers.

The debugger transcript does not emit a distinct breakpoint-hit event, and its `RUN` response is only `OK`; that acknowledgement is not proof of the hit or a post-service return. No service return location, returned base value, carry flag or status was captured. Thus one complete, defensible DPMI call/return was **not** established. The isolated transcript is retained at [`debugger-transcript.jsonl`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e11-doom-le-startup/debugger-transcript.jsonl). The experiment did not modify DOSBox-X or collect uncontrolled instruction logs.

## G5 — WAD open service: PARTIAL

A second bounded run installed `BPINT 21 3D` and captured a register state consistent with DOS open/read-only: `AX=3D00`, `DS:DX=0759:1190`. A debugger memory dump at that address contained `C:\DOOM.EXE\0`, identifying the first observed open as the game executable, not the WAD. The raw guest-byte output is retained in [`wad-open-ds-dx-dump.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e11-doom-le-startup/wad-open-ds-dx-dump.txt); the raw debugger transcript is retained with the host-specific directory redacted in [`wad-debugger-transcript.jsonl`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e11-doom-le-startup/wad-debugger-transcript.jsonl). It does not contain a validated DOS return state.

E10’s DOSBox-X file logger records reads from `DOOM1.WAD`, but that logger is not proof of a guest `INT 21h` open request and does not provide the requested mode, carry or returned handle. The earliest guest WAD open and its result are NOT TESTED.

## G6 — ProtoOS capability gap

| Requirement | E11 evidence | Existing ProtoOS capability | Missing work | Priority |
|---|---|---|---|---|
| MZ startup | Outer MZ plus a nested MZ/LE chain; E10 observed DOS startup calls | R5 interprets a bounded 16-bit instruction subset | DOS process startup, MZ relocation/overlay semantics and verified extender handoff | First blocker |
| LE object loading | 3 objects, 108 pages, deterministic host reconstruction | No LE loader; R8 only proves a bounded native specimen path | Exact file/page semantics, page protections, mapping lifecycle and runtime comparison | High |
| LE relocation | 12,103 internal 32-bit offset and one internal 16-bit offset records | No LE fixup engine | Apply and independently validate exact-subset fixups, including cross-page cases | High |
| Runtime descriptors | DPMI candidate registers and protected-mode ring-0 observation only | R2/R8 have isolated native execution/service-trap proofs | DOS4GW descriptor, selector, privilege and return semantics | High |
| DPMI service | Candidate function 0006h only; call/return not proven | One experimental R8 service trap, not DPMI | Observe one authentic call/return before selecting a service scope | High |
| DOS file open | First captured candidate opens `C:\DOOM.EXE`; E10 file logger later reads WAD | S-01 provides bounded read-only FAT parsing, not DOS file handles | Observe WAD open mode/result and map DOS handles/errors onto a future bounded adapter | High |
| Application entry | Entry metadata and file-backed byte sample validated | R2/R8 provide selected CPL3 execution experiments | Runtime entry correlation and full startup chain | High |

R2’s compatibility-mode proof, R8’s private native execution/trap experiment, R5/R6 interpreter and console work, R7 Mode 13h model and S-01 read-only FAT parser are reusable evidence/components only at their proven boundaries. None supplies the DOS/4GW process, LE, DPMI or DOS file-handle integration required here. Any future transfer must retain AD-011 isolation, validated address spaces, bounded mappings and controlled traps; E11 makes no placement decision.

## G7 — Proposed next milestone (not authorized here)

Recommend a **bounded host-only LE relocation experiment for this exact specimen**. Reuse the validated object/page reconstruction and implement only the two observed internal fixup forms, without executing code. Acceptance should independently verify every patched source site and target against the decoded fixup records, include malformed/cross-page mutations, preserve the input SHA, and prove no writes escape the three bounded arrays. This would test the largest remaining image-format uncertainty without creating a production loader or changing architecture. The DOSBox-X DPMI request/return trace remains an independent prerequisite before choosing a DPMI compatibility scope.

## Verification record

| Activity | Result | Evidence |
|---|---|---|
| Specimen size and SHA-256 | PASS | `environment.json` |
| Unique nested MZ → LE header link | PASS | `doom-le-layout.json` |
| Object/page ranges and file bounds | PASS | `doom-le-layout.json` (108 page entries) |
| Fixup page-table monotonicity and record bounds | PASS | `doom-le-layout.json` |
| Fixup type/target inventory | PASS | 12,104 decoded records in `doom-le-layout.json` |
| Bounded host image reconstruction; no execution | PASS | object hashes in `doom-le-layout.json` |
| Synthetic truncated-input rejection | PASS | `py tools/retro/test_e11_le_probe.py -v` |
| Synthetic out-of-bounds page and malformed fixup rejection | PASS | same focused test command |
| DOSBox-X DPMI request/return | NOT TESTED to completion | attempt transcript; no conclusive hit/return/carry evidence |
| Runtime entry/page mapping | NOT TESTED | no live memory comparison |
| Guest DOS WAD open/result | NOT TESTED | E10 file logger shows WAD reads only |
| QEMU/kernel regressions | NOT APPLICABLE — host-only scope | no kernel or boot path changed |
| `git diff --check` | Run before commit | see branch verification record |

Reproduce the focused host checks from the repository root:

```powershell
py tools\retro\test_e11_le_probe.py -v
py tools\retro\e11_le_probe.py <path-to-DOOM.EXE> --output <path-to-doom-le-layout.json>
```

Full file hashes, raw debugger requests, outputs and environment provenance are under [`evidence/e11-doom-le-startup/`](evidence/e11-doom-le-startup/). The original game files and complete emulator logs remain outside Git. No GitHub Actions workflow was run or changed. No ProtoOS kernel, `main`, architecture contract, E12 or R10 work was started.
