# ProtoOS — Deliberately Open Architecture Questions

**Status:** Question backlog, not an implementation plan.  
**Principle:** If a choice is listed here, Codex must not treat it as already agreed. Experiments may inform a choice but do not approve it.

## A. Identity and core contracts

1. **Kernel/system boundary (OQ-1):** The prior alternatives—monolithic, microkernel, hybrid or another structure—and the broad privileged/service placement policy are resolved by AD-014. Exact component boundaries and mechanisms remain open.
2. **Contract granularity:** Which contracts are stable cross-architecture interfaces, and which must explicitly expose platform capabilities?
3. **Native ABI and loading:** What execution format, process model, system-call ABI and dynamic linking strategy will native applications use?
4. **Resource model (OQ-4):** How are memory, devices, handles, capabilities, errors, revocation and ownership represented without multi-user accounts? AD-010/AD-015 resolve the resource-authority policy; detailed mechanisms remain open below. AD-017 permits temporary bounded per-frame ownership, mapping and generation state for M-02 only. AD-018 additionally permits only two fixed private task IDs and bounded M-02 frame cleanup for M-03; no public process/handle/capability API is approved.
5. **Scheduler architecture:** Scheduling algorithm and policy remain OPEN, including preemptive scheduling; scheduling classes and priorities; interactive responsiveness; fairness and starvation prevention; CPU allocation across cores; deadline-sensitive work; event blocking and wakeup semantics; context-switch overhead; workload-aware scheduling; background-task deferral; coordination with power management; resource contention; and application isolation. Threading, multicore scaling, interrupts, IPC and real-time deadlines also remain open. AD-018 selects temporary two-task PIT/PIC FIFO round robin with one private event for M-03 only; permanent scheduler mechanisms remain OPEN.
6. **Memory (OQ-6):** Page-table abstractions, physical/virtual allocators, sharing, copy-on-write, protection, memory pressure and swap/hibernation interactions. AD-017 approves a bounded M-02 memory-lifecycle slice; general memory architecture remains open.

**OQ-1 — ARCHITECTURAL POLICY RESOLVED; DETAILED BOUNDARIES OPEN (AD-014, 2026-11-09):** The owner selected a small-core hybrid kernel with hardware-enforced execution, memory protection, scheduling enforcement, resource authority and necessary low-level hardware mediation. Isolated, replaceable higher-level services are preferred by default. Selected privileged hardware components are permitted only where their placement is explicitly justified. The precise placement of individual components, communication mechanisms, kernel APIs and implementation contracts remains unresolved. Related unresolved questions are OQ-2 (contract granularity), OQ-3 (native ABI/loading), OQ-4 (resource representation/authority), OQ-5 (scheduling mechanisms), OQ-6 (memory management), OQ-11 (Linux driver reuse), OQ-12 (driver placement), OQ-23 (isolation implementation), OQ-29 (essential capability contracts), OQ-30 (auxiliary execution/IPC), OQ-31 (driver adapter scope) and OQ-32 (device lifecycle). These questions remain open; OQ-12 is not resolved by the general preference for isolation. M-00 remains a completed bounded experiment under AD-013; it does not authorize M-01 or general implementation under OQ-26.

**OQ-4 — BOUNDED INTERNAL OWNERSHIP ONLY; RESOURCE REPRESENTATION OPEN (AD-010/AD-015/AD-017, 2026-11-09):** AD-010 establishes the resource ownership and lifecycle guarantees, including identifiable ownership, caller-authorized access, deliberate sharing/authority transfer, defined lifecycles, stale-reference rejection, pending-operation outcomes, revocation, cleanup/recovery and useful error distinctions. AD-015 approves capability-oriented authority; lightweight process-local handles or references are the approved application-facing direction. Sharing and delegation must be explicit and rights-limited. Stale references must not gain authority through resource reuse. AD-017 permits temporary per-frame owner, mapping and generation metadata for bounded M-02 implementation only. It does not select a public capability, handle, namespace, resource-object representation or general revocation mechanism. Still OPEN: handle/capability representation; object model and namespaces; rights encoding; delegation/transfer implementation; revocation implementation and timing beyond M-02; resource mappings beyond the bounded M-02 test; kernel/service responsibility; native ABI; and performance validation. The earlier alternatives of opaque handle, explicit capability or service-owned identifier remain relevant to implementation choice. OQ-4 is not fully closed. AD-018 additionally permits internal fixed task identities and M-02 lease cleanup on task termination in M-03 only. This does not choose a public task handle or capability representation.

**OQ-30 — ARCHITECTURAL POLICY RESOLVED; DETAILED COMMUNICATION MECHANISMS OPEN (AD-014/AD-015, 2026-11-09):** Isolated services remain preferred under AD-014. Small validated messages are the preferred general control-plane pattern. Authorised shared memory is supported as a bulk-data pattern. Event-driven completion and blocking are approved directions. Direct calls remain permissible within protection domains or justified privileged paths. Batching and zero-copy optimisations require workload-specific justification and verification. Still OPEN: permanent IPC API/ABI; message format and transport; shared-buffer representation; queue structures; synchronization semantics; notification and completion mechanisms; scheduler interactions; detailed per-driver or per-service placement; and communication performance thresholds. No single transport, message format, shared-memory mechanism, or performance guarantee is selected. OQ-30 is not fully closed. AD-018 permits one private sequence event and test-only traps for M-03 only; this does not resolve permanent IPC, event, wait-queue or service mechanisms.

