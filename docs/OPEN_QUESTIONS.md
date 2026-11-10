# ProtoOS — Deliberately Open Architecture Questions

**Status:** Question backlog, not an implementation plan.  
**Principle:** If a choice is listed here, Codex must not treat it as already agreed. Experiments may inform a choice but do not approve it.

## A. Identity and core contracts

1. **Kernel/system boundary (OQ-1):** The prior alternatives—monolithic, microkernel, hybrid or another structure—and the broad privileged/service placement policy are resolved by AD-014. Exact component boundaries and mechanisms remain open.
2. **Contract granularity:** Which contracts are stable cross-architecture interfaces, and which must explicitly expose platform capabilities?
3. **Native ABI and loading:** What execution format, process model, system-call ABI and dynamic linking strategy will native applications use?
4. **Resource model (OQ-4):** How are memory, devices, handles, capabilities, errors, revocation and ownership represented without multi-user accounts? AD-010/AD-015 establish the policy, AD-017 permits temporary bounded per-frame metadata, and AD-018 permits only two temporary internal task identities with M-02 cleanup. General resource mechanisms remain OPEN.
5. **Scheduler architecture:** AD-012 approves preemption, fair progress and blocking principles. AD-018 approves only M-03's two fixed tasks, temporary PIT/PIC preemption, FIFO round robin, one private event and an idle wakeup test. Permanent scheduler algorithm, priority/weight model, queue structures, quantum, deadlines, SMP, timer architecture, ABI, Eco coordination and general event mechanisms remain OPEN.
6. **Memory (OQ-6):** Page-table abstractions, physical/virtual allocators, sharing, copy-on-write, protection, memory pressure and swap/hibernation interactions. AD-017 approves a bounded M-02 memory-lifecycle slice; general memory architecture remains open.

**OQ-1 — ARCHITECTURAL POLICY RESOLVED; DETAILED BOUNDARIES OPEN (AD-014, 2026-11-09):** The owner selected a small-core hybrid kernel with hardware-enforced execution, memory protection, scheduling enforcement, resource authority and necessary low-level hardware mediation. Isolated, replaceable higher-level services are preferred by default. Selected privileged hardware components are permitted only where their placement is explicitly justified. The precise placement of individual components, communication mechanisms, kernel APIs and implementation contracts remains unresolved. Related unresolved questions are OQ-2 (contract granularity), OQ-3 (native ABI/loading), OQ-4 (resource representation/authority), OQ-5 (scheduling mechanisms), OQ-6 (memory management), OQ-11 (Linux driver reuse), OQ-12 (driver placement), OQ-23 (isolation implementation), OQ-29 (essential capability contracts), OQ-30 (auxiliary execution/IPC), OQ-31 (driver adapter scope) and OQ-32 (device lifecycle). These questions remain open; OQ-12 is not resolved by the general preference for isolation. M-00 remains a completed bounded experiment under AD-013; it does not authorize M-01 or general implementation under OQ-26.

**OQ-4 — TEMPORARY M-03 TASK OWNERSHIP/CLEANUP ONLY; RESOURCE REPRESENTATION OPEN (AD-010/AD-015/AD-017/AD-018, 2026-11-10):** AD-010 retains the resource lifecycle guarantees and AD-015 retains capability-oriented resource authority policy. AD-017's frame owner/generation mechanisms remain bounded. AD-018 permits two internal task IDs and cleanup of M-02 scratch leases at termination, not public handles, capabilities, namespaces or general process ownership. General representation, delegation, revocation, service placement, ABI and performance mechanisms remain OPEN.

**OQ-30 — PRIVATE M-03 EVENT ONLY; GENERAL COMMUNICATION MECHANISMS OPEN (AD-014/AD-015/AD-018, 2026-11-10):** AD-014/AD-015 approve isolated services, validated control messages, authorised bulk shared memory and event-driven completion as policy. AD-018 permits only one private sequence event and test-only yield/block/signal/finish traps for two fixed tasks; it does not select a permanent IPC transport, message format, wait/event object, scheduler integration, shared-memory protocol or service ABI. Detailed communication mechanisms remain OPEN.

