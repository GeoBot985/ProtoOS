# ProtoOS — GUI-20
## Legacy Privileged Instruction Mediation

**Status:** Authorized for Codex implementation  
**Baseline:** `59be25bd501961f522491954e32cd0a60432ee62`  
**Branch:** `codex/gui-20-legacy-instruction-mediation`  
**Type:** Bounded native execution feasibility experiment  
**Target:** Self-authored 32-bit x86 application  
**Environment:** Native Windows/QEMU  
**Integration:** Draft PR; independent review; owner-controlled merge

---

## 1. Objective

Demonstrate that a legacy 32-bit application can execute selected privileged instructions through controlled mediation while remaining inside ProtoOS's protected CPL3 execution environment.

The application must execute ordinary instructions directly on the processor.

Selected instructions that would otherwise cause protection faults must be intercepted, validated, given appropriate experimental guest-visible semantics, and followed by successful application continuation.

The application must never gain actual kernel privileges or unrestricted hardware access.

## 2. Motivation and existing evidence

GUI-18 demonstrated:

- Genuine 32-bit CPL3 application execution.
- Private address-space mappings.
- Cross-page OFFSET32 relocation.
- Internal selector16 relocation.
- Controlled exception handling.
- Application completion and resource cleanup.

GUI-19R2 established that Psycho Pinball executes code within its LE image in a legacy protected-mode reference environment with CPL0 and paging disabled.

The matched application code region contains instructions including:

- OUTSB.
- STI.
- CLI.

Their presence identifies a compatibility risk but does not establish that every instruction was executed or that the application intrinsically requires CPL0.

GUI-20 investigates whether selected legacy privileged behaviour can instead be supported through protected instruction mediation.

No commercial executable will be used in this experiment.

## 3. Architectural boundaries

Applicable decisions:

- AD-003 — Process isolation.
- AD-005 — Modular, evidence-driven development.
- AD-006 — Selective foreign software compatibility.
- AD-008 — Core and auxiliary capability boundaries.
- AD-009 — Bounded prototype experiments.
- AD-010 — Resource ownership and lifecycle.
- AD-011 — Claim-specific verification.
- AD-012 — Responsive and demand-driven scheduling.
- AD-014 — Small-core hybrid kernel.
- AD-015 — Capability-oriented resource authority.

Open questions OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open.

This milestone does not establish the permanent placement, ABI or architecture of a DOS compatibility service.

The experimental mediator must remain feature-local.

## 4. Baseline and source inspection

Confirm PR #39 is merged and remote main matches the approved baseline.

Create an isolated branch and worktree.

Commit this specification before implementation.

Inspect the existing:

- `kernel/core/src/arch/x86_64/exceptions.rs`
- `kernel/core/src/arch/x86_64/r2.rs`
- `kernel/core/src/arch/x86_64/r10.rs`
- `kernel/core/src/arch/x86_64/r11.rs`
- GUI-18 execution and verification tooling.
- M-01/M-02 protection and resource mechanisms.
- M-03 interrupt and execution-state restoration mechanisms.

The existing R11 controller is primarily a controlled entry, terminal trap and restoration experiment.

GUI-20 introduces a materially different requirement: **handling a fault and returning to the same application so that it can continue executing.**

Do not assume the existing terminal exception path already supports resumable mediation.

## 5. G0 — Integration feasibility assessment

Before implementation, document:

| Facility | Required assessment |
|---|---|
| CPL3 compatibility execution | Existing R11 reuse |
| General-protection fault entry | Actual exception-frame layout |
| Saved application registers | Safe access and modification |
| Instruction pointer | Controlled advancement |
| Exception return | Resumable CPL3 return |
| Address-space ownership | Preservation across mediation |
| Instruction fetching | Checked user-code access |
| Physical I/O permissions | Verification that direct access is denied |
| Interrupt state | Distinction between real and virtual IF |
| Failure containment | Controlled rejection and cleanup |

Identify the smallest required extension.

