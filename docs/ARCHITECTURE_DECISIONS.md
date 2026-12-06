# ProtoOS — Architecture Decision Register

**Status:** Owner-approved decisions, separated from directions and open questions.  
**Recorded:** 2026-11-08  
**Change authority:** Project owner, explicitly. Codex may propose but not approve or silently change an ADR.

## How to read this register

- **APPROVED**: Explicitly agreed design or project-scope decision. Binding until superseded by the owner.
- **APPROVED IN PRINCIPLE**: Goal/policy agreed, but mechanisms or detailed contracts not yet selected.
- **DIRECTION / CANDIDATE**: Supported idea, not a binding technical choice.
- **OPEN**: Do not choose without owner approval.
- Mark superseded decisions `SUPERSEDED by AD-xxx`; preserve the historical rationale.

---

## AD-001 — Rust-first, not Rust-only

**Status:** APPROVED

**Decision:** Rust is the preferred language for original OS/core/service components. C/C++ and other languages are welcome for useful existing components, including Linux driver source and Wine. Assembly is explicitly acceptable for CPU startup, interrupts, context transitions, and other justified low-level mechanisms.

**Intent:** Keep the original system modern, explicit and memory-safe where practical without pointless rewrites or language purity.

**Not decided:** Exact crate layout, FFI conventions, compiler toolchain, or selection of any kernel architecture.

## AD-002 — Shared GUI foundation and interchangeable Windows-inspired shells

**Status:** APPROVED

**Decision:** One common windowing/compositor foundation with swappable desktop shells, rather than separately implementing the graphics stack for each visual theme. Prefer familiar Windows layout/behaviour; Windows 7 Aero is a preferred aesthetic. GUI may be omitted for headless configurations.

**Intent:** Familiarity, flexibility, modest memory overhead, and no unnecessary idle repainting.

**Not decided:** Graphics protocol, compositor design, GPU API, UI toolkit, shell plugin ABI, or whether/when individual visual themes ship.

## AD-003 — Single-owner system with process isolation

**Status:** APPROVED

**Decision:** One human developer has unrestricted administrative authority; no multi-user account hierarchy, sudo, UAC or privilege-elevation prompts. Applications remain separately isolated by memory protection and must not automatically inherit unrestricted access to other processes, devices, or the OS. Maintain network-facing security and containment for browsers, Wine and other untrusted components.

**Intent:** Eliminate needless human permissions while preventing software bugs and compromise from taking down or taking over the system.

**Not decided:** The precise resource capability/handle model, sandbox mechanisms, privileged command endpoint, or policy for intentionally trusted programs.

## AD-004 — Presence-aware, demand-driven power management

**Status:** APPROVED IN PRINCIPLE

**Decision:** A central OS policy considers user presence/activity and legitimate application work. When the owner is absent, continue useful tasks with only required devices awake; when no work remains, suspend the system when safe. With the owner present, keep essential interactions responsive while putting unused hardware into quick-wake states where supported. Use application activity declarations, measured resource use, and learned idle baselines.

**Selective Eco behaviour:** Assign deferral/batching only to applications and work types suited to it. True event-waiters should block until an event rather than poll every 30 seconds. Nonessential timers may be coalesced. Downloads, compile jobs, audio, and required deadlines must be honoured; global arbitrary 30-second delays are **not** approved. Optional camera presence should be privacy-conscious and power-accounted; input activity should be metadata rather than recording typed content.

**Not decided:** Power-state contracts, thresholds, deadlines, explicit inhibitor rules, presence-sensor design, suspend/hibernate implementation, or hardware-specific power support.

## AD-005 — Contract-first modular engineering with continuous integration

**Status:** APPROVED

**Decision (amended by AD-009):** Use an iterative Explore → Decide → Design → Implement → Validate → Reassess loop. During pre-kernel research, run independent, evidence-producing prototypes **without an obligation to integrate them** or grow one MVP into an OS. Do not force permanent common contracts before the experiments. If and when the owner authorises OS implementation, define meaningful module contracts and integrate selected production modules into a continuously tested bootable system. Use focused testing and measured performance/resource evidence. Test high-risk Windows compatibility and Linux-driver-source reuse through narrow experiments. No one-shot OS blueprint.

**Codex usage:** Normally one task/session at a time; at most two independent ones when valuable. Worktree/branch isolation for concurrent edits. Conserve subscription tokens; avoid agent swarms and wasteful full test repetition. Once the initial QEMU baseline is bootable, protect it against regressions.

**Not decided:** Repository tooling, CI provider, branch names, programming milestones or delivery dates.

## AD-006 — Selective foreign software compatibility; no Linux app ABI

**Status:** APPROVED (scope correction)

**Decision (clarified with AD-009):** ProtoOS will **not** provide general Linux userspace application compatibility. Intended reuse is (a) selected Linux **hardware-driver source** via narrow driver-oriented adapters and (b) study/reuse/adaptation of **selected Wine Windows-compatibility implementations**, where evidence justifies them, to support chosen Windows applications. **A full Wine runtime port is not required or preapproved.** A smaller original compatibility implementation remains an option. Optional later Proton/Vulkan work is separate; native applications may also be built for ProtoOS.

**Important boundaries:** A Linux *driver* compatibility layer is not a Linux *application* compatibility layer. Wine's POSIX/Unix dependencies are implementation details to assess, isolate, replace or reject—not requirements to recreate Linux or POSIX under ProtoOS. Limited Unix-like helpers, if genuinely justified, must remain private to an optional compatibility module and must not dictate kernel contracts. Wine does not translate x86 instructions to ARM; an ARM platform running x86 Windows binaries would need an additional translator.

**Not decided:** Exact Wine port approach, Linux driver kernel API subset, whether driver processes are isolated, graphics backend, specific application compatibility milestones.

## AD-007 — Platform-portable OS as a design goal

**Status:** APPROVED IN PRINCIPLE

**Decision:** Pursue an OS architecture whose major policies and services are independent of any single CPU or board, supported through architecture/platform mappings. The OS's long-lived contracts should be more durable than a particular kernel implementation where feasible. Start in a VM; eventually boot directly on physical hardware, with the existing Raspberry Pi 5 (ARM64, 4 GB) an identified target. Modern x86-64 is in scope as an architecture target; 32-bit retro x86 is a stretch/bonus goal.

**Intent:** Share OS fundamentals while adapting low-level startup, MMU, interrupts, clocks, and drivers appropriately.

**Not decided:** Whether the kernel itself is replaceable, exact low-level contract boundaries, mandatory architecture parity, or initial ISA implementation order.

## AD-008 — Stable core capabilities with an extensible auxiliary layer

**Status:** APPROVED IN PRINCIPLE (boundary philosophy; not a selected kernel implementation)

**Decision:** Define the common ProtoOS foundation around the essential capabilities of **input/output, storage, memory, and networking**, alongside the previously agreed execution and isolation mechanisms. Device-specific implementations and optional functionality belong in a replaceable **auxiliary layer** ("auxiliary ring"): examples include Wi-Fi, wired Ethernet, USB, Bluetooth, printers, and the relevant device drivers and compatibility adapters. New supported hardware should normally extend the auxiliary layer and reuse existing core contracts, without modifying the protected core.

**Important interpretation:** "Core" here means **essential OS capabilities/contracts**, **not** a decision to place entire networking stacks, storage filesystems, or input subsystems inside the privileged kernel. The auxiliary ring is a conceptual component boundary, **not an x86 CPU privilege ring**. Kernel-versus-service placement, execution isolation, and call/IPC mechanisms remain undecided. Necessary CPU/interrupt/MMU mechanisms and hardware mediation still need platform-specific implementations.

**Extension and change control:** Keep the protected core small, stable, and difficult to change, **not physically immutable**. Add device-specific behaviour and foreign-driver interfaces outside the core whenever sound. Change a core mechanism only if evidence identifies a fundamental deficiency and the owner explicitly approves the architectural revision. An agent must never expand core responsibilities merely for implementation convenience.

**Linux driver reuse:** Develop only the Linux kernel API adapters and supporting semantics required by selected driver sources, preferably reusable across similar drivers. A successful first port does **not** imply that unrelated drivers automatically work; API versioning, kernel assumptions, device buses, DMA, concurrency, and required support subsystems must be examined and tested.

**Intent:** Preserve portability and a lean baseline while allowing incremental device support without continually enlarging the privileged core.

**Not decided:** Exact kernel structure; IPC versus shared-memory/direct-call boundaries; placement of protocol stacks, filesystems, and driver processes; DMA/IOMMU and interrupt mediation; driver isolation and failure recovery; lifecycle, power, and versioning of auxiliary components.

## AD-009 — Evidence-led Prototype Portfolio before OS implementation

**Status:** APPROVED · **Date:** 2026-11-08

**Problem:** Growing a single MVP or building a kernel too early would lock ProtoOS into untested assumptions, and adapting all of Wine could accidentally turn Linux/POSIX host details into OS requirements.

**Decision:** Before selecting the detailed OS architecture, investigate separate, bounded prototypes for relevant problems (e.g. DOS host/input-output, Windows compatibility, driver reuse, execution/isolation, storage, device events, portability and power). Each prototype answers a focused engineering question on whatever temporary Windows, Linux/WSL, emulator or QEMU host is appropriate. The prototypes are **not obliged to become the OS, integrate with each other, share a premature API, or be carried to product completeness**. Stop when the experiment has enough reproducible evidence to inform a decision; classify its output as reusable code, reusable design or knowledge only.

