# ProtoOS — GUI-14
## Psycho Pinball DOS/4GW Startup Instrumentation

**Status:** Approved for Codex implementation  
**Baseline:** `30c50ed9c784ad4de52027f4061b8aff4f0af6cc`  
**Branch:** `codex/gui-14-dos4gw-instrumentation`  
**Type:** Controlled reference experimentation and runtime analysis  
**Target:** Psycho Pinball, DOS edition  
**Integration:** Draft PR; independent review; owner-controlled merge

---

## 1. Objective

Identify the runtime mechanisms involved in launching Psycho Pinball's 386-targeted LE executable.

Five questions drive this milestone:

1. Does `_P_.EXE` actually load the separate `DOS4GW.EXE`?
2. What executes first: the MZ DOS stub, an external extender, or an embedded loader?
3. Which DOS and memory-management interfaces participate in startup?
4. Where and how does execution transition into the LE application?
5. What does ProtoOS need to implement to reproduce that startup sequence?

**The primary deliverable is a traceable startup and loader dependency model.**

A second successful menu launch without additional diagnostic evidence does not meet the milestone's objective.

## 2. Development controls

Before starting:

- Confirm `main` matches the approved baseline.
- Create an isolated GUI-14 worktree and branch.
- Commit this specification first.
- Preserve previous GUI-13 evidence.
- Keep all 11 GitHub Actions workflows disabled.
- Do not modify unrelated worktrees, caches or untracked artifacts.
- Do not modify ProtoOS execution code.

The architectural decisions remain authoritative.

No permanent loader, DPMI, DOS/4GW or process-execution contract is authorized by this milestone.

## 3. Reference environment

Reuse the established GUI-13 QEMU/FreeDOS configuration wherever possible.

Previously verified environment:

- QEMU 11.1 with WHPX.
- FreeDOS 1.4 LiveCD.
- One virtual CPU.
- 512 MiB configured guest RAM.
- Disposable qcow2 writable overlay.
- Read-only game transfer ISO.
- Networking disabled.
- No host-shared directories.
- No host-device passthrough.
- 120-second host watchdog.

The original archive and its SHA-256 must be reverified before use.

All probes must run from disposable guest copies. Never modify the source archive.

The Windows QEMU build lacks `-sandbox`. Preserve the existing isolation measures and document this limitation.

### DOSBox-X option

DOSBox-X 2026.10.01 was previously downloaded and hash-verified.

It may be used if an isolated execution environment is established.

A suitable option is a disposable Linux VM under QEMU running a compatible DOSBox-X build, provided the necessary graphics, debugging and log facilities are available.

Do not assume the existing Windows executable can run in that guest.

Do not substitute direct Windows-host execution for a missing isolated environment.

If DOSBox-X remains unavailable, proceed with appropriately bounded QEMU/FreeDOS probes instead of blocking all work.

## 4. Experiment A — External DOS4GW dependency

This experiment has the highest priority.

Use two otherwise identical disposable guest environments.

### A1 — Baseline

Launch `PSYCHO.BAT` with the original package.

Record:

- Whether the title menu appears.
- Visible messages.
- Exit or failure state.
- Approximate time to the first visible result.
- Relevant file and process evidence, if available.

### A2 — Companion unavailable

In a separate disposable guest copy, rename the external `DOS4GW.EXE` so it cannot be found by its original name.

Do not delete it from the archive or original installation.

Run the same command with identical configuration.

Record:

- Whether the game starts.
- Whether the title menu appears.
- Any explicit DOS4GW error.
- Whether a different failure occurs.
- Any change in the startup sequence.

### Interpretation

| Outcome | Interpretation |
|---|---|
| Missing companion causes an explicit loader error | Strong evidence of dependency |
| Game still reaches menu | External companion may not be needed for that path |
| Game fails differently | Relationship remains inconclusive |
| Both runs fail | Experiment inconclusive |

