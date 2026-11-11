# ProtoOS Retro — Owner Decision Dossier

**Purpose:** Identify decisions that remain open after the bounded R0/R1 investigation. Nothing below records or implies an approved architecture decision.

## Evidence-based recommendation

The lowest-cost next experiment is a separate, isolated, owner-issued test of a CPL3 32-bit compatibility-mode task under the existing x86-64 long-mode kernel. It tests the most plausible direct-execution path without claiming DOS support. It requires temporary privileged kernel changes and therefore needs its own implementation authorization. Acceptance should retain the existing M-01–M-04 validators unchanged.

Use the already completed P-01 Unicorn prototype as the DOS `.COM` interpretation reference. Only after a genuine compatibility-mode result should the owner decide whether to test protected-mode DOS/Win95 specimens further or pursue a distinct real-mode mechanism.

## Choices still belonging to the owner

1. **First Retro application target:** 32-bit protected-mode specimen, 16-bit protected-mode specimen, or a DOS `.COM` program with an explicitly mediated execution environment. These are materially different objectives.
2. **CPU strategy:** direct compatibility mode, controlled mode switching, hardware virtualization, instruction interpretation/translation, or a staged combination. R1 does not select one.
3. **Scope of guest environment:** which DOS calls, BIOS services, display, input, audio, timing and storage behaviors are required for the first useful application. Broad DOS/Win95 compatibility is not evidenced.
4. **Permanent contracts:** whether any future loader, CPU-context, exception, DOS-service, virtual-device or compatibility ABI becomes permanent. No such interface is authorized by this investigation.
5. **Development hardware dependency:** whether future virtualization experiments may require nested AMD SVM in WSL2, another QEMU/KVM host, or later physical AMD hardware. Current WSL2 did not demonstrate nested SVM.

## Proposed next milestone boundary

If authorized, the next implementation goal should be limited to a disposable QEMU proof of 32-bit CPL3 compatibility-mode entry, isolated memory access, one deterministic trap/return and clean long-mode continuation. It should contain no DOS dispatcher, BIOS emulation, VMM, emulator, permanent API, PE32 loader or graphics/device support. A separate owner decision is required before expanding to those areas or selecting a permanent execution mechanism.

The exact test sketch and what it leaves unproven are in [R1 CPU Execution Feasibility](R1-CPU-EXECUTION-FEASIBILITY.md#recommendation-smallest-discriminating-next-experiment). Hyper-V access is a separate environment issue documented in [R0](R0-ENVIRONMENT-REPORT.md#hyper-v-checks-and-vhd).
