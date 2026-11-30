# ProtoOS — GUI-09 Implementation Specification
## Interactive DOS Console with Cooperative Execution

**Status:** Approved for bounded implementation  
**Starting baseline:** `main` at `d077d5950902591cda2a32cbcf33761110f8f08b`  
**Implementation branch:** `codex/gui-09-interactive-dos`  
**Predecessor:** GUI-08 — accepted and integrated  
**Required environment:** Native Windows, QEMU 11.1, pinned repository toolchain

---

## 1. Objective

Extend ProtoOS so that an actual DOS `.COM` program can receive keyboard input and produce text output inside an ordinary GUI window, without blocking the rest of the desktop.

The demonstration must show:

1. Launching an interactive DOS application from the Start menu.
2. The program displaying a prompt.
3. The interpreter reaching DOS keyboard input and suspending.
4. The desktop continuing to respond while the DOS program waits.
5. Keyboard input being delivered to the focused DOS window only.
6. The program resuming and echoing/responding to that input.
7. The interpreter terminating normally, with its exit code displayed.
8. Closing and relaunching the application with fresh state.

The DOS program must execute its committed x86 instructions. The GUI must not simulate the expected program behaviour.

**Primary acceptance condition:** A DOS program waiting for keyboard input must consume no guest instructions and must not prevent native GUI applications from functioning.

## 2. Existing architecture

Use the integrated implementation, particularly:

- `dos16/src/lib.rs` — interpreter, registers, interrupts, memory and existing synchronous execution.
- `gui/src/dos_execution.rs` — one statically reserved interpreter workspace and lease.
- `gui/src/applications.rs` — DOS application adapter.
- `gui/src/desktop.rs` — keyboard focus, window lifecycle and application dispatch.
- `gui/src/event.rs` — normalized input events.
- `gui/src/runtime.rs` — application instance lifecycle.
- `kernel/core/src/arch/x86_64/gui.rs` — cooperative desktop loop and input processing.
- `specimens/retro-r6/interactive.com` — existing interactive DOS specimen.

The existing R6 implementation supports:

- `INT 21h`, AH=`01h`: keyboard input with echo.
- `INT 21h`, AH=`02h`: output character.
- `INT 21h`, AH=`08h`: keyboard input without echo.
- `INT 21h`, AH=`09h`: output string.
- `INT 21h`, AH=`4Ch`: terminate.

These services must be reused.

The existing GUI input system already distinguishes character input, Enter, Backspace, Escape, Tab and other keys, and routes events according to desktop focus.

Do not introduce a second keyboard driver.

## 3. Required execution architecture

Implement a resumable interpreter using the existing machine state.

Conceptual structure:

```text
PS/2 Keyboard
     |
     v
Existing GUI Input Decoder
     |
     v
Desktop Focus Routing
     |
     v
Interactive DOS Window
     |
     v
Bounded DOS Input Queue
     |
     v
DOS Session Adapter
     |
     v
Machine::execute_slice()
     |
     +-- Executed instruction(s)
     +-- Output available
     +-- Waiting for input
     +-- Terminated
     +-- Execution error
     |
     v
Shared GUI Renderer
```

The GUI remains responsible for window ownership, input routing and rendering.

The DOS interpreter remains responsible for instruction semantics and modeled guest state.

The session adapter owns input buffering, execution state and lifecycle.

No permanent kernel application ABI is introduced.

## 4. Incremental interpreter interface

Introduce an appropriately named bounded interface in `protoos-dos16`. `execute_slice()` is the suggested name, not a mandated public contract.

Conceptual result:

```rust
pub enum SliceOutcome {
    Yielded,
    WaitingForInput,
    Terminated(ResultRecord),
    Failed(Error),
}
```

The actual API may differ if needed to fit the existing code.

### GUI-09 bounded implementation profile

The following choices apply only to this milestone and do not define a permanent DOS ABI, scheduler, or process model:

- One interpreter slice is limited to **32 instruction-equivalent operations**. A normal guest instruction costs one operation; each `REP STOSB` byte and each DOS AH=`09h` string scan/output step also costs one. The existing 10,000-operation total guest budget remains cumulative across slices.
- AH=`01h` and AH=`08h` enter an explicit pending-input state after the interrupt instruction is fetched and counted once. The DOS service counter is incremented once on entry. Repeated empty-input slices return `WaitingForInput` without changing guest instruction or service counters. A later byte completes the saved service once; AH=`01h` echoes it and AH=`08h` does not.
- AH=`09h` and `REP STOSB` retain bounded continuation state so neither operation can overrun a slice. The synchronous interpreter entry points will drive the same decoder to completion and retain their existing externally visible behavior.
- The one global machine workspace has a lifetime lease plus a short access guard and a monotonically changing session generation. The lease remains held while the Console is runnable or waiting. Completion, failure, and close reset the machine under the access guard, invalidate the generation, then release the lease. Stale handles cannot access a new session. DOS Hello continues to use the same workspace and receives a controlled occupied result while Console owns it.
- The Console owns a 32-byte FIFO for normalized key-down input. Printable ASCII and Enter (`0x0D`) are accepted. Key-up and Backspace are ignored. Non-ASCII characters and queue overflow are rejected and counted. InputReset leaves already accepted bytes intact.
- The existing GUI PIT is the only periodic execution opportunity: after queued GUI input is serviced, at most one DOS slice runs per 10 Hz tick while the Console is CPU-runnable. A newly opened session or newly delivered input may trigger one immediate slice. A waiting Console does not unmask PIT solely to poll; keyboard input wakes the existing event loop and resumes the pending DOS service. Any unrelated timer-backed GUI work may keep PIT active, but waiting guest counters must remain unchanged on those ticks.
- The existing R6 `interactive.com` specimen is used. It prints a prompt, blocks for one actual AH=`01h` byte, echoes through DOS, and exits through AH=`4Ch`. This milestone demonstrates one input/resumption cycle; repeated input is not claimed by this fixture.

The compatibility obligations are unchanged: DOS16 host tests and the R5/R6/R7 tests must continue to pass, and the GUI must not introduce a second interpreter workspace or a new kernel scheduler.

### 4.1 Execution slices

Each call must:

- Execute at most a configured number of guest instruction-equivalent operations.
- Preserve guest registers, flags, instruction pointer, memory and output state.
- Return control to the caller when the slice budget expires.
- Preserve the existing total instruction budget across all slices.
- Report termination or failure explicitly.
- Avoid reinitializing the machine between slices.
- Avoid duplicating DOS output during resumption.

The slice allowance is not a fresh total program budget.

### 4.2 Input suspension

When guest execution reaches AH=`01h` or AH=`08h` without available keyboard input:

- Return `WaitingForInput`.
- Preserve the pending DOS interrupt operation.
- Do not convert temporary input unavailability into `InputTimeout`.
- Do not advance into the following guest instruction.
- Do not repeatedly count the suspended instruction.
- Do not repeatedly increment the DOS service counter.
- Do not echo anything prematurely.

When an input byte becomes available, complete that pending operation exactly once and resume execution.

**Critical:** The current interpreter fetches the interrupt and increments counters before calling its input callback. Simply returning an input error and calling `run()` again is not acceptable. That would risk incorrect instruction-pointer, budget and call-counter behaviour.

Implement an explicit pending-input state or an equivalently safe resumable mechanism.

### 4.3 Instruction accounting

Review all execution paths for slice-budget compliance, including compound operations such as `REP STOSB`.

A single interpreter call must not bypass its slice allowance by completing an unbounded internal loop.

If an instruction contains iterative work, the interpreter must either:

- Suspend and resume that work correctly; or
- Prove a fixed, strictly bounded maximum cost that meets the declared per-slice execution limit.

Retain existing instruction-budget rejection semantics.

Do not replace bounded execution with an arbitrary wall-clock sleep.

