# ProtoOS — Prototype Portfolio

**Adopted:** 2026-11-08 · **Authority:** AD-009  
**Status:** Approved research strategy; *individual new prototypes remain proposed until authorised*.  
**This is a laboratory inventory, not an integrated product backlog.**

## Purpose and governing limits

Investigate independent parts of the envisioned operating system using the cheapest realistic host. A prototype may run as a Windows program, a Linux/WSL process, inside QEMU, or with a hardware/device simulator. It **does not need to become ProtoOS**, run on bare metal, use the final OS API, or integrate with sibling prototypes.

Design the OS from verified requirements and explicitly approved decisions, **not by accumulating one growing MVP**. Do not build a kernel merely to demonstrate console input/output, DOS execution, or Wine operation. No common API or kernel/user-space boundary should be cemented only because multiple experiments need an expedient interface.

Wine is a reference implementation and potential selective source-code donor. We will not build a Linux/POSIX clone solely to run Wine. Existing Wine POSIX calls are evidence of Wine's host choices, not automatically ProtoOS requirements. Apply the same discipline to Linux-driver-source reuse.

## Portfolio candidates

| Track | Candidate narrow question | Initial proof idea | Current state |
|---|---|---|---|
| **DOS Host** | Can a deliberately limited 16-bit DOS program use an independent host's input/output/lifecycle services? | Run a tiny real `.COM` workload through a minimal reused 8086 execution facility and record interactive output/input; emulator-internal scheduling is not native scheduling | **P-01 PASS; isolated experiment only** |
| **Windows Host** (E-01) | Which selected Windows behaviours and Wine implementations can be adapted through minimal explicit host interfaces? | E-01A baseline, then isolated E-01B real Wine timing or similar call path, with backend invocation and negative test | **E-01A PASS; E-01B adapter NOT TESTED** |
| **Driver Host** (E-02) | Can a selected real Linux driver source component work behind a narrow host kernel/device adapter? | Pin source and demonstrate real exercised driver behaviour without general Linux API emulation | **PROPOSED** |
| **Execution Host** | What isolation, resource ownership, mapping, concurrency and lifecycle semantics would real applications require? | Focused multi-workload/failure experiments; distinguish simulation from actual CPU protection | **PROPOSED** |
| **Storage Host** | Which persistence, file handle, lifetime, rollback and crash failure behaviours are unavoidable? | Hosted file experiments with explicit failure injection | **PROPOSED** |
| **Device Host** | How should discovery, events, interrupts, DMA and shutdown be represented, without premature kernel placement? | Simulated or selected physical device trace with lifecycle/failure checks | **PROPOSED** |
| **Portability Host** (E-03) | What behaviours can remain platform-independent and what must remain hardware-specific? | Compare bounded logic/adapters on two real host/CPU targets; QEMU guest boot only if separately approved | **PROPOSED** |
| **Power Host** (E-04) | Can event-driven behaviour reduce wakeups while meeting deadlines? | Repeatable baseline and intervention with wakeup counts and latency/deadline checks | **PROPOSED** |
| **Engineering observability** (future DBG-01) | Can ProtoOS expose meaningful internal activity without compromising responsiveness, isolation or resource limits? | Later experiment: bounded structured trace events for GUI/input/window/runtime/rendering, an optional translucent desktop overlay, filtering/pause, and optional serial output; measure overhead and dropped events | **DEFERRED — idea recorded, not authorised** |

The list is not exhaustive and the order is not fixed. **A candidate is not a commitment to implement a complete subsystem.** A prototype is finished once its architectural question is answered sufficiently, or a material blocker/failure is documented. Avoid adding features simply to make the demonstration more impressive.

## Deferred concept — DBG-01 Engineer Overlay and Structured Trace

**Status: deferred roadmap concept; not authorised for implementation.** Continue the active GUI-04 programme without incorporating instrumentation into its acceptance gates.

Envision a small, optional, semi-transparent corner window offering a live engineering view into the system's internal operations. Start with concise, structured events for hardware input decoding, window focus and lifecycle, application-instance dispatch, widget actions, damage/repaint, scheduling and filesystem operations where those components actually exist. The same bounded event source could support serial output, diagnostics, replay analysis and future architecture visualisations.

A future feasibility specification should evaluate: static trace-event schema and versioning without prematurely freezing an ABI; fixed-capacity ring buffering and drop counters; timestamping and event ordering; producer overhead, interrupt safety, privacy and access policy; an event-driven overlay that does not generate self-sustaining repaint/trace loops; filters, pause and compact/expanded modes; disabled-by-default release behavior and reproducible native QEMU measurement.

**Instruction-level machine-code tracing is a separate later investigation.** It may require emulator/debugger facilities or hardware tracing; logging every CPU instruction is neither implied nor required by DBG-01. No promise of full instruction coverage or negligible overhead is made.

**Activation gate:** Revisit after the GUI runtime, compositor, input pipeline and relevant resource/event contracts are stable and observable. Any code, interface or architecture decision requires a separate owner-approved spec. This entry does not change GUI-04 scope, current priorities, approved architectural decisions or open questions.

## Prototype dossier (copy for an authorised experiment)

- **ID / single question:** 
- **Owner-authorised scope:** what may be implemented, what must not.
- **Host and dependencies:** OS, runtime, upstream revision, privileges and temporary tooling.
- **Competing hypotheses:** what evidence could favour each.
- **Minimal actual workload:** executable inputs/outputs or device operations, not diagrams alone.
- **Acceptance / falsification:** observable expected success, negative case, limits.
- **Results:** exact commands, logs, exit codes, versions, actual measurements; PASS / FAIL / NOT RUN.
- **Requirements learned:** distinguish unavoidable semantics from implementation artifacts.
- **Disposition:** REUSE CODE / REUSE DESIGN / KNOWLEDGE ONLY / INCONCLUSIVE.
- **What remains open / stop condition:** what would justify a separate follow-up.
- **Commit and independent review references:** pushed SHA and evidence location.

## Synthesis gate, not integration pressure

Periodically compare findings across tracks. Promote a candidate service contract or architecture decision **only through explicit owner review**. Keep incompatible prototype interfaces independent until evidence makes a shared contract worthwhile.

Before proposing actual kernel implementation, identify which required behaviours have real evidence, what remains uncertain, the expected cost of proposed privileged primitives, alternatives, and a smallest meaningful platform proof. The owner decides whether evidence is sufficient. Until then, **there is no ProtoOS kernel implementation milestone**.

## Existing evidence

- P-01: A NASM-built 16-bit `.COM` specimen executed under Unicorn 2.1.4 on Windows 11 with a temporary DOS interrupt/console adapter; acceptance tests A–H passed. This is not ProtoOS, a security sandbox, or an approved permanent interface. See `docs/experiments/P-01-DOS-HOST.md` and committed test output.
- E-01A: Native Windows specimen and Wine 11.0 under Ubuntu 24.04.5/WSL2 both reported PASS; local Wine specimen executed three times with expected output and exit status, as recorded in `docs/LOCAL_WSL_WINE.md` and `docs/experiments/E-01A/`.
- E-01B: Wine host-service adapter has not been implemented or validated. The baseline is not evidence that a Wine port to ProtoOS works.
- Bootable ProtoOS, real device drivers, native isolation and Raspberry Pi execution: NOT IMPLEMENTED / NOT TESTED.
