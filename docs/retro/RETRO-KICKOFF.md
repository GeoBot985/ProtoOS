# ProtoOS Retro — Experimental Track

**Status:** R0 QEMU environment and three-boot baseline complete; optional Hyper-V qualification is blocked by current Windows management permissions. R1 CPU execution feasibility review complete. No Retro execution architecture is selected, no compatibility implementation is authorized by this work, and no Retro milestone is accepted. See [R0 report](R0-ENVIRONMENT-REPORT.md), [R1 report](R1-CPU-EXECUTION-FEASIBILITY.md), and [owner decision dossier](OWNER-DECISION-DOSSIER.md).
**Start:** 2026-11-11  
**Base:** ProtoOS integrated `main` at `eee34b766e0f0015785f7e4ef7221185b6cafc5a` (including M-01–M-04 and S-01).  
**Git branch:** `experiment/retro-native-execution`.  
**Governance:** The parent `AGENTS.md`, `docs/FOUNDING_CHARTER.md`, `docs/ARCHITECTURE_DECISIONS.md`, `docs/DEVELOPMENT_PLAN.md`, `docs/OPEN_QUESTIONS.md` and `docs/INDEPENDENT_REVIEW.md` remain authoritative. This document is **NOT** an Architecture Decision, approval for a kernel change, a permanent fork, or permission to merge to `main`.

## Intent

Research a specialized Retro compatibility environment built on the **existing original x86-64 ProtoOS kernel**. The target is unmodified 16-bit DOS software and 32-bit Windows 95-era programs, especially games, using efficient execution and modern host display/audio hardware. Preserve the ability to add modern scaling, post-process shaders, optional texture replacement and GPU acceleration at a later stage. Retro is a **compatibility environment**, not an alternative DOS kernel, an embedded DOS VM by default, or permission to port a Linux userspace.

Retain the common foundation: boot, memory ownership/isolation, M-03 execution evidence, M-04 ELF64 loading, and S-01 FAT16/FAT32 read-only parsing. The current components are deliberately bounded experiments and do **not** yet supply general process/ABI, graphics, keyboard, DOS interrupt, legacy CPU-mode or persistent storage services.

## Key feasibility fact

x86-64 IA-32e compatibility mode supports legacy 16-bit *protected-mode* and 32-bit user code with relevant segment descriptors, but does not support Virtual 8086 mode. Ordinary DOS real-mode programs expect real-mode segmentation, interrupts and access to historical devices. Native mode transitions, hardware virtualization for DOS execution, or instruction interpretation/dynamic translation are research alternatives. **Do not imply that a 64-bit CPL3 DOS .COM program can execute unchanged solely by selecting a compatibility-mode code segment.** Hardware virtualization inside the ProtoOS guest may require nested virtualization from its development hypervisor and is **not** preapproved.

External QEMU/Hyper-V virtualization is for testing ProtoOS's kernel; it is not automatically the strategy for DOS program execution *within* ProtoOS. The previously completed P-01 Unicorn DOS-host prototype is separate experimental knowledge, not the selected production mechanism.

## Proposed research gates — no architecture approval

- **R-RETRO-01 — CPU execution feasibility:** identify reproducible real-mode DOS and 16/32-bit protected-mode specimens. Determine precise CPU modes, privilege traps, address-space needs and feasibility of execution from the current 64-bit kernel. Compare mechanisms with implementation complexity, correctness, performance, nested-hypervisor assumptions and confinement. Produce a decision dossier. Stop before embedding a mode switcher, VMM, emulator or permanent ABI in the integrated kernel.
- **R-RETRO-02 — Display and input feasibility:** propose a simple common pixel-surface/software-renderer/text/keyboard event model that can evolve into a framebuffer, DirectDraw-style surface translation and modern GPU backend without requiring real CGA/VGA register emulation for all workloads. Analyze legacy register/port access expectations explicitly.
- **R-RETRO-03 — Compatibility boundaries:** inventory DOS file/console/program-loader/interrupt services, DOS extenders and Win95-era PE32/Win32 dependencies. Separate essential application-visible semantics from the historical kernel, BIOS and hardware environment. Do not promise broad Win95 game compatibility from a single executable specimen.
- **R-RETRO-04 — VM and portability check:** reproduce current native boot and serial evidence in QEMU, then try a **separate** Hyper-V Generation 1 BIOS guest. Record differences in available hardware, display and debug-exit rather than weakening QEMU acceptance.
- **Decision gate:** owner reviews evidence and chooses the smallest Retro milestone. Only a new owner-approved AD (when needed) and separately issued implementation goal authorize a production integration. The branch must not silently develop a second OS.

## Proposed historical-capability ladder (not committed milestones)

1. BIOS/QEMU boot and basic text/keyboard I/O; simple DOS-like command interface.
2. DOS-style files on shared read-only FAT, then independently authorized storage writes as appropriate; DOS interrupt/service adapter and bounded .COM specimen.
3. Legacy-compatible software graphics (CGA-like/EGA-like/VGA-like logical surfaces) through reusable framebuffer/software rendering.
4. DOS extenders and selected 16/32-bit protected-mode program execution and required device I/O.
5. Selected Win95-era Win32/PE32, GDI/DirectDraw and audio semantics. Direct3D compatibility is a separate feasibility question.
6. GPU-driven scaling/compositing and optional AI/texture enhancement without replacing the software-renderer fallback.

## First repeatable environment

Primary: same pinned Ubuntu 24.04/WSL2 + Rust nightly-2026-11-08 + QEMU 8.2.2 `pc-i440fx-8.2`, `qemu64`, one vCPU, 256 MiB, serial logs and `isa-debug-exit`. No new OS image or DOS guest is needed. **Run the unmodified M-01 baseline at this branch SHA and retain the validation result before experimenting.**

Secondary: Windows Hyper-V **Generation 1** (legacy BIOS/IDE), isolated and network-disconnected initially. This is an optional boot compatibility experiment only. To test the existing BIOS raw disk, first validate a raw-to-VHD conversion using QEMU's `qemu-img` `vpc` output and then attach the VHD as an IDE boot disk. Do not assume small boot-image geometry or the QEMU `isa-debug-exit` port behaves the same on Hyper-V. Gen2 UEFI is not a drop-in replacement for the current boot image.

See [LOCAL-VIRTUALIZATION.md](LOCAL-VIRTUALIZATION.md).

## Repo and evidence discipline

- Keep `main` authoritative; do not create a new permanent Retro repository, separate kernel codebase, or Retro product branch until evidence and owner decision justify it.
- Work on `experiment/retro-native-execution` or additional narrow experimental worktrees; never merge exploratory code without review.
- Do not change the founding charter or approved ADs, silently authorize S-02, or claim original software licenses are irrelevant merely because the project is personal/noncommercial.
- Record exact source SHA, VM and toolchain configuration, test inputs, raw serial/VM logs, unexpected errors, negative probes and documented uncertainty. No claim of native Retro execution before executing a true guest specimen through ProtoOS.
