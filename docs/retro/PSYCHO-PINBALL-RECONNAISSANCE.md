# GUI-12 — Psycho Pinball Compatibility Reconnaissance

**Disposition: PARTIAL; game-specific validation is blocked pending verified provenance.**  
**Baseline:** `4506186016405a700d0995216e2a7ab70cff88f7`  
**Specification-first commit:** `be80b32ad3da946baceca28563ade9e15e4b18ab`  
**Inspector source SHA:** `dcfa951ff4b5a92d40b2436fdfe77cb5ae107fa9`  
**Branch:** `codex/gui-12-psycho-recon`

## Findings

No Psycho Pinball executable or extracted commercial package was inspected. A matching-named archive exists under the owner's Downloads folder, but its source has not been confirmed. Its contents and hash were intentionally not read; only the matching name, location, size and timestamp were previously noted. Consequently, no exact release, executable format, launcher, extender, dependency, API use, device access or runtime behavior is established for the owner's copy. The archive is not included in Git.

Public research found a DOSBox compatibility-list entry for “Psycho Pinball - Codemasters (1995)” reporting a supported/playable result with DOSBox 0.73. This is a community-submitted compatibility observation; it does not identify the tested distribution, configuration, executable hash, or individual DOS/BIOS/hardware requirements. It is evidence that at least one unidentified copy was reported to work in DOSBox, not a ProtoOS compatibility result. [DOSBox compatibility entry](https://www.dosbox.com/comp_list.php?showID=1720)

Claims sometimes repeated for the game (386-class CPU, 4 MB RAM, VGA, sound devices and DOS/4GW) remain **research leads only** until tied to an identified release and its files. No claim in that list is used as a confirmed requirement here.

## Public format and reference-runtime research

- The DOS MZ header and loader fields are documented in Microsoft's *MS-DOS Encyclopedia* and the *MS-DOS Programmer's Reference*. The MZ page-count, header, relocation, initial register and allocation fields are the basis for the bounded inspector. [MS-DOS Encyclopedia](https://msarchive.pcjs.org/mspl13/msdos/encyclopedia/section2/), [MS-DOS Programmer's Reference (1991)](https://ftpmirror.your.org/pub/misc/bitsavers/pdf/microsoft/msdos_5/Microsoft_-_MS-DOS_Programmers_Reference_1991.pdf)
- Open Watcom's `exeflat.h` defines the 196-byte LE/LX header, object records, and distinct map entry structures: 4-byte LE entries and 8-byte LX entries. The inspector reports only bounded header/table metadata; it does not reconstruct or load an image. [Open Watcom `exeflat.h`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/watcom/h/exeflat.h)
- DOSBox-X documents options for logging INT 21h and file I/O and provides debugger facilities. Such logs can support selected observations, but they do not by themselves constitute complete CPU, VGA, keyboard, timer or sound traces. A future run would need a pinned build, explicit machine configuration, game identity and scope-specific instrumentation. [DOSBox-X command-line options](https://dosbox-x.com/wiki/DOSBox%E2%80%90X%E2%80%99s-Command%E2%80%90Line-Options)

## Inventory and dependency graph

| Item | Result | Confidence |
|---|---|---|
| Owner-accessible game archive | Matching-named archive noticed; provenance not verified; not opened | Unknown |
| Executable filenames, lengths, hashes | Not collected | Unknown |
| Launcher / batch files / configuration | Not inspected | Unknown |
| Main executable format | Not inspected | Unknown |
| Extender and external runtime files | Not inspected; string matches would be leads only | Unknown |
| Game resources, saves, working directory | Not inspected | Unknown |
| DOSBox reference run | Not performed | Blocked |

There is no evidence-based dependency graph yet. The following is an **empty evidence template**, not a claim about the game:

```text
Launcher / batch file  -- unknown -->  game executable  -- unknown -->  extender
          |                                     |                      |
          +-- unknown --> config/resources      +-- unknown --> data   +-- unknown --> DPMI services
```

## Current ProtoOS comparison

The integrated GUI-11 DOS Compatibility Lab runs six committed `.COM` specimens through the bounded `protoos-dos16::Machine`; it is not a general DOS loader or protected-mode DOS environment. The DOS16 workspace models 1 MiB and the GUI provides cooperative, bounded slices. GUI-10/11 provide a fixed indexed Mode 13h snapshot and shared desktop composition. These are evidenced existing facilities, but they do not establish compatibility with an unidentified MZ/LE/LX program, protected-mode extender, arbitrary VGA programming, sound hardware or a general DOS file system. See the GUI-11 implementation report and committed evidence under `docs/gui/`.

The feasibility comparison and evidence-qualified gap list are in [the compatibility matrix](PSYCHO-PINBALL-COMPATIBILITY-MATRIX.md). No permanent architecture choice is made. The ordered follow-up proposals are in [the feasibility roadmap](GUI-12-FEASIBILITY-ROADMAP.md).

## Gate status

| Gate | Result | Basis |
|---|---|---|
| G0 — Baseline and design | PASS | Isolated worktree from the approved baseline; this specification was committed first; no architecture documents changed. |
| G1 — Static inspector | PASS (tool scope) | Seven focused synthetic-fixture tests cover MZ fields, malformed bounds, LE/LX chained structures, LX map sizing, raw `.COM` heuristic and signature classification. No game file was parsed. |
| G2 — Software inventory | PARTIAL / provenance pending | Matching-named archive exists but is unopened and unhashed. No game-specific inventory or dependency chain is claimed. |
| G3 — Reference runtime | BLOCKED | Requires a provenance-verified game copy. No DOSBox run or game execution occurred. |
| G4 — Compatibility analysis | PARTIAL | Current ProtoOS facilities and public format/runtime references are described; all unobserved game requirements remain unknown. |
| G5 — Architecture comparison | PASS (analysis only) | Candidate trade-offs are compared in the roadmap; no architecture was selected. |
| G6 — Roadmap | PARTIAL | Dependency-ordered, bounded future experiments are proposed; prioritization cannot be game-specific until artifacts are identified. |
| G7 — Documentation and regression | PARTIAL | Source-pinned reports and synthetic evidence are prepared; game-specific report/evidence is unavailable. Focused inspector tests pass; GUI code was untouched. |

## Limits and owner input

To unblock G2/G3, the owner must confirm the archive was obtained from a legitimate source and authorize static inspection. Until then, it remains unopened. If provenance is confirmed, inspect in place, keep all bytes outside Git, record filenames/lengths/SHA-256, then consider a bounded external DOSBox-X run. No implementation experiment is authorized by this report.

**No RAM, power, latency or game-performance measurement was made. NOT APPLICABLE — no kernel/boot path is in scope for this hosted analysis/tooling milestone.** GitHub Actions were not run.
