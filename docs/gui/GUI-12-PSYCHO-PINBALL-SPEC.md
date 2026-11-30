# ProtoOS — GUI-12
## Psycho Pinball Compatibility Reconnaissance

**Status:** Approved for implementation  
**Starting baseline:** `4506186016405a700d0995216e2a7ab70cff88f7`  
**Branch:** `codex/gui-12-psycho-recon`  
**Type:** Analysis, tooling and compatibility feasibility  
**Primary target:** Psycho Pinball, DOS edition  
**Testing:** Focused host verification; QEMU only when justified  
**Integration:** Draft PR, independent review, owner-controlled merge

---

## 1. Objective

Determine what ProtoOS would need to implement to load, initialize and eventually execute the DOS version of Psycho Pinball.

This milestone is **reconnaissance, not game execution**.

The work must establish:

1. The game's actual executable format.
2. Its launcher and executable dependency chain.
3. Whether DOS/4GW, DPMI, DOS/32A or another extender is involved.
4. Required CPU operating modes and memory facilities.
5. DOS, BIOS and hardware interfaces used.
6. Graphics modes and presentation requirements.
7. Keyboard and timing dependencies.
8. Sound dependencies.
9. File-loading and filesystem behaviour.
10. The gap between these requirements and current ProtoOS capabilities.
11. A prioritized implementation roadmap supported by evidence.

The result must distinguish verified facts from hypotheses.

Do not attempt to implement the complete missing compatibility layer.

## 2. Baseline and governance

Before changes:

- Verify remote `main` is the approved GUI-11 integration SHA.
- Create the GUI-12 branch from that exact commit.
- Commit this specification first.
- Do not modify `main`.
- Do not enable GitHub Actions.
- Preserve unrelated worktrees and artifacts.

Founding architectural decisions and approved contracts remain authoritative.

This work must not introduce permanent architecture decisions without owner approval.

## 3. Target software identification

The target is the PC/MS-DOS version of Psycho Pinball, developed by Codemasters.

Background research indicates:

- 386-class processor requirement.
- At least 4 MB system memory.
- VGA and possibly tweaked VGA modes.
- Keyboard input.
- Optional Sound Blaster, Gravis Ultrasound and PC Speaker support.
- A likely DOS/4GW extender dependency.

Treat these as research leads until confirmed against a specific executable distribution.

Record the source and confidence level for each claim.

Do not assume all versions, releases or distribution packages are identical.

## 4. Commercial software handling

Psycho Pinball is commercial software.

**Do not download, redistribute, modify or commit copyrighted game binaries as part of GUI-12.**

Do not use unofficial game-download sites as an automatic acquisition mechanism.

Check whether a legitimate local installation or owner-provided copy is already accessible.

If available:

- Inspect it locally.
- Record executable filenames, sizes and SHA-256 hashes.
- Keep all commercial binary content outside the Git repository.
- Retain only derived technical findings and small non-copyrighted metadata.
- Record the local evidence source without exposing unnecessary private paths.

If unavailable:

- Continue with documented public technical research.
- Build and validate the inspection pipeline using repository-owned or freely redistributable test binaries.
- Mark all game-binary-specific findings as unverified.
- Do not invent executable headers, imports, runtime traces or file layouts.
- Report the missing artifact as a blocker for complete game-specific acceptance.

GUI-12 may be partially completed without the original game binaries, provided the remaining gaps are accurately documented.

## 5. Deliverable A — DOS executable inspector

Implement a reusable host-side binary-inspection tool.

Suggested location:

`tools/dos_executable_inspector.py`

Supported initial identification:

- Raw `.COM` candidates.
- DOS MZ executables.
- MZ relocation tables.
- DOS executable headers and initial register settings.
- Embedded or chained LE/LX executable images.
- Potential DOS extender signatures.
- DOS stub presence.
- Overlay indicators where reliably identifiable.
- Unknown or unsupported formats.

Inspect byte-level structures with explicit bounds checks.

For MZ files, report:

- Header size.
- Declared file size.
- Relocation count and table bounds.
- Initial CS:IP.
- Initial SS:SP.
- Minimum/maximum allocation fields.
- Overlay number.
- File-backed load-image range.

For LE/LX structures, report available validated metadata without implementing execution.

