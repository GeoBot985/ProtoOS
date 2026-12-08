# GUI-12R — Psycho Pinball Static Reconnaissance

**Static result: PASS with provenance and runtime caveats.** The local archive and launch chain are inventoried; no installer or game binary was executed.
**Baseline:** `4506186016405a700d0995216e2a7ab70cff88f7`
**Specification-first commit:** `be80b32ad3da946baceca28563ade9e15e4b18ab`
**Tested inspector source SHA:** `d33812b7c5ddc346c6ec9393360af072bad3a7f0`
**Branch:** `codex/gui-12-psycho-recon`

## Archive identification and handling

| Field | Value |
|---|---|
| Filename | `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip` |
| Location | Existing file in the user's Downloads folder; full personal path omitted |
| Format | ZIP |
| Size | 6,376,670 bytes |
| SHA-256 | `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c` |
| Entry count | 120 |
| Declared aggregate expanded size | 11,937,247 bytes |
| Provenance | **Unverified.** The archive itself contains no provenance proof sufficient to identify its source. The filename is not treated as proof of a release or lawful source. |

The ZIP inventory rejected no entries: all member paths passed absolute/drive/traversal, Windows-special-name, duplicate-name, special-file, encryption, per-file size, aggregate size and compression-ratio checks. Limits were 256 MiB archive size, 20,000 members, 128 MiB per expanded member, 1 GiB total expansion, and 1000:1 maximum ratio. Only batch/config/help text and four executable candidates were extracted, into a temporary directory outside the repository. Executable candidates were hashed and inspected as bytes; they were never launched. No commercial bytes were added to Git. Full entry names and size/CRC metadata are in [`archive-inventory.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/gui/evidence/gui-12/archive-inventory.json).

## Executable inventory

SHA-256 values below identify the files inside this exact local ZIP; they do not authenticate the distributor or release.

| Archive path | Size | SHA-256 | Static structure | Assessment |
|---|---:|---|---|---|
| `_p_.exe` | 487,871 | `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6` | DOS MZ; `e_lfanew` resolves to LE at file offset `0x2a50` (10,832), just beyond the DOS-declared size of 10,830. LE CPU type 2 (386), OS type 1, format level 0, 88 pages, 2 objects, 4096-byte pages; entry metadata object 1/offset 213,668 and stack object 2/offset 177,152. | **Confirmed likely game executable:** `psycho.bat` invokes it. DOS/4G string at offset 487,197. |
| `dos4gw.exe` | 265,420 | `dd9f4f342533f99570475b62e53231a468de2e3d83e4fc31e80c27d3a7d6b49c` | DOS MZ; declared MZ size 62,580, with 202,840 trailing bytes; DOS4GW and DOS/4G string matches. | Packaged extender candidate. The launcher does not name it directly; whether `_p_.exe` loads it remains unconfirmed. |
| `install.exe` | 77,546 | `e71d800c801bb1ff5e992fa917a9604e6007f0745d9b60e93ad95573b276b33b` | DOS MZ; no recognized chained header. | Configuration/install utility candidate, invoked by helper batch files. Not executed. |
| `PSYCHOTR.EXE` | 2,192 | `4d48d2697e7988a4967ffc6f25c4b34d384ed74c41bed5e0e1c0b70be4f6397c` | DOS MZ with a 32-byte header; no recognized chained header. | Role unresolved; not referenced by inspected batch files. Not executed. |

The inspector reads the bounded LE fixed header and object/page-map extents. It does not load or execute LE code and does not validate every LE table or infer the runtime DPMI provider. Full JSON results are in [`executable-inspections.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/gui/evidence/gui-12/executable-inspections.json).

## Launcher and dependency evidence

The extracted batch files establish these source-level edges:

```mermaid
flowchart TD
    U[User command: PSYCHO] --> B[psycho.bat]
    B -->|sets BLASTER=A220 I5 D1; launches| G[_P_.EXE]
    G -->|e_lfanew at 0x3c points to LE at 0x2a50| LE[LE image: 386 CPU type]
    G -.->|DOS/4G string; relationship not proved| D[dos4gw.exe in archive]
    H[help.bat] -->|invokes| I[install.exe]
    H --> HF[cfg/f_help.cfg]
    S[sound.bat] -->|invokes| I
    S --> SF[cfg/f_sound.cfg]
    N[next.bat] -->|absolute C:\\install path| I
    N --> NF[cfg/f_end.cfg]
    G -.->|co-packaged candidates; runtime opens unknown| R[graphics, titles, fmv, sound, other data]
```

`help.bat` and `sound.bat` display `PSYCHO`, `HELP` and `SOUND` as commands. `psycho.bat` sets the BLASTER environment string and invokes `_P_.EXE`. `sound.bat` passes `cfg/f_sound.cfg` to `install.exe`. That configuration offers “No Sound,” internal-speaker effects, several Sound Blaster variants, and Gravis Ultrasound/Max; choices configure `CONTROL.BIN`. This confirms offered setup options, not that every device works or that sound is optional during game startup. `next.bat` contains the absolute `C:\install` invocation, indicating an install-layout assumption. Five language-prefixed configuration/help sets are present (`e`, `f`, `g`, `i`, `s`).

