# ProtoOS — Deliberately Open Architecture Questions

**Status:** Question backlog, not an implementation plan.  
**Principle:** If a choice is listed here, Codex must not treat it as already agreed. Experiments may inform a choice but do not approve it.

## A. Identity and core contracts

1. **Kernel/system boundary (OQ-1):** The prior alternatives—monolithic, microkernel, hybrid or another structure—and the broad privileged/service placement policy are resolved by AD-014. Exact component boundaries and mechanisms remain open.
2. **Contract granularity:** Which contracts are stable cross-architecture interfaces, and which must explicitly expose platform capabilities?
3. **Native ABI and loading (OQ-3):** What execution format, process model, system-call ABI and dynamic linking strategy will native applications use? AD-019 permits only a temporary bounded ELF64 ET_EXEC loader and private M-04 entry/result/exit convention on x86-64 QEMU; permanent format, ABI, process model and dynamic linking remain open.
4. **Resource model (OQ-4):** How are memory, devices, handles, capabilities, errors, revocation and ownership represented without multi-user accounts? AD-010/AD-015 resolve the resource-authority policy; detailed mechanisms remain open below. AD-017 permits temporary bounded per-frame ownership, mapping and generation state for M-02 only. AD-018 additionally permits only two fixed private task IDs and bounded M-02 frame cleanup for M-03; AD-019 permits bounded task-A lease ownership/cleanup for M-04 only; no public process/handle/capability API is approved.
5. **Scheduler architecture:** Scheduling algorithm and policy remain OPEN, including preemptive scheduling; scheduling classes and priorities; interactive responsiveness; fairness and starvation prevention; CPU allocation across cores; deadline-sensitive work; event blocking and wakeup semantics; context-switch overhead; workload-aware scheduling; background-task deferral; coordination with power management; resource contention; and application isolation. Threading, multicore scaling, interrupts, IPC and real-time deadlines also remain open. AD-018 selects temporary two-task PIT/PIC FIFO round robin with one private event for M-03 only; permanent scheduler mechanisms remain OPEN.
6. **Memory (OQ-6):** Page-table abstractions, physical/virtual allocators, sharing, copy-on-write, protection, memory pressure and swap/hibernation interactions. AD-017 approves a bounded M-02 memory-lifecycle slice; AD-019 permits reuse of task A's fixed page tables with bounded load-frame mappings for M-04 only; general memory architecture remains open.

**OQ-1 — ARCHITECTURAL POLICY RESOLVED; DETAILED BOUNDARIES OPEN (AD-014, 2026-11-09):** The owner selected a small-core hybrid kernel with hardware-enforced execution, memory protection, scheduling enforcement, resource authority and necessary low-level hardware mediation. Isolated, replaceable higher-level services are preferred by default. Selected privileged hardware components are permitted only where their placement is explicitly justified. The precise placement of individual components, communication mechanisms, kernel APIs and implementation contracts remains unresolved. Related unresolved questions are OQ-2 (contract granularity), OQ-3 (native ABI/loading), OQ-4 (resource representation/authority), OQ-5 (scheduling mechanisms), OQ-6 (memory management), OQ-11 (Linux driver reuse), OQ-12 (driver placement), OQ-23 (isolation implementation), OQ-29 (essential capability contracts), OQ-30 (auxiliary execution/IPC), OQ-31 (driver adapter scope) and OQ-32 (device lifecycle). These questions remain open; OQ-12 is not resolved by the general preference for isolation. M-00 remains a completed bounded experiment under AD-013; it does not authorize M-01 or general implementation under OQ-26.

**OQ-3 — TEMPORARY M-04 EXECUTABLE CONVENTION ONLY; PERMANENT NATIVE ABI OPEN (AD-019, 2026-11-10):** AD-019 permits one independently built, static ELF64 little-endian EM_X86_64 ET_EXEC image in the bounded M-04 x86-64 QEMU experiment, with a private entry convention and bounded result/exit traps. Dynamic linking, shared libraries, runtime relocations, TLS, an interpreter and a permanent syscall ABI are excluded. Permanent format, process model, public native ABI, compatibility/versioning and support beyond this experiment remain open. M-04 scope approval does not authorize implementation; a separate owner-issued goal is required.