**Authority and integration gate:** Prototype findings never approve kernel placement, IPC, ABI, common service contracts or construction of a bootable kernel. Those require separate owner decisions after evidence synthesis. After OS construction is specifically authorised, retain AD-005's rule to integrate selected production components incrementally and keep an established bootable baseline working.

**Foreign-code boundary:** Wine is a reference and possible selective source-code donor, not a mandated wholesale port; no general POSIX/Linux compatibility substrate may be built solely to make Wine work. Selected Linux driver adaptations likewise must not dictate the OS design.

**Evidence:** See `docs/PROTOTYPE_PORTFOLIO.md` for candidate tracks, scope and experiment dossiers. E-01A demonstrates Windows/Wine baseline execution **on Linux**, not a ProtoOS port.

**Not decided:** Which prototypes to run next or in what order, their implementation languages, cross-prototype contracts, OS architecture, kernel or service design, or implementation commencement.

## AD-010 — Resource Ownership and Lifecycle Guarantees

**Status:** APPROVED IN PRINCIPLE<br>
**Date:** 2026-11-09

**Problem:** ProtoOS needs consistent resource ownership and lifecycle behaviour without a human multi-user permission hierarchy. Applications must remain isolated, and resource failures must not automatically compromise other applications or the OS. P-04, P-05, P-06 and P-07 provide evidence for explicit lifecycle and recovery rules, but not a final ProtoOS resource representation.

**Approved principles:**

1. Every managed resource must have identifiable ownership or a responsible managing service.
2. Applications must not automatically gain access to another application's private resources.
3. Access to protected resources must be checked against the caller's authority.
4. Resource sharing and authority transfer must occur through deliberate, authorised operations.
5. Creation, use, cancellation, closing, failure and recovery must have defined lifecycle semantics.
6. Destroyed resources must not accidentally be accessed through stale references that have been reused for replacement objects.
7. Pending operations must have defined completion, cancellation, timeout and failure outcomes.
8. Cancellation and completion races must not generate duplicate terminal reporting for the same operation within a surviving execution context.
9. Revocation must prevent further unauthorised access and define how operations already in progress are resolved.
10. Resource cleanup must occur after normal closure and be supported after process or service failure.
11. Errors must distinguish relevant failure categories, including invalid references, unavailable resources, cancellation, timeout and revoked authority.
12. The implementation must not assume that cancellation can reverse an operation already completed by hardware or persistent storage.

Where an acknowledgement is lost during process failure, the actual outcome may be unknown to the caller. Lifecycle management does not promise exactly-once external effects.

**Scope:** These are behavioural guarantees, not an approved universal object model. Specific resource classes may require different mechanisms, provided they satisfy the relevant requirements.

**Still open:** Opaque handle versus explicit capability versus service-owned identifier; handle representation and size; resource namespace and generation encoding; rights delegation and transfer; revocation mechanism and timing guarantees; privileged implementation placement; in-process versus IPC access; shared resources and reference counting; memory mapping and ownership; driver and device ownership; performance and memory costs; native application ABI; and compatibility mapping for selected Wine and Linux-driver components.

**Relationship to existing decisions:** AD-010 refines requirements implied by AD-003 and AD-008 and supersedes neither. It introduces no human user hierarchy, sudo, UAC or privilege-elevation process. It selects no kernel architecture.

**Evidence:** R-01 and relevant observations from P-04 through P-07, distinguishing host implementation from ProtoOS requirements.

## AD-011 — Evidence-Based Verification Policy

**Status:** APPROVED<br>
**Date:** 2026-11-09

**Problem:** Different engineering claims require different forms of verification. Hosted tests are useful for portable logic and compatibility experiments but cannot establish native ProtoOS isolation, boot behaviour, physical interrupt handling or energy consumption. Testing must be reproducible without imposing irrelevant and expensive validation on every experiment.

**Approved policy:** Use claim-specific, risk-proportionate evidence.

### Level 1 — Logic and source verification

Suitable for deterministic algorithms, serialization and validation, state transitions, pure library functionality, static analysis, sanitizers, unit tests and controlled fault injection. Level 1 tests do not establish privileged OS or physical hardware behaviour.

### Level 2 — Hosted integration

Suitable for Windows/Linux host API behaviour, foreign-code adaptation, host process and resource lifetimes, native host filesystem operations, host-mediated asynchronous I/O, and cross-ISA application execution under suitable emulation. Hosted isolation is not ProtoOS-enforced isolation. QEMU user-mode application execution belongs here, not in guest-system verification.

### Level 3 — Emulated-system verification

Suitable for claims involving OS image boot, kernel initialization, target-controlled page tables, privilege transitions, MMU enforcement, exception handling, interrupt controllers and emulated devices, and guest-system scheduling and integration. A QEMU guest result must identify the actual emulated architecture, machine, device configuration and observed behaviour. It does not automatically establish physical hardware correctness or energy consumption.

### Level 4 — Physical hardware verification

Required for claims that inherently concern particular physical boards or firmware, physical device operation, hardware-specific interrupt/DMA/IOMMU behaviour, actual suspend/resume, physical power states, hardware timing guarantees, or whole-system energy consumption. Use appropriate instrumentation, identified hardware and controlled repeatable workloads. A physical test is not required for an unrelated, purely portable algorithm.

### General evidence requirements

For each substantive test, retain source revision and relevant dependency versions; host or target environment; toolchain information; reproduction commands; workload and inputs; expected results; actual outputs and exit status; negative tests where informative; and limitations and untested claims. Performance and energy claims also need appropriate baselines, repeated observations, measurement methodology and acceptance criteria.

Use R-01's E0–E4 confidence classifications to distinguish reproduced tests, source-backed records, indirect conclusions, hypotheses and unsupported evidence. These classifications describe evidence quality, not mandatory stages every implementation must pass.

### Research efficiency

Use the narrowest legitimate evidence tier and test set sufficient for the claim. Expand verification when integration risk, failures or new architecture assumptions require it. Do not repeatedly run expensive tests without a meaningful reason. A successful documentation-integrity CI job is not a functional implementation test.

**Still open:** Exact CI pipelines and protected branch rules; test runners and infrastructure; performance and reliability thresholds; hardware target inventory; regression frequency; boot acceptance markers; production release gates; test coverage targets; and power measurement instrumentation.

**Relationship to existing decisions:** AD-011 formalizes verification principles already present in AD-005 and AD-009 and supersedes neither. It does not authorise kernel development or impose a universal requirement to use QEMU or physical hardware for every change.

## AD-012 — Responsive, Fair and Demand-Driven Scheduling

**Status:** APPROVED IN PRINCIPLE<br>
**Date:** 2026-11-09

**Problem**

ProtoOS requires reliable CPU scheduling for interactive desktop applications, background workloads, multimedia, system services and eventual multicore hardware.

The project values responsiveness, fairness and resource efficiency without attempting to invent a novel scheduling algorithm or reproduce another OS scheduler wholesale.

**Approved principles**

1. ProtoOS shall support preemptive multitasking.
2. Ordinary runnable applications shall receive fair CPU service.
3. CPU-intensive work shall not indefinitely starve unrelated runnable applications or protected system functions.
4. Interactive responsiveness may be improved through bounded, temporary scheduling adjustments.
5. Applications shall not automatically gain unrestricted priority merely because they are in the foreground.
6. Genuine deadline-sensitive work shall be accommodated where justified, with safeguards against CPU monopolization.
7. Runnable and blocked states shall be distinguished explicitly.
8. Tasks blocked awaiting events shall not consume CPU solely to poll for completion.
9. The scheduler shall support efficient idle behaviour where target timer and hardware capabilities permit.
10. Deferrable background work and timers may be coordinated with AD-004's power-management policy without violating legitimate deadlines or useful background activity.
11. Multicore scheduling shall consider fairness, CPU locality, load balance and migration overhead.
12. Scheduling complexity and overhead must be justified by observed benefits.
13. Scheduling policy shall respect application isolation and resource-authority principles from AD-003 and AD-010.

**Scope**

These are scheduling requirements and design principles, not implementation choices.

**Still open**

- Exact scheduling algorithm.
- Priority and weight representation.
- Round-robin versus virtual-runtime or other fair scheduling.
- Queue data structures.
- Quantum and preemption timing.
- Context-switch implementation.
- Multicore queue organization.
- Load balancing and migration.
- Priority inheritance and synchronization interactions.
- Real-time scheduling classes.
- Deadline admission and CPU budgets.
- Timer resolution and tickless mechanisms.
- CPU affinity and topology awareness.
- Kernel versus service boundaries.
- Scheduling ABI.
- Power-state coordination mechanisms.
- Performance thresholds and implementation cost.

**Relationship to existing decisions**

AD-012 refines AD-004's energy and responsiveness direction.

It is consistent with AD-003, AD-005, AD-008, AD-010 and AD-011.

It does not supersede any of them.

It does not authorise a kernel, implementation of a native scheduler, permanent API or architecture selection.

**Evidence**

Prior owner scheduler review; R-01's open scheduling, responsiveness and energy evidence gaps; and applicable observations from P-04, P-06 and P-07. These experiments did not implement or benchmark a ProtoOS scheduler. Hosted results are not treated as ProtoOS scheduler measurements.

## AD-013 — Authorisation of the First Native ProtoOS Milestone

**Status:** APPROVED
**Date:** 2026-11-09

**Problem**

Eight hosted prototypes have provided evidence for selected compatibility behaviours, resource lifetimes, fault containment by existing host operating systems, device-event handling, deterministic portability and scheduling-policy feasibility.

However, no original ProtoOS implementation has booted or demonstrated its own memory protection and execution isolation. Hosted evidence cannot establish those properties.

**Owner decision**

Authorise M-00 as a bounded x86-64 QEMU-only native bootstrap and memory-isolation experiment.

