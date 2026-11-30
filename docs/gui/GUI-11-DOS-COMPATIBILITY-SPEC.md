# ProtoOS — GUI-11 Implementation Specification
## DOS Application Compatibility Harness

**Status:** Approved specification; implementation conditional on GUI-10 integration  
**Expected predecessor:** GUI-10 PR #30 at `4c769a8c40e827d166ea329d7ee6a237cab1a05c`  
**Implementation branch:** `codex/gui-11-dos-compatibility`  
**Environment:** Native Windows, pinned Rust toolchain, QEMU 11.1  
**Governance:** No architectural changes, GitHub Actions disabled, owner-controlled merges

---

## 1. Objective

Create an integrated compatibility harness that allows ProtoOS to run and assess several known DOS `.COM` programs using the existing execution infrastructure.

GUI-11 must provide:

1. A catalog of approved DOS specimens.
2. A graphical application-selection interface.
3. Execution through the existing DOS16 interpreter.
4. Appropriate text or VGA presentation according to the selected specimen.
5. Keyboard interaction where supported.
6. Structured execution diagnostics.
7. Explicit classification of successful and unsuccessful execution.
8. Machine-readable compatibility reports.
9. Reliable cancellation, cleanup and relaunch.

This is a compatibility investigation platform, not a general-purpose DOS launcher.

**Primary acceptance condition:** The user can select different DOS specimens through one application, execute them and inspect genuine compatibility results without changing or recompiling the kernel for each specimen.

## 2. Starting baseline

Before beginning implementation:

- Confirm GUI-10 PR #30 is merged.
- Confirm remote `main` equals the approved GUI-10 integration commit.
- Record the exact baseline SHA.
- Create `codex/gui-11-dos-compatibility` from that commit.
- Commit this specification before implementation.

Do not stack GUI-11 on unmerged work or start from the GUI-09 baseline.

## 3. Compatibility philosophy

Develop DOS compatibility from observed application requirements.

The intended progression is:

```text
Known DOS executable
        |
        v
Static inspection
        |
        v
Compatibility catalog
        |
        v
Bounded execution
        |
        +-- Supported operation
        |       |
        |       v
        |   Continue execution
        |
        +-- Unsupported operation
        |       |
        |       v
        |   Capture diagnostic
        |
        v
Structured result
        |
        v
Compatibility assessment
```

Do not automatically implement missing instructions or DOS services merely because a specimen encounters them.

Record the gap first. Extending the interpreter requires separate approval when outside the narrow GUI-11 implementation scope.

## 4. Specimen catalog

Implement a small, statically defined catalog.

Use the already committed specimens as the initial foundation:

| ID | Specimen | Expected behaviour |
|---|---|---|
| COM-01 | R5 `hello.com` | Text output and exit 42 |
| COM-02 | R6 `interactive.com` | Keyboard input, echo and exit 0 |
| COM-03 | R7 `graphics.com` | Mode 13h graphics, movement and exit 0 |
| COM-04 | Unsupported opcode specimen | Controlled failure |
| COM-05 | Unsupported DOS service specimen | Controlled failure |
| COM-06 | Instruction-budget specimen | Controlled termination by budget |

For negative specimens, use small, audited `.COM` programs with committed source and deterministic expected failure conditions.

All specimens must be committed to the repository.

Each catalog entry must specify:

- Stable specimen ID.
- Display name.
- Executable source path.
- Executable byte length.
- SHA-256 hash.
- Expected execution category.
- Input script where applicable.
- Maximum instruction/operation budget.
- Expected termination or failure condition.
- Expected output or framebuffer validation.
- Known limitations.

The catalog must not use executable filenames as unique identity.

Do not permit arbitrary host paths, URL downloads or unrestricted filesystem execution.

## 5. Shared execution host

Refactor the existing GUI-08/09/10 adapters only where needed to allow catalog-driven execution.

The required conceptual interface is:

```rust
struct DosSpecimen {
    id: SpecimenId,
    name: &'static str,
    bytes: &'static [u8],
    profile: ExecutionProfile,
    expected: ExpectedResult,
}
```

The exact Rust representation is an implementation detail.

### Requirements

- Reuse `protoos_dos16::Machine`.
- Retain the single approximately 1 MiB interpreter workspace.
- Retain session-generation protection.
- Retain bounded incremental execution.
- Retain the existing text and VGA output paths.
- Retain the bounded keyboard queue.
- Prevent two applications from executing DOS simultaneously.
- Ensure failed launches release all logical resources.
- Avoid storing the entire interpreter inside GUI app instances.