**OQ-4 — BOUNDED INTERNAL OWNERSHIP ONLY; RESOURCE REPRESENTATION OPEN (AD-010/AD-015/AD-017/AD-019, 2026-11-10):** AD-010 establishes the resource ownership and lifecycle guarantees, including identifiable ownership, caller-authorized access, deliberate sharing/authority transfer, defined lifecycles, stale-reference rejection, pending-operation outcomes, revocation, cleanup/recovery and useful error distinctions. AD-015 approves capability-oriented authority; lightweight process-local handles or references are the approved application-facing direction. Sharing and delegation must be explicit and rights-limited. Stale references must not gain authority through resource reuse. AD-017 permits temporary per-frame owner, mapping and generation metadata for bounded M-02 implementation only. It does not select a public capability, handle, namespace, resource-object representation or general revocation mechanism. Still OPEN: handle/capability representation; object model and namespaces; rights encoding; delegation/transfer implementation; revocation implementation and timing beyond M-02; resource mappings beyond the bounded M-02 test; kernel/service responsibility; native ABI; and performance validation. The earlier alternatives of opaque handle, explicit capability or service-owned identifier remain relevant to implementation choice. OQ-4 is not fully closed. AD-018 additionally permits internal fixed task identities and M-02 lease cleanup on task termination in M-03 only. AD-019 additionally permits bounded task-A lease ownership and cleanup for one fixed application slot in M-04 only; it does not select a general resource model, public task handle or capability representation.

**OQ-30 — ARCHITECTURAL POLICY RESOLVED; DETAILED COMMUNICATION MECHANISMS OPEN (AD-014/AD-015, 2026-11-09):** Isolated services remain preferred under AD-014. Small validated messages are the preferred general control-plane pattern. Authorised shared memory is supported as a bulk-data pattern. Event-driven completion and blocking are approved directions. Direct calls remain permissible within protection domains or justified privileged paths. Batching and zero-copy optimisations require workload-specific justification and verification. Still OPEN: permanent IPC API/ABI; message format and transport; shared-buffer representation; queue structures; synchronization semantics; notification and completion mechanisms; scheduler interactions; detailed per-driver or per-service placement; and communication performance thresholds. No single transport, message format, shared-memory mechanism, or performance guarantee is selected. OQ-30 is not fully closed. AD-018 permits one private sequence event and test-only traps for M-03 only; AD-019 permits private task-A result/exit traps for M-04 only. These do not resolve permanent IPC, event, wait-queue, syscall or service mechanisms.

**OQ-5 — OPEN for scheduling mechanisms (AD-012, 2026-11-09):** AD-012 approves scheduling requirements and principles only. Exact algorithm, priority/weight model, queues, quantum/preemption timing, context switches, multicore organization and balancing, real-time/deadline policy, timers, affinity, placement, ABI, power coordination and performance cost remain undecided. P-08 is an owner-authorized independent hosted policy and event-wait experiment, not kernel or native scheduler implementation. Preserve AD-004's demand-driven and selectively assigned Eco principles; do not infer global deferral of application wakeups. AD-018 now approves, for M-03 only, two fixed tasks with temporary PIT/PIC IRQ0 preemption, FIFO round robin, private READY/RUNNING/BLOCKED/TERMINATED lifecycle, one private event/waiter, and separately verified no-runnable idle wake. All permanent scheduling, timer and ABI choices remain open.

**OQ-6 — BOUNDED M-02/M-04 MEMORY SLICES; GENERAL MEMORY ARCHITECTURE OPEN (AD-017/AD-019, 2026-11-10):** AD-017 approves a temporary bounded 4 KiB physical-frame allocator, internal ownership/generation tracking, and checked mappings into two fixed contexts for M-02. AD-019 permits bounded load-frame mappings in task A's existing fixed page-table hierarchy for M-04 only; no general page-table allocator or VM contract is selected. Permanent allocation strategy, general page-table allocation, virtual-memory contracts, memory pressure, sharing, copy-on-write, swap, NUMA, SMP and other broader mechanisms remain open.

## B. Boot and machines