Do not identify an executable as DOS/4GW simply because its contents contain the string `DOS4GW`.

Separate:

- Structural identification.
- Signature matches.
- Heuristics.
- Unsupported/ambiguous identification.

Malformed files must produce controlled errors.

No executable code may run during static inspection.

## 6. Deliverable B — Launcher dependency analysis

If game files are available, identify the startup chain.

Determine:

- Primary entry executable or batch script.
- Referenced executable files.
- DOS extender executable.
- Configuration files.
- Required resource archives.
- Relative working-directory assumptions.
- Environment variables.
- Command-line options.
- Installer versus game runtime.
- External libraries or overlay files.

Create a directed dependency graph.

For example, a possible dependency pattern is:

```text
Launcher / batch file
        |
        v
DOS executable
        |
        +-- DOS extender
        |
        +-- Game resources
        |
        +-- Configuration
        |
        +-- Audio configuration
```

This is illustrative; the actual dependency graph must come from inspection evidence.

Do not assume `DOS4GW.EXE` is necessarily the main game executable.

## 7. Deliverable C — Controlled reference runtime

When a legitimate game copy is available, use an established DOS compatibility environment as a behavioural reference.

Prefer a reproducible DOSBox configuration.

The reference environment must not be represented as ProtoOS.

Record:

- Emulator name and version.
- CPU configuration.
- Guest memory allocation.
- Video configuration.
- Sound configuration.
- Working directory.
- Launch command.
- Actual game startup sequence.

Where supported by the reference environment, capture:

- Executable and file opens.
- Video-mode changes.
- DOS/BIOS interrupts.
- Protected-mode or extender initialization.
- Timer usage.
- Keyboard activity.
- Errors and termination.
- Relevant guest register/memory observations.

Use existing debugger or logging facilities where available.

Do not claim a complete API trace from screen recordings or uninstrumented emulator output.

If the game runs successfully, observe a bounded scenario:

1. Startup.
2. Main menu.
3. Table selection.
4. Enter a table.
5. Basic flipper interaction.
6. Exit.

No exhaustive gameplay testing.

If debugging or tracing is unavailable, record that limitation and continue with static evidence.

## 8. Deliverable D — CPU and memory compatibility

Establish the executable's requirements for:

- 16-bit real mode.
- 16-bit protected mode, if applicable.
- 32-bit protected mode, if applicable.
- 386 instruction support.
- Segment descriptors and selectors.
- Memory allocation.
- Address translation.
- Interrupt handling.
- Privileged instructions.
- Protected-mode transitions.
- DPMI or equivalent extender services.

Distinguish the game's requirements from those of its extender.

Compare against ProtoOS:

- Existing bounded 16-bit `.COM` interpreter.
- Existing 1 MiB modeled guest memory.
- Existing GUI DOS execution sessions.
- Existing protected-mode kernel experiments.
- Existing CPL3 feasibility work.
- Current absence of a general DOS protected-mode process environment.

Do not assume the GUI DOS interpreter's limitations imply that the ProtoOS kernel cannot support the required CPU mode.

Consider alternative architectures without implementing them.

### Candidate architecture A — Extend DOS16 interpretation

Advantages:
- Leverages existing code.
- Straightforward diagnostic integration.

Disadvantages:
- Large instruction coverage burden.
- Potential performance limitations.
- Greater complexity for protected-mode memory semantics.

### Candidate architecture B — Isolated native guest execution

Use hardware CPU execution where appropriate, with controlled guest memory and traps.

Advantages:
- Potentially much higher guest execution throughput.
- Less instruction emulation for ordinary CPU operations.

Disadvantages:
- Privileged instruction handling.
- Isolation and address-space requirements.
- DOS extender compatibility.
- More complex scheduling and recovery.

### Candidate architecture C — Hybrid compatibility environment

Combine native or emulated execution with selective DOS/BIOS/hardware services.

Assess whether this offers a practical route given ProtoOS's existing contracts.

No candidate is automatically approved for implementation.

Provide evidence, complexity estimates and major risks for each.

## 9. Deliverable E — Graphics requirements

Determine the game's actual video behaviour.

Investigate:

