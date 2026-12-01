# ProtoOS — GUI-18
## Isolated 386 Protected-Mode Execution Integration Feasibility

**Status:** Authorized for Codex implementation, conditional on GUI-17 integration  
**Baseline:** Merge commit of PR #37, incorporating `fb64704cc8f7caae2404c9eb53cd7b524511c883`  
**Branch:** `codex/gui-18-protected-execution`  
**Type:** Bounded kernel/QEMU feasibility experiment  
**Target:** Self-authored 386 LE executable  
**Execution:** Existing x86-64 IA-32e compatibility mode, CPL3  
**Integration:** Draft PR; independent review; owner-controlled merge

---

## 1. Objective

Demonstrate that ProtoOS can safely execute a small 386-targeted LE program whose image requires the relocation mechanisms established in GUI-17.

The experiment must reuse existing R10/R11 execution facilities wherever practicable.

The program must:

1. Enter as a 32-bit CPL3 application.
2. Read a pointer supplied by an LE `OFFSET32` relocation crossing a page boundary.
3. Use a selector supplied by an internal `selector16` relocation.
4. Perform a deterministic calculation.
5. Write its result into private application data.
6. Return through the existing controlled R11 completion mechanism.
7. Leave the kernel and unrelated memory unchanged.
8. Release its allocated resources.

**Primary objective:** prove that the enhanced LE relocation subset can work with ProtoOS's existing protected-mode execution boundary.

This is not a general DOS/4GW execution environment.

## 2. Mandatory prerequisite

GUI-17 must be integrated before GUI-18 development.

Codex must:

- Confirm PR #37 is merged.
- Confirm remote `main` contains GUI-17 HEAD `fb64704cc8f7caae2404c9eb53cd7b524511c883`.
- Record the actual integrated `main` SHA.
- Branch from that integrated commit.
- Commit this specification first.

If GUI-17 has not been integrated, stop and report the missing prerequisite.

Do not silently branch GUI-18 from an unmerged feature branch or merge PR #37 without the existing authorization and verification requirements.

## 3. Existing architecture — reuse before implementation

Inspect the actual source, not only historical reports.

Relevant components:

`kernel/core/src/arch/x86_64/r2.rs`

`kernel/core/src/arch/x86_64/r8.rs`

`kernel/core/src/arch/x86_64/r10.rs`

`kernel/core/src/arch/x86_64/r10/le32.rs`

`kernel/core/src/arch/x86_64/r11.rs`

`kernel/scripts/verify_r11_qemu.py`

`tools/le_complete_relocation.py`

Also inspect the relevant M-01/M-02 memory and isolation contracts.

### Existing proven R11 capabilities

R11 previously demonstrated:

- Genuine 386-compatible instructions in CPL3.
- A 32-bit compatibility code descriptor.
- Private page-table roots.
- Read-only executable code pages.
- Writable non-executable data pages.
- Guarded user stack.
- Supervisor mapping protection.
- Controlled completion through interrupt `0x84`.
- Expected page-fault capture.
- Resource cleanup and allocator-count restoration.

Do not create a replacement execution controller without demonstrating why the existing one cannot support the experiment.

### Architectural boundary

R10/R11 are deliberately limited experiments, not permanent process or executable-loading APIs.

GUI-18 may extend the existing feature-local experiment or use a clearly isolated sibling feature.

Do not convert those modules into an unrestricted production loader.

## 4. G0 — Feasibility assessment before coding

Produce a short source-based assessment comparing:

| Facility | Existing R11 | Required for GUI-18 |
|---|---|---|
| 32-bit CPL3 entry | Demonstrated | Reuse |
| Private page mappings | Demonstrated | Reuse |
| OFFSET32 relocation | One narrow case | Add cross-page case |
| Internal selector fixup | Unsupported | Add controlled case |
| Descriptor mapping | Fixed test descriptors | Verify target compatibility |
| Completion trap | Demonstrated | Reuse |
| Page-fault isolation | Demonstrated | Reuse |
| Resource cleanup | Demonstrated | Reuse |

Identify the smallest necessary changes.

Record any incompatibilities between the existing Rust R10 LE parser and the newer Python GUI-17 implementation.

**Important:** The Python GUI-17 relocation engine is a verified reference implementation, not executable kernel code. It must not be invoked as a runtime kernel dependency.

## 5. Experimental image

Create one self-authored 386 LE specimen.

Prefer extending the existing R11 specimen generator rather than introducing an unrelated format generator.

Required properties:

- Two LE objects.
- Executable code object.
- Writable data object.
- At least two initialized code pages.
- A four-byte `OFFSET32` relocation straddling those pages.
- A paired fixup representation matching verified LE semantics.
- An internal `selector16` relocation.
- A valid executable entry point.
- A bounded private stack.
- No imports or unresolved runtime dependencies.

The executable must be small enough for the existing feature-local allocation model.

The specimen must include assembly source and a deterministic generated binary or an equivalent reproducible build.

No commercial bytes may be incorporated.

## 6. Cross-page execution test

The application must actually use the pointer produced by the cross-page relocation.

A passing test must establish:

1. Both fixup records decode correctly.
2. They resolve to one logical four-byte destination.
3. The relocation is written exactly once.
4. The relocated pointer equals the expected private data address.
5. The application reads through that pointer after entering CPL3.
6. The resulting calculation is correct.

Do not accept a test that merely inspects relocated bytes from kernel code.

The pointer must be consumed by the running 32-bit specimen.

Provide negative controls for missing or conflicting continuation records.

## 7. Selector16 execution test

The selector relocation must have an observable runtime purpose.

### Selection of an existing descriptor

Inspect R11's actual descriptors and verify their suitability.

The existing R11 code uses compatibility code selector `0x3B` and user data selector `0x1B`.

A descriptor may be used only if its present bit, privilege level, segment type, width, base and limit are appropriate for the instruction and address involved.

Do not assume that every segment register accepts the same selector semantics.

Prefer a bounded test using an existing verified CPL3 data descriptor, if it meets the required semantics.

If it does not, propose the smallest feature-local descriptor addition.

Do not modify the permanent descriptor architecture merely to accommodate the specimen.

### Required demonstration

The executable must consume the relocated selector in a controlled protected-mode instruction sequence.

Record:

- The target LE object.
- The supplied selector value.
- The actual descriptor associated with that selector.
- The segment register or instruction using it.
- The expected effective address.
- The observed result.

Validate the selector's base and limit against the address interpretation. In particular, do not assume that an LE object's declared base equals the base of an existing flat data descriptor.

If correct selector semantics cannot be established, stop the selector execution portion and report it as blocked. Do not substitute a synthetic selector value that lacks a matching actual descriptor.

No generalized GDT/LDT allocator is authorized.

## 8. Execution and memory isolation

Reuse the R11 isolation model.

Required checks:

- CPL3 execution.
- 32-bit compatibility code selector.
- Private CR3 or explicitly verified equivalent isolation.
- User-accessible executable code.
- User-accessible writable data.
- NX on non-executable data.
- No user-accessible supervisor memory.
- Stack guard pages.
- No writable-executable mappings.
- Expected entry EIP.
- Controlled completion.
- No unexpected privileged instruction execution.

Keep memory mappings and ownership specific to this test.

The experiment must not rely on the application's behaving correctly to protect the kernel.

## 9. Completion and exception handling

Use R11's existing trap and restoration mechanisms wherever possible.

A positive run should:

1. Enter CPL3.
2. Execute the specimen.
3. Return the expected result through the completion trap.
4. Verify the result in private data.
5. Verify the trap originated in the intended CPL3 context.
6. Restore the kernel address-space root.
7. Release image and stack resources.
8. Verify allocator counts and supervisor sentinels.

### Negative controls

Use a small set of meaningful cases:

- Invalid cross-page relocation pairing.
- Invalid selector reference.
- Selector privilege or type violation.
- User write to code page.
- User access to supervisor memory.
- NX execution attempt.
- Invalid entry or injected post-map failure.

Capture the expected fault and return to the verification controller.

Do not turn a guest crash or timeout into a passing negative test.

The existing R11 fault controls may be reused rather than reimplemented.

## 10. Relationship with GUI-17

The kernel experiment must compare its relocation result with the GUI-17 reference tooling.

For the synthetic specimen:

- Run the host-side LE validator.
- Decode its fixup records.
- Obtain a reference relocation plan.
- Supply the actual experimental object placements and selector assignments.
- Compute independently expected relocation bytes.
- Verify the kernel-produced relocation values in QEMU.

The host-side expected values must be computed before accepting the guest run.

At least one test must demonstrate that changing the selected placement or selector model changes the expected relocated value, even if the executed guest run uses only one approved configuration.

Avoid common-mode verification where both expected and actual values are generated by exactly the same kernel routine.

## 11. Safety restrictions

GUI-18 is explicitly limited to the self-authored specimen.

Prohibited:

- Executing Psycho Pinball.
- Executing DOS4GW.EXE.
- Running arbitrary LE binaries.
- Implementing DPMI.
- Implementing BIOS/DOS interrupts for the game.
- General process scheduling changes.
- Adding a permanent executable ABI.
- Adding a general-purpose selector allocator.
- Broadening compatibility claims to DOS or Windows programs.
- Modifying ARM or Raspberry Pi execution paths.
- Enabling GitHub Actions.

The experiment must run under the established QEMU boundary using the pinned toolchain and a bounded host watchdog.

No physical hardware boot is required.

## 12. Verification strategy

Testing should be focused and reuse earlier evidence where possible.

### Required

- Host tests for the new LE fixup subset.
- Existing GUI-15, GUI-16R and GUI-17 host tests relevant to the fixture.
- R10/R11 parser or fixture tests affected by changes.
- QEMU positive execution case.
- QEMU targeted negative cases.
- One unchanged R11 positive regression.
- One relevant memory/fault regression if shared entry or mapping code changes.

Do not run a full historical regression matrix without a specific reason.

Use native Windows/QEMU 11.1 experimental acceptance if that remains the verified local environment.

Do not invoke GitHub Actions.

Record the actual QEMU executable hash, kernel build pin, test command and guest exit status.

## 13. Acceptance evidence

The guest must emit unambiguous, machine-verifiable evidence of:

- Loaded LE image identity.
- Exact entry EIP.
- CPL3 and compatibility selector.
- Object placement addresses.
- Actual selector mapping and descriptor properties.
- Cross-page relocation target.
- Selector relocation value.
- Application-computed result.
- Trap vector and return state.
- Expected isolation faults.
- Resource cleanup.
- Final PASS/FAIL.

A host validator must reject missing, duplicated, contradictory or out-of-order evidence.

Do not accept a serial marker alone as proof of the underlying hardware state; use existing register, page-table, descriptor and fault evidence where practical.

## 14. Deliverables

Create:

`docs/gui/GUI-18-IMPLEMENTATION-SPECIFICATION.md`

`docs/gui/GUI-18-IMPLEMENTATION-REPORT.md`

`docs/retro/GUI-18-R11-INTEGRATION-ASSESSMENT.md`

`docs/retro/GUI-18-PROTECTED-EXECUTION-FEASIBILITY.md`

`docs/gui/evidence/gui-18/`

The evidence bundle must contain:

- Actual integrated baseline SHA.
- Tested source SHA.
- Synthetic fixture source and hash.
- Host reference relocation results.
- Descriptor verification.
- QEMU command and environment.
- Positive execution evidence.
- Focused negative controls.
- Raw relevant logs.
- Resource restoration evidence.
- Test summary.
- SHA-256 manifest.

Keep evidence size proportionate to this milestone.

Do not alter historical R11 evidence.

## 15. Acceptance gates

| Gate | Requirement |
|---|---|
| G0 | GUI-17 integrated; correct baseline and spec-first commit |
| G1 | Source-based R11 reuse assessment completed |
| G2 | Valid synthetic LE specimen with cross-page and selector fixups |
| G3 | Kernel relocation matches independent host reference |
| G4 | Genuine CPL3 execution consumes the cross-page relocated pointer |
| G5 | Genuine protected-mode execution consumes the verified selector |
| G6 | Controlled completion and expected fault handling |
| G7 | Cleanup and memory isolation preserved |
| G8 | Focused regressions pass |
| G9 | Source-pinned reproducible evidence |
| G10 | No permanent architecture or compatibility contract changes |

If the selector execution experiment is blocked by a genuine descriptor incompatibility, do not mark G5 PASS. Report the precise limitation and preserve partial results.

## 16. Stop conditions

Stop the affected work if:

- GUI-17 is not integrated.
- The existing R11 execution path cannot be reused safely without substantial redesign.
- The required selector cannot be represented within a feature-local experiment.
- The application requires broader DOS or extender services.
- A protection fault escapes the bounded verification controller.
- Cleanup fails.
- The work requires a global scheduling or memory contract change.
- Any commercial executable would need to run.
- The project would be forced into an unapproved permanent ABI.

Do not weaken the isolation boundary to force a passing result.

## 17. Completion

GUI-18 succeeds when ProtoOS demonstrates:

**A self-authored 386 LE application entering protected-mode CPL3, consuming an independently verified cross-page relocation and selector relocation, producing the expected result, and returning safely with complete resource cleanup.**

The result must be achieved using or narrowly extending the established R10/R11 execution facilities.

Push the isolated branch and create a draft PR for independent review.

Do not merge automatically.

Do not proceed to executing Psycho Pinball or DOS/4GW as part of this milestone.