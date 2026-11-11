# ProtoOS Retro R2 — Decision Dossier

**Purpose:** Independent interpretation of the bounded R2 experiment. This is not an architecture decision or authorization for follow-on implementation.

## What R2 establishes

On the tested x86-64 QEMU TCG configuration, the kernel remained in IA-32e long mode and entered one user code segment configured for 32-bit compatibility mode. The CPU executed the fixture's 32-bit instructions directly at CPL3. A private software trap returned control to a 64-bit CPL0 handler; expected page faults from unauthorized reads/writes were captured with selector, error-code and CR2 evidence. The implementation then restored kernel execution and passed its existing 64-bit CPL3 checks. Invalid selector/entry inputs and an incorrect result were rejected, and repeated cold boots passed.

This provides concrete evidence that the current experiment's x86-64 GDT, long-mode paging, IDT and return machinery can host this narrowly selected 32-bit instruction stream without instruction interpretation. The memory layout depends on a private page-table subtree and does not expose the low supervisor identity subtree.

## What R2 does not establish

- No 16-bit real mode, virtual-8086 mode, BIOS/DOS interrupt behavior, DOS process environment, .COM/.EXE loader or DOS extender.
- No Win16, Win32, NTVDM, PE32 loading, Wine, Linux ABI, virtualization or hardware virtualization.
- No permanent 32-bit code/data descriptor, syscall, exception ABI, task/process API, general loader, scheduler contract or compatibility service.
- No behavior on physical x86 hardware, ARM64, Raspberry Pi, or any ISA other than the emulated x86-64 target.
- No compatibility with arbitrary compiler output, runtime libraries, binaries, privilege transitions, segmentation assumptions or memory models.
- No performance, energy, power, usability or application-compatibility claim.

## Trade-offs visible in the experiment

Compatibility mode lets the processor directly execute many 32-bit protected-mode instructions while the kernel retains long mode. That avoids an instruction interpreter for this specimen, but requires careful descriptor semantics, representable sub-4-GiB mappings, validated 32-bit entry/stack state, and traps that return to a controlled 64-bit continuation. The private test path adds static page-table and page storage and temporary exception setup; it is not evidence that a reusable process model is desirable or complete.

The chosen single software completion vector and expected page-fault recovery are harness mechanisms. Promoting them to a general entry/exception interface would affect architecture, security and compatibility contracts and therefore needs separate analysis and owner approval.

## Questions that remain owner-level or explicitly open

R2 does not settle the open questions referenced by its goal: OQ-3, OQ-7, OQ-9, OQ-23, OQ-25–OQ-27 and OQ-30. In particular, it does not decide whether ProtoOS should ship any legacy 32-bit execution facility, what application formats or runtime semantics would be supported, how that facility would be isolated/loaded, or whether any permanent compatibility interface belongs in core or an auxiliary service. Existing AD-003, AD-005, AD-007, AD-009–AD-011 and AD-014–AD-020 remain unchanged.

## Recommendation

Use the source and captured evidence for independent technical review. Keep R2 on its isolated goal branch. Do not merge it into production `main` or authorize DOS, Windows, PE32, service, ABI or broader compatibility work on the basis of this result. A follow-on goal needs a distinct owner decision that identifies the next question and bounded acceptance test.