**OQ-5 — M-03 BOUNDED EXECUTION SCHEDULING APPROVED; GENERAL SCHEDULER ARCHITECTURE OPEN (AD-012/AD-018, 2026-11-10):** AD-012 approves scheduling principles; AD-018 permits only two fixed CPL3 tasks, private READY/RUNNING/BLOCKED/TERMINATED state, temporary FIFO round robin with PIT/PIC timer IRQ0, test-only yield/block/signal/finish, one internal sequence event with one waiter and a separate idle/wakeup test. Permanent scheduler policy, priority/weight/queues, quantum and timing, multicore, deadlines, affinity, ABI and power coordination remain OPEN. P-08 remains hosted evidence, not a native ProtoOS scheduler.

**OQ-6 — M-02 BOUNDED MEMORY LIFECYCLE APPROVED; GENERAL MEMORY ARCHITECTURE OPEN (AD-017, 2026-11-09):** AD-017 approves a temporary bounded 4 KiB physical-frame allocator, internal ownership/generation tracking, and checked mappings into two fixed contexts for M-02. Permanent allocation strategy, general page-table allocation, virtual-memory contracts, memory pressure, sharing, copy-on-write, swap, NUMA, SMP and other broader mechanisms remain open.

## B. Boot and machines

7. **First kernel target (OQ-7):** x86-64 QEMU is approved for bounded M-01, M-02 and M-03 only. ARM64, Raspberry Pi 5, physical x86-64 and permanent target sequencing remain OPEN.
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

25. **Repository structure and build (OQ-25):** M-01/M-02/M-03 continue the top-level `kernel/` implementation and narrowly scoped QEMU regression baseline. Permanent cross-platform build organization, boot protocols, toolchain evolution and release packaging remain OPEN.
26. **OS implementation approval and vertical slices (OQ-26):** Bounded M-01, M-02 and M-03 scopes are approved under AD-016/AD-017/AD-018. Each implementation requires separately issued owner authority. Broader subsystem implementation and later milestones remain UNAUTHORISED.
27. **Contract evolution (OQ-27):** Versioning and compatibility rules for approved module interfaces remain OPEN.
28. **Testing strategy:** Host unit tests vs QEMU/real-metal system tests, failure injection, performance baselines and evidence recording. **AD-011 approves the claim-specific, risk-proportionate evidence policy; OQ-28 remains partially OPEN for implementation details.**

**OQ-7 — M-03 TARGET LIMITED TO EXISTING X86-64 QEMU CONFIGURATION (AD-016/AD-017/AD-018, 2026-11-10):** M-03 continues QEMU 8.2.2, `pc-i440fx-8.2`, `qemu64`, single TCG vCPU and 256 MiB only. Permanent target sequencing and physical hardware remain OPEN.

**OQ-25 — M-03 CONTINUES EXISTING KERNEL BUILD BASELINE (AD-016/AD-017/AD-018, 2026-11-10):** M-03 extends the existing `kernel/` tree and separately executable M-01/M-02/M-03 QEMU regressions. Permanent cross-platform build architecture, boot methods, toolchain strategy and packaging remain OPEN.

**OQ-26 — M-03 SCOPE APPROVED; EXECUTION REQUIRES SEPARATE OWNER GOAL (AD-016/AD-017/AD-018, 2026-11-10):** M-01 and M-02 have separately issued and completed bounded scopes. AD-018 authorises only the proposed M-03 two-task preemptive execution and event-lifecycle scope. AD-018 registration is not implementation issuance. The owner must separately issue the M-03 goal. General OS subsystem implementation and M-04/later milestones remain UNAUTHORISED.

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