**Important:** A successful run without the companion does not prove that the executable never uses DOS/4GW functionality. It may use an embedded extender or another loading mechanism.

No modifications beyond this controlled guest-local rename are authorized for Experiment A.

## 5. Experiment B — DOS stub analysis

Use the previously identified `_P_.EXE`.

Relevant static evidence:

- MZ executable.
- 96-byte DOS header.
- DOS-declared image size: 10,830 bytes.
- LE header at file offset `0x2A50`.
- LE CPU type: 386.
- Two LE objects.
- External DOS4GW candidate in the package.

Perform bounded static inspection of the DOS stub.

Identify:

- Its real-mode entry point.
- Initial stack setup.
- Relevant DOS interrupts.
- Potential external loader references.
- Any observed DOS4GW name or path construction.
- Loader initialization logic.
- Protected-mode transition candidates.
- LE header discovery.
- Relevant embedded strings.

A disassembler may be used for a short, targeted section of the DOS stub.

Do not attempt to reverse-engineer the complete game.

Record instruction offsets and short technical observations rather than committing large disassembly dumps.

Separate instruction decoding from hypotheses about program control flow.

## 6. Experiment C — Targeted DOS startup tracing

Choose one feasible instrumentation method:

1. DOSBox-X debugger and INT 21h logging inside a suitable VM.
2. A narrowly scoped DOS diagnostic utility or interrupt logger inside the FreeDOS guest.
3. QEMU-supported CPU debugging, provided the guest execution context can be identified reliably.

Do not implement a general-purpose DOS debugger.

### Required events

Prioritize:

| Interface | Observation |
|---|---|
| INT 21h AH=4Bh | Program execute/load |
| INT 21h AH=3Dh | File open |
| INT 21h AH=3Fh | File read |
| INT 21h AH=42h | File seek |
| INT 21h AH=3Eh | File close |
| INT 21h AH=48h/49h/4Ah | DOS memory allocation/free/resize |
| INT 2Fh | Multiplex services, where relevant |
| INT 31h | DPMI services, if observed |
| XMS/EMS interfaces | Memory-management involvement, if observed |

Log only selected calls necessary to answer the startup questions.

Do not infer that a call was absent merely because the chosen logger did not capture it.

### Logger constraints

If using a guest-side interrupt logger:

- Prefer a trusted, existing diagnostic mechanism.
- Use minimal, fixed-capacity logging.
- Avoid recursive DOS calls from interrupt handlers.
- Preserve original registers and flags correctly.
- Handle reentrancy and interrupt-vector restoration.
- Validate the logger using a small redistributable DOS fixture before running Psycho Pinball.
- Stop if instrumentation causes instability or significantly alters program behavior.

A logger that changes the execution outcome cannot be treated as neutral evidence.

## 7. Experiment D — LE handoff

Investigate how control reaches the LE executable.

Candidate observations:

- DOS stub execution.
- Extender initialization.
- Protected-mode entry.
- LE image mapping or relocation.
- Segment or selector setup.
- Entry-object and entry-offset transfer.
- Initial protected-mode code execution.

The current static inspector identifies the LE structure but does not establish its runtime loading mechanism.

Record the highest stage supported by evidence.

Use these outcome levels:

- `MZ_ENTRY_OBSERVED`
- `EXTENDER_ACTIVITY_OBSERVED`
- `PROTECTED_MODE_OBSERVED`
- `LE_IMAGE_LOAD_OBSERVED`
- `LE_ENTRY_OBSERVED`
- `HANDOFF_UNRESOLVED`

Do not mark a stage reached merely because the title menu appeared.

The menu proves that some functional application startup path completed, but not which internal mechanism supplied it.

## 8. Controlled scope

Keep each experiment bounded.

Maximum initial execution time: 120 seconds per guest run.

Do not perform:

- Full gameplay testing.
- Audio reverse engineering.
- Extensive instruction traces.
- Arbitrary resource-format decoding.
- Binary patching.
- Game decompilation.
- DOS/4GW implementation.
- New ProtoOS execution architecture.
- Performance benchmarking.