Permitted work includes:

- Minimal boot integration.
- Original privileged Rust `no_std` code.
- Limited x86-64 assembly where required.
- Serial diagnostics.
- Page-table creation and switching.
- Minimal descriptor tables.
- Exception handling.
- Privilege transitions.
- Two unprivileged test contexts.
- Fixed-size experimental memory structures.
- Deterministic fault injection.
- QEMU verification and regression tests.

**Required result**

Demonstrate that original ProtoOS-controlled execution can enter user mode, enforce private memory mappings, reject unauthorised accesses and contain a fault without terminating unrelated test execution.

**Scope limits**

M-00 does not authorise:

- A general process manager.
- A production scheduler.
- Persistent system-call or IPC interfaces.
- A production memory allocator.
- General device drivers.
- Filesystem implementation.
- Networking.
- Application loading.
- Wine or Linux driver integration.
- GUI development.
- Physical hardware modification.
- A permanent microkernel, monolithic or hybrid architecture selection.

Experimental privileged mechanisms and internal test interfaces are permitted only where needed to establish the stated hypothesis.

**Verification**

Apply AD-011 Level 3 evidence requirements. Reproducible QEMU execution and negative fault tests are mandatory. A boot marker alone does not constitute M-00 completion.

**Still open**

OQ-1, OQ-2, OQ-3, OQ-4, OQ-5, OQ-6, OQ-7, OQ-10, OQ-12, OQ-23, OQ-26, OQ-29 and OQ-30 remain open wherever their implementation choices extend beyond this experiment.

**Stopping condition**

After successful verification, stop and request a separate owner decision before constructing or integrating further production OS subsystems. M-00 must not automatically become the permanent kernel architecture.

**Relationship to existing decisions**

AD-013 is a limited exception to the pre-kernel implementation prohibition in AD-009, granted through explicit owner approval. It does not supersede AD-009's evidence-led workflow. AD-001 through AD-012 remain binding within their approved scope.

## AD-014 — Small-Core Hybrid Kernel and Service-Oriented System

**Status:** APPROVED

**Date:** 2026-11-09

### Problem

ProtoOS requires a durable kernel/system boundary capable of supporting hardware-enforced process isolation, cross-platform implementation, resource-conscious execution, extensible device support and selected Windows software compatibility.

A fully monolithic design risks accumulating unnecessary privileged code and broadening the impact of driver or service faults.

A strictly minimal microkernel design may impose avoidable restrictions on complex driver adaptation, hardware integration and performance-sensitive subsystems.

The approved architecture must preserve isolation and modularity without committing prematurely to specific communication protocols, driver implementations or kernel internals.

### Owner decision

ProtoOS shall pursue a **small-core hybrid kernel architecture with service-oriented system organization**.

The privileged kernel shall provide the minimum foundational mechanisms needed for:

1. CPU privilege transitions, exceptions and controlled execution.
2. Hardware-enforced virtual-memory protection and address-space isolation.
3. Thread execution control, context switching and scheduling enforcement.
4. Enforcement of resource ownership and access authority.
5. Essential low-level interrupt, timer and hardware mediation.
6. Security-sensitive device-memory and DMA authorization mechanisms where supported and required.

The exact internal design and interface representation remain subject to subsequent decisions.

### Service placement policy

Higher-level operating-system functionality shall preferably run in isolated, replaceable services.

Candidate user-space functions include:

- Filesystem implementations and storage policy.
- Network protocol services.
- Device management and selected hardware drivers.
- Display compositing and desktop environments.
- Native application support services.
- Selected Windows compatibility components.
- Auxiliary hardware and compatibility services.

These are preferred placement directions, not an irrevocable assignment of every implementation.

A capability being essential to the operating system does not require its complete implementation to reside in the privileged kernel.

This interpretation preserves AD-008.

### Privileged driver exception

Selected driver or hardware-support components may execute in privileged space only where justified.

Acceptable justifications include:

- Required hardware functionality that cannot practically be provided through the available isolated mechanisms.
- Bootstrap or platform-initialization requirements.
- Hardware constraints.
- Measured performance or latency requirements.
- A documented integration limitation involving selected existing driver implementations.

Such an exception must be explicit and justified.

The presence of Linux kernel dependencies alone shall not automatically authorize porting large Linux subsystems into ProtoOS.

Modular privileged components remain part of the kernel's failure and security domain.

Driver isolation is therefore preferred where practical, but is not an absolute requirement.

Exact placement of individual drivers remains open under OQ-11, OQ-12, OQ-30, OQ-31 and OQ-32.

### Communication and data movement

The architecture shall permit efficient communication between protected components.

Where justified, future designs may use direct privileged calls, validated requests, controlled shared memory, event notification or batched operations.

However, AD-014 does not select an IPC transport or require all data movement to pass through message copying.

The eventual design must preserve resource ownership, memory protection, failure containment and correct lifecycle semantics under AD-003 and AD-010.

Performance-sensitive interfaces must be measured before making irreversible placement decisions.

### Power and resource efficiency

Isolated services shall not automatically become always-running background processes.

Service activation, event blocking, cancellation, shutdown and idle behaviour should support the demand-driven principles of AD-004 and the scheduler requirements of AD-012.

Measure total system resource costs, including memory, wakeups, context switching and communication overhead where relevant.

Do not optimize for kernel size alone.

### Portability

Common OS policies and stable contracts shall remain independent of x86-64, ARM64 and specific hardware platforms where feasible.

CPU privilege, MMU, interrupt-controller and hardware mechanisms require architecture-specific implementations.

The hybrid-kernel direction does not select a permanent boot protocol, initial production platform or universal hardware capability set.

### Compatibility constraints

The native ProtoOS foundation must remain independent of:

- Linux/POSIX application ABI requirements.
- Windows-specific kernel semantics.
- Mandatory wholesale Wine integration.
- Wholesale Linux kernel/DRM subsystem replication.
- A particular GPU vendor or graphics API.
- A particular retro-game execution or virtualization implementation.

Selected Wine and Linux driver source may be reused through appropriately bounded components in accordance with AD-006 and AD-008.

### Evidence and rationale

The decision is informed by:

- P-03's selective Linux driver adaptation evidence.
- P-04's hosted fault-containment observations.
- P-06's device-event and lifecycle experiments.
- P-07's portability evidence.
- P-08's scheduling and blocking-event research.
- R-01's capability and decision synthesis.
- M-00's successful QEMU-level privilege and memory-isolation proof.

These experiments establish useful mechanisms and constraints, but do not measure the performance of a production hybrid kernel.

No general driver-host model, IPC implementation or production kernel was benchmarked.

### Explicitly unresolved

AD-014 does **not** select:

- A kernel object model.
- A native system-call ABI.
- IPC transport or message representation.
- Shared-memory protocol.
- Handle or capability encoding.
- Resource revocation implementation.
- Scheduling algorithm, run queues or quantum.
- Thread representation or process ABI.
- Physical or virtual memory allocator.
- Production page-table abstraction.
- Driver ABI or driver-host framework.
- General DMA/IOMMU implementation.
- Individual driver placement.
- Dynamic kernel-module loading.
- Service-manager or service-restart architecture.
- Filesystem or network API.
- Production x86-64 versus ARM64 platform sequencing.
- Permanent virtualization, GPU or Retro architecture.

These require subsequent evidence and owner approval.

### Relationship to existing decisions

AD-014 refines the architectural direction established by AD-003, AD-005, AD-006, AD-007, AD-008, AD-010, AD-011 and AD-012.

It does not supersede those decisions.

AD-013 remains the historical authorisation for the bounded M-00 experiment. AD-014 does not retroactively convert M-00 into a production kernel implementation.

### Implementation authority

**AD-014 approves architecture policy only.**

It does not authorize M-01, production kernel construction, service integration, syscall implementation, IPC development, scheduler development or driver porting.

Every subsequent implementation milestone requires a separate owner-approved scope and acceptance criteria.

## AD-015 — Capability-Oriented Resource Authority and Efficient Service Communication

**Status:** APPROVED

**Date:** 2026-11-09

### Problem

ProtoOS's approved small-core hybrid architecture places applications and many replaceable services in separate protection domains.

Those components require a coherent method for:

- Identifying and accessing resources.
- Restricting access according to granted authority.
- Sharing resources without exposing unrelated memory or devices.
- Communicating across isolation boundaries.
- Transferring large volumes of data efficiently.
- Completing asynchronous operations without continuous polling.
- Handling resource closure, service failure, revocation and recovery.

A design based purely on globally accessible resource identifiers could compromise application isolation.

Conversely, requiring every operation and byte of transferred data to pass through a heavyweight message-copying interface could impose avoidable overhead.

The architecture requires clear authority and communication principles without prematurely defining a universal object model or fixed IPC ABI.

### Owner decision — Resource authority

ProtoOS shall adopt a **capability-oriented resource-authority policy**.

Protected-resource access must be checked against authority explicitly granted to the caller.

Applications shall use lightweight process-local handles or references, subject to the eventual resource-model design.

The handle or reference is not itself permission to access arbitrary resources. The applicable trusted authority mechanism must establish:

- The resource to which it refers.
- The authority held by the caller.
- The permitted operations.
- The resource's valid lifetime.
- Relevant sharing, transfer and revocation conditions.

These are required behaviours, not a selection of a particular handle-table implementation.

### Delegation and sharing

Protected resources may be shared or delegated only through deliberate, authorised operations.

Delegation shall be rights-limited:

- A delegating party cannot grant authority it does not possess.
- A recipient does not automatically acquire access to unrelated resources.
- Resource sharing must not bypass process isolation.
- Authority transfer and duplication must have defined lifecycle consequences.
- Stale references must not silently grant access to replacement resources.

The implementation must preserve the resource lifecycle and revocation guarantees approved under AD-010.

This decision does not select the binary representation of rights, delegation mechanism, transfer protocol or revocation implementation.

### Service communication — Control plane

Interactions between isolated services should generally use small, validated control requests and responses.

Control operations may include:

- Creating or opening resources.
- Configuring devices.
- Submitting work.
- Requesting access to an authorised resource.
- Querying operation status.
- Initiating cancellation or closure.

The architecture should support clear request identity, authority validation and defined outcomes.

However, this policy does not require every operation to use a message or establish a permanent message format.

Direct calls remain appropriate within a protection domain and for justified privileged mechanisms.

### Service communication — Data plane

ProtoOS shall permit authorised shared memory for efficient bulk-data exchange.

Examples may include:

- Graphics framebuffers.
- Media buffers.
- Storage transfers.
- Network buffers.
- Large application data.
- GPU command or data buffers where justified.

Shared access must remain subject to appropriate authority, ownership, protection, lifetime and synchronization rules.

The architecture shall not require unnecessary copies merely because two components operate in separate protection domains.

However, zero-copy operation is not guaranteed. Actual hardware, cache coherence, DMA restrictions, synchronization and buffer formats may require copying or staging.

The design must not expose arbitrary physical memory or device registers to an untrusted process.

### Event-driven operation

Asynchronous operations should support event-driven completion and blocking waits.

Tasks genuinely waiting for an event should not consume CPU continuously to poll for completion.

Batching and shared submission/completion structures may be considered where measurable benefits justify them.

The eventual event model must preserve the responsiveness, fairness and demand-driven scheduling principles approved under AD-004 and AD-012.

No event queue, notification ABI, scheduler integration or batching implementation is selected by AD-015.

### Failure and lifecycle behaviour

Resource and communication mechanisms must preserve the guarantees of AD-010.

In particular:

1. Resource access shall not silently expand after service failure or restart.
2. Invalid and stale references must be rejected.
3. Pending requests must have defined completion and failure outcomes.
4. Cancellation and completion races must not produce duplicate terminal reporting within a surviving execution context.
5. Resource cleanup must be supported after normal closure and process/service failure.
6. Loss of an acknowledgement may leave the caller uncertain whether an external operation completed.
7. Revocation must prevent further unauthorised access according to defined future mechanisms.
8. Revocation and cancellation cannot be assumed to reverse completed hardware or persistent-storage operations.

Closing a local handle must not automatically be equated with revoking every separately authorised reference held by another party.

The exact cancellation, cleanup, generation, revocation, transfer and recovery mechanisms remain open.

### Performance and resource efficiency

Communication designs must be evaluated using measured costs where relevant:

- Request/response latency.
- Tail latency.
- Context switches and wakeups.
- Memory-copy and allocation overhead.
- Shared-buffer management costs.
- Per-service and whole-system memory usage.
- CPU idle activity.
- Recovery and service-restart costs.

The design should avoid unconditional polling, unnecessary copying and mandatory activation of services that have no work.

No specific latency, throughput or memory-performance claim is approved without appropriate evidence.

### Portability and compatibility

The resource-authority and communication policies shall remain independent of a particular CPU architecture or host operating system wherever feasible.

Platform-dependent protection mechanisms may differ across x86-64 and ARM64.

Selected Wine and Linux-driver components may use private adaptation layers, but their host-specific interfaces shall not automatically become ProtoOS kernel contracts.

AD-015 introduces no Linux/POSIX userspace ABI, Windows kernel ABI or universal foreign-driver ABI.

### Alternatives considered

The review considered:

- Global resource identifiers.
- Service-owned resource identifiers.
- Opaque process-local handles.
- Explicit capabilities and authority tokens.
- Capability-oriented handles/references.
- Direct calls.
- Message passing.
- Shared-memory communication.
- Event notification.
- Batched asynchronous communication.

The approved direction combines capability-oriented authority with lightweight local references and workload-appropriate communication.

No single transport or representation is imposed on all resource types.

### Rationale and evidence

AD-015 follows the approved kernel architecture of AD-014 and the resource lifecycle principles of AD-010.

P-04, P-05 and P-06 demonstrated relevant lifecycle and failure behaviours on existing operating systems.

R-01 identified unresolved resource and communication boundaries and the limitations of the hosted evidence.

M-00 demonstrated hardware-enforced guest memory isolation on x86-64 QEMU.

None of these experiments validates a production ProtoOS resource manager, IPC implementation or shared-memory communication mechanism.

The policy therefore establishes architectural direction without claiming implementation performance or production correctness.

### Explicitly unresolved

AD-015 does not select:

- Universal kernel object representation.
- Handle size, format or encoding.
- Capability-table structure.
- Resource namespace and generation encoding.
- Rights-bit representation.
- Delegation/transfer syscall semantics.
- Revocation algorithm or timing guarantees.
- Service-owned resource lookup mechanism.
- Permanent IPC ABI.
- IPC message format or framing.
- Synchronous versus asynchronous transport implementation.
- Shared-memory allocation and mapping API.
- Shared-memory synchronization protocol.
- Copy-on-write or page-grant mechanisms.
- Kernel versus service ownership of every resource class.
- Completion-queue or event representation.
- Notification and wakeup implementation.
- Scheduler algorithm or run queues.
- Priority inheritance.
- Service-management implementation.
- Driver ABI.
- DMA/IOMMU implementation.
- Native application ABI.
- Production performance thresholds.

The detailed mechanisms remain subject to future investigation and explicit owner approval.

### Relationship to existing decisions

AD-015 refines AD-010's resource-lifecycle guarantees and AD-014's hybrid-kernel/service architecture.

It is consistent with AD-003, AD-004, AD-005, AD-006, AD-008, AD-011 and AD-012.

It supersedes no approved decision.

### Implementation authority

**AD-015 authorises architectural policy only.**

It does not authorise:

- M-01.
- Production kernel implementation.
- A resource manager.
- A capability system.
- A process handle table.
- An IPC implementation.
- A shared-memory protocol.
- Scheduler or event-queue implementation.
- Driver development.
- Integration of M-00 experimental code.
- Any other production OS subsystem.

Separate owner approval is required for subsequent implementation.

---

## AD-016 — Authorisation and Scope of the First Integrated ProtoOS Kernel Foundation

**Status:** APPROVED — SCOPE ONLY; EXECUTION SUBJECT TO SEPARATE GOAL
**Date:** 2026-11-09

### Problem

ProtoOS has completed independent foundational research and native experiments, including M-00 and P-09.

M-00 demonstrated kernel-controlled page tables, privilege transitions, protected user contexts and fault containment on x86-64 QEMU.

P-09 demonstrated bounded cooperation between independent CPL3 contexts, controlled shared-memory access, access revocation and client continuation after a service fault.

Those experiments remain isolated and are not production kernel implementations.

AD-014 and AD-015 establish the broad hybrid-kernel, resource-authority and communication policies.

ProtoOS now requires a stable, maintainable, continuously tested kernel foundation into which subsequent approved components can be integrated.

### Owner decision

Approve the bounded scope of:

**M-01 — Integrated Kernel Bootstrap and Isolation Foundation**

The milestone will create the first production-oriented ProtoOS kernel foundation.

It shall establish:

1. A maintainable Rust-first `no_std` kernel codebase.
2. Repeatable native boot on x86-64 QEMU.
3. Kernel-controlled supervisor page tables.
4. Essential GDT, TSS and IDT infrastructure.
5. Correct exception handling and privilege transitions.
6. Two fixed protected CPL3 test contexts.
7. Hardware-enforced private and supervisor-only memory mappings.
8. Fault containment without corrupting unrelated execution state.
9. Automated QEMU smoke and negative verification tests.
10. Controlled integration into `main` after all acceptance gates pass.

M-01 is the beginning of continuous production-oriented OS integration under AD-005, not approval to construct the full operating system.

### Target selection

Select **x86-64 QEMU for M-01 only**.

The initial reference environment is:

- QEMU 8.2.2.
- `pc-i440fx-8.2`.
- `qemu64`.
- One virtual CPU.
- 256 MiB configured RAM.
- Serial diagnostics.
- Reproducible virtual boot image.

The boot environment may initially use the version-pinned rust-osdev bootloader approach validated by M-00.

This is a replaceable bootstrap dependency, not a permanent native boot protocol.

ARM64, Raspberry Pi 5, physical x86-64 hardware and other target configurations remain open for later milestones.

### Repository and portability direction

Approve a dedicated top-level `kernel/` production source tree for M-01.

The implementation shall distinguish platform-independent kernel logic from x86-64-specific execution mechanisms where practical.

The precise internal module organization may be selected during implementation, provided it does not introduce an unapproved permanent ABI or undermine future architecture portability.

M-00 and P-09 remain in separate experimental branches.

Their code may be selectively adapted after source review, but their branches must not be wholesale merged into `main`.

### Required verification

M-01 must pass AD-011 Level 3 system verification.

At minimum:

- Actual boot into ProtoOS-controlled code.
- Correct transition to CPL3.
- Distinct user address spaces.
- Successful authorised memory operations.
- Rejected unauthorised user-memory operations.
- Correct page-fault provenance.
- Context continuation after another context faults.
- Intact supervisor and private-data sentinels.
- Repeatable QEMU results.
- Negative validator tests.
- Successful automated regression workflow on relevant changes.

A serial success marker or successful compilation alone does not satisfy M-01.

### Required source-control outcome

