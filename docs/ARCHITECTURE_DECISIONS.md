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

---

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