Additional focused runs are permitted only when they address a concrete unresolved startup question.

Avoid an unbounded sequence of trials.

## 9. Evidence requirements

Create:

`docs/retro/PSYCHO-PINBALL-EXTENDER-ANALYSIS.md`

`docs/retro/PSYCHO-PINBALL-STARTUP-TRACE.md`

`docs/retro/GUI-14-COMPATIBILITY-IMPLICATIONS.md`

`docs/gui/GUI-14-IMPLEMENTATION-REPORT.md`

`docs/gui/evidence/gui-14/`

Structured evidence must include:

- Source SHA.
- Reference environment and tooling.
- Exact game archive SHA-256.
- Baseline run result.
- Companion-unavailable run result.
- DOS stub findings.
- Selected trace events, if available.
- Evidence-based execution-stage classification.
- Comparison to GUI-13 startup evidence.
- Known limitations.
- SHA-256 manifest.

Do not commit commercial executables, extracted assets, substantial disassembly dumps or entire game disk images.

## 10. Compatibility implications

Use the evidence to update the following decisions.

### Decision A — External extender requirement

Is the companion `DOS4GW.EXE` necessary for the observed startup?

Record confirmed, probable or unresolved status.

### Decision B — Protected-mode execution

What evidence supports a protected-mode execution requirement, and how far can the transition be observed?

Distinguish LE structural metadata from runtime observations.

### Decision C — Execution architecture

Compare three candidate approaches:

- Extend the current DOS16 interpreter.
- Build an isolated native x86 guest execution environment.
- Introduce a hybrid loader and execution service.

Do not select a permanent approach without a separate architectural decision.

### Decision D — Next implementation target

Propose **one** narrow ProtoOS implementation experiment supported by the strongest findings.

Its goal must be attainable without running Psycho Pinball inside ProtoOS.

Examples include:

- A bounded real-mode MZ loader specimen.
- A protected-mode guest execution feasibility probe.
- A small LE image layout validator.
- A synthetic DOS service interface experiment.

The recommended experiment must specify:

- Objective.
- Architectural prerequisites.
- Small noncommercial specimen.
- Pass/fail criteria.
- Memory and execution boundaries.
- Risks.
- Explicit exclusions.

## 11. Acceptance gates

| Gate | Required result |
|---|---|
| G0 | Correct baseline, isolated branch, spec-first commit |
| G1 | Reproducible guest and verified source artifacts |
| G2 | Controlled companion-available and companion-unavailable comparison |
| G3 | Bounded DOS stub investigation |
| G4 | Targeted DOS/file/memory tracing attempted with documented coverage |
| G5 | LE handoff stage assessed without unsupported claims |
| G6 | Updated compatibility and architecture analysis |
| G7 | Source-pinned evidence, manifest and focused verification |

If detailed instrumentation is unavailable, report that explicitly. A valid controlled comparison and meaningful stub analysis may still justify partial acceptance, but do not claim complete startup tracing.

## 12. Stop conditions

Stop and report if:

- The reference VM loses its intended isolation.
- The original archive or unrelated host data would be modified.
- The diagnostic tool requires elevated or privileged host execution.
- Instrumentation becomes unstable.
- The required tracing is substantially broader than planned.
- The experiment would require unauthorized architecture changes.
- The only remaining progress would require commercial executable redistribution.

Do not weaken the isolation boundary merely to obtain more trace data.

## 13. Completion

GUI-14 should deliver a defensible answer to:

**How does Psycho Pinball's DOS startup reach its protected-mode application, and what minimum capabilities would ProtoOS need to reproduce that process?**

The ideal result establishes the external DOS4GW dependency and captures an observable LE handoff.

A narrower result is acceptable if the unobserved stages are identified precisely and supported by a reproducible follow-up plan.

Push the branch and open a draft PR for independent review.

Do not merge automatically or implement the resulting compatibility architecture.