The compatibility harness must not become a second emulator.

Prefer modest reuse of existing adapters over creating an elaborate plugin or driver architecture.

## 6. Graphical compatibility application

Add one Start menu entry:

**DOS Compatibility Lab**

The window should be divided into three functional areas.

### Left — Program catalog

Show the known programs with their names and categories.

Examples:

- Hello.COM — Text
- Interactive.COM — Keyboard/Text
- Graphics.COM — VGA
- Unsupported Opcode — Negative test
- Unsupported Service — Negative test
- Budget Exhaustion — Negative test

### Centre — Execution display

Present the selected program using the appropriate existing mechanism.

Text programs use the bounded DOS console renderer.

Graphics programs use the GUI-10 VGA renderer.

A negative specimen can display its error condition.

Do not introduce an additional graphics renderer.

### Right or bottom — Diagnostics

Show:

- Program ID.
- Execution state.
- Instruction count.
- DOS service counts.
- Video mode.
- VGA write count where applicable.
- Captured output length.
- Exit code.
- Failure category.
- Workspace ownership status.
- Input queue metrics.
- Compatibility classification.

Suggested actions:

- Run.
- Stop.
- Reset.
- Select another program.

All actions must have real, deterministic functionality.

Do not display controls that are placeholders for later milestones.

Preserve the existing DOS Hello, DOS Console and DOS VGA Demo applications.

## 7. Compatibility result model

Introduce a structured result object.

Recommended classifications:

| Classification | Meaning |
|---|---|
| PASS | Observed behaviour matches the specimen's expected result |
| EXPECTED_FAILURE | Negative test failed exactly as specified |
| UNSUPPORTED | An instruction, interrupt or DOS service is unavailable |
| ERROR | Unexpected execution failure |
| BUDGET_EXCEEDED | Execution exhausted its permitted budget |
| CANCELLED | User intentionally terminated the session |
| NOT_RUN | Specimen has not been executed |

**Important:** A negative specimen that fails as expected counts as a passing test of error handling, but must not be misrepresented as a compatible DOS application.

Maintain both:

- **Observed execution outcome**
- **Expectation comparison result**

This distinction is required in the GUI and structured reports.

## 8. Structured diagnostics

Extend the interpreter's reporting only as needed to expose reliable diagnostics.

Required fields:

```text
specimen_id
specimen_sha256
source_commit
execution_profile
observed_outcome
expectation_result
termination_reason
exit_code
instruction_count
operation_count
last_supported_instruction
failure_opcode
failure_interrupt
failure_dos_service
video_mode
vga_write_count
output_length
output_hash
frame_hash
accepted_input
rejected_input
workspace_released
```

Fields unsupported by the current interpreter must be recorded as unavailable rather than invented.

Do not guess the instruction that caused a failure by subtracting instruction-pointer lengths.

If reliable fault-location capture requires additional interpreter changes, implement only a small, bounded diagnostic snapshot.

Preserve the distinction between actual guest instruction counts and operation-equivalent slice accounting.

## 9. Unsupported instruction reporting

Improve diagnostics for unsupported instructions without substantially expanding instruction support.

When an unsupported opcode is encountered, capture:

- The offending opcode.
- Guest CS:IP at the beginning of the offending instruction.
- Available instruction bytes, bounded to a small window.
- The specific error category.
- Total executed instructions at failure.

For unsupported interrupts and DOS services, capture:

- Interrupt number.
- Requested service/function.
- Guest instruction location.
- Available relevant register values.

Store only a small bounded diagnostic record.

The diagnostic path must not introduce dynamic tracing buffers or an unbounded instruction history.

## 10. Execution profiles

Preserve the existing profiles:

**Text profile**

- GUI-09 bounded execution.
- 32 operations per slice unless explicitly justified otherwise.
- Cumulative 10,000-operation/instruction-equivalent budget according to existing interpreter semantics.

**Graphics profile**

- GUI-10 bounded execution.
- 4,096 operations per slice.
- Cumulative 250,000-operation/instruction-equivalent budget.
- Existing Mode 13h snapshot policy.

**Negative test profile**

- Small fixed bounds appropriate to the specimen.
- Deterministic error termination.
- No busy spinning.

Profiles must be selected from approved catalog metadata, not arbitrary external input.

