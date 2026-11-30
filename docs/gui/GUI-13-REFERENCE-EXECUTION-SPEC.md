# ProtoOS — GUI-13 Implementation Specification
## Psycho Pinball Reference Execution and Runtime Dependency Analysis

**Status:** Approved for implementation  
**Prerequisite:** GUI-12R integrated into `main`  
**Approved GUI-12R head:** `9ac394e11ca10b3cf41ebbfb0003e68ea235b922`  
**Branch:** `codex/gui-13-psycho-reference`  
**Environment:** Native Windows host; isolated DOSBox-X reference environment  
**Game:** Psycho Pinball, DOS version  
**Execution scope:** External reference environment only  
**Integration:** Draft PR; owner-controlled merge

---

## 1. Objective

Execute the identified Psycho Pinball distribution in a controlled DOSBox-X environment and record its actual runtime requirements.

The primary questions are:

1. Does `_P_.EXE` load the separate `DOS4GW.EXE`?
2. How does the MZ stub transfer control to the LE program?
3. Which memory-management and DOS extender services are exercised?
4. Which DOS and BIOS calls are observed during startup?
5. Which resource files are opened?
6. Which graphics mode is selected?
7. Does the program use direct VGA register access?
8. How is keyboard input handled?
9. Which timing mechanisms appear necessary?
10. Can the game start and enter gameplay without sound hardware?
11. Which requirements are absent from ProtoOS?
12. What should the next bounded ProtoOS implementation milestone address?

**Primary deliverable:** An evidence-backed runtime dependency report identifying the first significant compatibility barriers.

Do not implement those missing capabilities during GUI-13.

## 2. Prerequisite integration

GUI-12R is approved but was unmerged at specification time.

Codex is authorized to:

1. Confirm remote `main` is at `4506186016405a700d0995216e2a7ab70cff88f7`.
2. Confirm GUI-12R PR #32 is at `9ac394e11ca10b3cf41ebbfb0003e68ea235b922`.
3. Verify a clean fast-forward.
4. Integrate GUI-12R, preserving commit history.
5. Confirm remote `main` and PR #32's merged status.
6. Create `codex/gui-13-psycho-reference` from the integrated baseline.

If the references differ or a clean fast-forward is impossible, stop and report the discrepancy.

Do not start GUI-13 from the earlier GUI-11 baseline.

Commit this specification before making implementation changes.

## 3. Identified game artifact

Use the existing local archive:

`%USERPROFILE%\Downloads\Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`

Previously recorded SHA-256:

`fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`

Confirm the hash before use.

Known package components include:

| Component | Established role |
|---|---|
| `psycho.bat` | Launches the game |
| `_P_.EXE` | Main MZ + LE executable |
| `DOS4GW.EXE` | Packaged DOS extender candidate |
| `install.exe` | Installer/configuration utility |
| `CONTROL.BIN` | Configuration data |
| `graphics/`, `titles/`, `fmv/`, `sound/`, `other/` | Packaged game resources |

The game archive has 120 inventoried entries.

Game-specific provenance remains unverified. Do not describe the archive as an authenticated commercial release.

The owner's instruction authorizes a bounded technical reference run of this local copy, not installation into Windows, redistribution or unrestricted execution.

## 4. Isolation and safety

Treat the archive as untrusted input.

Preferred execution environment:

- Disposable Windows Sandbox or isolated VM.
- DOSBox-X installed inside that environment.
- No network access.
- No shared writable host directories.
- No privileged execution.
- No access to the user's documents or other projects.
- No persistent changes outside the analysis workspace.

If Windows Sandbox or a suitable VM is unavailable, do not silently execute the game directly in the normal Windows user session. Document the available isolation options and stop at preparation.

Retain the original archive unchanged.

Stage the game in a disposable working directory and verify extracted file hashes against GUI-12R.

Do not run its Windows installers, if any.

All actual game execution must occur inside DOSBox-X.

Do not use an untrusted program to download additional executables, utilities or patches.

## 5. DOSBox-X environment

Use a pinned, identifiable DOSBox-X build.

Record:

- Version and build identifier.
- Download/distribution source.
- Executable SHA-256.
- Host environment.
- CPU profile.
- Memory allocation.
- Graphics machine profile.
- Cycles configuration.
- Sound settings.
- Mounted directory.
- Game command.
- Logging configuration.
- Time limit.

