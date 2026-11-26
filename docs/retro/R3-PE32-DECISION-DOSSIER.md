# ProtoOS Retro R3 — Decision and Scope Dossier

## Authority

R3 is an owner-authorized bounded experiment based on `goal/retro-r2-compat32` at `20e3666cddec306bdb5e61a97ec37ed7838d39a8`. The implementation is isolated to `codex/retro-r3-pe32-implementation`; the separate CI scaffold branch/worktree `codex/retro-r3-pe32` is preserved. `main` is not a target and is not modified by this work.

The R3 assignment permits demonstrating an independently built PE32/I386 specimen executing directly on the emulated x86 processor at CPL3 compatibility mode, using temporary feature-gated mechanisms. It does not approve a permanent PE/Win32 loader or ABI, Windows API services, DLL loading, relocations, R4, or changes to unresolved architecture policy.

## Applicable governance

The implementation follows the Founding Charter and existing decisions, especially AD-003, AD-005, AD-007, AD-009–AD-011 and AD-014–AD-020. AD-005's evidence-driven prototype strategy and AD-011's source-attributed verification safeguards apply. AD-008's core/auxiliary boundary is not reinterpreted as a placement choice. OQ-3, OQ-4, OQ-6, OQ-23, OQ-25–OQ-27 and OQ-30 remain open as applicable. No new permanent contract or architectural decision is recorded.

## Bounded technical choices

- The parser is independent, fixed-capacity, `no_std`, and rejects unsupported runtime features rather than emulating or resolving them.
- The specimen is compiled separately using the pinned Clang/LLD PE32 toolchain, inspected independently, and delivered using the existing bounded `fw_cfg` transport.
- A private R3 page-table root reuses existing M-02 frame leases and the tested R2 compatibility transition. R2's own test mappings and M-04 ELF64 mapping contract remain separate.
- The temporary `int 0x84` completion convention is private to the experiment; it is not a system call or Windows API.
- The mapped image is bounded below 4 GiB, enforces RO/NX headers, RX text, RW/NX data and stack, and an unmapped stack guard. Import, TLS, relocation, and malformed permission layouts are rejected.
- All partial acquisitions/mappings must roll back to baseline ownership counts and leave no user PTEs.

## Gate record

| Gate | Requirement | Evidence/status |
|---|---|---|
| G0 | Exact base, clean isolated worktree, R2 baseline and bounded design | **PASS** before kernel implementation; see [G0 design note](R3-PE32-G0-DESIGN.md) and R2 baseline run 45765331491. |
| G1 | Parser, negative tests, independently compiled/inspected specimen | **PASS** in run 45774875484: 8 host tests, no-std target check and independent LLVM PE32 inspection. |
| G2 | PE-derived delivery, mapping, zero-fill and permissions | **PASS** in run 45774875484 across all nine modes; mapped entry/trap byte checks and permission/guard validators passed. |
| G3 | Direct CPL3 compatibility-mode execution and controlled return | **PASS** in run 45774875484: positive specimen completed three cold boots with verified CS/CPL/EIP/ESP, result and cleanup. |
| G4 | Supervisor faults, wrong result, malformed/unsupported rejection, rollback | **PASS** in run 45774875484: eight selected failure/recovery modes × three cold boots, including malformed W+X PE, valid unsupported import, both supervisor faults and all three rollback injections. |
| G5 | R2 and affected M-01–M-04/S-01 regressions, artifacts and final CI | **PASS** across R3 run 45774875484 (six unchanged R2 modes, 18 boots) and regression run 45773626148 at ancestor SHA `8c1a699798328650437cb3d0e8674c10a8f6d17d` (S-01 G0/FAT plus M-01–M-04). Final PR-head hosted checks remain the merge gate; no merge is authorized here. |

## Owner review boundary

This dossier records only the authorized experiment and its evidence. A passing R3 experiment cannot establish a general PE32 loader, native application ABI, permanent process model, Windows semantics, service placement or broad hardware/ISA portability. Any of those require separate owner review and authorization. No merge is authorized by this dossier.
