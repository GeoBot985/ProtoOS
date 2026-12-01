# ProtoOS — GUI-19
## DOS/4GW Runtime Interface Reconnaissance

**Status:** Authorized for Codex implementation, conditional on GUI-18 integration  
**Baseline:** Actual `main` SHA after PR #38 is merged  
**Required ancestor:** `58d8f30d3c55972a05e4e5c9dc820d491c583dd5`  
**Branch:** `codex/gui-19-dos4gw-runtime`  
**Milestone:** Controlled reference-environment instrumentation  
**Target:** Psycho Pinball DOS version, `_P_.EXE` and its external `DOS4GW.EXE`  
**Implementation impact:** Host tooling, disposable guest instrumentation, reports and evidence only  
**Integration:** Draft PR, independent review, owner-controlled merge

---

## 1. Objective

Observe the actual DOS/4GW runtime environment used by Psycho Pinball during startup.

Previous milestones established:

- Psycho Pinball reaches its title menu under FreeDOS 1.4/QEMU.
- The startup path requires an external `DOS4GW.EXE` companion.
- Its MZ and LE executable structures have been identified.
- GUI-16R independently decoded its 15,700 LE fixup records.
- GUI-17 relocated the LE image using explicit experimental selector assignments.
- GUI-18 demonstrated genuine CPL3 execution of a self-authored 386 LE specimen using cross-page and selector relocations.

The remaining uncertainty concerns the **runtime contract** rather than the executable format itself.

GUI-19 must investigate:

1. DOS stub and extender startup.
2. Actual DOS/4GW execution and handoff.
3. Protected-mode entry state.
4. Descriptor and selector assignments.
5. DOS, BIOS and DPMI service usage.
6. Memory allocation and ownership expectations.
7. Interrupt handling.
8. The minimum runtime functionality required to reach the game's initial screen.

**No ProtoOS DOS/4GW implementation is authorized.**

## 2. Mandatory baseline

Before starting:

1. Confirm PR #38 is merged.
2. Confirm remote `main` includes the accepted GUI-18 implementation and evidence.
3. Record the actual merged SHA.
4. Create an isolated GUI-19 branch and worktree.
5. Commit this specification first.
6. Leave unrelated worktrees and untracked files untouched.
7. Keep all 11 GitHub Actions workflows disabled.

If GUI-18 is not integrated, report the unmet prerequisite without proceeding to implementation.

Do not silently merge GUI-18 or stack GUI-19 onto an unmerged branch.

## 3. Existing evidence and scope

Review the following documents before developing instrumentation:

- `docs/retro/PSYCHO-PINBALL-RUNTIME-ANALYSIS.md`
- `docs/retro/PSYCHO-PINBALL-RUNTIME-COMPATIBILITY-MATRIX.md`
- `docs/retro/PSYCHO-PINBALL-STARTUP-TRACE.md`
- `docs/retro/PSYCHO-PINBALL-EXTENDER-ANALYSIS.md`
- `docs/retro/GUI-14-COMPATIBILITY-IMPLICATIONS.md`
- `docs/retro/PSYCHO-PINBALL-COMPLETE-RELOCATION.md`
- `docs/retro/GUI-18-PROTECTED-EXECUTION-FEASIBILITY.md`

These documents establish useful baselines but do not prove the actual DOS/4GW handoff sequence.

GUI-19 must not promote their earlier hypotheses into runtime facts without direct evidence.

## 4. Specimen identification

Use the established Psycho Pinball archive.

Archive SHA-256:

`fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`

Main executable `_P_.EXE` SHA-256:

`a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`

DOS/4GW companion SHA-256:

`dd9f4f342533f99570475b62e53231a468de2e3d83e4fc31e80c27d3a7d6b49c`

Verify the actual files before running experiments.

Use the same specimens throughout, unless explicitly documenting a different version.

Do not commit commercial binaries, memory dumps containing executable code, proprietary assets or substantial disassembly.

## 5. Isolation requirements

All commercial code execution must occur inside a disposable, isolated reference environment.

The known-good reference was:

- FreeDOS 1.4 LiveCD.
- QEMU 11.1 on Windows.
- One guest CPU.
- 512 MiB guest RAM.
- Offline guest.
- Read-only game transfer media.
- Disposable guest storage.
- No host folder sharing or device passthrough.

These conditions are the minimum reference baseline, not a claim of perfect containment.

### Required protections

- Disable guest networking.
- No shared writable host folders.
- No host device passthrough.
- Do not execute DOS binaries directly on Windows.
- Keep the original archive immutable.
- Stage copies inside disposable guest storage.
- Use a host watchdog.
- Prevent guest persistence beyond the controlled experiment.
- Record the VM configuration and executable hashes.