Start with a conservative configuration:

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
mount c C:\PsychoReference\game
c:
psycho
```

This is an illustrative starting configuration; substitute the actual isolated guest-accessible staging path.

Do not assume these settings are Psycho Pinball's requirements.

Validate settings against the installed DOSBox-X version.

Use a host-enforced execution timeout. The candidate 120-second limit may be reduced for individual probes.

Start with a read-only staged mount if compatible with startup. If the game requires writes, use a disposable writable copy inside the sandbox, with before/after hashes and a changed-file inventory.

Never grant writes to the original archive or installation.

## 6. Execution sequence

### Phase A — Initial startup

1. Verify the staged game files.
2. Start DOSBox-X with the pinned configuration.
3. Invoke the original `psycho.bat`.
4. Observe the initial program behaviour.
5. Record screen changes and diagnostic output.
6. Determine whether the game reaches a title/menu screen.
7. Stop when the objective is met or the configured limit is reached.

Record the exact result:

- Reaches title/menu.
- Starts but crashes.
- Displays an error.
- Stalls.
- Returns to DOS.
- Cannot execute.

Do not classify a running process as a successful game launch unless visible game functionality is observed.

### Phase B — Extender investigation

Investigate the transition from MZ startup to protected-mode execution.

Determine, where observable:

- Whether `DOS4GW.EXE` is opened or executed.
- Whether the extender is embedded, invoked externally or provided by the emulator.
- Whether DPMI services are requested.
- Whether XMS/EMS services are used.
- Whether the program enters protected mode.
- Whether the LE image is loaded.
- Whether control reaches the LE entry point.

Distinguish structural evidence from dynamically observed actions.

If the available instrumentation cannot distinguish these relationships, record them as unresolved.

Do not claim that the DOS extender was externally loaded merely because the game started successfully.

### Phase C — Basic interaction

Only if startup succeeds:

1. Observe the title/menu screen.
2. Navigate to a table if possible.
3. Start one game.
4. Test basic left/right flipper controls.
5. Observe a short game scene.
6. Exit through the game's normal interface if supported.

Keep interaction bounded. No comprehensive gameplay campaign.

Do not implement an AI player or controller automation for this milestone.

## 7. DOS and BIOS call analysis

Use DOSBox-X's documented INT 21h and file-I/O logging capabilities where supported.

Capture targeted observations including:

- File open.
- File read.
- File seek.
- File close.
- Memory allocation.
- Program execution.
- Program termination.
- Directory/current-path operations.
- Environment access, if observable.

For each observed event, record:

- Interface.
- Function number.
- Available arguments.
- Return result.
- Program phase.
- Timestamp or ordered sequence number.
- Evidence source.

Where BIOS interrupts are relevant, identify the relevant interrupts using supported debugging mechanisms.

Do not claim a complete API inventory from partial logging.

Avoid unbounded instruction tracing or excessive logging that changes gameplay behaviour.

## 8. File dependency analysis

Produce an observed file-access inventory.

Classify files as:

- Opened during startup.
- Opened during menu.
- Opened during table loading.
- Opened during gameplay.
- Written during execution.
- Packaged but not observed being accessed.
- Unknown.

For each observed operation, retain:

- DOS path.
- Operation type.
- Result.
- Game phase.
- Relevant evidence.

If the game writes configuration or high scores, record the file change without committing the resulting commercial data.

Compare the observed file dependencies to the GUI-12R static dependency graph.

## 9. Graphics investigation

Identify the actual graphics mode used at startup and, if feasible, during gameplay.

Look for:

- INT 10h mode selection.
- VGA mode number.
- Resolution where observable.
- Indexed palette changes.
- Direct VGA register access.
- Mode X or planar addressing.
- VGA memory organization.
- Page flipping.
- Vertical-retrace synchronization.

Capture screenshots at:

1. Initial launch.
2. Title/menu.
3. Table selection, if reached.
4. Gameplay, if reached.
5. Any error or terminal failure.

Screenshots demonstrate visible behaviour, not exact hardware-register programming.

Do not infer VGA register usage solely from the game's appearance.

If precise VGA behaviour requires further instrumentation, identify the missing evidence and propose a focused follow-up rather than expanding this milestone.

## 10. Input and timing

Record the observed keyboard behaviour.

Investigate whether the game uses:

- DOS keyboard services.
- BIOS keyboard services.
- Direct keyboard hardware.
- Key press/release state.
- Multiple simultaneous keys.

For timing, investigate:

- PIT usage.
- Timer interrupts.
- Retrace polling.
- Busy-wait loops.
- Emulator cycle sensitivity.
- Frame cadence where measurable.

If startup and gameplay succeed, perform at most one controlled cycles comparison to identify obvious timing sensitivity.

Do not run an extensive performance benchmark.

Do not infer original hardware timing from host elapsed time alone.

## 11. Audio investigation

Start with sound disabled.

Determine whether Psycho Pinball can:

- Initialize.
- Reach its menu.
- Load a table.
- Enter gameplay.

If successful without sound, classify audio as nonessential for those observed phases.

Do not claim that audio is wholly optional unless a complete relevant scenario supports that statement.

If sound-disabled startup fails, record the error and investigate whether the failure is caused by configuration or a missing audio device.

Do not implement sound emulation.

## 12. Source and evidence discipline

Commercial game files must remain outside the repository.

Committed evidence may include:

- Executable hashes.
- File-access summaries.
- Structural metadata.
- Small technical traces.
- Emulator configuration.
- Aggregated service counts.
- Observed VGA mode identifiers.
- Derived compatibility findings.
- Small screenshots where appropriate and permitted.
- Source-pinned analysis reports.

Do not commit:

- Executable game binaries.
- Music.
- Extracted graphics assets.
- Resource archives.
- Large disassembly dumps.
- Complete commercial data files.

All findings must distinguish:

- CONFIRMED_STATIC.
- OBSERVED_RUNTIME.
- PROBABLE.
- UNKNOWN.
- NOT_OBSERVED.

`NOT_OBSERVED` must not be treated as proof that a dependency is absent.

## 13. Compatibility matrix update

Update the GUI-12 matrix with actual runtime observations.

Each finding must include:

| Field | Required |
|---|---|
| Capability | Yes |
| Observed requirement | Yes, or UNKNOWN |
| Evidence | Yes |
| Confidence | Yes |
| Runtime phase | Where applicable |
| ProtoOS support | Yes |
| Gap severity | Yes |
| Dependency | Yes |
| Candidate solution | Yes |
| Implementation priority | Yes |

Separate the requirements of:

1. The DOS stub.
2. The DOS extender.
3. The LE game image.
4. Optional peripherals.

Do not collapse all observed service calls into a generic "game requires DOS/4GW" statement.

## 14. Architecture implications

Compare the runtime findings against three execution approaches.

### A — Extended 16-bit interpretation

Evaluate its suitability for loading the DOS stub and handling the protected-mode transition.

### B — Isolated native 386-compatible guest execution

Evaluate the feasibility of executing suitable guest instructions natively while trapping privileged operations.

Do not assume x86-64 long-mode segmentation behaves like a native 386 protected-mode process.

Explicitly identify the compatibility and isolation requirements.

### C — Hybrid execution environment

Evaluate whether a bounded interpreter could handle initialization while a different guest-execution mechanism handles protected-mode application code.

Explain how transitions, shared memory and DOS/BIOS services would work conceptually.

No architecture is approved by this comparison.

## 15. Deliverables

Create:

- `docs/gui/GUI-13-REFERENCE-EXECUTION-SPEC.md`
- `docs/gui/GUI-13-IMPLEMENTATION-REPORT.md`
- `docs/retro/PSYCHO-PINBALL-RUNTIME-ANALYSIS.md`
- `docs/retro/PSYCHO-PINBALL-RUNTIME-COMPATIBILITY-MATRIX.md`
- `docs/retro/GUI-13-EXECUTION-ARCHITECTURE-OPTIONS.md`
- `docs/gui/evidence/gui-13/`

Evidence directory should contain:

- Emulator environment description.
- Emulator configuration.
- Game archive and executable hashes.
- Runtime result JSON.
- Selected log summaries.
- File-access observations.
- Graphics observations.
- Screenshots where appropriate.
- Test and verification output.
- SHA-256 manifest.

Reports must include the exact implementation source SHA.

## 16. Acceptance gates

### G0 — Baseline

- GUI-12R integrated.
- Correct new branch.
- Specification committed first.
- No architectural contracts changed.

### G1 — Environment

- Game artifact hash verified.
- Disposable isolation established.
- DOSBox-X build pinned.
- No network access.
- Original files preserved.

### G2 — Startup

- Game startup attempted in the reference environment.
- Actual result documented.
- Failure or success supported by evidence.

### G3 — Extender

- External versus embedded extender relationship investigated.
- LE startup/transition assessed.
- Unresolved details clearly reported.

### G4 — DOS services and files

- Targeted logs captured where supported.
- Startup file dependencies identified.
- No unsupported completeness claims.

### G5 — Graphics and interaction

- Actual visible startup state recorded.
- Graphics mode and input behaviour investigated.
- Gameplay interaction performed only if feasible.

### G6 — Compatibility and architecture

- Existing matrix updated.
- Requirements separated by runtime layer.
- Candidate execution approaches compared.
- Next implementation experiment identified.

### G7 — Verification and evidence

- Configurations and source versions pinned.
- Reports reproducible.
- Evidence manifest valid.
- Relevant focused tests pass.
- No commercial binaries committed.
- GitHub Actions remain disabled.

A blocked runtime probe must be reported as BLOCKED or PARTIAL rather than marked PASS.

## 17. Scope and testing policy

Do not modify:

- ProtoOS kernel execution.
- DOS16 interpreter.
- DOS application catalog.
- GUI rendering architecture.
- Process isolation.
- Filesystem drivers.
- Device contracts.

Host-only tooling and analysis scripts are permitted.

Do not run the complete OS regression matrix.

Native QEMU is unnecessary unless a new ProtoOS execution component is unexpectedly introduced, in which case stop for architectural approval.

## 18. Completion criteria

GUI-13 is complete when the team can explain, with observable evidence, what happens between launching `PSYCHO.BAT` and reaching the game's startup state or first failure.

The report must identify the significant remaining obstacles to reproducing that sequence in ProtoOS.

The preferred outcome is reaching the game's menu and observing a short gameplay sequence, but a well-characterized startup failure is also a useful technical result.

Open a draft PR for independent review.

Do not merge or begin implementing DOS4GW, DPMI, protected-mode execution or additional VGA features without owner approval.