- Standard VGA Mode 13h.
- Tweaked VGA modes.
- VGA register programming.
- Planar addressing.
- VGA memory banking.
- Palette/DAC writes.
- Scrolling mechanisms.
- Retrace synchronization.
- Framebuffer dimensions.
- Guest-to-host pixel conversion.
- Effective animation rate where measurable.

Compare with GUI-10:

- Existing Mode 13h support.
- Fixed indexed palette.
- 64,000-byte framebuffer snapshot.
- Nearest-neighbour rendering.
- Event-driven presentation.
- Existing desktop compositor.

Identify whether the current GUI-10 graphics model could display the application without substantial changes.

Do not implement new VGA modes, DAC programming or hardware register emulation in GUI-12.

## 10. Deliverable F — Input and timing requirements

Inspect keyboard usage:

- BIOS keyboard services.
- DOS keyboard services.
- Direct keyboard controller access.
- Hardware IRQ expectations.
- Key make/break behaviour.
- Simultaneous-key requirements.
- Input polling frequency.

Inspect timing:

- BIOS tick counter.
- PIT programming.
- Timer interrupts.
- Busy-wait loops.
- VBlank/retrace synchronization.
- Game-loop timing.
- Delay and sleep assumptions.

Assess whether ProtoOS's current 10 Hz cooperative DOS scheduling would be appropriate.

For a pinball game, pay particular attention to input responsiveness and simulation timing.

Do not infer precise timing requirements without measurements or direct program evidence.

## 11. Deliverable G — Audio and file services

Identify sound and storage requirements.

Audio:

- Sound Blaster models.
- AdLib/OPL.
- Gravis Ultrasound.
- PC Speaker.
- DMA.
- IRQ configuration.
- Audio initialization.
- Whether the game can run with sound disabled.

Storage:

- DOS file open/read/seek/close services.
- Working-directory handling.
- Configuration reads/writes.
- Save and high-score files.
- Resource archives.
- File enumeration.
- Required path semantics.

For each dependency, classify:

- Essential for startup.
- Essential for basic gameplay.
- Optional.
- Unknown.

Do not implement sound hardware or a DOS filesystem in this milestone.

## 12. Deliverable H — Compatibility gap matrix

Produce a structured compatibility matrix.

Required columns:

| Field | Purpose |
|---|---|
| Capability | Specific instruction/service/feature |
| Game requirement | What the application appears to require |
| Evidence | File offset, trace event or source |
| Confidence | Confirmed / probable / unknown |
| ProtoOS status | Supported / partial / absent |
| Implementation approach | Candidate solution |
| Dependency | Other facilities required first |
| Complexity | Low / medium / high |
| Risk | Technical or architectural risk |
| Priority | Recommended development order |

Avoid treating guessed requirements as confirmed gaps.

Every critical gap must have traceable evidence.

## 13. Prioritization

Use these priority classes:

**P0 — Cannot load**

Executable structure, loader, protected-mode environment, memory initialization and critical runtime setup.

**P1 — Cannot reach menu**

Essential DOS/BIOS services, resource loading and display initialization.

**P2 — Cannot play**

Keyboard, timers, game-loop behaviour and essential graphics operations.

**P3 — Optional fidelity**

Audio, enhanced graphics presentation, configuration conveniences and nonessential peripherals.

Order tasks by dependencies, not only by apparent difficulty.

Do not place a feature in P0 merely because it is absent from ProtoOS.

## 14. Recommended feasibility experiments

Based on findings, propose up to three narrowly scoped experiments for future approval.

Examples:

1. Load and inspect a legally distributable 32-bit DOS executable image.
2. Demonstrate a bounded protected-mode guest transition or execution environment.
3. Demonstrate a VGA register or planar-memory behaviour required by the game.

These are candidates, not authorized implementations.

Each proposed experiment must have:

- A single objective.
- Required prerequisites.
- A minimal specimen.
- Explicit pass/fail criteria.
- A bounded scope.
- An exit condition.
- Architectural implications.

## 15. GUI-11 integration

GUI-12 may add host-side analysis tools and a read-only report viewer to the existing DOS Compatibility Lab **only if this remains small and does not require changing its execution architecture**.

Primary output should be structured reports, not extensive new GUI development.

Do not add Psycho Pinball as a runnable catalog specimen unless the necessary executable format and execution environment already exist.