### 4.4 Preserve existing interfaces

The existing synchronous `run()`, `run_with_io()` and `run_with_graphics_io()` behaviour must remain compatible.

Prefer sharing the same instruction-decoding and execution core rather than maintaining two separate opcode implementations.

Existing R5, R6, R7 and DOS16 host tests must continue to pass.

## 5. Workspace and session ownership

Continue using the single statically reserved `Machine` workspace introduced in GUI-08.

However, GUI-09 changes its lifetime:

**The workspace lease must remain owned by the interactive DOS session while that session is waiting for keyboard input.**

Requirements:

- Only one active DOS execution session.
- No second physical `Machine` allocation.
- No interpreter state embedded in every `NativeApplication` instance.
- Clear session ownership and generation identity.
- No stale window may resume a terminated or reused session.
- Closing a running/waiting window cancels its session and releases the logical lease.
- All machine reset operations occur while the lease is exclusively held.
- Reopening creates a clean DOS program state.
- Completed and failed sessions release the lease.
- The UI may retain bounded output and final status after execution ends.

GUI-08 DOS Hello must continue working even when a GUI-09 session is open. If the interpreter workspace is occupied, GUI-08 must show its controlled workspace-occupied error rather than corrupt the active session.

Do not add another 1 MiB workspace to accommodate simultaneous execution.

Do not introduce a new allocator or memory manager.

## 6. DOS keyboard queue

Introduce one bounded input queue associated with the active DOS session.

Suggested capacity: **32 bytes**.

Requirements:

- Only normalized GUI keyboard events may enter the queue.
- Only key-down events are eligible for character delivery.
- Key-up events must not duplicate characters.
- Character keys must map deterministically to the supported DOS byte subset.
- Enter should map to carriage return (`0x0D`) where applicable.
- Unsupported Unicode input must not be silently truncated to arbitrary bytes.
- When the queue is full, reject input deterministically and record the rejection.
- Do not allocate memory dynamically per keystroke.
- Preserve ordering.
- Reset the queue on session close and relaunch.

For GUI-09, support printable ASCII and Enter as the required minimum.

Backspace may be added if the selected specimen requires it; otherwise explicitly reject or ignore it.

Do not implement a complete IBM PC keyboard translation layer.

### Focus behaviour

Keyboard input is delivered to DOS only when:

- The DOS window is focused.
- No modal dialog or Start/context menu owns input.
- The DOS session is active and accepting input.

Typing into Editor must never feed the DOS queue.

When the DOS window loses focus, already accepted input may remain queued, but new input goes to the newly focused recipient.

`Event::InputReset` must clear any transient keyboard capture or held-key state without corrupting the DOS session.

Do not globally reinterpret Escape, Tab or shell shortcuts as DOS characters.

## 7. Cooperative desktop scheduling

Integrate DOS execution into the existing GUI cooperative event loop.

The execution host must be invoked only when work is eligible:

- A new interactive session needs initial execution.
- A running session has additional bounded work.
- A waiting session receives input.
- A cancellation or termination needs processing.

**Do not run interpreter slices in a busy loop.**

The current GUI loop uses interrupt-driven input and PIT ticks, with `sti; hlt` when there is no pending work. Preserve that idle behaviour.

A waiting DOS program must not keep the timer enabled merely to poll for input.

For CPU-bound DOS execution, provide bounded scheduling opportunities while maintaining normal desktop event processing.

The order should favour servicing pending GUI input before another DOS slice.

Use existing cooperative-work infrastructure where practicable. Do not add a second OS scheduler, interrupt handler or general task subsystem.

Record the chosen instruction slice budget and scheduling policy.

## 8. Interactive DOS application

Add a Start menu entry:

**DOS Console**

Window title:

**DOS — Interactive.COM**

Keep the GUI-08 **DOS Hello** entry intact.

Use the committed R6 interactive specimen if it demonstrates input, echo and termination appropriately.

