# GUI-20 R11 Integration Assessment

**Assessment source:** `59be25bd501961f522491954e32cd0a60432ee62`  
**Specification-first commit:** `a4838efd26c01015a6b35d9eddd69240bcb75f7b`  
**Scope:** G0 feasibility review only; no implementation or runtime claims.

## G0 decision

The bounded mediation experiment is feasible as a feature-local extension to
the existing R11 compatibility-mode execution path. R11 already runs an
application in compatibility-mode CPL3 with a private CR3 and validates the
trap context. Its current #GP dispatch is deliberately terminal: it records
the trap, then the common R2 assembly restores the saved kernel stack and
returns from the entry routine. It does not modify the interrupted frame or
resume the application.

The smallest required extension is an R11-only #GP disposition that can return
either **resume this exact saved frame** or **terminate through the current R11
cleanup path**. The common assembly must retain the saved exception-frame
pointer, restore the interrupted general registers, and execute `iretq` only
for an explicitly validated resume disposition. All other vectors and all
unrecognized or invalid #GP cases continue through the existing terminal
path. No general exception policy or task model change is needed.

This is a source-based feasibility decision. Actual resumption and instruction
semantics remain unproven until the required QEMU scenarios pass.

## Facility-by-facility assessment

| Facility | Baseline observation | GUI-20 implication |
|---|---|---|
| CPL3 compatibility execution | `r2::enter_r11` enters selector `0x3b` using a ring-transition `iretq`; R11 uses data/stack selector `0x1b` and a private CR3. | Reuse the existing R11 entry and mappings. Keep the application at CPL3. |
| #GP entry | R11 installs vector 13 as an interrupt gate using `r2_isr13`. The processor supplies an error code; the stub adds vector 13. | Mediation accepts only vector 13 with error code zero and validated R11 provenance. |
| Saved register layout | `r2_exception_common` pushes RAX, RBX, RCX, RDX, RBP, RSI, RDI, R8–R15. Dispatch receives a pointer to R15 at slot 0. Slots 14–21 are RAX, vector, error, RIP, CS, RFLAGS, RSP, SS. | A feature-local mutable frame view can change only the approved registers, RIP and private virtual state. Verify offsets with compile-time layout assertions and tests. |
| Instruction pointer | The saved RIP is the faulting compatibility-mode EIP represented in the 64-bit frame. Current R11 validates its address against the application image. | Decode from checked executable bytes, then advance exactly by the accepted encoding length. Reject truncation and any out-of-range next EIP. |
| Exception return | The current R2 common path always restores `R2_ACTIVE_KERNEL_RSP` and returns to the caller. In contrast, the shared M-01/M-03 path demonstrates `iretq`, but it is not the active R11 return implementation. | Add a GUI-20-only resume result in the R2 common path. Restore saved GPRs and `iretq` from the original frame only on that result; otherwise preserve terminal behavior. |
| Address-space ownership | R11 checks the active CR3 against its expected private root and retains supervisor-only kernel mappings alongside user application mappings. | Keep the private root active through mediation and resume; do not switch to an application-supplied root. Terminal cleanup remains R11-owned. |
| Checked instruction/data access | R11 maps the parsed application objects at fixed `IMAGE_BASE` slots and verifies image page permissions. Ring 0 can read these mappings while CPL3 cannot access supervisor mappings. | Bound opcode fetch to executable bytes in the validated R11 image plan. OUTSB data access must resolve to an owned user-readable object mapping before reading one byte. |
| Direct physical I/O | The R11 path has no application I/O permission setup. The compatibility descriptor has DPL3, but the intended IOPL stays zero; IN/OUT and CLI/STI therefore fault in CPL3. | Confirm IOPL=0 in the actual frame and mediate only private virtual-port operations. The mediator must not issue physical IN/OUT. |
| Interrupt state | `enter_r2_compat32` constructs a return frame with RFLAGS `0x2`, so initial actual IF is clear and IOPL is zero. The R11 return validator requires reserved bit 1 and IOPL=0, but does not prove timer delivery. | Keep virtual IF separate, initially false. Do not claim real timer delivery or change hardware interrupt state. The interrupt gate's temporary kernel IF behavior is restored from the saved frame on `iretq`. |
| Failure and cleanup | Existing R11 dispatch accepts only bounded vectors and contexts; after a terminal trap `run_mapped` verifies the frame and calls R11 unmapping/lease cleanup. | Any invalid/unsupported mediation must select terminal cleanup without committing device output, ESI or EIP. Budget exhaustion uses the same terminal route. |

## Frame and control-flow notes

For the current 64-bit exception stub, before the Rust dispatch call the stack
contains the 15 saved GPRs followed by vector, error code, RIP, CS, RFLAGS, RSP
and SS. The CPL3-to-CPL0 transition supplies the five return values. #GP
supplies its error code, and `r2_isr13` pushes the vector. This slot accounting
matches R11's existing reads at `frame + 14` through `frame + 21`.

The proposed resume disposition must be produced only after validating all of:

- R11 is active and the active compatibility selector is CPL3 (`CS=0x3b`).
- The vector is #GP with error code zero.
- Current CR3 matches the active R11 private root.
- SS is the expected user data selector and saved RSP is within the owned stack.
- Saved RIP and the entire instruction encoding are within executable image bytes.
- The instruction is one of the exact approved encodings and its virtual operation
  has passed authorization and capacity checks.

For an accepted operation, preserve the original frame except for the documented
target state and EIP. Resume by restoring the frame's GPRs and using `iretq`,
which returns with CPL3 and the saved user selectors. For all other outcomes,
return the existing terminal marker and let `run_mapped` perform its established
mapping and lease cleanup. The new code must not convert unrelated #GP faults
into successful instructions.

## Scope and residual risk

This extension is confined to GUI-20's R11 specimen. It does not establish a
permanent exception API, process ABI, compatibility service placement, general
decoder, virtual interrupt controller or scheduler policy. OQ-3, OQ-4, OQ-6,
OQ-23 and OQ-30 remain open. The main risk is correctness of mutable saved-frame
handling and assembly restoration; compile-time frame assertions, focused host
tests, positive and negative QEMU scenarios, and the specified R11/GUI-18/M-01
regressions are required before claiming feasibility.

## G0 result

**PASS — bounded implementation may proceed.** The smallest required extension
is local to the R11/R2 experimental exception path and requires no architectural
redesign. This result does not claim a successful resume, protected I/O denial,
virtual device behavior, or cleanup until those runtime gates are demonstrated.