Do not redesign the global exception architecture merely to accommodate this experiment.

If safe resumable exception handling cannot be introduced as a bounded feature-local change, stop and report the architectural blocker.

## 6. Execution model

The experimental flow is:

```text
32-bit application at CPL3
           |
           v
Ordinary instruction execution
           |
           v
Selected privileged instruction
           |
           v
Expected protection fault
           |
           v
Validate fault and application context
           |
           v
Decode supported instruction
           |
           v
Apply permitted virtual effect
           |
           v
Update saved application state
           |
           v
Return to CPL3 and continue
```

The application's actual CPU privilege must remain CPL3.

The experimental mediator may execute within the existing trusted exception boundary, but this does not authorize permanent compatibility logic in the privileged kernel.

Separate pure instruction decoding and virtual-device logic from architecture-specific exception entry wherever practical.

## 7. Self-authored specimen

Extend or reuse the GUI-18 fixture infrastructure.

Create a small 32-bit application that:

1. Performs ordinary arithmetic.
2. Executes CLI.
3. Performs additional ordinary arithmetic.
4. Executes STI.
5. Executes a permitted OUT instruction.
6. Executes a permitted IN instruction.
7. Executes a permitted OUTSB instruction.
8. Verifies the returned data and register state.
9. Writes a deterministic result to private application memory.
10. Exits through the existing controlled completion mechanism.

The fixture must contain reproducible assembly source.

No DOS/4GW, Watcom runtime or commercial executable bytes may be incorporated.

The specimen need not be a general DOS application.

## 8. Instruction subset

Implement only the following bounded instruction subset.

| Instruction | Experimental semantics |
|---|---|
| CLI | Set application-private virtual IF to 0 |
| STI | Set application-private virtual IF to 1 |
| OUT imm8, AL | Write one byte to an allowed virtual port |
| OUT DX, AL | Write one byte to an allowed virtual port |
| IN AL, imm8 | Read one byte from an allowed virtual port |
| IN AL, DX | Read one byte from an allowed virtual port |
| OUTSB | Read one authorized application byte and send it to an allowed virtual port |

Support the exact encodings necessary for the approved specimen.

All other instructions that fault must be rejected unless explicitly included in this specification.

Do not implement a general x86 instruction decoder.

Do not intercept ordinary instructions unnecessarily.

### Encoding requirements

- Validate the complete supported instruction encoding.
- Reject unsupported prefixes.
- Reject LOCK.
- Reject REP/REPE/REPNE for this milestone.
- Reject unsupported operand/address-size overrides.
- Reject unsupported segment overrides.
- Reject unsupported 16-bit and 32-bit port transfers.

OUTSB initially supports only the normal 32-bit address-size form without prefixes and with DF=0.

Document these restrictions explicitly.

## 9. Virtual interrupt state

Maintain an application-private virtual interrupt state.

Initial value must be explicit and verified.

CLI and STI update this state without modifying actual kernel interrupt permissions.

The mediator must not:

- Give the application IOPL greater than zero.
- Disable real hardware interrupts on behalf of the application.
- Allow the application to modify the host interrupt controller.
- Enable VIF/VIP or other CPU virtualization facilities without separate justification and authorization.
- Change the scheduler's permanent interrupt policy.

### Required verification

Demonstrate:

1. CLI sets virtual IF to zero.
2. Application execution continues.
3. STI sets virtual IF to one.
4. Application execution continues again.
5. The actual application return-frame IF and IOPL remain consistent with the existing approved execution policy.
6. Kernel interrupt handling remains intact.

If the existing R11 experiment enters with actual IF disabled, explicitly document that limitation.

Do not claim that virtual CLI preserves ongoing hardware-timer delivery unless real timer delivery is actually tested.

### Scope limitation

This is a virtual interrupt-state feasibility experiment.

It does not implement:

- Virtual IRQ delivery.
- STI interrupt-shadow semantics.
- PUSHF/POPF virtualization.
- Virtual PIC or APIC.
- Interrupt nesting.
- Complete legacy interrupt semantics.