After verification, integrate only reviewed M-01 production files, tests, tooling and documentation into `main`.

The result must establish a reproducible QEMU boot baseline that later production changes are required to preserve.

Do not merge M-00 or P-09 implementation history or evidence into `main`.

### Explicit exclusions

M-01 does not authorise:

- General process creation.
- Dynamic application loading.
- A permanent native syscall ABI.
- A production scheduler.
- General memory allocators or memory-pressure management.
- A resource/capability manager.
- IPC or shared-memory transport.
- A service manager.
- A driver framework.
- Filesystems or networking.
- Graphics, GPU acceleration or a desktop.
- Wine or Windows compatibility integration.
- Physical hardware testing or modification.
- ARM64 kernel implementation.
- Subsequent production milestones.

Fixed test-only traps, mappings and context handoffs are permitted solely where necessary to verify the M-01 foundation.

They must be clearly distinguished from production contracts.

### Relationship to approved decisions

AD-016 implements the transition to a narrowly scoped production foundation under AD-005 and AD-009.

It is consistent with AD-003, AD-004, AD-007, AD-010, AD-011, AD-012, AD-014 and AD-015.

It does not supersede any previous decision.

AD-013 remains the historical authority for M-00 only.

### Execution authority

This decision records the approved M-01 scope.

AD-016 alone does not initiate implementation.

Implementation requires a separately issued owner instruction under the bounded M-01 Codex execution goal.

No subsequent milestone receives automatic implementation authority.

## AD-017 — Bounded M-02 Memory Ownership and Lifecycle Foundation

**Status:** APPROVED — SCOPE ONLY; IMPLEMENTATION REQUIRES SEPARATE OWNER-ISSUED GOAL
**Date:** 2026-11-09

### Problem

M-01 established the first integrated ProtoOS kernel foundation, including native x86-64 QEMU boot, supervisor-controlled paging, hardware-enforced CPL3 isolation and fault containment.

However, its user contexts, physical frames and page-table structures are statically allocated for the lifetime of the test.

There is no mechanism for allocating usable physical frames, recording their ownership, safely removing mappings, reclaiming released frames or preventing stale access following reuse.

The R-02 review established a bounded approach for addressing these gaps without requiring a permanent process model, syscall ABI, scheduler, capability representation or general virtual-memory subsystem.

### Owner decision

Approve the bounded scope of:

**M-02 — Memory Ownership and Lifecycle Foundation**

M-02 shall extend the integrated M-01 kernel with controlled physical-frame acquisition, ownership, mapping, unmapping, release and safe reuse.

The milestone shall establish:

1. Conservative discovery of usable 4 KiB physical frames.
2. Exclusion of unavailable, reserved and already-owned frames.
3. A bounded internal physical-frame allocator.
4. Explicit internal frame ownership and allocation state.
5. Rejection of invalid, stale, forged and wrong-owner operations.
6. Checked user mapping and unmapping into the two existing fixed CPL3 contexts.
7. Hardware-enforced virtual-memory permissions.
8. Correct translation invalidation before physical-frame reuse.
9. Zeroing before a frame becomes accessible to a new owner.
10. Deterministic exhaustion and allocation-failure behaviour.
11. Safe release and reconciliation of all test allocations.
12. Preservation of the complete M-01 regression baseline.

M-02 is a limited production-oriented increment, not authorisation for unrestricted memory-management or operating-system development.

### Platform selection

Continue the M-01 test configuration for M-02 only:

- x86-64 QEMU.
- QEMU 8.2.2.
- `pc-i440fx-8.2`.
- `qemu64`.
- One TCG virtual CPU.
- 256 MiB configured guest RAM.
- Pinned Rust `no_std` toolchain.
- Serial diagnostics and reproducible guest verification.

No broader platform selection is implied.

### Bounded implementation approach

For M-02, approve a small private bitmap-based allocation mechanism with:

- A scan cursor.
- Per-frame ownership state.
- Mapping-state tracking.
- Generation-based stale-reference detection.
- Defined allocation/release errors.

The implementation may use statically reserved allocator metadata and the existing fixed page-table structures.

Dynamic mappings shall be confined to explicitly reserved scratch virtual addresses in the existing test contexts.

The selected data structures are **M-02-specific implementation choices**, not permanent ProtoOS resource contracts.

This decision does not establish:

- A universal physical allocator algorithm.
- A public memory-management API.
- A native process handle.
- A capability representation.
- A permanent mapping ABI.
- A general memory service.
- A universal ownership namespace.

Any later replacement or generalisation requires appropriate architectural review.

### Safeguard 1 — Conservative memory ownership

The allocator shall derive available frames from the bootloader-provided physical-memory map.

Only complete 4 KiB frames classified as usable may be allocated.

All non-usable, reserved or unknown memory must remain unavailable.

If map entries overlap, restrictions take precedence.

Bootloader-owned structures, the kernel image, active stacks, page tables, fixed-context frames, allocator metadata, firmware/device regions and other reserved resources must not be reclaimed.

Unsupported ranges, capacity overruns, arithmetic overflow or unresolved ownership must fail safely before any affected frame is exposed.

No bootloader-memory reclamation is authorised in M-02.

### Safeguard 2 — Revocation before reuse

A physical frame may be released only when its live ownership and mapping state permit release.

Unmapping shall remove the correct mapping and invalidate the affected address-space translation before the frame can be reassigned.

The previous owner must not retain access through a stale virtual address or obsolete generation-bearing internal reference.

An old lease must not gain authority when its physical frame is reused.

Frames must be zeroed before publication to a new owner.

Invalid operations must not leave partially modified allocator or page-table state.

This milestone verifies these guarantees only in its single-CPU, PCID-disabled QEMU configuration.

### Safeguard 3 — Verification integrity

M-02 requires:

- Host-side deterministic state-machine tests.
- Positive and negative allocator tests.
- Actual QEMU execution of mapping and protection scenarios.
- Explicit stale-address and stale-generation tests.
- Demonstrated physical-frame reuse and content zeroing.
- Exhaustion tests with accurate identification of the tested capacity.
- At least three independent QEMU correctness runs.
- Strict source-attributed evidence validation.
- Continued passing M-01 regression tests.
- Measurement of allocator metadata and relevant operation costs.

A synthetic quota-exhaustion test must not be reported as exhaustion of all physical machine memory.

A successful build, serial success marker or hosted logic test alone is not sufficient to establish native memory-protection correctness.

### Explicit exclusions

M-02 does not authorise:

- General process creation.
- Dynamic executable loading.
- A permanent native syscall ABI.
- General scheduling or concurrent allocator use.
- IPC, service communication or service management.
- Universal resource/capability management.
- Public shared-memory APIs.
- Copy-on-write.
- Swap, hibernation or memory-pressure policy.
- General contiguous or DMA allocation.
- NUMA or SMP memory management.
- IOMMU support.
- Physical device drivers.
- Filesystem, networking, graphics or GPU development.
- ARM64 or Raspberry Pi implementation.
- Physical-hardware modification.
- Bootloader resource reclamation.
- M-03 or subsequent milestones.

### Relationship to existing decisions

AD-017 extends the bounded production foundation established by AD-016.

It implements a limited subset of the memory lifecycle requirements under AD-010, within the hybrid-kernel direction of AD-014 and authority policy of AD-015.

It preserves the verification requirements of AD-011 and the incremental integration requirements of AD-005.

It does not supersede any approved architecture decision.

Detailed mechanisms remain open under OQ-3, OQ-4, OQ-5, OQ-6, OQ-23, OQ-25, OQ-26, OQ-27 and OQ-30 wherever they extend beyond this milestone.

### Execution authority

This decision approves the M-02 scope.

It does not independently authorise implementation.

M-02 may begin only after:

1. AD-017 is correctly registered.
2. The registration is integrated into authoritative main.
3. Documentation validation passes.
4. The owner separately and explicitly issues the M-02 implementation goal.

No subsequent milestone receives automatic implementation authority.

## AD-018 — Bounded M-03 Preemptive Execution and Event Lifecycle Foundation

**Status:** APPROVED — SCOPE ONLY; IMPLEMENTATION REQUIRES SEPARATE OWNER-ISSUED GOAL
**Date:** 2026-11-10

### Problem

M-01 demonstrated protected CPL3 execution and hardware-enforced memory isolation. M-02 added bounded frame ownership, mapping, unmapping, revocation and safe reuse. Both still execute fixed user contexts through a supervisor-directed test sequence rather than independently resumable tasks. The integrated kernel has not demonstrated real timer preemption, fairness, event-driven blocking, interrupt-driven idle wakeup or termination with owned-resource cleanup.

AD-012 approves responsive, fair, preemptive and event-driven scheduling principles but deliberately leaves the mechanisms open. R-03 reviewed M-01/M-02 source, P-08 host simulation and wait evidence, and P-09 native QEMU service-boundary evidence. R-03 recommended a bounded two-task, single-CPU execution-lifecycle increment, subject to three implementation safeguards and separate owner execution authority.

### Owner decision

Approve the **scope only** of **M-03 — Preemptive Execution and Event Lifecycle Foundation** on the existing M-01/M-02 kernel baseline. A separately issued implementation goal may establish:

1. Two statically defined, independently resumable, isolated CPL3 tasks A and B.
2. READY, RUNNING, BLOCKED and TERMINATED states with checked transitions.
3. Preservation and restoration of all architectural state required by the tested CPU configuration.
4. Separate task-owned privileged stacks and correctly selected TSS `rsp0`.
5. Genuine hardware-timer preemption of noncooperative CPU-bound user execution.
6. A temporary FIFO round-robin scheduling mechanism for two equal test tasks.
7. One private sequence event and at most one waiter, with non-polling block/wake semantics.
8. An independent no-runnable CPU idle and timer-driven wakeup path.
9. Normal task completion, contained user-fault termination and peer continuation.
10. Safe M-02 lease unmapping, TLB invalidation, release and zero-before-reuse following termination.
11. Strict native verification, negative controls, and independently preserved M-01/M-02 regressions.