QEMU's unsupported Windows `-sandbox` flag must not be treated as enabled.

A debugging environment may be substituted only if it supplies an equivalent or stronger isolation boundary.

A host-level DOSBox-X execution is not authorized simply because the emulator is convenient. The previous project evidence explicitly identified the absence of a suitable second isolation boundary.

## 6. G0 — Instrumentation feasibility assessment

Before launching the game, assess practical observation methods.

Compare:

**A. QEMU TCG debugging**

Potential observations:

- CPU mode transitions.
- Register state.
- Segment selectors.
- Descriptor-table state.
- Selected interrupt and exception activity.
- Breakpoint-controlled execution.

Limitations:

- Generic interrupt tracing may be noisy.
- Guest debugging can be difficult before the protected-mode handoff.
- CPU debugging alone does not necessarily identify DOS API semantics.

**B. Guest-local DOS instrumentation**

Potential observations:

- Selected INT 21h functions.
- File opens and EXEC operations.
- Interrupt-vector changes.
- Memory allocation calls.
- Entry and return register state.

Limitations:

- Hooking DOS interrupts may affect execution.
- Protected-mode services may bypass real-mode hooks.
- A TSR or debugger cannot automatically observe every DOS/4GW interaction.

**C. Isolated DOSBox-X debugger**

Potential observations:

- DOS and BIOS interrupt activity.
- CPU transitions.
- Memory and descriptor state.
- Extender execution.

Limitations:

- Must run inside an acceptable isolation boundary.
- Performance and debugger behaviour may differ from the existing QEMU reference.

### Decision requirement

Select the method with the best practical chance of answering the targeted questions.

Prefer a bounded, minimally invasive approach.

Do not build a general DOS debugger or emulator.

If necessary, combine two methods, but only when the second answers a specific question the first cannot.

Record why the selected approach is trustworthy and what it cannot observe.

## 7. G1 — Reference startup reproduction

Reproduce the known-good startup.

Expected sequence:

1. Boot FreeDOS.
2. Verify guest-local game files.
3. Launch the original `PSYCHO.BAT`.
4. Observe the Codemasters splash.
5. Reach the Psycho Pinball title menu.
6. Stop before gameplay.

Do not repeat the missing-DOS4GW comparison unless it is necessary for instrumentation validation; GUI-14 already established that dependency.

Record:

- Source hashes.
- VM configuration.
- Exact launch command.
- Startup outcome.
- Failure point, if any.
- Host watchdog status.

A successful screenshot is an endpoint observation, not proof of specific internal services.

## 8. G2 — DOS stub and extender handoff

Investigate the transition from `_P_.EXE` to the external `DOS4GW.EXE` and onward to the LE application.

Target observations:

- Initial MZ stub execution.
- DOS EXEC request for the companion.
- Companion executable entry.
- Relevant DOS version or memory checks.
- Protected-mode initialization.
- LE loading or relocation activity.
- Transfer of control to the application entry.

### Evidence requirements

Where accessible, record:

- Instruction address.
- CPU execution mode.
- CS:EIP or CS:IP.
- Register snapshot.
- Relevant interrupt number and function.
- Target filename or module identity.
- Return status.
- Observed transition sequence.

Use addresses and register values from captured runtime state, not solely static LE metadata.

The most important result is whether we can **directly observe the LE entry being reached**.

If this cannot be established, mark:

`LE_ENTRY_UNOBSERVED`

Do not infer the entry transfer merely because the game later displays its menu.

## 9. G3 — Protected-mode execution state

Capture a bounded snapshot immediately before or at the earliest verified LE application execution point.

Investigate:

- CR0 protected-mode state.
- CR3 and paging state, where applicable.
- CR4, where relevant.
- CS, DS, ES, FS, GS and SS.
- EIP.
- ESP.
- EFLAGS.
- GDTR and LDTR.
- Available descriptor definitions.
- Code/data/stack segment base and limit.
- CPL and relevant privilege attributes.

The reference environment may use a legacy 386 protected-mode configuration rather than ProtoOS's IA-32e compatibility mode.

**Do not equate those operating modes.**

### Selector analysis

Specifically determine whether the seven Psycho Pinball selector fixups correspond to runtime descriptors that can be observed.

For each relevant selector, record:

- Target LE object.
- Actual selector value, if observed.
- Descriptor base.
- Effective limit.
- Access rights.
- Privilege level.
- Whether it appears to address the object's memory.
- Whether the value is stable across reference runs.

Do not invent selector values.

If instrumentation cannot establish selector assignments, preserve them as unresolved.

A single snapshot may not prove that all seven fixup sites received a particular selector. Distinguish directly inspected fixup sites from inferred common assignments.

