# GUI-22A — Native Memory and Descriptor Infrastructure Feasibility

**Branch:** `codex/gui-22-dpmi-memory-descriptors`  
**Base:** `33943a24fb5149c94a7e13838b7a95f9555cf99a`  
**Specification commit:** `e94c1b611065c2ba793b0dce727847e9d68e1b81`  
**Investigation source:** `e94c1b611065c2ba793b0dce727847e9d68e1b81`

## Result

GUI-22A is **PARTIAL**. Source inspection establishes that the current pieces are bounded experiments, not a reusable dynamic task memory/descriptor subsystem. No feasibility experiment was run and no production kernel code was changed. GUI-22B should not start until the owner approves the architectural choices listed below.

## Current infrastructure

- `kernel/core/src/frames.rs`: `FrameAllocator::{acquire,release}` uses page-sized `Lease` records with owner, generation and mapped-state validation. It is a bounded physical-frame allocator, not a virtual-address allocator.
- `kernel/core/src/arch/x86_64/memory.rs`: wraps that allocator and exposes counts/map-state operations. It has no task virtual-region allocator or dynamic page-table allocator.
- `kernel/core/src/arch/x86_64/r10.rs`: owns fixed R11 image page-table structures and maps image pages into the fixed task-A hierarchy. `cleanup_r11` clears leaves, executes `invlpg`, restores the kernel root, and releases frames.
- `kernel/core/src/arch/x86_64/contexts.rs`: separate statically allocated page tables for two fixed M-02 contexts. Its checked map/unmap path validates a lease and invalidates the local translation. This is not a per-task general page-table hierarchy.
- `kernel/core/src/arch/x86_64/r11.rs`: one fixed DOS execution slot, private CR3, fixed code/data/stack layout, and a terminal cleanup path. GUI-21 services validate user pointers by inspecting this fixed layout. There is no general task object or concurrent DOS-task scheduler in this path.
- `kernel/core/src/arch/x86_64/exceptions.rs`: `GDT` is `[u64; 8]`; the R2/R11 transition loads the fixed compatibility selector. `install_r2_vectors(true)` installs only the GUI-21 DPL3 INT 21h gate. No LDT system descriptor, `LLDT` lifecycle, or per-task selector state exists.

These fixed mappings and selectors are implementation limits of M-02/M-04 and retro experiments, not a documented permanent memory architecture. Relevant source contracts remain narrow under AD-017/018/019.

## Memory alternatives

| Design | Assessment |
|---|---|
| A. Preallocated task arena | Reserving VA alone is not allocation; permanently mapping frames wastes memory and fails on-demand/release semantics. An arena that maps/unmaps frames is effectively B. Low immediate page-table cost, but needs allocator metadata and rollback. |
| B. Dynamic page-backed task allocations | Recommended bounded foundation: reserve a disjoint task VA window; allocate zeroed frames on demand; map user/RW/NX; record owner, handle, range, leases and lifecycle; clear PTEs, invalidate TLB, then release frames on free/exit. Reuse the existing frame allocator. Requires page-table allocation/ownership and transactional map/unmap extensions. |
| C. General VMM | More reusable but requires region trees, general address spaces, sharing, demand paging and likely cross-architecture contracts. Too broad for GUI-22; defer. |

B has moderate implementation and regression cost, bounded memory overhead, and supports native applications better than permanently backed arenas. Portable policy should express owned regions, permissions and lifecycle; page tables/TLB remain x86-64 implementation details. ARM64 needs a separate mapping backend. Owner approval is required because OQ-6 explicitly leaves general virtual memory and page-table allocation open.

## LDT alternatives and recommendation

The hardware path requires a GDT LDT system descriptor, an aligned per-task LDT table, `LLDT` before CPL3 entry, selector ownership metadata, and restoring/clearing LDTR before freeing the table. The current GDT has no spare documented LDT contract, and segment-register hidden caches survive descriptor-table edits. A shared global user descriptor table is rejected: selector guessing/reuse could cross task ownership.

