# GUI-22 Implementation Report — Protected DPMI Memory and Descriptors

**Status: GUI-22L-D PASS; full GUI-22 PARTIAL.** Two independently mapped protected contexts now alternate at controlled CPL3 yields, preserve their execution and extended state, reject cross-context handle/selector probes, terminate independently, and reclaim all resources. Desktop/DOS-window lifecycle integration (G08) remains outside GUI-22L-D, so this report does not claim full GUI-22 acceptance.

GUI-22L-C's two DOS/DPMI states, per-context dynamic arenas, owner-scoped frames, and separate hardware LDTs are now exercised concurrently by GUI-22L-D. Historical GUI-22L-C evidence remains under [`gui22l-c-9106949/`](evidence/gui-22/acceptance/gui22l-c-9106949/); the current paired-context evidence is [`gui22l-d-a4693e4/`](evidence/gui-22/acceptance/gui22l-d-a4693e4/).

## Source and evidence

Branch: `codex/gui-22-dpmi-memory-descriptors`, PR #42. GUI-22L-D tested source: `a4693e4e7324d89b0aecf4bf179d8dba34f6cfdc`. Exact-source Windows/QEMU evidence is under [`docs/gui/evidence/gui-22/acceptance/gui22l-d-a4693e4/`](evidence/gui-22/acceptance/gui22l-d-a4693e4/), with component regression evidence under [`docs/gui/evidence/gui-22/regressions/`](evidence/gui-22/regressions/). The GUI-22 runner regenerates the FAT16 fixture with the established GUI-21 generator. Its `summary.json` binds source SHA, images, fixtures, QEMU commands, serial logs and hashes. Earlier GUI-22R/GUI-22L-C and development evidence directories are preserved without modification.

The GUI-22R runner and validator historically reported `SPECIMENS_PASS_MILESTONE_PARTIAL`; those results and their TCG/WHPX segment-limit observations remain in the preserved GUI-22R directory. For GUI-22L-D, the latest exact-source validator reports all six specimen/build boots passing, with G08 as the only unmet overall GUI-22 gate. The combined pair proves 200 alternating voluntary yields (100 per context), distinct CR3 roots and LDT backing addresses, per-context DOS and DPMI calls, CPL3 rejection of A's live handle and selector from B, per-context GP/x87/SSE witnesses, termination of both tasks, survivor execution after the first termination, and final global resource counts restored to baseline.

## Implementation

- INT 31h dispatch is gated by the active R11 application's CPL3 frame, CR3 and task identity. DPMI memory is backed by native frame leases mapped user/writable/NX and zeroed before application use. Application handles do not choose ownership.
- A monotonically increasing generation is retained across sequential starts; handles fail closed rather than wrapping. Slots are reused only with a new generation. Selector lookup accepts RPL aliases for an LDT selector and rejects GDT selectors. Identical selector values in separate private LDTs are intentionally allowed.
- Hardware LDT descriptors are installed only after their ranges validate against live owned allocations. DS/ES/FS/GS cache clearing/reload accounts for selector aliases. A descriptor still referenced by saved SS is rejected for mutation/free, avoiding unsafe interrupt return. Task teardown replaces the LDT and cleans all owned resources.
- Multi-page free prevalidates every mapping, PTE and lease before unmapping. An impossible post-validation failure is fatal rather than returning a partially freed allocation. Allocation rollback verifies cleanup invariants. Invalid/stale DPMI memory handles return 8023h; descriptor range errors use the audited bounded profile.
- GUI-22 terminal handling is independent of fixture-specific exit codes and always invokes DOS/DPMI cleanup. GUI-21 abnormal close reclaims open DOS handles rather than requiring none to exist. The acceptance validator owns specimen-specific expected exit/fault checks.
- The fixture's segment-bound case owns two adjacent dynamic pages, configures a descriptor to page one, performs in-range segment-relative access and a flat access to page two, then attempts beyond-limit segment-relative access. Released-page and stale-selector cases remain separate.

## DPMI ABI audit and service-count discrepancy

