# ProtoOS R9 — Real DOS Game Compatibility Assessment

**Target:** id Software DOOM 1.9 shareware, `DOOM.EXE` 709,905 bytes; SHA-256 `b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27`. **Base:** R8 `09318f3739e70769de6aa6c579e9ae147c031669`. Analysis only; independent review requested.

## Provenance and method

A filename search under the owner's Documents, Downloads and Desktop found no Psycho Pinball copy; this is not proof none exists elsewhere. The fallback is the original Doom 1.9 shareware distribution from the [mirror of id Software's FTP archive](https://ftp.gwdg.de/pub/misc/ftp.idsoftware.com/idstuff/doom/doom19s.zip). Archive SHA-256 `cacf0142b31ca1af00796b4a0339e07992ac5f21bc3f81e7532fe1b5e1b486e6`; its MD5 `244d181457c9be5f28b91b488e67e042` matches the [SlackBuilds distribution record](https://www.slackbuilds.org/repository/15.0/games/doom_shareware_data/). The archive's original `DOOMS_19.DAT` identifies id Software, version 1.9, shareware and permits distribution. The binary and assets remain outside the repository under `%LOCALAPPDATA%\ProtoOS\r9-game`.

Extracted the ZIP, concatenated `DOOMS_19.1` then `.2`, and used `tar -tf joined.bin` and `tar -xf joined.bin` to inspect/extract the self-extracting archive; no installer or game was executed. `DOOM1.WAD` is 4,196,020 bytes, SHA-256 `1d7d43be501e67d927e415e0b8f3e29c3bf33075e859721816f652a526cac771`. Companion executables: `SETUP.EXE` 45,884 bytes, `DM.EXE` 33,640, `DWANGO.EXE` 65,021, `IPXSETUP.EXE` 18,051 and `SERSETUP.EXE` 20,257. Readme describes SETUP and optional network/serial helpers; their need for the selected startup path is unverified. The game binary contains `doom1.wad`; actual file opens and configuration behavior are not traced.

## Binary inspection

[`doom-executable-metadata.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r9-doom19s/doom-executable-metadata.json) records the read-only inspector result, including raw values. MZ declared image length is 62,116 bytes, header 512 bytes, 78 relocation entries at file offset 30; initial CS:IP `01bd:2372`, SS:SP `0121:0340`. Bytes immediately after the MZ image begin `BW`; `DOS/4G`, `DOS/4GW Professional Protected Mode Run-time`, and DPMI strings occur in the binary. This supports a bound DOS/4G-family extender, but exact startup control flow and which services execute remain untraced. The MZ `e_lfanew` value is outside this file, so it must not be blindly followed.

A structurally plausible embedded LE header is at file offset `0x27acc`. It specifies 108 pages of 4096 bytes, three objects, entry object 1 offset `0x40b48`, and stack object 3 offset `0x85e10`. Objects: 1 size `0x44f71`, base `0x10000`, flags `0x2045`, 69 pages; 2 size `0x19`, base `0x60000`, flags `0x1045`, one page; 3 size `0x85e10`, base `0x70000`, flags `0x2043`, 38 file pages. The inspector validates the MZ declared extent and relocation table bounds, LE header/object table/page-map/fixup-section extents, entry/stack object bounds, and object page ranges. It does **not** decode individual LE fixup records, validate all page-data offsets, resolve runtime relocations, or establish which LE candidate is reached at runtime. Treat this as metadata evidence, not proof of a working loader or complete validation. The LE data-page offset field is `0x1ce00`; its base interpretation must be verified before loading. Open Watcom documents DOS/4GW and LE behavior in its [programmer's guide](https://open-watcom.github.io/open-watcom-v2-wikidocs/cpguide.html).

## Compatibility matrix

| Requirement | Evidence | ProtoOS and gap | Priority |
|---|---|---|---|
| 16-bit DOS startup | MZ CS:IP, relocations and BW following image | R5–R7 interpret a narrow COM subset; no general MZ/extender startup | First blocker |
| Protected-mode executable | Plausible LE objects and entry above | R8 executes a flat supplied specimen; no LE object/fixup loader | Startup critical, extent needs validation |
| 32-bit execution | LE 386 header; extender strings | R2/R8 have one CPL3 compatibility execution proof; full register/interrupt semantics unknown | Startup critical |
| Memory and descriptors | LE object sizes; DPMI strings | R8 fixed pages only; allocation, descriptors and mapping behavior missing | Likely startup; actual calls unknown |
| DOS/DPMI services | Extender and DPMI strings | No general service implementation; actual requested calls **Unknown** | Trace before prioritizing |
| Filesystem read | `doom1.wad` string and accompanying data | S-01 bounded read-only FAT parser exists; no DOS file service integration | Likely startup; exact sequence unknown |
| Filesystem write/configuration | README describes SETUP config | DOS write integration absent; whether first startup needs it **Unknown** | Unknown |
| VGA, keyboard, sound | README lists VGA and recommends sound; binary has sound/keyboard startup strings | R7/R6 interpreter-side models; no native bridge or audio. Actual first requests **Unknown** | Graphics likely for visible startup; input/audio timing unknown |

## Strategy and next experiment

**A — native compatibility adapter:** R8's CPL3 transition is reusable; safely loading this specific LE layout and implementing observed DOS/DPMI calls would require substantial bounded loader, memory and trap work. It preserves isolation but the true service set is still unknown.

**B — reuse an existing open-source emulator/extender component:** an established implementation may cover startup and devices, but source license, host dependencies, isolation and maintenance must be reviewed before selection. DOSBox-X is an example to evaluate ([source and license](https://github.com/joncampbell123/dosbox-x)); no code was imported and suitability for ProtoOS is unproven.

**C — limited real-mode interpreter followed by native 32-bit execution:** R5–R7's interpreter supplies a starting design, but the real MZ/BW extender startup and transitions are far beyond its existing subset. A boundary for DOS callbacks and native execution would need careful state and memory mediation; whether this is less work than reusing an emulator is unknown.

Recommend **B for the next discovery step**, using a locally isolated emulator with tracing to observe the genuine game's startup and earliest DOS/DPMI/file requests, while retaining A as a possible later implementation path. A trace can distinguish the first actual blocker from assumed API requirements. The smallest defensible next milestone is to boot the genuine shareware executable in that isolated diagnostic environment and capture its initial MZ/extender path and first file or DPMI requests, with executable hash and reproducible configuration; it requires a suitable tracing emulator and a separate owner-issued milestone. No production interfaces or R10 are authorized by this assessment.

## Verification and limitations

- **PASS:** inspected the extracted real `DOOM.EXE` with `python kernel/scripts/inspect_r9_mz_le.py <path-to-DOOM.EXE>`; output and hash are retained in the metadata JSON.
- **PASS:** a 64-byte truncation of the actual executable was rejected with exit 1; see [`truncated-input.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r9-doom19s/truncated-input.txt). Python 3.13.17 and bsdtar/libarchive 3.8.9 were used.
- **NOT TESTED:** game execution, observed DOS/DPMI calls, dynamic relocation, graphics, keyboard, sound, configuration behavior and gameplay. Strings and documentation do not prove a call occurs on the first startup path.
- **NOT TESTED:** full historical QEMU regressions; no kernel or shared runtime was changed. Existing main boot status is not revalidated here.
- **Architecture:** AD-003, AD-005/009, AD-011, AD-014/015 and OQ-3/OQ-30 remain in force; no architecture decision or permanent contract changed. No GitHub Actions runs were triggered. This branch is isolated from `main` and R8.
