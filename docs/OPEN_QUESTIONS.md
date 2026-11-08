# ProtoOS — Deliberately Open Architecture Questions

**Status:** Question backlog, not an implementation plan.  
**Principle:** If a choice is listed here, Codex must not treat it as already agreed. Experiments may inform a choice but do not approve it.

## A. Identity and core contracts

1. **Kernel/system boundary:** Which operations must be privileged and which can be replaceable services? Monolithic, microkernel, hybrid or another structure?
2. **Contract granularity:** Which contracts are stable cross-architecture interfaces, and which must explicitly expose platform capabilities?
3. **Native ABI and loading:** What execution format, process model, system-call ABI and dynamic linking strategy will native applications use?
4. **Resource model:** How are memory, devices, handles, capabilities, errors, revocation and ownership represented without multi-user accounts?
5. **Concurrency:** Scheduling policy, threads, multicore scaling, interrupts, IPC and real-time deadlines.
6. **Memory:** Page-table abstractions, physical/virtual allocators, sharing, copy-on-write, protection, memory pressure and swap/hibernation interactions.

## B. Boot and machines

7. **First kernel target:** QEMU `virt` ARM64, QEMU x86-64, or another initial platform? What minimal VM device set?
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

25. **Repository structure and build:** Rust toolchain, compilation targets, linker, boot image packaging, testing harness, reproducibility and license inventory.
26. **First OS implementation approval and vertical slice:** What portfolio evidence is sufficient to authorise a kernel, which contracts then need physical verification, and what is the smallest meaningful bootable slice?
27. **Contract evolution:** Versioning and compatibility rules for approved module interfaces.
28. **Testing strategy:** Host unit tests vs QEMU/real-metal system tests, failure injection, performance baselines and evidence recording.

## F. Core / auxiliary-ring boundaries (AD-008 direction agreed; mechanics open)

29. **Essential capability contracts:** What exactly do core input/output, storage, memory, and networking interfaces guarantee, and which elements belong in separate services rather than privileged kernel code?
30. **Auxiliary execution:** In-kernel versus isolated/user-space implementations, direct calls versus IPC/shared memory, and performance/failure isolation trade-offs.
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