Do not hardcode a fake Psycho Pinball compatibility result.

The existing six GUI-11 specimens and tests must remain unchanged.

## 16. Reports and evidence

Create:

`docs/retro/PSYCHO-PINBALL-RECONNAISSANCE.md`

`docs/retro/PSYCHO-PINBALL-COMPATIBILITY-MATRIX.md`

`docs/retro/GUI-12-FEASIBILITY-ROADMAP.md`

`docs/gui/GUI-12-IMPLEMENTATION-REPORT.md`

`docs/gui/evidence/gui-12/`

Required evidence:

- Exact source SHA.
- Toolchain versions.
- Game distribution identification, if available.
- Executable SHA-256 hashes.
- Static inspection JSON.
- Dependency graph.
- Runtime observations, if collected.
- Compatibility matrix.
- Unresolved questions.
- Proposed next experiments.
- SHA-256 evidence manifest.

Do not commit copyrighted game binaries, extracted commercial assets, or substantial disassembly dumps.

Keep game-specific evidence minimal and technical.

## 17. Acceptance gates

### G0 — Baseline and design

- Correct GUI-11 baseline.
- Branch isolated.
- Specification committed first.
- Existing architecture decisions unchanged.

### G1 — Static inspector

- MZ header parsing.
- Format identification.
- Bounds validation.
- LE/LX recognition where structurally present.
- Clear unknown-format handling.
- Controlled malformed-file rejection.
- Focused host tests.

### G2 — Software inventory

- Provenance recorded.
- Available artifacts cataloged.
- Extender dependencies assessed.
- Unavailable binaries explicitly identified.

### G3 — Reference runtime

- Reproducible environment documented where a game copy exists.
- Bounded launch scenario performed where feasible.
- Real observations separated from assumptions.
- No fabricated traces.

If the game is unavailable, report BLOCKED for game-specific dynamic validation rather than claiming PASS.

### G4 — Compatibility analysis

- CPU and memory.
- DOS/BIOS services.
- Graphics.
- Input.
- Timing.
- Audio.
- Filesystem.
- Confidence and evidence per finding.

### G5 — Architecture comparison

- Current ProtoOS capability mapped.
- Alternative execution approaches compared.
- No permanent decision made without approval.

### G6 — Roadmap

- Prioritized gaps.
- Explicit dependency order.
- Up to three bounded experiments.
- Estimated implementation complexity.
- Risks and stop conditions.

### G7 — Documentation and regression

- Source-pinned evidence.
- Valid JSON and hashes.
- Focused inspector tests.
- Relevant GUI-11 regressions if code is touched.
- Clear PASS/PARTIAL/BLOCKED verdicts.
- No GitHub Actions.

A missing proprietary binary is not grounds for manufacturing data or silently broadening scope.

## 18. Explicit exclusions

GUI-12 must not implement:

- DOS/4GW compatibility.
- DPMI services.
- A protected-mode DOS loader.
- General MZ/LE/LX execution.
- VGA register emulation.
- Sound Blaster emulation.
- General DOS filesystem services.
- New game-specific engine logic.
- Game binary patching.
- Protected-mode process scheduling.
- Permanent ABI or driver contracts.
- General DOS gaming support.

No changes to existing memory-isolation contracts are authorized.

## 19. Stop conditions

Stop implementation work and report if:

- Executable analysis requires unauthorized acquisition or redistribution.
- The game version cannot be reliably identified.
- Static inspection would require an unbounded reverse-engineering project.
- The task requires executing commercial binaries within ProtoOS.
- A permanent architecture change becomes necessary.
- A compatibility conclusion cannot be supported by evidence.
- The work significantly disrupts existing GUI-11 behaviour.

Research may continue within the approved bounded scope even when game-specific dynamic verification is blocked.

## 20. Completion

GUI-12 is complete when it produces a defensible technical answer to:

**What exactly must ProtoOS implement to load and run Psycho Pinball, and in what order should those capabilities be developed?**

The answer must be supported by reproducible evidence, distinguish confirmed requirements from uncertain ones, and propose bounded next steps.

Push the finished branch and open a draft PR for independent review.

Do not merge or begin the proposed implementation experiments without owner authorization.