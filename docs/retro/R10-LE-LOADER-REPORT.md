# ProtoOS Retro R10 — Bounded LE Loader and Isolated Image Mapping

**Status:** IN PROGRESS — implementation and validation evidence will be recorded against the final source revision.
**Base:** `a7aa73065fa6a421f7ab85ccdf7c7e9fe7cac78a`
**Branch:** `codex/retro-r10-le-loader`

## G0 — Architecture and implementation plan

This is a feature-gated Retro experiment, separate from M-04 and AD-019. Applicable governance includes AD-003 (isolation), AD-005/AD-009 (bounded prototypes and evidence), AD-006 (no Linux application ABI), AD-008 (core/auxiliary boundary only), AD-011 (evidence), AD-014/AD-015 (placement remains open), and OQ-3/OQ-4/OQ-6/OQ-23/OQ-30. No decision register or permanent interface is changed.

**Existing components:** R8 establishes a private page-table root and low 32-bit user mappings; M-02 provides bounded frame leases, ownership, mapping accounting, zeroing and checked physical writes; R2 supplies the existing compatibility execution history, but R10 will not enter application code. E11/E12 provide verified field/link/page/fixup semantics to reproduce safely. QEMU/fw_cfg provides a bounded test-image input without filesystem integration.

**Important limit:** M-04's fixed task window begins above 4 GiB and its ELF64 loader is not a 32-bit address-space API. R10 therefore uses a small, feature-local low-address page-table root over leased M-02 frames. It does not generalize the two fixed M-01 contexts, create a process model, or modify their contracts. Kernel access to backing bytes uses M-02's existing supervisor physical-memory view; final user PTEs are checked before image acceptance.

**Plan:** (1) correct E15 attribution and narrow existing evidence attributes; (2) implement a no-std, fixed-capacity LE subset parser/planner with host mutation tests; (3) generate an independent, non-proprietary specimen; (4) allocate/map/copy/relocate/check permissions in a temporary private low-32-bit root; (5) test accepted and rejected inputs under QEMU, never jumping to the entry; (6) run focused and affected existing regressions. A substantial architectural change is not required for this bounded test. No DOS services, OFFSET16, imports, or application execution are included.

## G1 — E15 documentation and evidence attributes

Corrected the H2/E12 attribution. `.gitattributes` now scopes byte-preserving behavior to the existing committed evidence bundles instead of every present and future `docs/retro/evidence/**` path. The E15 diagnostic patch retains its existing file-specific whitespace attributes. The G1 check will verify all existing SHA256 manifests remain valid after the change.

## Verification log

Results are pending implementation. No PASS is asserted in this initial plan.