## 10. G4 — DOS and DPMI service reconnaissance

Capture a **bounded startup service inventory**.

Prioritize:

| Interface | Questions |
|---|---|
| INT 21h | File operations, EXEC, memory, version, environment, termination |
| INT 31h | DPMI descriptor, memory and callback services |
| INT 2Fh | Multiplex, XMS or DPMI discovery and related services |
| INT 10h | Video initialization or mode changes |
| INT 16h | Keyboard initialization or polling |
| INT 1Ah | Time/clock queries |
| IRQ/exception routes | Interrupt ownership and protected-mode fault handling |

These are candidate interfaces, **not claims that Psycho Pinball necessarily uses them**.

Record each observed call's:

- Interface and function.
- Entry register values relevant to its meaning.
- Return values or status.
- Phase of startup.
- Count.
- Caller context, if available.

Distinguish:

- DOS stub calls.
- DOS/4GW extender calls.
- Game-application calls.
- Unknown caller.

If a call cannot be attributed reliably, classify it as unknown rather than guessing.

Do not log every instruction or every repeated polling call.

Aggregate repetitive activity and retain representative examples.

## 11. G5 — Memory requirements

Investigate how the extender establishes the game's memory environment.

Questions:

1. Does DOS/4GW provide its own DPMI host?
2. Does it detect or use an existing DPMI provider?
3. What conventional-memory services are used?
4. Are XMS or EMS facilities queried or used?
5. How are protected-mode objects allocated?
6. How are descriptors assigned?
7. What code/data/stack addressing conventions are established?
8. Is paging enabled?
9. What memory ownership and cleanup behaviour is observable?

Report only directly supported findings.

In particular, do not assume that the presence of INT 31h calls proves which component is providing DPMI services.

If no DPMI calls are captured, distinguish lack of instrumentation coverage from genuine absence.

## 12. G6 — Minimal graphics and resource observations

If the instrumented reference reaches the title menu, capture only the following additional information where inexpensive:

- First observed video-mode transition.
- Whether the mode is established through BIOS or direct hardware programming.
- Selected startup file opens.
- The first evidence of application-side display activity.

Do not instrument full gameplay.

Do not implement VGA, keyboard, sound or filesystem compatibility.

Audio, mouse, persistence and performance profiling are outside GUI-19.

## 13. Controlled repeat

Perform one additional focused run when useful to verify a material observation.

Priority examples:

- Confirm the same LE entry.
- Check whether selector values are deterministic.
- Confirm a critical DPMI service call.
- Establish whether an observation was caused by the debugger.

Keep the repeat small.

Do not run a broad matrix or multiple execution environments just to increase evidence volume.

If the debugger materially alters startup behaviour, record the disturbance and do not claim an unaffected reference run.

## 14. Instrumentation output

Produce a concise versioned JSON report:

`protoos-gui19-runtime-observations-v1`

Suggested fields:

```json
{
  "schema": "protoos-gui19-runtime-observations-v1",
  "source_sha": "",
  "specimen_sha256": "",
  "reference_environment": {},
  "instrumentation": {},
  "startup": {},
  "extender_handoff": {},
  "protected_mode_state": {},
  "selectors": [],
  "service_calls": [],
  "memory_observations": [],
  "unresolved_questions": [],
  "confidence": {},
  "errors": []
}
```

Every substantive observation should have:

- An evidence reference.
- An observation phase.
- A clear confidence classification.

Use these classifications:

- `OBSERVED_RUNTIME`
- `CORROBORATED_RUNTIME`
- `CONFIRMED_STATIC`
- `INFERRED`
- `UNOBSERVED`
- `BLOCKED`

Do not treat `UNOBSERVED` as proof of non-use.

## 15. Comparison with ProtoOS

Compare the observed reference environment with the accepted ProtoOS capabilities.

The comparison should explicitly recognize that ProtoOS already has:

- Genuine 32-bit CPL3 execution under x86-64 compatibility mode.
- LE layout validation.
- Full relocation under modeled selector assignments.
- A feature-local executable-mapping experiment.
- Protected code and data pages.
- Controlled fault capture.
- Controlled exit and resource cleanup.

These are established capabilities, but they do not automatically provide DOS/4GW-compatible execution semantics.

### Gap matrix

For each observed requirement, record:

- What Psycho Pinball actually requests.
- Which reference component supplies it.
- Whether ProtoOS already provides an equivalent.
- Whether the difference is structural, semantic or architectural.
- Estimated implementation complexity.
- Dependencies.
- A recommended next investigation or experiment.

Use qualitative complexity bands rather than unsupported effort estimates.

### Architectural caution