Recommend per-task LDTs with a small fixed descriptor capacity, reserved null/system slots, user DPL=3 data descriptors only, and bases/limits constrained to that task's allocated user memory. Validate the effective byte range after granularity expansion. Do not allow code, call/task gates, ring-0 privilege, or ranges outside owned mappings. Before freeing a loaded selector, load safe flat selectors into DS/ES/FS/GS (and prove SS is not the selector), reload/invalidate the task's LDTR as appropriate, then clear the descriptor; never assume editing an LDT entry changes a hidden cache. CPU task switching is absent in the R11 path, so activation and teardown must be explicit around the one task transition. A future concurrent scheduler will need per-task LDTR state.

This adds x86-specific mechanisms and relies on the existing x86-64 compatibility mode. It must not be represented as portable segmentation. Descriptor ownership and task resource lifecycle remain portable policy concepts; encoding, GDT/LDT, selector caches and `LLDT` are architecture-owned.

## Proposed responsibilities (not API approval)

- Native memory policy: task ownership, allocation handles, bounds, zeroing, quotas, lifecycle and rollback.
- x86-64 address-space backend: reserve VA, allocate page-table pages, install/remove leaves, enforce U/RW/NX, invalidate TLB, walk/validate ranges.
- x86-64 descriptor backend: GDT/LDT descriptors, selector allocation, descriptor validation, LDTR activation and safe invalidation.
- DOS compatibility adapter: DPMI register decoding, error/flag mapping, DPMI handles/selectors and bounded profile/version response.
- Existing R11 task lifecycle: invoke cleanup on normal termination and all terminal faults; no DPMI resources survive task teardown.

Allocation is transactional: validate size/overflow/quota, reserve handle and VA, acquire/zero frames, prepare page tables, map, then publish success. On failure reverse completed steps. Free validates exact owned handle and complete allocation; unmap and invalidate before frame release. Exit performs the same cleanup in reverse dependency order. Descriptor update validates ownership and complete effective range before publication. A failed request leaves mappings, descriptors, ownership and counters unchanged.

## Feasibility experiments and gates

No experiment was executed in GUI-22A. Existing `contexts::unmap_application_page` evidence demonstrates a checked single-page map/unmap and local `invlpg`, but does not establish dynamic allocation during a live CPL3 R11 task or reusable page-table reclamation. Existing R11 evidence establishes fixed task mappings and protection, not LDT behavior. Therefore F01–F06 remain experimentally unverified; in particular F03–F05 require QEMU before production implementation.

| Gate | Result |
|---|---|
| A01 memory infrastructure understood | PASS by source inspection |
| A02 descriptor infrastructure understood | PASS by source inspection |
| A03 alternatives evaluated | PASS |
| A04 LDT designs evaluated | PASS |
| A05 portability boundary proposed | PASS |
| A06 protection invariants defined | PASS |
| A07 critical experiments | PARTIAL; F01–F06 not run; fixed-map evidence is insufficient |
| A08 implementation design produced | PASS, proposal only |
| A09 open decisions identified | PASS |
| A10 production kernel unchanged | PASS |

## Decisions requiring owner approval

- **OQ-6 / AD-017/019:** permit bounded dynamic page-table allocation and dynamic task VA regions beyond the fixed M-02/M-04 layouts. Alternatives and tradeoffs appear above. This is necessary for truthful DPMI 0501/0502; a bookkeeping-only implementation is unacceptable.
- **OQ-4 / AD-010/015/017/019:** approve temporary internal task-owned memory handles, quotas, stale/foreign rejection and deterministic teardown for GUI-22, without establishing a permanent public resource ABI.
- **OQ-23 / AD-003/019:** approve GUI-22-specific DOS-task isolation invariants and cross-task negative testing; existing fixed task-A/task-B evidence does not define reusable sandbox policy.
- **OQ-3 / AD-019:** keep the current private LE/DOS fixture convention experimental; no permanent ABI follows from INT 31h.
- **OQ-7 / AD-016–019:** experiments remain x86-64 QEMU only; no ARM64 or physical-hardware claim.

Approval of GUI-22 implementation scope does not settle these reusable architecture contracts. GUI-22B should first obtain explicit approval for the bounded B memory backend and per-task LDT design, then run F01–F06 in isolated experiments before production integration.

**Governance:** No workflow, main branch, or production kernel changes were made. GUI-22A is documentation-only and does not pass GUI-22 acceptance gates.