Do not claim transparent CLI/STI compatibility for arbitrary applications.

## 10. Virtual port device

Create one small deterministic experimental virtual device.

Suggested virtual ports:

- `0xE0`: byte output.
- `0xE1`: deterministic byte input.

These are private experimental port identifiers, not actual hardware assignments.

For example:

- OUT writes a byte into the virtual device's bounded output buffer.
- IN returns a predefined byte.
- OUTSB appends one application-memory byte to the output buffer.

Use a small fixed-capacity buffer, such as 32 bytes.

Validate all accesses against the application's explicitly permitted port set.

No mediator operation may issue a corresponding physical IN or OUT instruction.

### Required rejection

Reject:

- Unknown virtual ports.
- Writes exceeding buffer capacity.
- Invalid transfer widths.
- Unauthorized device operations.

The experimental virtual device is not a VGA, Sound Blaster, PIC, PIT or DMA implementation.

## 11. OUTSB semantics

OUTSB is important because it occurs in the matched Psycho Pinball application code region.

For the approved subset, implement its guest-visible behaviour:

1. Determine the virtual destination port from DX.
2. Determine the source byte from DS:ESI.
3. Verify that the segment interpretation matches the approved flat application data model.
4. Validate the source address against application-owned readable memory.
5. Read exactly one byte.
6. Append that byte to the authorized virtual device.
7. Increment ESI by one when DF=0.
8. Advance the saved application instruction pointer.
9. Resume CPL3 execution.

The byte read and virtual-device write must not bypass application memory ownership checks.

Do not accept an arbitrary supervisor address merely because the kernel could read it.

### Failure atomicity

If any validation fails:

- Do not append a byte.
- Do not advance ESI.
- Do not advance EIP.
- Do not partially commit the virtual-device operation.

Return through the controlled failure path.

REP OUTSB, reverse-direction transfers and non-flat segment addressing are explicitly deferred.

## 12. Protection-fault mediation

A supported instruction may be mediated only when the exception provenance is valid.

Verify:

- Expected exception vector.
- Appropriate error code.
- CPL3 origin.
- Approved compatibility code selector.
- Active application context.
- Expected private CR3.
- Valid application instruction address.
- Valid saved stack state.
- Valid return frame.

For the supported privileged instructions, expect a general-protection fault with the appropriate zero error code under the selected configuration.

Do not treat every #GP as an instruction mediation request.

Other causes of #GP must remain distinguishable and must not be silently converted into successful operations.

The instruction bytes must be fetched from the actual protected application mapping using bounded, checked access.

Reject instructions extending beyond the available executable bytes.

Do not decode directly from unchecked user pointers.

## 13. Resumable exception return

Implement the minimum necessary feature-local mechanism to return from a successfully mediated exception.

The return path must:

- Preserve the application's execution context.
- Apply only the intended register changes.
- Advance EIP by the exact decoded instruction length.
- Preserve the expected CS and SS.
- Preserve the application address-space root.
- Preserve the stack pointer.
- Preserve non-target general-purpose registers.
- Preserve application flags except where the approved instruction semantics require a change.
- Maintain actual CPL3 privilege.
- Keep actual IOPL at zero.

The mediator must not return to a kernel address supplied by the application.

Do not restart the application from its entry point after each mediated instruction.

The experiment requires actual continuation at the instruction following the faulting operation.

Use the existing R11 completion and cleanup mechanism for terminal exit where practicable.

## 14. State preservation tests

The positive specimen must establish distinctive register values before mediation.

Verify that:

- CLI and STI preserve general-purpose registers.
- OUT preserves the source register.
- IN modifies AL only, preserving the upper EAX bits.
- OUTSB modifies ESI exactly as specified.
- DX remains unchanged.
- Stack contents remain intact.
- Ordinary instructions following mediation execute correctly.
- No instruction is skipped accidentally.
- No instruction is executed twice.

Use application-side witnesses and independently checked kernel observations.