M-03 is a bounded production-oriented implementation milestone, not authorisation to implement a general-purpose scheduler or process manager.

### Platform and temporary mechanisms

For M-03 only, continue QEMU 8.2.2, `pc-i440fx-8.2`, `qemu64`, TCG, one virtual CPU, 256 MiB guest RAM, pinned Rust-first `no_std` toolchain, and serial/source-attributed QEMU evidence.

Permit the PIT channel 0 timer and legacy 8259 PIC, including a remapped IRQ0 vector `0x20`, correctly programmed one-shot ticks and EOI, as a temporary mechanism for this virtual PC. Begin with a nominal approximately 10 ms test quantum, validate actual interrupt behaviour, and do not claim precise real-time timing from the nominal divisor.

Permit temporary two-task FIFO round robin, a fixed runnable set, and test-only yield/block/signal/finish traps. These are private M-03 implementation choices and do not select any permanent timer, interrupt-controller, scheduler, syscall, task, event, or IPC contract.

Protect scheduler, run-queue, event and memory mutation against maskable interrupt re-entry on this single CPU. Validate interrupt entry/return and avoid unsafe nested scheduling. Preserve double-fault protection and provide a defensible, non-scheduling NMI handling path with an appropriate exceptional stack or equivalently demonstrated safety.

### Safeguard 1 — Independent idle-wakeup verification

The ordinary internal task-to-task event signal test and the no-runnable idle/wakeup test must be **separate independently verified scenarios**.

In the idle scenario there must be no READY task, and the kernel must arm a real pending internal wake deadline before entering a properly guarded `sti; hlt` path. The timer interrupt must wake the CPU, make the intended task READY and allow that task to resume from its saved state. Do not disable or mask the only outstanding wake source. When there is no ready task and no pending wake deadline, the timer may be masked/disarmed appropriately. Do not substitute a polling idle loop. QEMU idle behaviour does not establish physical energy savings or deep idle residency.

Use separate fixed-task test modes or deterministic fixtures if required, without reusing a TERMINATED task identity in one boot.

### Safeguard 2 — Complete interrupted execution state

Preemption must suspend and later resume actual user execution; restarting a task entry point is insufficient. Preserve and verify GPRs, RIP, RSP, CS/SS where required, RFLAGS, CR3, per-task kernel stack and TSS `rsp0`. Confirm the relevant CPU features and enabled architectural-state policy before using aligned, initialized `FXSAVE64`/`FXRSTOR`, and verify x87, XMM and MXCSR sentinels across repeated timer preemptions. Do not silently enable state which the selected save format cannot preserve. Unsupported required state, wrong stack, incorrect exception frame or unsafe return must fail acceptance.

### Safeguard 3 — Independent M-01/M-02 regression preservation

Maintain the original boot, isolation, fault-containment, physical-memory ownership, map/unmap, revocation, stale-lease and zero-before-reuse tests in **independently executable regression modes**. Do not weaken validators, expected fault provenance, evidence markers or protected-state checks to make M-03 pass. Where the new scheduler needs a different test mode, isolate it. Require source- and image-attributed results for every required mode.

### Task lifecycle and internal event requirements

Only A and B may exist. Each must occupy one valid lifecycle state; BLOCKED and TERMINATED tasks must not be runnable. A terminated task must never be dispatched again, and no task-ID reuse or dynamic task creation is allowed. A task blocked awaiting an internal event must receive no CPU service solely to poll.

Use one private monotonic event generation and at most one blocked waiter. Under appropriate single-CPU interrupt exclusion, prevent a lost notification across check-and-block, duplicate runnable enqueue, wake of a terminated waiter, and invalid cancellation/termination transitions. Test both signal-before-block and block-before-signal orderings.

For normal and contained-fault termination, revoke the task's M-02 scratch mapping, invalidate the correct target translation, and only then release the generation-checked lease. Reject stale, wrong-owner and still-mapped releases, verify zero-before-reuse, and preserve peer state. The existing fixed code/pages, page-table trees, task records and kernel stacks may remain reserved for this milestone; do not claim general process cleanup.

### Verification and evidence

Apply AD-011 Level 3 verification. Require host-side task/lifecycle/event tests and real QEMU evidence of repeated IRQ0 delivery and EOI, noncooperative preemption, correct user/kernel stacks and FPU/SIMD state, bounded test-scope fair service, event block/wake races, independent `hlt` idle wake, contained task fault with peer continuation, M-02 cleanup, and preservation of independently runnable M-01/M-02 regressions.

Run at least three independent cold QEMU correctness boots for each required native test mode. Retain exact source SHA, build and image hashes, pinned tool/QEMU versions, commands, serial and QEMU stdout/stderr, exit statuses, strict validation and negative controls, and CI artifacts. Report task memory footprint, timer/switch/wait/idle counters and relevant noisy QEMU observations. Do not infer physical latency, power, energy, battery or general scheduling guarantees from QEMU TCG.

### Explicit exclusions

M-03 does **not** authorise a third or dynamic task, task-ID reuse, dynamic executable loading, a permanent syscall/native ABI, public process/thread handles, permanent scheduling algorithm, priority/weight/deadline/affinity/Eco policy, public IPC/event/wait interface, general synchronization framework, general process manager, universal resource/capability manager, shared-memory service, multicore scheduling, NUMA/SMP, dynamic page-table reclamation, generalized device or driver support, filesystem, networking, GPU/graphics, Wine/Windows compatibility, Linux/POSIX userspace ABI, ARM64/Raspberry Pi, physical hardware work, or M-04 and subsequent milestones.

### Relationship to existing decisions and open questions

AD-018 is a bounded continuation under AD-003, AD-004, AD-005, AD-009, AD-010, AD-011, AD-012, AD-014, AD-015, AD-016 and AD-017. None of these decisions is superseded. AD-012's preemptive, fair, responsive and event-driven scheduling principles remain binding, but exact permanent mechanisms are not selected. OQ-3, OQ-4, OQ-5, OQ-6, OQ-7, OQ-23, OQ-25, OQ-26, OQ-27 and OQ-30 remain open beyond M-03's limited implementation mechanisms.

### Execution authority

**AD-018 approves the scope only. It does not issue or initiate M-03 implementation.** Implementation requires (1) registration of this decision on authoritative `main`, (2) a passing documentation check, and (3) the owner's **separate explicit issuance** of the standalone M-03 implementation goal. No subsequent milestone is automatically authorised.

## AD-019 — Bounded M-04 Native Application Loading and Execution Foundation

**Status:** APPROVED — SCOPE ONLY; IMPLEMENTATION REQUIRES SEPARATE OWNER-ISSUED GOAL
**Date:** 2026-11-10

### Problem

M-01 established protected x86-64 user execution. M-02 established bounded physical-memory ownership, mapping, revocation and safe reuse. M-03 established timer-preemptive execution of two fixed isolated user tasks, event-driven blocking/wakeup, contained termination and bounded cleanup.

The kernel still executes test programs incorporated into its own image. It cannot independently discover, validate, map and execute a separately compiled native application. R-04 reviewed the actual source and recommended a narrow loading experiment that reuses the current execution and memory foundations without prematurely implementing dynamic process creation, a general executable loader, filesystem infrastructure or a permanent application ABI.

### Owner decision

Approve the bounded scope of **M-04 — Native Application Loading and Execution Foundation** on the existing x86-64 QEMU test platform only. Permit:

1. Independently built freestanding native application binaries.
2. A restricted static ELF64 ET_EXEC executable format for x86-64.
3. External delivery of the application through QEMU fw_cfg.
4. Guest-side validation of the supplied executable.
5. Bounded executable, data, BSS and stack mappings.
6. Reuse of fixed task A's existing protected execution context and identity.
7. Continued operation of fixed task B as the scheduling/isolation peer.
8. Temporary private result and exit traps.
9. Normal application completion and fault containment.
10. Rollback of partial loading and safe resource cleanup.
11. Independent evidence that changing only the application payload changes the program executed.
12. Preservation of all existing M-01/M-02/M-03 regressions.

M-04 may not add a third task, dynamically allocate task identities, or introduce a general process manager.

### Platform and executable limits

Continue the tested platform configuration: QEMU 8.2.2; x86-64; pc-i440fx-8.2; qemu64; one TCG virtual CPU; 256 MiB guest RAM; and the existing pinned Rust-first no_std kernel toolchain.

The temporary executable format is restricted to ELF64, little-endian, EM_X86_64, ET_EXEC, static fixed-address execution, a maximum input file size of 64 KiB, at most four PT_LOAD segments, at most sixteen distinct mapped load pages, one 4 KiB user stack page, one unmapped user-stack guard page, and task A's fixed user address window within its existing 2 MiB mapping capacity.

These are experimental bounds, not permanent native application requirements. Dynamic linking, shared libraries, runtime relocation processing, TLS, an interpreter, general stack growth, a heap manager and demand paging are not authorised.

### Safeguard 1 — fw_cfg input validation

Permit a temporary x86 guest-side fw_cfg reader using QEMU's documented selector/data interface. The implementation must verify the device signature and locate exactly one explicitly named application input: opt/org.protoos/application.

