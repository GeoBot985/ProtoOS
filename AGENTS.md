# ProtoOS — Standing Instructions for Codex

**Read this file at the start of every task. These are persistent project instructions, not a request to implement anything.**

## Required project context

Before proposing architecture, changing code, editing a contract, or planning a task, **read all three**:

1. `docs/FOUNDING_CHARTER.md` — purpose, permanent design philosophies, scope boundaries.
2. `docs/ARCHITECTURE_DECISIONS.md` — approved decisions and their precise limits.
3. `docs/OPEN_QUESTIONS.md` — deliberately undecided matters; do not fill in by assumption.

Before proposing a milestone, conducting an experiment, or implementing a component, also read:

- `docs/DEVELOPMENT_PLAN.md` — the evidence-driven phases and task acceptance standards.
- `docs/INDEPENDENT_REVIEW.md` — how progress is verified from actual source, commits and test artifacts.

`docs/PROJECT_STATUS.md` is a navigation aid, not evidence of implementation or test success. Independent ChatGPT inspection requires pushed commits in an accessible repository or an owner-provided source snapshot; uncommitted local work is not visible through GitHub. Include the Git commit SHA (or explicitly `UNCOMMITTED`), changed paths and actual command results in task handoffs. A green documentation-integrity workflow is not evidence that ProtoOS builds or boots.

If one is missing or conflicts with another, **stop the affected work and report the discrepancy**. State which approved decisions and open questions apply to the task. Do not assume a previous conversation contains the current authoritative decision.

## Authority and change control

- The human project owner makes architectural decisions. Codex may propose alternatives, but **must not silently adopt, reverse, expand, or reinterpret** an approved decision.
- Never treat a proposal, experimental result, placeholder implementation, or convenient library default as an approved architecture.
- If implementation requires a new architectural choice, explain the alternatives and their consequences, and **request explicit owner approval before implementing that choice**.
- Changes to the charter, the decision register, or architectural contracts require explicit owner direction. A valid approved change must record what changed, why, any superseded decision, and compatibility implications.
- A task request authorizes work only within its stated scope. Unless the owner explicitly asks for implementation, **do not begin implementation**.

## Essential non-negotiable project context

- **ProtoOS is a new OS**, defined by portable system contracts rather than by Linux, Windows, or any specific kernel implementation.
- **Rust-first, not Rust-only**: freely use C/C++ and limited assembly as technically warranted; retain the original source of useful external components when practical.
- **One human developer owns the machine**: no multi-user model, `sudo`, UAC, or admin role escalation. Do preserve **process memory isolation**, OS integrity, and confinement of untrusted software. Owner authority does not confer unrestricted access on every application.
- **No general Linux application compatibility or Linux userspace ABI.** Target selected Linux *driver source* through driver-specific adapters. Study Wine as a Windows-semantics reference and potential source-code donor; selectively adapt/reuse its useful components where justified, but **a full Wine port is not mandated**. Never build a general POSIX/Linux substrate just to make Wine work. Vulkan/Proton are possible later extensions.
- **Portable by design**: QEMU first; real Raspberry Pi 5 (ARM64, 4 GB) is a physical target. Modern x86-64 and retro 32-bit x86 are other targets or aspirations. Do not promise identical binary compatibility across CPU ISAs.
- **Power and memory efficiency are architectural goals**: load components only on demand, block idle work on events, minimise pointless CPU wakeups, retain real work, and use selectively assigned presence-aware Eco scheduling. Do **not** globally defer all app wakeups.
- **GUI is optional and modular**: one shared compositor/window foundation, interchangeable Windows-familiar shells; Windows 7 Aero is a preferred visual reference. The OS must also be able to run headlessly.
- **Core / auxiliary boundary (AD-008)**: core contracts cover I/O, storage, memory, and networking, with execution and isolation foundations; device-specific Wi-Fi, Ethernet, USB, Bluetooth, printer and driver support extends an auxiliary layer. This is **not** a decision to put every implementation inside the privileged kernel or to choose an IPC/driver process model. No core expansion without explicit owner approval.
- **Filesystem direction, not blanket implementation permission**: FAT32 for boot/early use and NTFS for potential longer-term storage; exact driver and on-disk-system choices remain subject to discussion.

## Development workflow (AD-005, AD-009)

- **Prototype Portfolio is the approved pre-kernel development strategy** (`docs/PROTOTYPE_PORTFOLIO.md`). Run independent, narrowly bounded prototypes on convenient existing hosts (Windows, WSL/Linux, QEMU) to discover requirements; do **not** grow one MVP into the OS.
- Each prototype asks one engineering question; stop when evidence is sufficient. Its output may be reusable code, reusable design, or knowledge only. Do not force prototypes to share an ABI/API or integrate them prematurely.
- **No ProtoOS kernel/bootable skeleton without a separate, explicit owner-approved architecture and implementation milestone.** Host-only experiments are valid and must not be represented as bare-metal or kernel evidence.
- **Explore → Decide → Design → Implement → Validate → Reassess.** Do not attempt to one-shot the entire architecture or roadmap.
- Contract-first at genuine module boundaries; avoid pointless interfaces for tiny internal details.
- Only after the owner separately authorises OS construction: once a bootable baseline exists, keep main bootable; integrate selected production components in small increments and test in QEMU.
- A module passing unit tests is not complete until its integration and affected contracts are verified.
- Prove risky assumptions (especially Wine hosting and reuse of Linux driver code) with narrow experiments early, once authorised.
- Measure RAM, wakeups, latency, and performance where relevant; do not claim efficiency without evidence.
- Optimise for a limited Codex token budget: **normally one active task**, at most two genuinely independent tasks. Avoid broad agent swarms and repeated full test runs where focused tests suffice.
- For two simultaneous tasks, use independent branches/worktrees, avoid conflicting files, and integrate deliberately.

## Mandatory completion report for every coding task

Report briefly:

1. What changed and why.
2. Applicable decision IDs and contracts, and whether they were respected.
3. Tests actually run and their results (do not imply unrun tests passed).
4. RAM/power/performance evidence where relevant.
5. New questions, compromises, or required owner approvals.
6. For OS integration work, whether the main QEMU boot path still works; for hosted prototypes, state **NOT APPLICABLE — no kernel/boot path is in scope**.

**Rule of interpretation:** If the task conflicts with these documents, flag the conflict. Never hide the conflict by making a 'reasonable' design choice on the owner's behalf.