**OQ-5 — OPEN for scheduling mechanisms (AD-012, 2026-11-09):** AD-012 approves scheduling requirements and principles only. Exact algorithm, priority/weight model, queues, quantum/preemption timing, context switches, multicore organization and balancing, real-time/deadline policy, timers, affinity, placement, ABI, power coordination and performance cost remain undecided. P-08 is an owner-authorized independent hosted policy and event-wait experiment, not kernel or native scheduler implementation. Preserve AD-004's demand-driven and selectively assigned Eco principles; do not infer global deferral of application wakeups. AD-018 now approves, for M-03 only, two fixed tasks with temporary PIT/PIC IRQ0 preemption, FIFO round robin, private READY/RUNNING/BLOCKED/TERMINATED lifecycle, one private event/waiter, and separately verified no-runnable idle wake. All permanent scheduling, timer and ABI choices remain open.

**OQ-6 — M-02 BOUNDED MEMORY LIFECYCLE APPROVED; GENERAL MEMORY ARCHITECTURE OPEN (AD-017, 2026-11-09):** AD-017 approves a temporary bounded 4 KiB physical-frame allocator, internal ownership/generation tracking, and checked mappings into two fixed contexts for M-02. Permanent allocation strategy, general page-table allocation, virtual-memory contracts, memory pressure, sharing, copy-on-write, swap, NUMA, SMP and other broader mechanisms remain open.

## B. Boot and machines

7. **First kernel target (OQ-7):** x86-64 QEMU is approved for M-01 and the bounded M-02 and M-03 scopes only. ARM64, Raspberry Pi 5, physical x86-64 and permanent target sequencing remain open.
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
23. **Isolation:** Exact sandbox/capability implementation, trusted developer tools, untrusted browser/Wine apps and owner override semantics.
24. **Metrics:** RAM-at-idle vs total workload, CPU wakeups, real whole-system energy, responsiveness, test repeatability and failure thresholds.

## E. Engineering

25. **Repository structure and build (OQ-25):** M-01, M-02 and M-03 continue the top-level `kernel/` implementation and QEMU regression baseline. Permanent cross-platform build organization, boot protocols, toolchain evolution and release packaging remain open. Independently executable M-01/M-02/M-03 regressions are required under AD-018.
26. **OS implementation approval and vertical slices (OQ-26):** Bounded M-01, M-02 and M-03 scopes are approved under AD-016/AD-017/AD-018; each implementation requires separate owner authority. Broader subsystem implementation and later milestones remain unauthorized. M-03 requires its own separately issued implementation goal; its scope approval is not implementation issuance.
27. **Contract evolution (OQ-27):** Versioning and compatibility rules for approved module interfaces remain OPEN.
28. **Testing strategy:** Host unit tests vs QEMU/real-metal system tests, failure injection, performance baselines and evidence recording. **AD-011 approves the claim-specific, risk-proportionate evidence policy; OQ-28 remains partially OPEN for implementation details.**

**OQ-7 — M-03 TARGET LIMITED TO EXISTING X86-64 QEMU CONFIGURATION (AD-016/AD-017/AD-018, 2026-11-10):** x86-64 QEMU is approved solely for M-01, M-02 and M-03. M-02 continues QEMU 8.2.2, `pc-i440fx-8.2`, `qemu64`, one TCG virtual CPU and 256 MiB. Permanent platform sequencing, ARM64, Raspberry Pi 5 and physical hardware remain open. M-03 does not change the one-vCPU/256 MiB QEMU configuration, or authorise physical hardware.

**OQ-25 — M-03 CONTINUES EXISTING KERNEL BASELINE (AD-016/AD-017/AD-018, 2026-11-10):** M-02 and M-03 extend the existing `kernel/` implementation and QEMU regression infrastructure. Permanent cross-platform build architecture, boot protocols, toolchain evolution and packaging remain open. AD-018 requires separate M-01/M-02/M-03 test modes without selecting permanent build structure.

**OQ-26 — BOUNDED M-03 SCOPE APPROVED; IMPLEMENTATION REQUIRES SEPARATE GOAL (AD-016/AD-017/AD-018, 2026-11-10):** AD-016 approves the bounded M-01 foundation. AD-017 approved M-02's memory-lifecycle scope; AD-018 approves only M-03's two-task preemptive execution/event lifecycle scope. M-03 implementation requires separately issued owner authority, and later milestones remain unauthorized. General subsystem implementation remains outside these approved scopes.

**OQ-28 — Partially OPEN for implementation details (AD-011, 2026-11-09):** The overarching four-level evidence policy and general evidence-record requirements are approved. Detailed CI implementation, target-specific verification infrastructure, performance thresholds and regression gates remain open. Hardware-test requirements must correspond to the actual claim; not every experiment requires all four levels. Protected branch rules, runners, release gates, coverage targets and instrumentation are also undecided.

## F. Core / auxiliary-ring boundaries (AD-008 direction agreed; mechanics open)

29. **Essential capability contracts:** What exactly do core input/output, storage, memory, and networking interfaces guarantee, and which elements belong in separate services rather than privileged kernel code?
30. **Auxiliary execution (OQ-30):** In-kernel versus isolated/user-space implementations, direct calls versus IPC/shared memory, and performance/failure isolation trade-offs. AD-014/AD-015 resolve the broad communication policy; implementation details remain open below.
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
