# ProtoOS — Founding Charter and Design Philosophy

**Status:** Foundational project guidance; living document.  
**Recorded:** 2026-11-08  
**Owner:** Single human developer.  
**Important:** This document captures the vision. Approved architectural decisions are recorded precisely in `ARCHITECTURE_DECISIONS.md`; unsettled mechanisms remain in `OPEN_QUESTIONS.md`.

## 1. Purpose

ProtoOS is an original, portable, resource-conscious operating environment designed from first principles. It should eventually run directly on supported physical or virtual machines through replaceable platform implementations, and make practical use of existing software through **specific, deliberately chosen compatibility environments**.

The long-term application ambition is selected Windows software through a lean Windows-compatibility layer informed by Wine's accumulated engineering. We may reuse or adapt specific Wine components, but **are not committed to porting Wine wholesale**. Linux driver source is a possible source of hardware support; Linux application compatibility is **not** a product goal. A native OS interface remains available for software developed expressly for ProtoOS.

This is also a learning project: each architectural choice must be understood, evaluated, recorded, tested when possible, and reversible by deliberate owner decision.

## 2. Original design philosophies

### P-01 — Contracts define the system

The system's durable identity should be its agreed resource, execution, communication, protection, storage, and device contracts — not a particular CPU, platform-specific boot path, driver, GUI, or kernel implementation. **This is a direction of design**, not a claim that the contracts or kernel structure have already been selected.

### P-02 — Platform independence without pretending hardware is identical

Separate common policies/services from architecture- and board-dependent mechanisms. Build separately for different CPU architectures where necessary. Require the platform implementation to describe actual capabilities, limitations, wake sources, and timing guarantees. Avoid abstraction layers that conceal essential hardware distinctions.

### P-03 — Selective compatibility, not wholesale OS emulation

Reuse source and engineering knowledge where it is worthwhile. Study **Wine's Windows API implementations** as a reference and selective source-code donor, plus **selected Linux hardware-driver source** as potential hardware support. No wholesale Wine-port obligation exists; a Wine dependency must not force a general-purpose Linux/POSIX userspace or Linux binary ABI into ProtoOS. Vulkan/Proton may be explored later. Never claim x86 Windows applications run on ARM without additional instruction translation.

### P-04 — Developer sovereignty, application containment

One human developer is the sole owner with unrestricted management authority. No human account hierarchy, sudo, UAC, or elevation dialogues. This does **not** abolish CPU privilege modes, page protection, process isolation, or controlled access to critical system resources. Applications and hostile external content must not silently inherit owner-level access.

### P-05 — Lean by default, optional by demand

No mandatory background ecosystem merely for tradition or distribution convenience. Load and operate only components required by the running workload. Judge efficiency using **total system** memory and power, not kernel size alone. Do not sacrifice correctness, stability, or security for superficially small numbers.

### P-06 — Energy follows useful work

Power management is an OS-level concern coordinated with the scheduler, service management, and device/platform implementations. Observe user presence/activity, application work and deadlines, I/O, and learned idle baselines. Block truly event-waiting tasks until events; coalesce deferrable polling/timers only where safe. Keep useful background work running. Selective Eco mode is per suitable application, not a global slowdown. Hardware states are contingent on actual firmware/device support.

### P-07 — Familiar desktop, replaceable shell

Maintain one shared window/compositor foundation with interchangeable Windows-inspired shells. Windows 7 Aero is a preferred visual inspiration; other Windows-like looks may follow. A polished interface must not imply always-on rendering, wasteful memory copies, or a mandatory GUI. Headless execution remains supported. Use original or appropriately licensed visual assets; do not assume Windows artwork can be copied.

### P-08 — Rust-first, language-pragmatic

Prefer Rust for original systems code, `no_std` where appropriate. Use C/C++ for existing drivers and compatible libraries, assembly for unavoidable CPU/platform mechanisms, and other languages when their use is justified. Define language-neutral contracts at integration boundaries where practical.

### P-09 — Proposed supporting safeguard (not yet a detailed decision)

As a recommendation for later agreement, native resource contracts should make ownership, lifetimes, error handling, cancellation, shutdown, and recovery understandable. Foreign components may demand adaptation, but should not silently dictate the fundamental ProtoOS model. **Specific contract semantics remain OPEN.**