7. **First kernel target (OQ-7):** x86-64 QEMU is approved for the bounded M-01, M-02, M-03 and M-04 scopes only. ARM64, Raspberry Pi 5, physical x86-64 and permanent target sequencing remain open.
8. **Pi 5 support:** Raspberry Pi boot firmware handoff, initial console, timers, interrupt routing, RP1 peripherals, memory map, boot medium and device tree.
9. **Retro support:** Whether and when to implement 32-bit x86/Pentium-class architecture, including limitations in compiler targets and hardware capabilities.
10. **Portability tests:** What must be identical across platforms and what can be optional/degraded?

## C. Drivers, storage, graphics, compatibility

11. **Linux driver reuse:** First representative driver, version pin, API scope, C toolchain and adaptation boundary; avoid assuming all kernel drivers will port similarly.
12. **Driver placement:** In-kernel, isolated services, or hybrid? Include DMA/IOMMU and crash recovery implications.
13. **Wine host:** Narrow required host services, portability changes, thread/process semantics, signals/exceptions and filesystem expectations — without Linux userspace ABI emulation.
14. **Cross-ISA Windows software:** If ARM eventually runs x86 Windows applications, choose an instruction translator separately from Wine.
15. **Filesystem sequencing:** FAT32 implementation for boot/early tests, when writable NTFS becomes appropriate, crash-consistency and security semantics; exFAT only if justified.
16. **Graphical protocols:** Window surfaces, compositor ownership, input, software rendering, eventual GPU backend and shell API.
17. **Vulkan and Proton:** Future feasibility, driver and API dependencies, licensing and priority.
18. **Native developer tools:** Bootstrap toolchain, native shell, filesystem utilities, and eventual Codex CLI port.
19. **Browser:** Modern browser feasibility, security isolation, media support, font/input stack, and whether any Wine browser route is viable.

## D. Power, efficiency, security

20. **Presence:** Keyboard/mouse activity vs opt-in local camera detection; confidence, privacy, false absence and power cost.
21. **Eco eligibility:** How an owner assigns suitable applications, discovers true event blocking, groups deferrable timers and sets deadlines/overrides.
22. **Hardware power:** Runtime device suspend, wake sources, system sleep, firmware-specific support, reliable resume and hibernation persistence.
23. **Isolation (OQ-23):** Exact sandbox/capability implementation, trusted developer tools, untrusted browser/Wine apps and owner override semantics remain open. AD-019 retains M-04's fixed task-A/task-B protected mapping boundary but does not select a general sandbox or trust model.
24. **Metrics:** RAM-at-idle vs total workload, CPU wakeups, real whole-system energy, responsiveness, test repeatability and failure thresholds.

## E. Engineering

25. **Repository structure and build (OQ-25):** M-01, M-02 and M-03 continue the top-level `kernel/` implementation and QEMU regression baseline. AD-019 permits isolated M-04 application build, payload validation and QEMU test modes only. Permanent cross-platform build organization, boot protocols, toolchain evolution and release packaging remain open. Independently executable M-01/M-02/M-03 regressions remain required.
26. **OS implementation approval and vertical slices (OQ-26):** Bounded M-01, M-02, M-03 and M-04 scopes are approved under AD-016/AD-017/AD-018/AD-019; each implementation requires separate owner authority. Broader subsystem implementation and later milestones remain unauthorized. M-04 scope approval is not implementation issuance; it requires a separate owner-issued goal.
27. **Contract evolution (OQ-27):** Versioning and compatibility rules for approved module interfaces remain OPEN. AD-019's application entry/result/exit convention is private and temporary to M-04 and does not establish compatibility or versioning policy.
28. **Testing strategy:** Host unit tests vs QEMU/real-metal system tests, failure injection, performance baselines and evidence recording. **AD-011 approves the claim-specific, risk-proportionate evidence policy; OQ-28 remains partially OPEN for implementation details.**

**OQ-7 — BOUNDED X86-64 QEMU TARGETS ONLY (AD-016/AD-017/AD-018/AD-019, 2026-11-10):** x86-64 QEMU is approved solely for the bounded M-01, M-02, M-03 and M-04 scopes. M-02/M-03/M-04 use QEMU 8.2.2, `pc-i440fx-8.2`, `qemu64`, one TCG virtual CPU and 256 MiB. AD-019 extends that configuration only to its native-application experiment. Permanent platform sequencing, ARM64, Raspberry Pi 5 and physical hardware remain open; M-04 does not authorize physical hardware.

