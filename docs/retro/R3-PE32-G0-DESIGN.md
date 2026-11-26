# R3 G0 — Baseline and Bounded Integration Design

**Status:** G0 passed; no kernel source changed for this gate.  
**Authorized base:** `goal/retro-r2-compat32` at `20e3666cddec306bdb5e61a97ec37ed7838d39a8`.  
**Implementation branch:** `codex/retro-r3-pe32-implementation`.

## Baseline evidence

The implementation worktree was created clean at the exact authorized base. The separately preserved CI-scaffold worktree remains on `codex/retro-r3-pe32` at `fb88e7d9dfdcf6c7f72020dcf5f328c6d236cfb7`; it was not reused or modified.

The unchanged hosted R2 workflow passed at this source revision: [GitHub Actions run 45765331491](https://github.com/GeoBot985/ProtoOS/actions/runs/45765331491), [raw artifact 15092245066](https://github.com/GeoBot985/ProtoOS/actions/runs/45765331491/artifacts/15092245066). The six modes (`r2-positive`, `r2-fault-read`, `r2-fault-write`, `r2-invalid-selector`, `r2-invalid-entry`, `r2-wrong-result`) each report three repetitions, the exact source SHA above, QEMU 8.2.2, NASM 2.16.01, and the pinned Rust nightly. All 18 records report `PASS`, QEMU exit 33, expected exit 33, and no timeout. No kernel source was changed before this baseline.

## Existing path and ownership trace

- `kernel/core/src/arch/x86_64/r2.rs::prepare` builds a private CR3 root, copies only the established supervisor root mappings, keeps the low identity subtree supervisor-only, and adds a user subtree at PDPT slot 1. Its current test leaves map code at `0x40001000`, data at `0x40003000`, and stack at `0x40005000`. `run` validates the selector, entry, stack and page permissions before transitioning, activates the private root, invokes `exceptions::enter_r2_compat32`, restores kernel CR3/IDT state, then checks continuation and sibling/supervisor sentinels.
- `kernel/core/src/arch/x86_64/exceptions.rs::enter_r2_compat32` is the one existing long-mode-to-compatibility-mode `iretq` path. The R2 descriptor uses selector `0x3b`; ring-3 data/stack use `0x1b`. The feature-local R2 handlers capture vector 132 completion or page fault 14 and return to the saved privileged continuation. R3 can reuse this transition and trap path with a bounded entry/result contract; no second transition mechanism or shared scheduler rewrite is needed.
- `kernel/core/src/arch/x86_64/memory.rs::acquire` obtains owner-tagged M-02 frame leases and zeros each frame through the supervisor physical-memory alias. `paging::copy_to_physical` performs bounded frame copies through that same alias; `memory::mark_mapped`/`release` track ownership. This provides the existing allocation, zero/copy, accounting and cleanup primitives for PE pages.
- `kernel/core/src/arch/x86_64/contexts.rs::map_application_page` is intentionally constrained to M-04's high ELF64 task-A window and its `Context` page table. R3 must not broaden or repurpose that ELF contract. A small R3-local mapper/root can use M-02 leases and the R2 user/supervisor page-table layout, with its own bounded addresses and teardown.
- `kernel/core/src/arch/x86_64/m04.rs::load_from_fwcfg` reads the named bounded payload from `fw_cfg`, hashes it, validates the complete format plan before frame acquisition, maps pages, checks a guard, and rolls mappings and leases back in reverse order. R3 can reuse the existing transport and the same failure-atomic pattern while keeping PE parsing independent from `protoos-elf64`.

## Address and page-table check

The proposed fixed PE image window `[0x40000000, 0x40010000)` lies in the 1–2 GiB virtual range (PML4 index 0, PDPT index 1), precisely the existing R2 user subtree. It is distinct from the supervisor-only identity subtree at PDPT index 0 and from the high physical-memory alias at PML4 index 128. The current M-01/M-04 task mappings use PML4 index 1 and do not overlap this window. R2's current code/data/stack leaf VAs do lie within the proposed image window; therefore R3 must use a private R3 page-table root and must never run concurrently with or reuse R2's three specimen leaf mappings. Under that isolated root, the image can occupy pages in the stated 64 KiB window; a one-page stack can use `0x40020000` and its unmapped guard `0x4001f000`, leaving a gap after the image limit. Both remain in the already validated PDPT-1 user subtree and below 4 GiB. All non-user and supervisor identity mappings remain supervisor-only.

```text
Virtual address                 Existing R2/R3 page-table meaning
0x00000000–0x3fffffff          PDPT[0]: supervisor identity mapping (U/S clear)
0x40000000–0x4000ffff          PDPT[1]: R3 PE image, private user leaves
0x4001f000                      R3 unmapped stack guard
0x40020000–0x40020fff          R3 user stack page, RW/NX
0x800000000000 and above       Existing separate M-01 user-context region
PML4[128] high alias            Supervisor-only physical-memory access
```

Address arithmetic and all section-derived ranges remain subject to the parser's checked 32-bit and 64 KiB bounds. The loader must validate the whole plan before making any user leaf present, then validate final effective permissions and exact accounting. Image pages are leased, initialized through the supervisor alias, and only then mapped. On every reject or trap, it clears leaves, invalidates translations as needed, updates lease mapping state, releases frames, restores kernel CR3/IDT, and verifies baseline counts.

## Bounded implementation integration points

1. New standalone `pe32/` parser and host tests; no dependency on kernel state.
2. Independently built specimen source and PE inspection script; generated PE remains in the external build cache and is transported through the existing `fw_cfg` named-file path.
3. Feature-gated `kernel/core/src/arch/x86_64/r3.rs` to read/parse/map/execute the PE. A private R3 page-table root and feature-local mapper avoid changing ELF64 mapping semantics.
4. Reuse the existing selector, `iretq` entry and private vector 132/#PF trap path. Any exception-handler adjustment will remain feature-gated and preserve exact R2 behavior, proven by its unchanged six-mode matrix.
5. Add separate R3 modes and strict source-attributed QEMU validators to the already merged R3 workflow. CI will install a pinned Clang/LLD package pair and verify the exact versions; no local WSL or Windows host changes are needed.

## G0 verdict

**PASS — bounded experiment fits the approved architecture.** The required frame ownership, writable supervisor alias, user permission hierarchy, read-only executable mapping, NX data/stack and controlled return all have existing mechanisms. The proposed image address is reachable in the existing isolated R2 user subtree and does not collide with supervisor identity or physical aliases. Only the leaf mappings at the R2 specimen's VAs overlap, and private R3 CR3 isolation resolves that without changing the shared transition, general paging policy, scheduler, memory allocator contract or permanent ABI. The exact-source R2 baseline passed remotely before implementation edits. Proceeding to G1 is within the explicit R3 authorization; this conclusion does not approve a permanent PE/Win32 loader or ABI.