### P-10 — Evidence before complexity

Test assumptions through multiple independent, bounded prototypes before fixing the OS architecture. Do **not** build a bootable kernel merely to advance a prototype. After sufficient evidence and explicit owner approval to construct the OS, establish a minimal correct bootable baseline and integrate continuously. All resource/performance and portability claims require measurable evidence.

### P-11 — No grand upfront blueprint

The architecture and roadmap evolve through **Explore → Decide → Design → Implement → Validate → Reassess**, guided by a **Prototype Portfolio** (`PROTOTYPE_PORTFOLIO.md`): parallel or sequential investigations are independent and disposable; their output may be code, design, or knowledge. No shared API, kernel, or integration path should be imposed until the relevant evidence is sufficient. The owner approves architectural changes; Codex may investigate and recommend but may not self-authorise architecture.

### P-12 — Stable core contracts, expandable auxiliary capabilities

**Approved direction (AD-008):** ProtoOS's essential capabilities include input/output, storage, memory, and networking, with execution and process isolation as foundational mechanisms. Device-specific functions (Wi-Fi, Ethernet, USB, Bluetooth, printer support and selected imported Linux drivers) belong in an extensible auxiliary layer wherever sound. Grow hardware support by implementing or extending adapters against the core's contracts, not by reflexively enlarging the protected core. Core changes require a demonstrated fundamental need and explicit owner approval.

The "auxiliary ring" is a **logical architecture boundary**, not an assertion about x86 privilege levels or where every protocol runs. A capability being essential to the OS does not mean its implementation has to execute in privileged kernel space. Concrete process placement, interface semantics, DMA/interrupt mediation, and service-to-core communication remain open. Keep shared compatibility facilities targeted to selected hardware instead of recreating all Linux driver subsystems.

## 3. Intended environment and software outcomes

- **Virtual first:** QEMU for repeatable boot and system integration tests.
- **Real hardware:** Raspberry Pi 5, 4 GB RAM, ARM64, as the first identified physical target.
- **Additional architecture goals:** Modern x86-64 systems; an older 32-bit x86/Pentium-class configuration is a bonus target, not a constraint on modern variants.
- **Modern app goals:** Windows applications using Wine, web productivity and YouTube via a suitable modern browser, and Codex CLI through an eventual native port or an appropriate supported route. Success is not guaranteed merely by having Wine.
- **Future exploration:** Vulkan, Proton, and (if ARM needs to execute x86 Windows binaries) instruction translation.
- **Low-cost devices:** Low memory overhead and strong idle/suspend behaviour are meaningful goals for an 8 GB laptop and the Pi's 4 GB RAM; do not promise specific savings before hardware tests.

## 4. Explicit non-goals and exclusions

- General Linux application binary compatibility or a Linux userspace ABI.
- Reimplementing Linux or Windows as the operating system's underlying architecture.
- Multi-user login/account/role/ACL systems to separate human users.
- Mandatory administrator elevation prompts for the owner.
- An always-running GUI or always-on Wine runtime.
- A general POSIX/Linux compatibility substrate introduced solely to satisfy Wine or a third-party runtime.
- Unconditional universal support for every Linux driver, every Windows executable, and every processor architecture.
- Heavy, always-on local CPU translation/JIT as a prerequisite to boot.
- Perfect feature parity across Pentium-class hardware, Raspberry Pi, and modern PCs.

## 5. Source-of-truth and change process

1. Read this charter with `ARCHITECTURE_DECISIONS.md` and `OPEN_QUESTIONS.md` before work.
2. For any material change: explain the need, alternatives, effects on portability, power, security, compatibility, and tests.
3. Obtain explicit approval from the human owner before changing an approved decision.
4. Record the approved alteration and any supersession in the decision register; revise this charter only when the guiding philosophy itself changes.
5. Keep undecided matters labelled **OPEN**. Do not make them implicit decisions through code.
6. Do not treat the existing text as infallible: a deliberate owner-approved change is always possible.

## 6. Test of architectural fidelity

A proposed component belongs in ProtoOS only if we can state what contract it fulfills, why it must exist, what happens when absent, what resources it costs, how it behaves on supported machines, and what external software assumptions it introduces.

**Measure a functional system, not just a small kernel.**