The final result alone is insufficient if register or instruction-pointer corruption could remain hidden.

## 15. Execution budget and failure containment

A malicious or defective application could repeatedly execute instructions that fault.

Introduce a small experiment-local mediation budget, for example 64 successful operations per execution.

When the budget is exhausted:

- Stop application execution.
- Record the reason.
- Restore the kernel execution context.
- Release application resources.

The exact limit is an experimental safeguard, not a permanent scheduling policy.

The QEMU host watchdog must remain active.

Do not claim this budget provides general protection against CPU monopolization: ordinary non-faulting infinite loops remain outside this experiment unless the existing execution infrastructure already handles them.

## 16. Required QEMU scenarios

### Positive scenario

Execute the complete self-authored specimen.

Verify:

- Successful CLI mediation.
- Successful STI mediation.
- Immediate-port OUT and IN.
- DX-based OUT and IN.
- Successful OUTSB.
- Correct virtual-device contents.
- Correct register preservation.
- Correct EIP advancement.
- Ordinary instructions between mediated operations.
- CPL3 completion.
- Expected final result.
- Complete cleanup.

### Negative scenarios

Use a focused set of isolated cases:

1. Unauthorized virtual port.
2. OUTSB referencing supervisor memory.
3. OUTSB referencing unmapped application memory.
4. Unsupported REP OUTSB.
5. Unsupported privileged instruction.
6. Mediation-budget exhaustion.

The unsupported privileged-instruction case may use a self-authored HLT instruction or another narrowly justified operation.

Reject it without applying an emulated effect.

Where practical, combine instruction-decoder edge cases in host tests instead of running a separate QEMU boot for every encoding.

Unexpected faults, guest crashes and watchdog timeouts are not successful negative controls.

## 17. Regression protection

GUI-20 modifies exception handling, which is a sensitive shared mechanism.

Run focused regressions covering:

- Unchanged R11 positive execution.
- Unchanged GUI-18 positive execution.
- GUI-18 selector privilege-fault case.
- Relevant M-01 CPL3 isolation/fault regression.
- Relevant M-03 interrupt/return regression if shared interrupt-frame or restoration code changes.

Preserve historical validators and evidence.

Do not weaken previous exception checks to make GUI-20 pass.

A broad historical regression matrix is not necessary unless the actual changes affect a wider boundary.

No GitHub Actions may be run or enabled.

## 18. Host-side tests

Where practical, implement pure Rust host tests for:

- Supported opcode recognition.
- Exact instruction lengths.
- Unsupported-prefix rejection.
- Truncated-instruction rejection.
- Port authorization.
- Virtual interrupt-state transitions.
- Virtual-device buffer limits.
- IN partial-register update.
- OUTSB address validation.
- Failed-operation atomicity.
- Mediation-budget enforcement.

Keep pure logic separate from unsafe exception-frame and memory-access mechanisms.

Host tests do not establish actual CPU fault behaviour or native execution continuation.

Those claims require QEMU evidence.

## 19. Required runtime evidence

Emit machine-verifiable records containing:

- Source and specimen identity.
- Application entry state.
- Initial virtual interrupt state.
- Actual IF and IOPL.
- Application CS and CPL.
- Application CR3.
- Fault vector and error code.
- Faulting instruction bytes.
- Decoded instruction.
- EIP before and after mediation.
- Relevant register changes.
- Virtual-device operation.
- Virtual interrupt-state transitions.
- Successful return to application execution.
- Rejection reason for negative scenarios.
- Completion trap.
- Final result.
- Kernel address-space restoration.
- Allocator and ownership cleanup.
- Final PASS/FAIL.

A validator must detect missing, contradictory, duplicated or improperly ordered evidence.

Do not emit a success marker for an operation before its actual state transition is verified.

Keep tracing proportional to the small fixture workload.

## 20. Resource and performance observations

Record:

- Configured guest RAM.
- Application image and stack allocation.
- Mediator state size.
- Virtual-device buffer capacity.
- Number of mediated operations.
- Number of rejected operations.
- Number of successful application resumptions.