If the R6 specimen does not sufficiently demonstrate repeated input or suspension, create one small independently assembled `.COM` specimen with an auditable NASM source.

Suggested demonstration:

```text
ProtoOS DOS Console

Enter a character: A
You entered: A

Enter another character: B
You entered: B

Program completed.
Exit code: 0
```

This is illustrative. The exact program and exit code should be defined by the committed fixture and asserted in tests.

The interpreter—not the GUI—must determine the output and exit behaviour.

Do not implement a DOS command interpreter, command parser or filesystem shell.

## 9. Window presentation

Use ordinary GUI window controls.

The DOS console must support:

- Moving.
- Focusing.
- Minimizing and restoring.
- Closing during execution.
- Closing while waiting for input.
- Theme changes.
- Text output update after each execution slice.
- Visible waiting/running/completed/error state.
- A clear input focus indication.

Use the existing renderer and damage tracking.

Implement a bounded text display buffer. Preserve output ordering and distinguish CR, LF and CRLF.

Do not treat the console as an unrestricted terminal emulator.

Avoid repainting the entire desktop for every guest instruction.

## 10. Error handling

Required controlled errors include:

1. Invalid `.COM` program.
2. Unsupported opcode.
3. Unsupported DOS service.
4. Total instruction-budget exhaustion.
5. Input queue full.
6. Interpreter workspace occupied.
7. Session closed while waiting.
8. Session closed while runnable.
9. Attempted resume of a stale session.
10. Unsupported keyboard input.

Errors must not leave the workspace permanently occupied.

The desktop must remain responsive and usable.

Do not describe interpreted DOS execution as CPL3 isolation. The existing engine runs in the trusted GUI host context.

## 11. Required tests

### G0 — Design and contracts

Before implementation, document:

- Interpreter suspension model.
- Input-pending semantics.
- Slice budget and accounting.
- Session and workspace ownership.
- Focus and input-routing policy.
- Cooperative scheduling and idle policy.

Identify any proposed architecture conflict before coding.

### G1 — Interpreter unit tests

Test:

- Suspension at AH=`01h`.
- Suspension at AH=`08h`.
- Resume with correct byte.
- Correct echo for AH=`01h`.
- No echo for AH=`08h`.
- No duplicated DOS service calls.
- No repeated instruction accounting during waiting.
- Correct execution after several slices.
- Total budget enforcement.
- Correct final exit code.
- Deterministic failure behaviour.
- Correct resumption around compound instructions.

Include a test comparing synchronous and incremental execution for the same input sequence, checking guest-visible output, exit status, instruction counts and relevant final machine state.

### G2 — Session tests

Verify:

- Single workspace ownership.
- Lease retained while waiting.
- Successful cancellation.
- Reset after termination.
- Reset after failure.
- Clean relaunch.
- Stale session rejection.
- Input queue order and capacity.
- GUI-08 contention handling.

### G3 — GUI tests

Verify:

- DOS Console appears in Start.
- Window opens with the correct title.
- Prompt is rendered.
- Waiting state is visible.
- Keyboard input is accepted only while focused.
- Editor and DOS inputs remain isolated.
- Closing during wait cleans up.
- Native application behaviour remains unchanged.

### G4 — Native QEMU acceptance

Use native Windows and QEMU 11.1.

Perform one focused interactive scenario:

1. Boot ProtoOS.
2. Open DOS Console.
3. Verify the initial DOS prompt was produced by the interpreter.
4. Verify the DOS execution state is `WaitingForInput`.
5. Leave the program waiting through multiple desktop ticks.
6. Verify no guest instruction or DOS input-call counter increases during this wait.
7. Launch and operate a native Counter or Calculator window.
8. Type characters with the native window focused; confirm no DOS input is accepted.
9. Refocus DOS Console.
10. Send a supported character through QMP keyboard events.
11. Verify the interpreter resumes and produces the correct output.
12. Repeat for another input if supported by the specimen.
13. Verify normal DOS termination and exit code.
14. Capture screenshots showing prompt, input and completion.
15. Relaunch the DOS program.
16. Close it while waiting for input.
17. Verify no workspace lease remains active.
18. Open a native app and verify the desktop remains functional.

