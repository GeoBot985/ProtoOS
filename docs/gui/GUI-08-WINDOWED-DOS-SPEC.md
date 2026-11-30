# ProtoOS GUI-08 — Windowed DOS `.COM` Execution

**Status:** Implementation specification; scope authorized by the owner-provided GUI-08 request.

**Branch:** `codex/gui-08-windowed-dos`

**Starting source:** `1b46396a4480fc28932dcbd2f3bf0abd9e53b8f1` (`origin/main`)

**Date:** 2026-11-30

## Goal and boundary

Launch the committed R5 `specimens/retro-r5/hello.com` from the GUI Start menu, execute its actual bytes with the existing `protoos-dos16::Machine`, and show captured text, terminal state, and DOS exit code in a normal managed desktop window. Closing and reopening creates a fresh interpreter session. This is a bounded GUI integration milestone, not a DOS compatibility environment.

The GUI runtime continues to own instance and window lifecycle; the desktop owns focus, movement, minimize/restore, close, themes, clipping, damage and composition. DOS state remains modeled interpreter state. The application adapter presents a bounded result and does not own a `Machine`. A single dedicated interpreter workspace is kept outside shared application slots, with explicit single-session acquisition and release/reset. It is statically reserved and reused; closing resets the logical session and does not release physical storage. A second simultaneous DOS session is rejected without disturbing the active one. No general allocator is introduced.

The adapter runs only the known noninteractive specimen using the interpreter's bounded run-to-completion interface. The current budget is 10,000 instructions; the R5 happy path is documented as nine instructions. The per-window presentation snapshot is capped at 64 bytes, while the interpreter's existing captured-output bound remains 512 bytes. No open-ended guest program is run from the GUI event loop. If focused measurement shows that this bounded call makes desktop input unresponsive, stop and report before considering incremental execution or other scheduler changes.

## Presentation and behavior

- Add one Start menu item, **DOS Hello**, titled **DOS — Hello.COM**.
- Render captured output (`Hello from ProtoOS DOS`) in a readable fixed-cell/monospaced presentation using existing renderer primitives and clipping.
- Show `Running`, `Completed`, or `Error`; show the DOS exit code when one is available (expected `0x2A`, decimal 42).
- Preserve ordinary managed-window focus, drag, minimize/restore, close and theme behavior.
- Keep desktop operation available after completion, rejection, error, close and relaunch.

The specimen bytes are compiled in from the committed R5 fixture. Arbitrary `.COM` file access, interactive input, graphics, DOS filesystem calls, simultaneous interpreter machines, DOSBox, DOS4GW, DPMI, native real-mode execution, Win32/Wine, and any permanent DOS ABI or process model remain out of scope.

## Resource and ownership constraints

- One active DOS execution session and one dedicated interpreter workspace only.
- Do not store `Machine` in `NativeApplication`, the shared application enum, or each runtime instance slot.
- Keep per-window application state small and report its measured size.
- Record `size_of::<Machine>()`, configured DOS guest RAM, shared application slot size before/after, and workspace count.
- Record instruction count, elapsed time where measurable, input events dropped during the focused run, and successful resets.
- Do not report a physical-memory high-water value unless the target can measure it reliably. Do not imply static BSS is freed on close.
- Treat DOS bytes as interpreted guest input. This does not establish CPL3 isolation: `Machine` is trusted host code with bounded modeled guest memory.

## Failure behavior

Show controlled `Error` status for invalid `.COM` input, unsupported instruction, unsupported DOS service, and instruction-budget exhaustion. Workspace contention is a deterministic rejection that leaves the existing session untouched. A failed or closed session must release its logical ownership and reset before a later launch. Rejection or failure must not affect unrelated GUI applications or desktop state.

## Applicable decisions and open matters

This implementation follows AD-001 (Rust-first, not Rust-only), AD-002 (one shared GUI/window foundation), AD-003 (containment remains required), AD-004 and AD-012 (responsiveness and demand-driven scheduling principles), AD-005/AD-009 (focused implementation with evidence), AD-010 (ownership, lifecycle and failure outcomes), AD-011 (claim-specific verification), AD-014/AD-015 (no implied new process, IPC, or service contract), and AD-016 through AD-019 only to the extent relevant to the existing bootable baseline. No decision is revised or expanded.

OQ-3, OQ-4, OQ-5, OQ-6, OQ-23 and OQ-30 remain open for permanent ABI, resource representation, scheduling, memory management, isolation and communication mechanisms. GUI-08 makes no permanent choice on those questions. The session workspace and adapter are private, fixed-scope implementation details. R5 behavior and limitations remain governed by `docs/retro/R5-DOS-EXECUTION-DESIGN.md`.

## Verification gates

1. **Specification gate:** commit this design before implementation changes.
2. **Host logic:** use existing DOS16 tests; add focused GUI/adapter tests for actual fixture execution, output, exit code, error mapping, workspace contention/reset, close/relaunch after success and failure, and compact adapter/application storage. Preserve existing application behavior.
3. **Formatting and focused regressions:** run Rust formatting, GUI host tests, DOS16 host tests, verifier tests, and one GUI baseline smoke; report exact commands and statuses. Do not rerun the historical full matrix.
4. **Native QEMU acceptance:** on native Windows with QEMU 11.1, boot GUI; verify desktop ready, launch from Start, actual DOS execution evidence, output and exit 42; capture screenshot; move/minimize/restore/close; open a standard application; relaunch and verify reset and continued responsiveness. Retain commands, build/image hashes, raw serial output, screenshot, and verifier results under `docs/gui/evidence/gui-08/`.
5. **Strict verification:** distinguish DOS execution markers from ordinary window-open markers. No acceptance may pass from text alone; prove the fixture was loaded and interpreter execution and DOS AH=09h/AH=4Ch paths ran. Exercise invalid input, unsupported opcode/service, budget exhaustion and occupied workspace in focused host tests. Do not weaken existing validators or regression modes.
6. **Report gate:** commit `docs/gui/GUI-08-IMPLEMENTATION-REPORT.md` and evidence with exact tested source SHA, dependency/tool versions, hashes, commands, outcomes, resource observations and limitations. Completion requires all seven owner-requested acceptance gates; any unavailable native step is `NOT TESTED`, not a pass.

## Stop conditions

Stop and report if the interpreter cannot be reused safely, the run measurably harms desktop responsiveness, integration requires changing the scheduler/process architecture or an architectural contract, ordinary GUI instance storage must absorb the 1 MiB `Machine`, or established memory protection must be disabled. Do not broaden the scope to solve such a blocker.
