# ProtoOS Retro R4 — G0 Design and Baseline

**Status:** G0 PASS; implementation may proceed within the owner-authorized R4 experiment.  
**Authorized base:** `goal/retro-r2-compat32` at `20ed4b7b0daba9fb9cb4ea7210a332edcf0a8a20`.  
**Implementation branch/worktree:** `codex/retro-r4-win32-imports`, created separately at the authorized base.  
**Production `main`:** unchanged.

## Authority and scope

The attached R4 assignment is explicitly an **owner-authorized experiment**. It authorizes only the bounded PE32 import and call proof described there. It does not change AD-003, AD-005, AD-006, AD-007, AD-008, AD-009, AD-011, AD-019, or any permanent interface. In particular, OQ-23 (general isolation mechanisms), OQ-26 (milestone/implementation authorization boundaries), OQ-27 (ABI evolution), and OQ-30 (auxiliary execution placement and communication) remain open beyond this experiment. The R4-specific thunks and the existing R2/R3 completion trap remain private test machinery.

The worktree is isolated from the existing R2, R3, and R3 implementation worktrees. The R4 base is the exact authorized SHA, also the remote goal-branch HEAD at G0. The source was clean when the R4 worktree was created. An unrelated untracked path in the separate main checkout was preserved and is not part of this worktree.

## Existing R3 architecture inspected

The existing path has one private four-level root, PDPT, PD, and PT; `prepare_tables()` places the user subtree under PML4[0] → PDPT[1] → PD[0] → PT. The single PT covers the low 2 MiB at this layout. R3 already bounds PE images to `[0x40000000, 0x40010000)`, places the guard at `0x4001f000`, and maps the non-executable stack at `0x40020000`.

The proposed R4 thunk page `[0x40010000, 0x40011000)` is the first page after the exclusive 64 KiB image window. Its PT index is 16; the existing guard and stack indices are 31 and 32. It therefore fits the existing private table without expanding the page-table hierarchy, overlapping the image window, guard, stack, or kernel mappings. The R4 run must explicitly reject any image plan that tries to claim the thunk page, and must verify the PTE is absent before acquisition. It will be supervisor-prepared through the leased frame/physical-copy path, then exposed as user RX and never W+X. The existing private root keeps the supervisor identity subtree at PDPT[0] supervisor-only and preserves seeded supervisor kernel mappings.

R4 can reuse the existing `iretq` compatibility-mode transition (CS `0x3b`, SS `0x1b`), the installed vector-14/vector-132 ISR path, the bounded stack/guard layout, M-02 frame leases, physical copy helper, and CR3/kernel-state verification. The ExitProcess thunk can use the existing private `int 0x84` completion, whose saved EIP is the address immediately after that instruction. The active R4 dispatcher will require that exact thunk-origin EIP, CPL3 selectors and flags, bounded stack, and expected exit value. The ISR path returns to its saved 64-bit kernel continuation; it does not resume the application or provide a general service-return path. `GetTickCount` is ordinary unprivileged x86 code (`mov eax, 0x12345678; ret`) and adds no trap.

The 4 KiB thunk page adds one leased/mapped frame. R4 therefore needs bounded bookkeeping for at most 16 image pages, one stack page, and one thunk page (18 total). The frame lease is returned and all user PTEs cleared on every completion and rejection path. No allocator, public mapping contract, page-table level, privileged service trap, or permanent ABI is required.

## Parser and IAT design constraints

The existing `protoos_pe32::parse()` rejects nonempty imports and must continue doing so. R4 will add a separately selected bounded parse path; it will accept only one `KERNEL32.DLL` descriptor and exactly one each of `GetTickCount` and `ExitProcess`. A fixed-size import binding plan will carry the name identities, source metadata, IAT RVAs/addresses, original values, and fixed thunk targets. All metadata RVAs will be translated through validated file-backed sections with checked bounds. No dynamic allocation or arbitrary DLL/function resolver is needed.

The R4 loader will validate the complete immutable plan before acquiring frames. It will copy image data, patch the private IAT through leased physical backing before final user permissions, populate the supervisor-prepared thunk frame, install final permissions, and independently verify mapping and patched values before entry. The IAT page must be non-executable; the thunk page must be user RX; the stack must stay RW/NX; the guard must remain absent. Unsupported or malformed imports will reject before application entry and roll back without leaving PTEs or leases.

The compiler-generated PE specimen will be inspected as an actual PE32 import image and disassembled independently. Acceptance requires observable indirect calls through its IAT, not merely parser recognition or success markers.

## Hosted R3 baseline at the exact R4 base

The existing [R3 workflow run 45873467802](https://github.com/GeoBot985/ProtoOS/actions/runs/45873467802) was dispatched with `suite=full` against exact source SHA `20ed4b7b0daba9fb9cb4ea7210a332edcf0a8a20`; conclusion: **success**. It reused Ubuntu 24.04, Rust `nightly-2026-11-08`, QEMU `8.2.2` (`1:8.2.2+ds-0ubuntu1.18`), NASM `2.16.01`, Clang/LLD/LLVM `18.1.3`, and Python 3.12.3. The complete source-attributed [baseline artifact 15143159716](https://github.com/GeoBot985/ProtoOS/actions/runs/45873467802/artifacts/15143159716) contains 290 files; archive size 3,623,299 bytes, SHA-256 `21362f74892af0efa2cf9ff5cfad7f530930d33934c59306a88c12304a1307b8`.

The unchanged R2 matrix passed all six modes × three cold QEMU boots (18). The unchanged R3 suite passed 9 modes × three cold boots (27), and the R3 unmapped-page-boundary regression passed three more boots with the gap page absent. Each guest used the existing strict validators and expected `isa-debug-exit` status 33; no timeout or guest failure occurred. Parser host tests, the `x86_64-unknown-none` no-std check, R3 validator controls, specimen build/inspection, and boundary specimen/validator controls also passed. Raw commands, outputs, serial transcripts, JSON verdicts, hashes, and runner tool versions are retained in the linked artifact. This establishes the R3 behavior to preserve before R4 changes.

## G0 outcome and next gate

| G0 check | Result |
|---|---|
| Authorized source SHA and goal branch | **PASS** — exact `20ed4b7b0daba9fb9cb4ea7210a332edcf0a8a20` |
| Separate R4 branch/worktree; prior worktrees preserved | **PASS** |
| R3 implementation and workflow availability | **PASS** |
| Pinned hosted environment and exact-base R2/R3 regressions | **PASS** — run 45873467802 |
| Thunk address compatible with existing user PT and reserved ranges | **PASS** — PT index 16, distinct from image indices 0–15, guard 31 and stack 32 |
| Existing execution/trap path sufficient without a new service-return ABI | **PASS** — exact-origin `int 0x84` exits only to the saved kernel continuation |
| Architectural approval needed for the bounded experiment | **No** — implementation remains within the explicitly issued R4 experiment; no permanent architecture is inferred |

G1 may proceed: implement and test the separate strict import parser while preserving `parse()` behavior and the existing `no_std` constraints.