The verifier must use actual source-attributed DOS execution markers, not merely window-opening markers or hardcoded expected text.

### G5 — Focused regression

Run:

- DOS16 host tests.
- GUI host tests.
- Focused GUI-09 verifier tests.
- Relevant existing GUI-08 tests.
- Formatting and Python syntax checks.
- One native QEMU GUI-09 acceptance scenario.

No complete historical OS regression matrix.

No GitHub Actions.

### G6 — Resource and responsiveness evidence

Record:

| Measurement | Requirement |
|---|---|
| Interpreter workspaces | One |
| Modeled guest RAM | Existing 1 MiB |
| Native application slot | No material increase due to interpreter storage |
| Session adapter size | Measured |
| Input queue bytes | Measured |
| Slice instruction budget | Explicit |
| Total instruction count | Recorded |
| Instruction count while waiting | Unchanged |
| Input drops/rejections | Counted |
| Desktop responsiveness | Verified by independent native UI interaction |
| Workspace active after close | Zero |

Record actual wall-clock timings only if a reliable measurement mechanism exists. Raw TSC ticks must not be presented as calibrated execution time.

### G7 — Documentation and evidence

Create:

- `docs/gui/GUI-09-INTERACTIVE-DOS-SPEC.md`
- `docs/gui/GUI-09-IMPLEMENTATION-REPORT.md`
- `docs/gui/evidence/gui-09/`

Commit the spec before implementation source.

Include tested source SHA, build provenance, QEMU command, raw serial log, screenshots, test results and SHA-256 manifest.

Update the project-status document to reflect the already integrated GUI-08 baseline and GUI-09's actual status.

## 12. Explicit exclusions

GUI-09 does not authorize:

- DOS4GW or DPMI.
- Protected-mode DOS execution.
- Multiple simultaneous DOS machines.
- General DOS filesystem services.
- Loading arbitrary `.COM` files from Explorer.
- DOS networking.
- DOS graphics/VGA window integration.
- DOS audio.
- Full terminal emulation.
- General task scheduling or preemptive multitasking.
- Permanent application ABI or IPC changes.
- Additional device drivers.

These require separate specifications.

## 13. Stop conditions

Stop and report if:

- Incremental execution cannot be implemented without duplicating the entire interpreter.
- Input suspension cannot preserve exact guest state.
- A single execution slice can monopolize the desktop indefinitely.
- The waiting DOS program causes CPU busy-spinning.
- Workspace ownership becomes ambiguous.
- Correctness requires weakening existing memory or input protections.
- Significant unrelated architectural changes become necessary.

Do not expand the scope to work around these issues without approval.

## 14. Implementation governance

- Branch from exact approved `main`: `d077d5950902591cda2a32cbcf33761110f8f08b`.
- Work on `codex/gui-09-interactive-dos`.
- Do not alter `main`.
- Do not squash or rewrite existing history.
- Keep all GitHub Actions workflows disabled.
- Preserve unrelated local artifacts.
- Run only focused native Windows tests.
- Push and open a draft PR after local acceptance so the implementation can be independently reviewed.
- Do not merge without owner approval.

## 15. Definition of done

GUI-09 is complete when:

**A real DOS `.COM` program can display a prompt inside a ProtoOS desktop window, suspend without blocking the desktop, receive keyboard input when focused, resume correctly, display output, terminate, and release its interpreter session cleanly.**

All gates G0–G7 must pass with source-attributed evidence.

The implementation report must distinguish what was actually tested from features deliberately deferred.

---

**Instruction to Codex:** Implement this milestone within the stated boundaries. Prefer small, auditable modifications to the existing DOS interpreter and GUI runtime. Preserve already accepted behaviour, and report architectural obstacles rather than silently replacing the execution model.