Do not weaken GUI responsiveness to make individual specimens finish faster.

## 11. Static compatibility inspection

Add a host-side Python inspection tool for committed specimens.

Suggested path:

`tools/dos_compat_inspect.py`

It should:

- Read the specimen catalog.
- Validate file existence and SHA-256 hashes.
- Report executable size.
- Identify `.COM` versus unsupported executable format.
- Summarize statically identifiable interrupts and relevant opcode patterns.
- Produce structured JSON output.

**Limitations must be explicit.**

The inspector is not required to perform general x86 disassembly.

Raw byte scanning can produce false positives and miss indirect or dynamically generated behaviour.

Therefore, distinguish:

- Confirmed metadata.
- Static candidates.
- Dynamically observed operations.

Do not report a complete instruction or DOS-service inventory based solely on byte-pattern scanning.

Do not execute untrusted files during static inspection.

## 12. Dynamic compatibility assessment

Build a host-side testing workflow that runs catalog specimens through the actual interpreter.

The harness must:

1. Reset the machine.
2. Load the selected specimen.
3. Apply its approved execution profile.
4. Provide the specified deterministic keyboard input.
5. Execute within the cumulative budget.
6. Capture output and guest state.
7. Detect termination or failure.
8. Compare against expected results.
9. Record structured findings.
10. Reset and release resources.

Use the same DOS16 engine as the GUI.

Do not implement a separate Python x86 interpreter.

Host tests should be fast and deterministic.

## 13. Compatibility report

Produce a machine-readable JSON report and a compact human-readable summary.

Suggested output:

`docs/gui/evidence/gui-11/compatibility-results.json`

`docs/gui/evidence/gui-11/compatibility-summary.md`

For each specimen, include:

- Identity and source hash.
- Test configuration.
- Execution outcome.
- Expectation verdict.
- Relevant input and output evidence.
- Unsupported operations.
- Resource cleanup results.
- Observed instruction and operation counts.
- Limitations.

Reports must identify the exact source commit used for execution.

The report should distinguish a supported specimen from a negative test that correctly triggers a failure.

## 14. Interactive GUI behaviour

The application must support these sequences:

**Positive text program**

Select Hello.COM, run it and show the actual output and exit code.

**Interactive text program**

Select Interactive.COM, run it, wait for keyboard input, accept a focused key and show the response.

**Graphics program**

Select Graphics.COM, run it, display its actual framebuffer and allow movement.

**Negative program**

Select a deliberately unsupported specimen, run it and show the precise failure classification.

**Switching programs**

Stop the current program, release the existing session, reset state and launch the newly selected specimen.

Switching must not retain the previous program's input queue, video state or execution counters.

If an incompatible simultaneous session is already running in another DOS window, report workspace contention.

Do not silently terminate another application's session.

## 15. Session ownership and cleanup

Required invariants:

- Only one active interpreter workspace.
- Every session has a distinct generation identity.
- Stale handles cannot access a newly allocated session.
- Machine state resets before releasing ownership.
- A completed program cannot resume executing.
- An errored program cannot resume executing.
- A cancelled program releases its workspace.
- Switching programs cannot mix guest state.
- The VGA snapshot is invalidated or reassigned appropriately.
- Existing DOS Hello, Console and VGA Demo ownership rules remain intact.

No second 1 MiB workspace is permitted.

## 16. Native QEMU acceptance

Run one focused scenario on native Windows/QEMU 11.1.

Required sequence:

1. Boot the integrated GUI image.
2. Open DOS Compatibility Lab.
3. Confirm all approved specimens are listed.
4. Select Hello.COM.
5. Execute it and verify actual output and exit code 42.
6. Return to the catalog.
7. Select Interactive.COM.
8. Confirm input-wait suspension.
9. Type `A` with the Lab focused.
10. Verify response and exit code 0.
11. Select Graphics.COM.
12. Verify Mode 13h.
13. Verify initial VGA framebuffer hash and visible square.
14. Move the square using `D` and `S`.
15. Verify updated guest framebuffer hash.
16. Exit the graphics program through the guest's Escape path.
17. Select the unsupported opcode specimen.
18. Verify the exact unsupported-opcode diagnostic.
19. Confirm the negative test is classified correctly.
20. Confirm the machine is no longer occupied.
21. Relaunch a positive specimen.
22. Verify fresh state.
23. Open a native Counter or Calculator and verify continued desktop operation.
24. Capture screenshots and structured results.