Where inexpensive, record the QEMU elapsed time for the bounded specimen.

Do not infer physical instruction-mediation latency, game FPS, power consumption or general performance from that result.

The milestone establishes feasibility, not production performance.

## 21. Explicit exclusions

GUI-20 must not implement:

- Psycho Pinball execution.
- DOS4GW execution.
- A general DOS subsystem.
- DPMI services.
- General INT 21h or INT 31h dispatch.
- VGA emulation.
- Sound Blaster emulation.
- PIC, PIT or DMA virtualization.
- General x86 interpretation.
- Dynamic binary translation.
- Hardware virtualization.
- General GDT/LDT allocation.
- A new process model.
- A permanent compatibility ABI.
- General virtual interrupt delivery.
- Scheduler redesign.
- ARM or Raspberry Pi compatibility changes.
- Direct physical port access from the application.

No commercial executable may run under ProtoOS.

No global weakening of memory permissions or interrupt protections is authorized.

## 22. Deliverables

Create:

`docs/gui/GUI-20-IMPLEMENTATION-SPECIFICATION.md`

`docs/gui/GUI-20-IMPLEMENTATION-REPORT.md`

`docs/retro/GUI-20-R11-INTEGRATION-ASSESSMENT.md`

`docs/retro/GUI-20-PRIVILEGED-INSTRUCTION-FEASIBILITY.md`

`docs/gui/evidence/gui-20/`

Retain:

- Spec-first commit SHA.
- Tested source SHA.
- Self-authored fixture source and hashes.
- Host test results.
- QEMU executable and image hashes.
- Exact QEMU commands.
- Raw serial logs.
- Positive and negative execution evidence.
- Regression evidence.
- Resource accounting.
- Verification results.
- SHA-256 manifest.

Verify all manifest-listed files against committed Git blobs.

Use narrowly scoped Git ignore and attribute rules where necessary.

Ensure critical raw transcripts are retrievable from GitHub.

## 23. Acceptance gates

| Gate | Requirement |
|---|---|
| G0 | Correct baseline and spec-first commit |
| G1 | Source-based resumable exception assessment |
| G2 | Bounded instruction decoder and virtual state |
| G3 | Actual CPL3 privileged-instruction faults |
| G4 | Successful CLI/STI virtual-state mediation |
| G5 | Successful IN/OUT virtual-device mediation |
| G6 | Successful OUTSB with checked memory access |
| G7 | Correct application continuation and state preservation |
| G8 | Unsupported and unauthorized operations rejected |
| G9 | Mediation budget enforced |
| G10 | Isolation and resource cleanup preserved |
| G11 | Focused regressions pass |
| G12 | Source-pinned and retrievable evidence |
| G13 | No unauthorized architecture expansion |

A simulated host-side instruction test is not a substitute for G3–G10.

## 24. Stop conditions

Stop and report if:

- Resumable exception handling requires substantial architectural redesign.
- Correct exception-frame restoration cannot be demonstrated.
- The mediator would require elevated application IOPL.
- Real physical port access is required.
- Application code can access unauthorized memory.
- The application can alter actual kernel interrupt state.
- A failed operation leaves partial virtual-device state.
- The application resumes at an invalid instruction address.
- Exception containment or resource cleanup fails.
- The experiment requires a permanent ABI or service-placement decision.

Do not weaken safeguards to obtain a passing result.

## 25. Completion

GUI-20 succeeds when a self-authored 32-bit CPL3 application:

**Executes ordinary instructions natively, encounters selected privileged-instruction faults, receives controlled virtual effects, resumes execution correctly, and exits with complete resource cleanup.**

The result must preserve ProtoOS's actual authority over hardware, interrupts and memory.

Push the isolated branch and create a draft PR.

Do not merge automatically.

Do not start GUI-21.

Conclude with the demonstrated capabilities, unresolved limitations and one recommended next feasibility milestone.