On the tested x86 configuration, the interface uses selector I/O port 0x510, data I/O port 0x511, signature selector 0x0000 returning QEMU, and file-directory selector 0x0019. The directory starts with a big-endian 32-bit entry count and contains fixed 64-byte entries with big-endian size, big-endian selector, reserved field and a 56-byte name. Directory traversal must use a documented finite entry cap and checked arithmetic.

Validate interface presence and identity; target name; exactly one matching entry; supported selector; declared length and maximum file-size bound; complete consumption of the declared payload; and executable contents. Missing, ambiguous, oversized, truncated or invalid input must not enter user execution.

Do not rely on fw_cfg to signal an error beyond an item's declared end; QEMU may return zero-valued data beyond that length. Validate payload contents separately. Do not introduce a general firmware-configuration, storage or driver subsystem. fw_cfg is only a temporary QEMU test transport, not a native application delivery standard.

### Safeguard 2 — Precise restricted ELF64 semantics

Accept only the explicitly bounded ELF64 subset. Validate ELF identification bytes, class, endianness, version, machine and executable type; exact supported header sizes; bounded program-header table; checked file offsets, lengths and virtual-address ranges; p_filesz <= p_memsz; segment/page count; supported page-alignment rules; page-rounded overlap; entry-point location and executability; permissions; non-executable stack; and absence of required unsupported dynamic-loading facilities.

Use a narrow program-header allowlist. Permit PT_LOAD, PT_NULL, and a non-executable PT_GNU_STACK only where justified by the selected test toolchain. Reject unsupported program-header types and unsupported loading requirements. Reject any page requiring writable and executable user permissions simultaneously. The entry point must lie in file-backed bytes of an executable, non-writable loaded segment. Require a fully linked fixed-address executable; do not apply runtime relocations.

If section headers and relocation sections are not parsed, do not claim to detect every relocation section. State instead which runtime relocation requirements and program-header types are rejected. Non-loaded section metadata must not affect the mapping plan. Produce the complete bounded load plan before frame allocation or task registration. Reject malformed input without executing it.

### Address-space and ownership boundaries

Reuse task A's existing static root, intermediate page tables and protected user window, and reuse owner identity A. Permit a fixed lease list of at most seventeen dynamically owned frames: up to sixteen executable/data/BSS pages and one user stack page. Do not add a general page-table allocator.

Zero-initialize every acquired frame. Map executable text user-readable/executable and not user-writable; writable data and stack user-readable/writable and non-executable; optional read-only data non-writable and non-executable. The application must not access kernel mappings, task B's private memory, page tables or unauthorized physical frames. Copy under supervisor control without leaving a writable executable alias accessible to the application. Preserve existing generation-checked ownership and mapping guarantees.

### Temporary application execution contract

Use task A as the application identity and task B as the existing protected peer. Build the application independently with a private M-04 entry convention. Explicitly validate the initial instruction pointer, stack pointer, segment state, flags and supported initial registers.

Permit a separate private DPL3 trap, proposed as vector 0x83, with only REPORT_RESULT (report one bounded integer from task A) and EXIT (terminate task A with a bounded exit status). Validate caller identity, command and state. Do not reinterpret M-03 vector 0x82 or create a permanent system-call interface. A success report is not valid merely because a host-provided payload contains an expected marker; prove actual protected user execution.

### Safeguard 3 — Native rejection, fault and cleanup evidence

Actual QEMU scenarios must prove:

1. A valid external native application executes in CPL3.
2. A second independently compiled application produces a different verified result.
3. Kernel and boot-disk image hashes remain unchanged between application variants.
4. A malformed application is rejected before user execution.
5. A loaded application performing an illegal user-memory access is contained.
6. Task B and kernel protection remain intact.
7. Normal completion and contained faults remove task A from scheduling.
8. Owned mappings are revoked and TLB entries invalidated before physical-frame release.
9. Stale and wrong-owner operations remain rejected.
10. Cleanup returns tracked frame accounting to the expected baseline.
11. Uncertain revocation fails closed without releasing a potentially accessible frame.

Host parser tests alone do not prove executable rejection or cleanup inside ProtoOS. Use at least three independent cold QEMU boots for each required native scenario and strict evidence validation with negative controls.

### Existing regressions and verification

M-01, M-02 and all three M-03 execution modes must remain independently executable. Do not weaken or replace previous validators, fault checks, ownership invariants, scheduler proofs or success markers. Isolate M-04 in a separate test mode where needed. Retain source-attributed evidence for M-01 boot/isolation, M-02 memory ownership/lifecycle, M-03 preemption/event waiting/idle wake/fault containment, and M-04 independent application loading/execution. A passing M-04 test does not excuse an earlier regression.

Apply AD-011 Level 1 and Level 3 verification: shared parser/load-plan host tests; bounds, overflow and malformed-input tests; guest loader/mapping verification; genuine CPL3 execution; external-payload identity checks; normal exit and protection-fault cases; rollback/cleanup; prior regressions; at least three independent QEMU boots per required native mode; strict positive/negative transcript controls; exact source/application/kernel/boot-image hashes; raw logs, exit codes and retained CI artifacts. Report actual code size, memory allocation, static storage, peak application frames and cleanup accounting. Do not infer physical performance, calibrated latency, power savings, ARM64 compatibility or general loader security from QEMU.

### Explicit exclusions

AD-019 does not authorise a third or dynamically created task; task-ID reuse; a general process manager; a permanent executable format or native ABI; dynamic linking or a runtime loader; general relocation processing; a public syscall table; general user/kernel pointer interfaces; general application memory APIs; dynamic page-table allocation; a filesystem or block driver; general firmware/fw_cfg management; general IPC or resource-handle systems; permanent scheduler design; Linux/POSIX application compatibility; Win32, Wine or Windows application loading; driver, graphics or GPU work; multicore or ARM64 support; Raspberry Pi 5 or physical hardware; or M-05 and later implementation.

### Relationship to architecture and execution authority

AD-019 extends the bounded implementation path established by AD-016, AD-017 and AD-018 and respects AD-003, AD-005, AD-006, AD-007, AD-008, AD-009, AD-010, AD-011, AD-012, AD-014 and AD-015. It supersedes none of them. Permanent native ABI, resource model, scheduler, virtual-memory architecture, service boundaries, platform sequence and contract evolution remain open under the relevant OQs.

**AD-019 approves M-04 scope only.** Implementation requires (1) AD-019 registered on authoritative main, (2) passing documentation-integrity validation, and (3) the owner's separate explicit issuance of the standalone M-04 implementation goal. Registration does not issue that goal. No later milestone is authorised.

## AD-020 — Shared FAT16/FAT32 Storage Foundation

**Status:** APPROVED — SCOPE ONLY  
**Date:** 2026-11-10  
**Authority:** Explicit owner acceptance of R-06 and the independently reviewed recommendation, with the memory-protection clarification below.

### Problem and decision

ProtoOS requires an early, portable FAT storage capability without prematurely choosing physical disk drivers, a privileged filesystem implementation, IPC, a DOS/Windows API, or a permanent storage ABI.

The owner approves developing a **shared, portable, allocation-bounded `no_std` FAT16/FAT32 library**, separate from hardware transports and OS compatibility mechanisms. Start with the separately issued **S-01 read-only implementation goal**, using a checked block-read interface and identical parser logic in hosted tests and the existing x86-64 QEMU guest. The initial guest input may be a bootloader-provided, RAM-backed FAT image, avoiding a new disk controller driver. Raw FAT volumes and explicitly selected MBR primary partitions (0–3) are in scope; FAT12, GPT, extended/logical partitions, formatting, and general block-device support are not. Physical storage and filesystem service placement remain undecided.

**S-02 write support** is a future, separately authorized goal only after independently reviewed and integrated S-01. S-02 would require explicit write/flush ordering, FAT mirror and FAT32 FSInfo handling, failure injection, independent host interoperability and candid separation of exported RAM snapshots, persistent writes and crash consistency. This AD does not issue S-02 or promise crash-safe transactions.

### Mandatory S-01 mapping and protection gate

Before executing FAT parser code against the ramdisk in the guest, prove the bootloader's ramdisk virtual/physical address, full length and reserved-frame ownership; translate/provide a bounded, supervisor-only, read-only and NX guest view that works **after ProtoOS replaces CR3**. Check every page and validate guest failures safely. Stop and request another owner decision if this cannot be done as a narrow change without weakening existing M-01/M-02 protection and lifecycle guarantees.

**Read-only semantics must not be overstated:** the current x86-64 kernel has broad supervisor-writable physical-memory mappings, so a new read-only virtual alias alone does not make its backing frames immutable. S-01 must inventory and explicitly report any writable aliases, test the actual permitted/forbidden accesses and prevent untrusted CPL3 access; distinguish parser/API read-only, read-only alias permissions, and physical-page immutability. A stronger global alias-removal/memory-manager redesign is **not** silently authorized by AD-020. No new user-accessible mapping is allowed.

### Constraints and evidence

Use geometry-based FAT type determination, checked partition/volume arithmetic, bounded chain walks and explicit corruption/unsupported/I/O errors; do not use a general heap or unbounded recursion. FAT16 fixed-root, FAT32 root-cluster and bounded nested traversal are included. Support validated 8.3 names and checksum-validated read-only VFAT long names as specified in R-06. Test externally generated FAT16/FAT32/raw/MBR specimens, correct content and fragmentation, malicious/malformed media, and early failure without panic, indefinite loops or out-of-bounds reads.

Use a temporary 64 MiB maximum guest FAT32 specimen on the 256 MiB QEMU experiment as a **resource planning limit**, not a permanent volume limit. Measure actual parser code, scratch/static data, bootloader RAM consumption and reserved frames rather than treating R-06 estimates as verified results.

