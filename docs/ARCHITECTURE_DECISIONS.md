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

**Decision:** Use an iterative Explore → Decide → Design → Implement → Validate → Reassess loop. Define meaningful component contracts before implementation; develop modules independently where possible but continuously integrate them into a bootable OS. Use focused testing and measured performance/resource evidence. Prove high-risk Wine-hosting and Linux-driver reuse assumptions early through narrow authorised experiments. Do not create a fully detailed one-shot OS plan.

**Codex usage:** Normally one task/session at a time; at most two independent ones when valuable. Worktree/branch isolation for concurrent edits. Conserve subscription tokens; avoid agent swarms and wasteful full test repetition. Once the initial QEMU baseline is bootable, protect it against regressions.

**Not decided:** Repository tooling, CI provider, branch names, programming milestones or delivery dates.

## AD-006 — Selective foreign software compatibility; no Linux app ABI

**Status:** APPROVED (scope correction)

**Decision:** ProtoOS will **not** provide general Linux userspace application compatibility. Intended reuse is (a) Linux **hardware driver source** via a driver-oriented adaptation/compatibility environment, and (b) **Wine** adapted to our OS to execute Windows applications. Optional later Proton/Vulkan work is separate. Native applications may also be built for ProtoOS.

**Important boundaries:** A Linux *driver* compatibility layer is not a Linux *application* compatibility layer. Supporting Wine may still require implementing or porting selected Unix-like host services **within Wine's adaptation**, without exposing a general Linux ABI. Wine does not translate x86 instructions to ARM; an ARM platform running x86 Windows binaries would need an additional translator.

**Not decided:** Exact Wine port approach, Linux driver kernel API subset, whether driver processes are isolated, graphics backend, specific application compatibility milestones.

## AD-007 — Platform-portable OS as a design goal

**Status:** APPROVED IN PRINCIPLE

**Decision:** Pursue an OS architecture whose major policies and services are independent of any single CPU or board, supported through architecture/platform mappings. The OS's long-lived contracts should be more durable than a particular kernel implementation where feasible. Start in a VM; eventually boot directly on physical hardware, with the existing Raspberry Pi 5 (ARM64, 4 GB) an identified target. Modern x86-64 is in scope as an architecture target; 32-bit retro x86 is a stretch/bonus goal.

**Intent:** Share OS fundamentals while adapting low-level startup, MMU, interrupts, clocks, and drivers appropriately.

**Not decided:** Whether the kernel itself is replaceable, exact low-level contract boundaries, mandatory architecture parity, or initial ISA implementation order.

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

- **2026-11-08:** Initial authoritative capture of user-approved AD-001 through AD-007 and clarification that **general Linux application compatibility is explicitly out of scope**. No technical implementation decisions are implied by this documentation capture.

## Template for an additional decision

```text
## AD-008 — <title>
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
