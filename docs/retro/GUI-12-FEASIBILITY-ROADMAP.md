# GUI-12 — Feasibility Roadmap

**Evidence baseline:** GUI-12 inspector source `dcfa951ff4b5a92d40b2436fdfe77cb5ae107fa9`.  
**Current disposition:** do not begin a compatibility implementation until game provenance, identity and requirements are established.

## Dependency order and provisional priorities

1. **P0 — Identify the artifact and launch chain.** Obtain provenance confirmation; inventory files in place; hash every candidate executable; inspect launch scripts/config; use the MZ/COM/LE/LX inspector. Exit when the primary executable, wrapper relationship and chain are known. If the local package is not legitimate or cannot be identified, stop game-specific work.
2. **P0 — Establish loader/extender requirements.** Determine whether the game image is 16-bit real mode, a DOS extender image, or another form; distinguish game code from extender responsibilities. Do not classify DOS/4GW by a byte string alone. Exit with a traceable format/dependency graph or record a specific unresolved blocker.
3. **P1 — Observe startup in an external reference runtime.** Pin emulator/build and configuration; perform a short launch; collect selected file opens, DOS/BIOS services, video mode changes and initialization errors. Extend tracing only to answer a concrete question. Do not call screen output a complete trace.
4. **P1 — Map static requirements to current facilities.** Compare observed requirements against GUI-11 COM interpreter, modeled 1 MiB, GUI-10/11 fixed Mode 13h display, bounded input slices and absent general DOS filesystem/audio services. Keep unknowns explicitly unknown.
5. **P2 — Measure interactive requirements.** Only if a verified game reaches a menu/table in reference runtime: observe key pathways, simultaneous controls, timer/retrace behavior and frame changes in the bounded scenario. Report measured cadence and limits; do not extrapolate to ProtoOS performance.
6. **P3 — Optional audio/persistence.** Establish whether the game can reach basic play with sound disabled; inventory any configuration/save writes. Avoid emulation work until essential startup/play requirements are known.

## Up to three candidate experiments for separate approval

### E1 — Provenance-verified package inventory and static inspection

- **Objective:** identify the main launch executable and its structurally validated format/dependencies.
- **Prerequisites:** owner confirms legitimate provenance and authorizes inspection; package remains outside Git.
- **Specimen:** the exact local package and files selected by its launcher.
- **Pass:** filenames, sizes, SHA-256 values, MZ/LE/LX/COM metadata and observed launcher references are recorded; ambiguities are named.
- **Fail:** unreadable/truncated/ambiguous files or unresolvable entry point, with no fabricated chain.
- **Bound/exit:** static only; no execution or disassembly campaign; stop after startup chain is mapped.
- **Implication:** narrows whether subsequent runtime reference work is necessary; selects no ProtoOS design.

### E2 — Bounded external DOSBox-X startup trace

- **Objective:** record only enough real behavior to understand startup requirements and failure point.
- **Prerequisites:** E1 identifies a provenance-verified copy; pinned DOSBox-X build; disposable read-only mount/config. The game runs only in the external reference environment, as allowed by the GUI-12 specification.
- **Specimen:** one identified installation; no modifications; outputs and logs outside Git except minimal derived evidence.
- **Pass:** reproducible configuration reaches a documented startup state and captures selected file, DOS/BIOS and video events.
- **Fail:** cannot launch or trace evidence is incomplete; record exact limitation.
- **Bound/exit:** startup through title/menu only; stop after objective met or first unresolved blocker; no broad gameplay trace.
- **Implication:** distinguishes observed game dependencies from extender/runtime dependencies; still not ProtoOS evidence.

### E3 — Requirement-specific reference probe

- **Objective:** answer one post-startup uncertainty (input, timer/retrace, VGA behavior, audio optionality, or persistence) selected from E2 evidence.
- **Prerequisites:** E2 reaches stable menu/game state and identifies one concrete unknown.
- **Specimen:** same verified copy and a pinned emulator configuration.
- **Pass:** one bounded observation answers the selected question with logs/counter/screenshot whose limitations are stated.
- **Fail:** selected instrumentation cannot expose the behavior; mark unknown rather than broaden scope.
- **Bound/exit:** one question and a short reproducible scenario; no compatibility campaign.
- **Implication:** updates only the corresponding matrix row; any implementation experiment requires separate approval.

## Stop conditions

Stop if provenance fails, the release cannot be identified, tracing expands into unbounded reverse engineering, the only path requires running the commercial binary inside ProtoOS, or a permanent loader/process/device architecture decision becomes necessary. Do not implement DPMI, DOS/4GW, a protected-mode DOS loader, new VGA modes, audio hardware, or a general DOS filesystem as part of this reconnaissance.