The verifier must confirm genuine interpreter execution using source-attributed guest counters and output evidence.

Simply detecting a GUI label or expected image is insufficient.

## 17. Acceptance gates

### G0 — Baseline and design

- GUI-10 integrated.
- Exact `main` SHA recorded.
- Specification committed first.
- Catalog and diagnostic contracts documented.

### G1 — Catalog

- All entries have stable identities.
- File hashes verified.
- Input scripts bounded.
- Expected outcomes defined.
- Unsupported formats rejected.

### G2 — Interpreter and diagnostics

- Existing interpreter reused.
- Correct fault diagnostics.
- Bounded execution.
- Deterministic output capture.
- No duplicated guest work.
- Existing DOS tests pass.

### G3 — GUI execution

- Program selection.
- Positive text execution.
- Interactive input.
- VGA presentation.
- Negative specimen handling.
- Stop/reset/switch.
- Focus isolation.
- Window lifecycle.

### G4 — Compatibility reports

- JSON schema defined.
- Every specimen assessed.
- Observed versus expected outcomes separated.
- Fault details retained.
- Source and specimen hashes included.

### G5 — Native QEMU

- Integrated GUI boot passes.
- Required application sequence passes.
- Native application responsiveness verified.
- Workspace cleanup verified.

### G6 — Resource observations

Record:

- Interpreter workspace bytes.
- VGA snapshot bytes.
- Catalog metadata bytes.
- Per-application adapter size.
- GUI application slot size.
- Execution slice budgets.
- Maximum instruction counts.
- Report buffer sizes.
- Input queue size and drops.
- Session cleanup results.

Avoid claims about physical RAM high-water, calibrated latency or power unless measured.

### G7 — Documentation

Create:

- `docs/gui/GUI-11-DOS-COMPATIBILITY-SPEC.md`
- `docs/gui/GUI-11-IMPLEMENTATION-REPORT.md`
- `docs/gui/evidence/gui-11/`

Include:

- Tested source SHA.
- Host test results.
- Native QEMU serial and build logs.
- Screenshots.
- Structured compatibility results.
- SHA-256 manifest.
- Explicit exclusions and unresolved gaps.

## 18. Testing policy

Run only focused tests:

- DOS16 host tests.
- GUI host tests.
- Catalog and inspector tests.
- GUI-08/09/10 focused regressions.
- GUI-11 native QEMU acceptance.
- Formatting and syntax checks.

Do not run the full historical OS regression matrix.

Do not use GitHub Actions.

Do not increase testing scope without a concrete regression or architectural risk.

## 19. Explicit exclusions

GUI-11 does not authorize:

- DOS4GW execution.
- DPMI.
- Protected-mode guest execution.
- General DOS filesystem emulation.
- Arbitrary user-supplied executable loading.
- Loading DOS games from arbitrary FAT directories.
- EXE relocation/loading support.
- Sound Blaster or AdLib.
- Additional graphics modes.
- General BIOS emulation.
- Automated implementation of unsupported opcodes.
- Unrestricted binary instrumentation.
- Permanent application ABI changes.
- Process isolation or general scheduling changes.

Do not expand the milestone to accommodate a commercial DOS game.

## 20. Stop conditions

Stop and report if:

- Catalog-driven execution requires duplicating the DOS interpreter.
- Fault reporting requires redesigning instruction execution.
- Session ownership becomes ambiguous.
- The GUI cannot switch programs without leaking guest state.
- The existing graphics path regresses.
- Resource usage grows materially beyond the bounded design.
- A permanent architectural decision becomes necessary.

## 21. Development governance

- Implement on `codex/gui-11-dos-compatibility`.
- Start from the integrated GUI-10 `main` SHA.
- Do not alter `main`.
- Preserve unrelated workspace artifacts.
- Keep all 11 GitHub Actions workflows disabled.
- Commit the design before implementation.
- Run local focused acceptance.
- Push the branch and open a draft PR.
- Do not merge without independent review and owner approval.

## 22. Definition of done

GUI-11 is complete when the ProtoOS desktop can select and execute multiple committed DOS specimens, show text or graphics as appropriate, produce precise compatibility diagnostics, classify expected and unexpected results, and reliably recover from failures without compromising desktop responsiveness.

The resulting compatibility report must provide a concrete, evidence-based foundation for deciding which DOS instructions, services and executable formats to implement next.

**All gates G0–G7 must pass.**