**OQ-25 — BOUNDED MILESTONES CONTINUE EXISTING KERNEL BASELINE (AD-016/AD-017/AD-018/AD-019, 2026-11-10):** M-02/M-03 and the approved M-04 scope use the existing `kernel/` implementation and QEMU regression infrastructure. M-04 requires isolated application build, payload-validation and QEMU test modes. Permanent cross-platform build architecture, boot protocols, toolchain evolution and packaging remain open. AD-018/AD-019 require separate regression modes without selecting permanent build structure.

**OQ-26 — BOUNDED M-04 SCOPE APPROVED; IMPLEMENTATION REQUIRES SEPARATE GOAL (AD-016/AD-017/AD-018/AD-019, 2026-11-10):** AD-016 approves the bounded M-01 foundation. AD-017 approves M-02's memory-lifecycle scope; AD-018 approves only M-03's two-task execution/event lifecycle scope; AD-019 approves only M-04's bounded native-application loading/execution scope. Each implementation requires separate owner authority. AD-019 registration does not issue M-04 implementation. Broader subsystem implementation and later milestones remain unauthorized.

**OQ-23 — ISOLATION MECHANISMS OPEN (AD-003/AD-019, 2026-11-10):** AD-003's application-isolation requirement remains binding. AD-019 requires the M-04 application in fixed task A to remain isolated from task B, kernel mappings and unauthorized physical frames, with actual QEMU rejection/fault/cleanup evidence. This bounded proof does not decide the general sandbox, capability implementation, trust model, owner override semantics or security assurance level.

**OQ-27 — M-04 TEST CONVENTION DOES NOT SET CONTRACT EVOLUTION (AD-019, 2026-11-10):** The private M-04 ELF entry, result and exit convention is experimental and limited to the approved x86-64 QEMU scope. Module-interface versioning, compatibility, migration and permanent native ABI evolution remain open.

**OQ-28 — Partially OPEN for implementation details (AD-011, 2026-11-09):** The overarching four-level evidence policy and general evidence-record requirements are approved. Detailed CI implementation, target-specific verification infrastructure, performance thresholds and regression gates remain open. Hardware-test requirements must correspond to the actual claim; not every experiment requires all four levels. Protected branch rules, runners, release gates, coverage targets and instrumentation are also undecided.

## F. Core / auxiliary-ring boundaries (AD-008 direction agreed; mechanics open)

29. **Essential capability contracts:** What exactly do core input/output, storage, memory, and networking interfaces guarantee, and which elements belong in separate services rather than privileged kernel code?
30. **Auxiliary execution (OQ-30):** In-kernel versus isolated/user-space implementations, direct calls versus IPC/shared memory, and performance/failure isolation trade-offs. AD-014/AD-015 resolve the broad communication policy; implementation details remain open below. AD-019's private result/exit traps are M-04 test machinery only and do not define permanent IPC or syscall interfaces.
31. **Driver adapter scope:** How do we organise reusable version-pinned Linux API shims across selected driver families without recreating large parts of Linux, and how do we test their runtime semantics?
32. **Device lifecycle:** How are bus discovery, interrupts, DMA, power state, dependency loading, driver restart, and hotplug coordinated across the core/auxiliary boundary?

## Decisions explicitly *not* to infer

- Linux driver reuse does not authorise Linux application binaries or Linux userspace ABI.
- Wine's presence does not mean any particular Windows app is proven compatible.
- Portability does not mean one native binary can execute on ARM and x86 without translation.
- A Windows-like shell does not require proprietary Windows assets or APIs.
- Owner's unrestricted authority does not make every process privileged.
- Low idle CPU usage does not prove low device/platform power.
- A learned idle baseline does not prove an app can be safely frozen.
- A convenient temporary implementation is not an approved permanent architecture.
- An essential **core capability** does not mean its full implementation belongs inside a privileged kernel.
- An **auxiliary ring** does not imply CPU hardware privilege rings or approval of a specific IPC/service model.

Keep the list current as the owner approves design decisions. Move settled answers into `ARCHITECTURE_DECISIONS.md`, retaining enough rationale for future Codex sessions.
