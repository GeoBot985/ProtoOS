# GUI-18 — R10/R11 Integration Assessment (G0)

**Assessed code baseline:** `fb64704cc8f7caae2404c9eb53cd7b524511c883`  
**Specification-first commit:** `e0d02678c588b142e2dd95d51792bd4abd70d04d`  
**Branch:** `codex/gui-18-protected-execution`

## Existing source findings

| Facility | Existing R11 source | GUI-18 need | Assessment |
|---|---|---|---|
| 32-bit CPL3 entry | `r11.rs::run_mapped` calls `r2::enter_r11`; `exceptions.rs` enters through the R2 compatibility descriptor | Same execution mode | Reuse the existing one-shot `iretq` transition. |
| Private page mappings | `r10.rs` creates a private four-level root and user leaf mappings from M-02 frame leases; R11 activates and verifies its CR3 | Image, data and stack private to the test | Reuse R10 mapping and R11 validation/cleanup. |
| OFFSET32 relocation | `r10/le32.rs::parse` accepts source flag `0x07` / target flag `0x10`, validates internal object+offset targets and bounds | A four-byte field straddling two initialized code pages | Existing parser recognizes a repeated adjacent-page representation and deduplicates equal source destinations; extend tests and ensure both serialized records remain evidenced. |
| selector16 fixup | Parser currently rejects source types other than OFFSET32 (`0x07`) | Internal selector relocation to object 2 | Add only the documented internal selector16 record form to this feature-local LE plan; represent its width and target distinctly so patching and overlap checks are type-aware. |
| Descriptor mapping | `exceptions.rs` installs user data selector `0x1b` from descriptor `USER_DATA = 0x00cf_f200_0000_ffff`; `r2_compat_descriptor_valid` checks the CPL3 data semantics | Use the selector relocation in an application instruction | Existing descriptor is present, DPL3 writable data, 32-bit, flat base 0, effective limit 4 GiB. The specimen will use a linear relocated pointer as the DS offset; it will not treat the descriptor as object-based. Verify the actual table entry, selector index/RPL/TI, decoded base/limit/access/flags, and that `base + offset` equals the relocated data VA. No GDT extension is needed. |
| Completion trap | R11 captures interrupt `0x84` from a verified CPL3 frame and returns to the kernel continuation | Deterministic result return | Reuse unchanged. |
| Page-fault isolation | R11 dispatches expected vector 14 faults and validates CR2/error code while private CR3 is active | Targeted invalid access controls | Reuse the R11 fault controller, adding only feature-local modes/evidence checks where needed. |
| Resource cleanup | `r10::cleanup_r11` clears user PTEs and invalidates TLB entries before restoring kernel CR3 and releasing image/stack leases; R11 compares memory counts | No leaked resources or changed supervisor sentinel | Reuse and extend the existing assertions for all GUI-18 outcomes. |

## Parser/reference differences

The Rust `r10/le32.rs` parser is fixed-capacity (2 objects, 8 pages, 16 fixup rows, 32 KiB per object) and currently models each fixup as a four-byte internal object+offset relocation. It accepts only the OFFSET32 flags `source=0x07`, `target=0x10`; its overlap logic coalesces an adjacent-page repeated OFFSET32 source when both rows resolve to the same destination and target. It has no representation for a two-byte selector fixup or target flags `0x00`.

The GUI-17 Python reference additionally supports the internal `selector16` form (source type `0x02`, two-byte source, target flags `0x00`, internal target object with no target offset) and verifies exact page-pair semantics before writing. It remains host-side reference tooling only. The kernel implementation will not import or invoke Python.

## Smallest authorized extension and bounds

Extend the R10 feature-local fixup model to distinguish OFFSET32 and selector16 widths and target forms, preserve strict all-record validation, and apply only preflighted patches. Keep the existing R11 transition, page tables, frame leases, fault traps, stack guards, and rollback controller. Add one self-authored two-object fixture with two initialized code pages, a boundary OFFSET32 pair and one selector16 relocation. Add GUI-18-only execution/evidence mode selection and negative controls; retain an unchanged R11 positive regression.

The specimen will map the data object in the established private user address window. Its selector relocation will supply the existing flat user data selector `0x1b`; its cross-page OFFSET32 value is a linear VA, so the verified descriptor's base-zero DS effective address reaches the relocated object. The page tables, rather than an object-specific segment descriptor, continue to provide memory isolation. This is a bounded experiment, not an LE selector allocator or permanent executable ABI.

**Disposition:** G0 **PASS**. The existing R11 path can be narrowly reused without global memory, descriptor, scheduling, or execution-contract changes. AD-003, AD-005/AD-009, AD-010 and AD-011 apply; no permanent architecture or compatibility claim changes. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain unresolved as applicable.