The authoritative DPMI 1.0 specification was checked for functions 0000h, 0001h, 0003h, 0006h, 0007h, 0008h, 0400h, 0501h and 0502h (see [DPMI 1.0 specification](https://www.phatcode.net/res/262/files/dpmi10.pdf#page=108)). GUI-22L confirms all **nine function codes** in the original specification are required and corrects GUI-22R's “eight functions” wording as an authoring error. All nine are implemented and the R08 count discrepancy is closed.

Function 0400h now identifies the implemented compatibility profile as DPMI 0.9, 32-bit client (AH:AL = 00:5Ah, BX bit 0 set), processor type 3. PIC base fields are zero because this runtime has no virtual PIC service; the profile does not claim full DPMI 0.9 conformance. Functions 0501h/0502h use BX:CX size and SI:DI handle as specified, with base returned in BX:CX; invalid/stale handles return 8023h. Descriptor base/limit functions use the documented CX:DX values and bounded private-LDT restrictions. Unsupported services set carry and return 8001h. Descriptor allocation defaults to not-present, and access rights are deliberately fixed rather than arbitrary. The implemented contract is listed in the GUI-22 specification and matrix; no general DPMI compatibility is claimed.

## Corrective findings R01–R10

| Finding | Result | Evidence / remaining boundary |
|---|---|---|
| R01 runtime/specimen separation | PASS | Terminal cleanup no longer depends on fixture-specific status or fault expectations; validator checks specimens externally. |
| R02 resource identity | PASS FOR GUI-22L-D | Globally monotonic handle generations survive context setup and slot reuse. During paired CPL3 execution, B probes A's still-live memory handle and LDT selector; both are rejected while B's own resources remain usable. |
| R03 segment lifecycle | PASS WITH RESTRICTION | Alias-aware cache handling and saved SS protection are implemented. Free/mutation of a selector referenced by SS is rejected. |
| R04 abnormal cleanup | PASS | `fault-with-open-file` faults with a DOS handle open, DPMI page allocated and LDT descriptor loaded; the kernel closes the handle and releases descriptors, mappings and leases back to baseline. |
| R05 segment limits | PASS UNDER WHPX | Two mapped pages, flat access to page two, in-range access and CPL3 #GP beyond limit are recorded; TCG limitation is retained diagnostically. |
| R06 transactionality | PASS FOR CHECKED PATHS | Mapping/lease prevalidation before release and checked rollback are implemented. Controlled allocator/mapping failure injection is not present. |
| R07 desktop integration | NOT IMPLEMENTED IN GUI-22L-D | GUI-22 now returns through a reusable kernel continuation and alternates protected contexts, but it does not launch through a desktop DOS window or schedule desktop work alongside those contexts. Those handoffs remain the GUI-22L desktop slice. |
| R08 ABI audit | PASS | Register/error/version behavior was audited and corrected for all nine approved function codes; GUI-22L explicitly resolves the earlier count typo. |
| R09 regression/evidence | PASS | At source `a4693e4e7324d89b0aecf4bf179d8dba34f6cfdc`, GUI-22 6/6 boots, R11 10/10, GUI-20 7/7, GUI-21 7/7, M-02 3/3, M-03 9/9, M-04 12/12, M-04 rollback 6/6 and M-01 cold boot passed. Host suites passed: kernel/scripts 121, tools 78, tools/retro 33 with one skip, M-02 host 8, M-03 host 12. Evidence is source-attributed under `gui-22/regressions/`. |
| R10 delivery | PASS | GUI-21R dependency is an ancestor of `origin/main`; PR #42 is retargeted to `main`, pushed at the final evidence head and remains draft. |

## GUI-22 acceptance gates

| Gate | Result | Evidence / limitation |
|---|---|---|
| G01 INT 31h subset | PASS | All nine function codes enumerated by the approved table pass the audited bounded implementation; unsupported calls fail predictably. |
| G02 real CPL3 memory | PASS | Real user mappings, guest memory patterns, zeroing, DOS file reads and frame/PTE evidence. |
| G03 hardware descriptors | PASS | Hardware LLDT and CPL3 segment-relative access. |
| G04 ownership isolation | PASS FOR GUI-22L-D | Distinct live CR3/LDT roots, per-context DOS/DPMI service activity, foreign live handle and selector rejection, independent per-context cleanup, and global baseline restoration are validated from QEMU evidence. |
| G05 negative/boundary cases | PASS WITH TEST LIMITS | Segment #GP, released page, stale selector, invalid API values, foreign-context handle/selector, and listed boundary negatives pass. Allocator failure injection remains absent. |
| G06 cleanup | PASS FOR EXERCISED PATHS | Normal, contained-fault, and paired-task termination return owner-scoped DOS/DPMI resources to their baselines. Terminating A leaves B runnable; final global counts match the pre-run baseline. |
| G07 DOS + DPMI | PASS | Combined fixture reads `TEST.TXT` through INT 21h into DPMI memory and verifies linear and segment paths. |
| G08 desktop lifecycle | NOT TESTED | No protected DOS-window launch integration exists in this source. |
| G09 regressions | PASS | At the GUI-22L-D tested source, GUI-22 6/6 boots, R11 10/10, GUI-20 7/7, GUI-21 7/7, M-02 3/3, M-03 9/9, M-04 12/12, rollback 6/6, M-01 cold boot, and all listed host tests pass. Exact raw outputs are in the new `gui22l-d-a4693e4` and matching regression directories. |
| G10 source-attributed QEMU | PASS | Source SHA and image/fixture/log hashes are validated in `gui22l-d-a4693e4/summary.json`; regression build/run metadata records the same tested SHA. |
| G11 documentation integrity | PASS | The exact configured workflow's file-presence and merge-marker checks passed locally; no Actions were run. |

## Regression and project boundaries

All regression commands below were run against tested source `a4693e4e7324d89b0aecf4bf179d8dba34f6cfdc`. GUI-22 acceptance passed the cold M-01 baseline and all five specimens. R11 passed 10/10; GUI-20 and GUI-21 passed 7/7 each; M-02 passed three full boots; M-03 passed three runs each in standard, idle and fault modes; M-04 passed 12/12 boots plus six rollback injection boots. Host regressions passed: `kernel/scripts` 121, `tools` 78, `tools/retro` 33 with one skip, M-02 frame host tests 8, and M-03 lifecycle host tests 12. Raw build, stdout, stderr and serial files are checked in under `docs/gui/evidence/gui-22/acceptance/gui22l-d-a4693e4/` and `docs/gui/evidence/gui-22/regressions/`.

Documentation integrity was checked locally using the workflow's file-presence and merge-marker rules; no GitHub Actions were invoked. The cold M-01 boot passed. No bare-metal/physical, RAM efficiency, power, latency or throughput claim is made.

This work follows AD-005/AD-009's prototype workflow and AD-008's core/auxiliary boundary, applies AD-021 and the approved M-03 task lifecycle, and changes no permanent contract or decision. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. GUI-22L-D demonstrates controlled cooperative switching only: no timer preemption, general DOS scheduler, or desktop/DOS-window integration is claimed. G08 is the remaining GUI-22 completion gate. PR #42 remains a draft and is not merged.