Do not assume that the best solution is to port DOS4GW, emulate DOS, provide DPMI, or introduce a hypervisor.

Assess the evidence before recommending one of those approaches.

The owner retains authority over architectural direction.

## 16. Explicit exclusions

GUI-19 must not:

- Execute Psycho Pinball under ProtoOS.
- Execute DOS4GW under ProtoOS.
- Implement a DOS subsystem.
- Implement DPMI.
- Add BIOS service emulation.
- Implement new executable-loader contracts.
- Add general process management.
- Change the scheduler.
- Change the kernel's memory model.
- Implement video or sound devices.
- Modify commercial executable files.
- Change the GUI.
- Enable GitHub Actions.
- Select a permanent compatibility architecture.

Reference-environment instrumentation and narrowly scoped host tooling are permitted.

No ProtoOS kernel changes are required or authorized.

## 17. Testing and verification

Use evidence-focused tests rather than the historical OS regression suite.

Required:

- Tooling argument and bounds tests, if new tooling is created.
- Controlled parser tests for trace records.
- Verification of source hashes.
- Exact guest-environment configuration.
- Confirmation that expected evidence files exist.
- Evidence manifest verification against committed Git bytes.
- Validation that reported service calls correspond to actual captured observations.
- Controlled treatment of truncated or unavailable traces.

A single bounded reference run plus one targeted repeat is sufficient if it answers the central questions.

Do not run R10/R11 or GUI-18 regressions; no executable implementation is changing.

### Failure handling

If tracing fails:

1. Preserve relevant diagnostic output.
2. Identify the failing stage.
3. Try one clearly justified alternate bounded method if safe.
4. Stop if the available tools cannot expose the required transition.

Do not silently replace runtime observations with static analysis.

## 18. Deliverables

Create:

`docs/gui/GUI-19-IMPLEMENTATION-SPECIFICATION.md`

`docs/gui/GUI-19-IMPLEMENTATION-REPORT.md`

`docs/retro/GUI-19-INSTRUMENTATION-ASSESSMENT.md`

`docs/retro/GUI-19-DOS4GW-HANDOFF-ANALYSIS.md`

`docs/retro/GUI-19-PROTECTED-MODE-STATE.md`

`docs/retro/GUI-19-RUNTIME-DEPENDENCY-MATRIX.md`

`docs/gui/evidence/gui-19/`

Evidence must include:

- Spec-first commit SHA.
- Tested source SHA.
- Input specimen hashes.
- Reference environment identity.
- Instrumentation configuration.
- Reproducible commands.
- Relevant bounded traces.
- Protected-mode register/selector observations, if captured.
- Service-call inventory.
- Evidence validation.
- SHA-256 manifest.

Commercial executable content and full memory snapshots must remain outside Git.

### Evidence packaging requirement

The GUI-18R issue must not recur.

Before pushing:

- Verify every manifest-listed file exists in the committed Git tree.
- Compute hashes from committed blobs, not only Windows checkout files.
- Use narrowly scoped ignore and attribute exceptions where required.
- Verify essential logs are retrievable from GitHub.
- Keep evidence compact and non-proprietary.

## 19. Acceptance gates

| Gate | Requirement |
|---|---|
| G0 | GUI-18 integrated; branch and specification correctly based |
| G1 | Safe and reproducible instrumentation setup |
| G2 | Known-good startup reproduced |
| G3 | DOS stub/extender handoff observed or accurately classified as unresolved |
| G4 | Protected-mode state and selector evidence captured where accessible |
| G5 | Relevant DOS/DPMI/BIOS calls inventoried with trace support |
| G6 | Memory/runtime requirements classified |
| G7 | ProtoOS compatibility gaps updated |
| G8 | Bounded, independently reviewable evidence |
| G9 | No unauthorized architecture or implementation changes |

**Important:** GUI-19 may conclude `PARTIAL` or `BLOCKED` if the necessary runtime instrumentation cannot be obtained safely. It must not report all gates as passing based on the title-menu screenshot alone.

## 20. Completion and next decision

GUI-19 should answer:

**Which specific runtime services and CPU-state conventions does Psycho Pinball receive from DOS/4GW, and which of those are absent from ProtoOS?**

The report should conclude with one recommended next milestone, selected according to the observations.

Possible outcomes include:

- A narrow DPMI or DOS-service feasibility experiment.
- A selector/descriptor compatibility experiment.
- A startup interrupt-handling experiment.
- A controlled LE-entry observation experiment.
- Additional reference instrumentation if the handoff remains unknown.

Do not begin that next milestone.

Push the GUI-19 branch and open a draft PR.

Do not merge automatically.

**No permanent DOS/4GW compatibility architecture is authorized by GUI-19.**