The ZIP includes `graphics/*.gfx` and `.bin`, `titles/*.gfx` and `.bin`, `fmv/*.vhi`, `sound/*.mus` and `.sfx`, root `control.bin`, and `other/` blocks/table/state files. These are confirmed package contents; direct file-open references from the game executable are not established. The exact dependency graph and small derived batch-command/hash record are in [`launcher-dependency-analysis.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/gui/evidence/gui-12/launcher-dependency-analysis.json).

### Extender conclusion

The main launch target is structurally an MZ file with an LE image, CPU type 2, and a DOS/4G string. A separate `dos4gw.exe` with matching DOS4GW/DOS/4G string signatures is present. This makes a DOS/4GW association **probable**, not fully confirmed: strings alone do not prove a dependency, and the batch launch does not explicitly invoke `dos4gw.exe`. A bounded runtime file-open/loader observation would be needed to resolve the external-versus-embedded relationship. DPMI services, entry transition, and actual game/extender division remain unobserved.

## Compatibility facts and remaining unknowns

Confirmed from static evidence: MZ + LE executable structure; LE's declared 386 CPU type; direct batch launch; BLASTER environment setup; package presence of configuration utilities and resource directories; sound setup choices including a no-sound option. Still unknown: exact CPU instructions and execution mode used at runtime, DPMI/provider calls, total memory requirement, DOS/BIOS services, actual VGA modes/registers, keyboard path and timing, resource file opens, save/high-score writes, and whether the external `dos4gw.exe` is loaded.

The public DOSBox compatibility list reports a playable/supported result for an unidentified Psycho Pinball copy in DOSBox 0.73. It provides no binary hash or configuration, so it remains a separate community observation and does not authenticate or describe this ZIP. [DOSBox compatibility entry](https://www.dosbox.com/comp_list.php?showID=1720)

MZ fields follow Microsoft's *MS-DOS Encyclopedia* and *MS-DOS Programmer's Reference*. LE/LX fixed-header, object, CPU and map entry sizes follow Open Watcom's format declarations; its definitions distinguish 4-byte LE page entries from 8-byte LX entries. [MS-DOS Encyclopedia](https://msarchive.pcjs.org/mspl13/msdos/encyclopedia/section2/), [MS-DOS Programmer's Reference](https://ftpmirror.your.org/pub/misc/bitsavers/pdf/microsoft/msdos_5/Microsoft_-_MS-DOS_Programmers_Reference_1991.pdf), [Open Watcom `exeflat.h`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/watcom/h/exeflat.h)

## Proposed bounded DOSBox-X reference configuration (not run)

Only after provenance and execution conditions are assessed, use a disposable copy outside Git, mounted read-only, and a pinned DOSBox-X build. Suggested first-startup baseline:

```ini
[dosbox]
machine=svga_s3
memsize=16

[cpu]
core=normal
cputype=386
cycles=fixed 12000

[sblaster]
sbtype=none

[gus]
gus=false

[autoexec]
mount -ro c <read-only-staged-install>
c:
set BLASTER=A220 I5 D1
psycho
```

Launch with DOSBox-X's `-time-limit 120`; add its documented INT 21h/file-I/O logs only if they answer a defined question. This is a bounded candidate setup, not a statement that 16 MiB, S3 VGA, 12,000 cycles, or any sound configuration are game requirements. A read-only mount is suitable for a first startup/menu observation but may cause attempted game writes to fail. DOSBox-X documents the CPU/cycle settings, config-file selection, time limit, read-only mount and selected logging options. [CPU settings](https://dosbox-x.com/wiki/Guide%3ACPU-settings-in-DOSBox%E2%80%90X), [command-line options](https://dosbox-x.com/wiki/DOSBox%E2%80%90X%E2%80%99s-Command%E2%80%90Line-Options), [DOSBox-X source help for `MOUNT -ro`](https://dosbox-x.com/doxygen/html/dos__programs_8cpp_source.html)

No reference execution occurred because archive provenance is still unverified. Do not run the installer or game directly on Windows. If provenance is established, the permitted first runtime objective should be limited to startup/menu and selected file/DOS/BIOS/video observations, with an externally enforced time limit. Do not run the game inside ProtoOS in GUI-12R.

## ProtoOS comparison and gates

GUI-11 still provides a bounded 16-bit `.COM` interpreter, a modeled 1 MiB workspace, cooperative execution slices, and GUI-10/11's fixed Mode 13h presentation path. The Psycho image is MZ + LE with a 386 CPU declaration; current GUI execution does not provide an LE/DOS-extender environment. This establishes a format gap, not a decision to use emulation, native execution, or any specific process model. The compatibility matrix and roadmap retain all unobserved interfaces as unknown.

| Gate | Result | Evidence |
|---|---|---|
| G0 — Baseline/design | PASS | Isolated branch from GUI-11 baseline; spec-first history retained. |
| G1 — Inspector | PASS | 13 focused tests; ordinary/malformed MZ, bounded LE/LX, configurable size limits; current source SHA above. |
| G2 — Software inventory | PASS (static inventory) | Archive/hash, 120 checked entries, extracted text/config, four executable hashes and structural reports. Provenance itself remains unverified. |
| G3 — Reference runtime | BLOCKED | No provenance verification; no installer or game executed. |
| G4 — Compatibility analysis | PARTIAL | Static executable/launcher/config facts updated; runtime CPU, services, VGA, input, timing, audio and file behavior remain unknown. |
| G5 — Architecture comparison | PASS (comparison only) | Options compared in matrix/roadmap; no permanent choice selected. |
| G6 — Roadmap | PARTIAL | E1 inventory complete; E2 runtime probe is gated on provenance; E3 only if E2 exposes a specific question. |
| G7 — Evidence/regression | PASS for static scope | Source-pinned JSON, complete archive entry list, SHA-256 manifest and 13 test log; no GUI code changed; Actions not run. |

No RAM, power, latency or game-performance measurements were made. **NOT APPLICABLE — no kernel/boot path is in scope.** No architecture decision changed; applicable decisions include AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open.
