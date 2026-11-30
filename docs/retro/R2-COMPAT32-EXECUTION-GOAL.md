# ProtoOS Retro — R2 32-bit CPL3 Compatibility-Mode Execution Proof

**Status:** OWNER-AUTHORIZED GOAL — NOT IMPLEMENTED / NOT INTEGRATED  
**Date:** 2026-11-11  
**Authority:** Owner's explicit "okay let's continue" following independent acceptance of Retro R0/R1 and recommendation for this bounded R2 proof.  
**Goal-source branch:** `goal/retro-r2-compat32`, based on reviewed R0/R1 commit `28602555a6d69ac374dd2b93a74744e26609cfd3`.  
**Production reference:** `main` at `eee34b766e0f0015785f7e4ef7221185b6cafc5a` (integrated M-01–M-04 and S-01); never silently merge to `main`.

## 1. Purpose and research question

**Can ProtoOS, while retaining its x86-64 long-mode kernel and existing supervisor protections, safely enter, execute and return from one genuine 32-bit protected-mode CPL3 user specimen in IA-32e compatibility mode, without interpreting or translating the CPU instructions?**

A passing R2 proves only this tightly bounded CPU execution and isolation path in pinned QEMU, not any part of DOS or Windows application compatibility. R1 explicitly distinguished long-mode 32-bit compatibility from 16-bit real mode and virtual-8086 mode. The latter are not provided by selecting a GDT descriptor.

## 2. Governance and baseline checks

Read `AGENTS.md`, `docs/FOUNDING_CHARTER.md`, `docs/ARCHITECTURE_DECISIONS.md`, `docs/OPEN_QUESTIONS.md`, `docs/DEVELOPMENT_PLAN.md`, `docs/INDEPENDENT_REVIEW.md`, `docs/retro/RETRO-KICKOFF.md`, `docs/retro/R0-ENVIRONMENT-REPORT.md`, `docs/retro/R1-CPU-EXECUTION-FEASIBILITY.md`, `docs/retro/OWNER-DECISION-DOSSIER.md`, and the integrated M-01–M-04 and S-01 reports.

Relevant: AD-003 process containment; AD-005/AD-009 research governance; AD-007 platform portability; AD-010/AD-011 resource and evidence rules; AD-014/AD-015 small-core/authority policy; AD-016–AD-020 bounded foundation milestones. OQ-3, OQ-7, OQ-9, OQ-23, OQ-25–OQ-27 and OQ-30 remain open. R2 is a disposable experimental exception within the existing x86-64 QEMU test kernel; it neither selects a permanent Retro architecture nor alters architectural decisions.

The developer's local Retro worktree is typically `C:\Users\Geo\Documents\Codex\ProtoOS.worktrees\retro`. Inspect its actual Git status first. Fetch this goal branch and make an **isolated implementation branch/worktree from its exact SHA** (for example `work/retro-r2-compat32`); do not overwrite uncommitted work or modify the main checkout. Pin the branch base and every evidence run to full SHAs. Keep build images/caches under a separate Linux-local path (for example `~/.cache/protoos-retro/r2`), not Git.

## 3. Technical constraints

1. **Keep the kernel 64-bit and privileged.** Implement an experiment-only user compatibility descriptor with code `L=0, D=1` and ring 3, together with a suitable ring-3 data/stack descriptor and a carefully validated entry/return frame. Continue using long-mode CR3 paging and supervisor IDT/TSS. Never run an untrusted specimen at CPL0.
2. **Real 32-bit instructions:** Assemble or compile one minimal independently built x86 32-bit specimen (e.g. pinned NASM `BITS 32` flat binary). Do not introduce a PE32 loader, ELF32 ABI or DOS runtime. Store the specimen bytes and SHA-256 as part of reproducible test evidence or source fixture. Verify its instruction encoding/expected result independently of the guest.
3. **Isolation:** Place 32-bit user code, data, stack and a guard/unmapped target in bounded pages below 4 GiB; use separate user/supervisor mappings, no general allocator expansion and no access to kernel or another task's memory. **Do not mark the existing low-address supervisor identity mapping user-accessible.** The current kernel uses supervisor-only identity mappings in the low 256 MiB; a compatibility user mapping below 4 GiB must use separate, narrowly controlled page-table subtrees/entries in the user root and prove that the supervisor identity and physical-offset aliases remain inaccessible from CPL3. Ensure normal user stack/data are not unexpectedly executable, and enforce checked page-table flags.
4. **Entry and return:** Prove entry actually uses the compatibility-code selector with CPL3 and 32-bit effective instruction/address behavior; prove controlled trap/exception transition to a 64-bit privileged handler, result capture and clean continuation in the long-mode kernel. Capture selector, CS privilege, expected result, fault provenance, post-return CPU state and integrity sentinels; do not equate a printed PASS marker with evidence without inspecting the mechanism.
5. **Bounded test mechanism:** A dedicated compile-time R2 test mode, local exception/trap handlers and private result convention are permitted only in the experiment. Preserve existing 64-bit M-01–M-04 test entry/return conventions unchanged where possible. Do not create or endorse a permanent syscall, application ABI, execution service or loader contract.
6. **Stop on architectural expansion:** If safe entry/return requires a general rewrite of GDT/IDT, traps, CR3 switching, scheduler, frame allocator, kernel ABI or memory layout, stop and present alternatives with source-supported reasoning before proceeding.

Do not assume nested virtualization/AMD SVM is available inside WSL2; R2 does **not** need VMX/SVM. Use pinned QEMU 8.2.2 TCG on `pc-i440fx-8.2`, `qemu64`, one vCPU, 256 MiB and no network.

## 4. Work gates

### G0 — Establish exact experiment baseline

