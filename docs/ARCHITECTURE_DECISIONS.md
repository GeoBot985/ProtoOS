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