Follow AD-011: retain source SHA, fixture-tool versions/commands/hashes, host tests, property/fuzz evidence, at least three cold QEMU boots per essential positive and negative mode, raw serial/QEMU output and validator results; rerun M-01–M-04 regressions unchanged before accepting S-01. QEMU evidence establishes only the identified emulated configuration, not real-device or ARM64 behaviour.

### Consequences, exclusions and retained decisions

This approves a **storage foundation and bounded experiment**, not a permanent privileged filesystem, process service, mounted-volume namespace, file-handle API, application ABI, general allocator, ATA/virtio driver, DOS INT 21h API, Linux/POSIX compatibility layer, Win32 implementation, NTFS/exFAT support or a production filesystem. Keep device I/O separate from parsing, and keep guest-specific unsafe mapping out of the portable parser. Do not adopt upstream `rust-fatfs` without pinning, source audit and bounded `no_std` verification; reuse versus a narrow custom implementation remains an implementation-level evidence decision.

**Supersedes:** None. This is consistent with AD-003, AD-005/AD-009, AD-008, AD-010/AD-011, AD-014/AD-015 and AD-019. OQ-15 (writable persistence, crash consistency, subsequent formats), OQ-2/4/6/23/29/30 (permanent contracts and mechanisms) remain open. R-06 at commit `07f1825ccb33c567d209810d5a89e1e469a649bf` is the proposal and scope/evidence reference.

**Issuance:** AD-020 registration on `main` and passing documentation-integrity checks are prerequisites to S-01 implementation. The owner separately authorizes S-01; approval of this architecture alone never authorizes S-02 or subsequent phases.

## AD-021 — GUI-22L Protected DOS Application Lifecycle Extension

**Status:** OWNER-ISSUED IMPLEMENTATION SCOPE — GUI-22 BRANCH ONLY  
**Date:** 2026-12-02  
**Authority:** Explicit GUI-22L request on PR #42.

### Decision and bounded extension

The owner authorizes extending the existing protected execution path into a reusable, desktop-hosted GUI-22 runtime on the current x86-64 QEMU platform. Reuse R11 loading, the two fixed protected contexts and native scheduling mechanisms; support two simultaneously existing GUI-22 application contexts with independent address spaces, saved CPU/extended state, DPMI LDTs, DOS handle tables, mappings, lifecycle state and DOS-window association. Permit the minimum single-CPU preemption, suspension/resumption, termination and GUI event/output routing changes required by GUI-22L. Normal exit, owner close, and contained user faults must reclaim per-context resources and return to the desktop. Keep direct-boot R11 as a separate regression path.

This scoped direction authorizes the GUI-22L requirements only. It does not create a third protected application task, permit task-ID reuse, choose a permanent scheduler/process/handle/IPC/ABI contract, or authorize SMP, a general process manager, GUI redesign, external emulation, or later milestones.

### Superseded limits and retained boundaries

For this GUI-22L branch scope only, this decision supersedes AD-019's single fixed application slot and one-app execution limit. It extends AD-018's two fixed CPL3 task identities so both can host independently owned GUI-22 applications; it does not supersede AD-018's fixed two-task ceiling or single-CPU boundary. AD-018/AD-019 remain authoritative for their own M-03/M-04 scopes and for all other exclusions. The work must keep existing M-01 through M-04 and GUI-20/21 regressions independently executable.

The application format and INT 31h/DOS interfaces remain experiment-local. The current approved GUI-22 subset contains all nine function codes listed by `docs/gui/GUI-22-SPECIFICATION.md`; the later GUI-22R “eight functions” wording is superseded by the explicit GUI-22L correction.

### Open questions and compatibility

This bounded implementation does not resolve OQ-3, OQ-4, OQ-5, OQ-6, OQ-23 or OQ-30 for ProtoOS generally. Existing R11 one-shot evidence remains valid as subsystem evidence, but GUI-22 acceptance must additionally prove desktop resumption, multi-context isolation, window ownership and repeated lifecycle at the new exact source SHA. No compatibility claim is expanded beyond the bounded DOS/DPMI subset and tested x86-64 QEMU configuration.

**Change record:** GUI-22L explicitly authorized this branch-scoped extension to close GUI-22 G04/G08 and R01–R10 lifecycle gaps. It supersedes only the listed AD-019/AD-018 limits inside this bounded GUI-22 scope; no charter or permanent contract changed, and `main` is not modified.

## Directional choices that are not yet architectural approvals

| Topic | Current direction | Status |
|---|---|---|
| Filesystems | FAT32 for boot and simple early storage; NTFS attractive for long-term Windows-interoperable storage; exFAT optional | DIRECTION — driver/source choice and sequence OPEN |
| Browser | Modern browser needed for YouTube/Docs; Firefox native port or other viable route discussed | TARGET — not guaranteed and not a Linux binary support commitment |
| Codex | CLI is sufficient; native port is a potential route | TARGET — not yet a committed runtime architecture |
| Games | Vulkan/Proton may be explored after basic system and Wine | FUTURE |
| ARM x86 translation | Required only if running x86 Windows binaries on ARM | POSSIBLE FUTURE |
| Porting model | Minimal OS contracts with platform adapters and selective compatibility environments | STRONG DESIGN DIRECTION — detailed boundaries OPEN |
| Driver architecture | Consider user-mode driver isolation and thin driver compatibility shims | OPEN, not selected |
| Native filesystem | No custom on-disk filesystem expected initially | DIRECTION, not a prohibition if later justified |

## Change record

- **2026-11-10:** AD-020 approved by the owner after R-06 independent review: bounded portable, read-only FAT16/FAT32 foundation and temporary bootloader ramdisk QEMU transport; S-01 mapping/alias gate is mandatory. S-02 and permanent storage contracts remain separate/unapproved; no earlier AD superseded.

- **2026-11-10:** AD-019 approved by the project owner as scope only for bounded M-04 native application loading/execution on x86-64 QEMU: external fw_cfg discovery/validation, restricted static ELF64 ET_EXEC semantics, fixed task-A context with task-B peer, bounded mappings/ownership, temporary result/exit traps, and required QEMU rejection/fault/cleanup evidence. It preserves M-01/M-02/M-03 regressions and does not approve a permanent ABI, general process manager, third task or later milestone. M-04 requires a separate owner-issued implementation goal.
- **2026-11-10:** AD-018 approved by the project owner as scope only: two fixed CPL3 tasks, timer preemption and temporary FIFO round robin, one internal event, independent no-ready idle wake, complete interrupted state preservation, normal/fault termination and M-02 frame cleanup. All prior M-01/M-02 regression paths must remain independently executable. Permanent scheduling, process, timer and IPC contracts remain open; M-03 needs separate implementation issuance.

- **2026-11-09:** AD-017 approved by the project owner: authorizes only the bounded M-02 memory ownership and lifecycle scope on the existing x86-64 QEMU configuration. Records conservative boot-memory ownership, revocation/TLB invalidation before frame reuse, and source-attributed verification safeguards. M-02 implementation requires a separate owner-issued goal; no later milestone is authorized.
- **2026-11-09:** AD-015 approved by the project owner: capability-oriented resource authority through lightweight process-local handles or references, explicit rights-limited delegation, validated message-based service control, authorised shared memory for bulk data and event-driven completion. OQ-4 and OQ-30 are resolved only at the policy level; detailed representations, IPC, memory, ABI and scheduler mechanisms remain open. M-01 remains unauthorised.
- **2026-11-09:** AD-014 approved by the project owner: ProtoOS shall use a small-core hybrid kernel architecture with isolated services preferred by default and explicitly justified privileged driver exceptions. OQ-1 is resolved at architectural-policy level; detailed kernel mechanisms, interfaces and driver placement remain open. No implementation milestone was authorised.
- **2026-11-09:** AD-013 approved by the project owner: authorises only the bounded M-00 x86-64 QEMU native bootstrap and memory-isolation experiment. OQ-7 records an M-00-only target selection; OQ-26 remains open for broader first-OS approval and implementation scope. No general kernel or production subsystem development is authorised.
- **2026-11-09:** AD-012 approved in principle: preemptive, fair, responsive, event-driven and demand-aware scheduling principles. OQ-5 updated but remains open for every algorithm and implementation mechanism; P-08 is authorized as an independent hosted experiment only. No native scheduler or kernel work authorised.
- **2026-11-09:** AD-010 approved in principle: resource ownership and lifecycle behavioural guarantees; AD-011 approved: claim-specific, risk-proportionate verification policy. OQ-4 and OQ-28 updated accordingly; representation, mechanisms and verification infrastructure remain open. No kernel or integration work authorised.
- **2026-11-08:** AD-009 approved: independent disposable prototype portfolio before kernel design; clarified AD-005 sequencing and AD-006's selective Wine reuse/no POSIX-clone boundary.
- **2026-11-08:** AD-008 approved in principle: core I/O, storage, memory and networking capabilities, with replaceable auxiliary device-specific implementations; privileged-kernel placement remains open.
- **2026-11-08:** Initial authoritative capture of user-approved AD-001 through AD-007 and clarification that **general Linux application compatibility is explicitly out of scope**. No technical implementation decisions are implied by this documentation capture.

## Template for an additional decision

```text
## AD-009 — <title>
Status: PROPOSED | APPROVED | APPROVED IN PRINCIPLE | SUPERSEDED
Date: YYYY-MM-DD
Problem: ...
Alternatives considered: ...
Owner decision: ...
Rationale/trade-offs: ...
Consequences and affected contracts: ...
Validation/evidence: ...
Still open: ...
Supersedes: ... (if applicable)
```