- Inspect and trace the existing 64-bit GDT entries in `kernel/core/src/arch/x86_64/exceptions.rs`, user context layout, exception/return paths, M-04 bounded loader and QEMU validators.
- Record the full source SHA, build/toolchain versions, existing M-01 baseline success and specific code paths to be temporarily adapted.
- Produce a short mode-entry design note explaining selector privilege, address widths, trap/return stack frames, user stack and memory isolation. Describe cleanup for each failure path.
- If CPU-architectural assumptions are uncertain, verify against the AMD64 architecture manual and a narrow hosted/assembled probe before privileged guest changes.

### G1 — Positive native 32-bit execution

- Build a deterministic 32-bit specimen performing several arithmetic/memory operations in bounded CPL3 memory, then invoke one strictly private test trap to return a 32-bit result. No BIOS, DOS or Win32 calls.
- Enter via a validated 32-bit compatibility code descriptor, then trap to an existing/temporary dedicated 64-bit handler and resume 64-bit supervisor execution.
- Verify result, ring level/CS, descriptor mode, data/stack accesses, CPU state restoration and kernel/sibling-task integrity.
- Retain at least **three independent cold QEMU boots** of this positive mode with strict unique/ordered success markers, raw serial, QEMU exit code, full command line, source SHA and fixture hash.

### G2 — Isolation and failure probes

In separate bounded test modes, validate at least:

- **Unauthorized user access:** A 32-bit CPL3 specimen attempts a read and a write to an unmapped, supervisor-only or other-task page. Prove actual CPL3 page-fault provenance, CR2, error bits, no memory corruption and recovery/continued kernel operation.
- **Invalid mode-entry inputs:** A deliberately invalid compatibility selector, entry point or stack frame must be rejected safely either before execution by explicit checked validation, or through a verified recoverable #GP; do not accept an uncontrolled triple fault as a success.
- **Incorrect completion value:** A specimen producing the wrong result must fail validation. Include at least one host-side evidence-validator negative control that rejects forged, missing, duplicate or out-of-order markers.
- **Preservation of the 64-bit path:** Demonstrate the original 64-bit test context remains unaffected and state is restored after successful and rejected 32-bit execution.

Use **three independent cold boots per essential positive and negative guest mode**; not every synthetic validator-control mutation needs a boot. Keep each QEMU run finite and record actual outcomes rather than altering assertions to force success.

### G3 — Regression and evidence

- Run host syntax/unit tests on all new test harness/validators, including their negative controls.
- Rerun existing **unchanged** M-01, M-02, M-03 and M-04 regressions on the final implementation SHA. If core page-table/exception mechanisms change, rerun the affected S-01 G0/FAT cases as well; S-01 is integrated on the production baseline and must not be silently weakened.
- Run the exact tested QEMU setup in a hosted CI workflow where feasible; upload actual source-linked serial logs, machine-readable outcomes, fixtures and command outputs. A documentation-integrity pass alone does not establish runtime execution.
- Record compiler/assembler versions and hashes, source/target mode evidence, and static code/data footprint changes. Do **not** make comparative performance or power claims without measuring them.
- Report intermittent startup/order failures even if subsequent retries pass; preserve failed artifacts and unchanged validators.

## 5. Outputs

Commit and push the experiment to its own branch. Prepare:

- `docs/retro/R2-COMPAT32-EXECUTION-REPORT.md`: goals, implementation boundaries, exact source SHAs, selectors/mode setup, CPL3 proof, QEMU outcomes, integrity/fault checks, known restrictions and next recommendation.
- `docs/retro/R2-COMPAT32-DECISION-DOSSIER.md`: what the CPU experiment establishes, what it does **not** establish for DOS/Win95, trade-offs and separately needed architectural decisions.
- Small experiment-only assembly/test fixture and x86-64 adapter code, source-linked QEMU validator, negative controls and evidence/CI definition as necessary.
- Strict, versioned evidence JSON and retained raw serial/QEMU stderr and exit codes for every counted cold boot.
- Clear status: **PASS**, **FAIL** or **NOT TESTED** for each gate. Unknowns must remain unknown.

Make a review PR with **base `goal/retro-r2-compat32`** and head your isolated R2 implementation branch; do not open it against production `main` or implicitly merge the R0/R1 history into the older Retro kickoff branch. Request independent technical inspection. Do not merge automatically.

## 6. Explicit exclusions

No real-mode/virtual-8086 DOS execution; no .COM, .EXE, Win16, PE32 or DOS extender loader; no DOS/BIOS interrupts; no Win32, Wine, NTVDM, VMM or interpreter; no hardware virtualization; no USB/PS2, graphics, DirectDraw, VGA, audio or GPU support; no persistent/writable FAT or S-02; no new general heap, user process API, syscall ABI, IPC, scheduler contract, permanent protected-mode service or architectural approval; no Hyper-V machine creation or Windows feature changes in this assignment.

The eventual product may be able to run selected legacy programs, but **R2 passing does not authorize or prove this**.

## 7. Acceptance decision

A positive R2 result requires:

1. Measured genuine 32-bit CPL3 compatibility-mode instructions running while the kernel remains in x86-64 long mode.
2. Correct private trap/result/return to 64-bit supervisor execution and preserved CPU/kernel/sibling-task state.
3. Unauthorized memory access and malformed entry paths rejected with captured fault/rejection evidence.
4. Three independent successful cold boots per required mode with strict validator negative controls.
5. Unchanged and passing relevant integrated kernel regressions on the final implementation SHA.
6. Evidence, code and a decision dossier pushed for **independent review**.
7. No permanent compatibility architecture chosen and no unapproved work introduced.

Owner integration and any next implementation milestone require separate decisions. This goal authorizes R2 research **only**.
