# GUI-22 Implementation Report — Protected DPMI Memory and Descriptors

**Status: PARTIAL.** The bounded CPL3 INT 31h, real memory mappings, hardware LDT, lifecycle cleanup, DOS/DPMI combined specimen and CPU segment-limit proof pass. Concurrent-context isolation and desktop/window lifecycle integration remain unimplemented acceptance gates; this branch does not claim full GUI-22 acceptance.

GUI-22L-C adds two independently indexed DOS/DPMI state slots selected by the kernel's active R11 context ID, per-slot dynamic-memory arena bookkeeping, per-slot frame ownership, and separate supervisor-backed LDTs with context-specific GDT descriptors. The GUI-22 test harness runs both context IDs sequentially in one boot and logs initialization, distinct LDT backing addresses, and cleanup for each. Exact-source artifacts are under [`gui22l-c-9106949/`](evidence/gui-22/acceptance/gui22l-c-9106949/). This does not prove simultaneous address-space isolation or foreign-context rejection; those remain for the subsequent hardware execution tests.

## Source and evidence

Branch: `codex/gui-22-dpmi-memory-descriptors`, based on GUI-21R `33943a24fb5149c94a7e13838b7a95f9555cf99a`. Final tested kernel/source SHA for the GUI-22R acceptance run: `84d1b59cdf16df37cccec9463441848d5d5a5123`. Exact-source Windows/QEMU artifacts are under [`docs/gui/evidence/gui-22/acceptance/gui22r/`](evidence/gui-22/acceptance/gui22r/); earlier feasibility and partial-run artifacts remain preserved beside them. The runner regenerates the FAT16 fixture with the established GUI-21 generator. `summary.json` binds the image, fixture, QEMU commands, serial logs and hashes to the tested SHA.

The GUI-22R runner and validator reported `SPECIMENS_PASS_MILESTONE_PARTIAL`: main M-01 baseline, combined DOS/DPMI, segment-limit, released-page, stale-selector and fault-with-open-file cases all passed with expected QEMU exit 33. The last case opens a DOS file, retains its DPMI allocation and loaded LDT descriptor, then faults; the trace records one open handle before termination, the live descriptor and mapped allocation, the controlled page fault, one automatically closed handle, and complete cleanup. The segment-limit case ran under both TCG and WHPX using the same image and fixture. TCG did not deliver the expected #GP; the preserved WHPX run did. It records CPL3 #GP vector 13/error 0 while the adjacent second page remains mapped and flat-address accessible, after the in-limit access and flat witness succeeded. The configured descriptor base is `0x40030000`, limit is `0xfff`, and target page is `0x40031000` with a present user writable PTE. This is evidence of CPU-enforced segment bounds under the tested WHPX configuration; it is not a physical CPU result.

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
| R02 resource identity | PARTIAL | Global monotonic handle generation closes reuse across sequential starts; handle/slot reuse negatives pass. No runner creates successive live application contexts, so cross-context foreign-handle/selector execution is not demonstrated. |
| R03 segment lifecycle | PASS WITH RESTRICTION | Alias-aware cache handling and saved SS protection are implemented. Free/mutation of a selector referenced by SS is rejected. |
| R04 abnormal cleanup | PASS | `fault-with-open-file` faults with a DOS handle open, DPMI page allocated and LDT descriptor loaded; the kernel closes the handle and releases descriptors, mappings and leases back to baseline. |
| R05 segment limits | PASS UNDER WHPX | Two mapped pages, flat access to page two, in-range access and CPL3 #GP beyond limit are recorded; TCG limitation is retained diagnostically. |
| R06 transactionality | PASS FOR CHECKED PATHS | Mapping/lease prevalidation before release and checked rollback are implemented. Controlled allocator/mapping failure injection is not present. |
| R07 desktop integration | BLOCKED BY CURRENT EXECUTION LIFECYCLE | R11 is entered as a single CPL3 context and the successful terminal path restores kernel state, cleans resources, then calls `exit_qemu(0x10)`; it has no continuation back to the GUI or DOS-window owner. A synchronous launch would stop desktop service while the specimen runs. Meeting R07 needs a task-to-window launch/termination handoff and a way to schedule desktop work during the protected app; the current fixed one-shot runner has neither. No general scheduler/process manager was added under this bounded milestone. |
| R08 ABI audit | PASS | Register/error/version behavior was audited and corrected for all nine approved function codes; GUI-22L explicitly resolves the earlier count typo. |
| R09 regression/evidence | PASS WITH SCOPE LIMIT | S-01 prerequisites restored; 121 script tests and all host suites pass. GUI desktop/QMP, native GUI application, GUI-20 7/7, GUI-21 7/7 and R11 10/10 QEMU suites pass. Evidence is checked in. GUI-22 DOS-window launch integration is the separate G08 gate. |
| R10 delivery | PASS | GUI-21R dependency is an ancestor of `origin/main`; PR #42 is retargeted to `main`, pushed at the final evidence head and remains draft. |

## GUI-22 acceptance gates

| Gate | Result | Evidence / limitation |
|---|---|---|
| G01 INT 31h subset | PASS | All nine function codes enumerated by the approved table pass the audited bounded implementation; unsupported calls fail predictably. |
| G02 real CPL3 memory | PASS | Real user mappings, guest memory patterns, zeroing, DOS file reads and frame/PTE evidence. |
| G03 hardware descriptors | PASS | Hardware LLDT and CPL3 segment-relative access. |
| G04 ownership isolation | PARTIAL | CR3-bound dispatch and task-owned leases; distinct live task contexts and foreign-resource attempts were unavailable in current bounded runner. |
| G05 negative/boundary cases | PASS WITH TEST LIMITS | Segment #GP, released page, stale selector and listed API boundary negatives pass. No allocator failure injection or foreign-context negative. |
| G06 cleanup | PASS FOR EXERCISED PATHS | Normal exit and contained faults return DOS/DPMI counters to baseline, including the R04 open-file/live-descriptor fault scenario. |
| G07 DOS + DPMI | PASS | Combined fixture reads `TEST.TXT` through INT 21h into DPMI memory and verifies linear and segment paths. |
| G08 desktop lifecycle | NOT TESTED | No protected DOS-window launch integration exists in this source. |
| G09 regressions | PASS | GUI desktop/QMP interaction, native Calculator/Editor behavior, GUI-20 7/7, GUI-21 7/7, R11 10/10, `kernel/scripts` 121/121, `tools` 78/78, `tools/retro` 33 pass/1 skip, `kernel/tests` 34/34. Detailed outputs are under `gui22r/`. |
| G10 source-attributed QEMU | PASS | Current source SHA and image/fixture/log hashes are validated in `gui22r/summary.json`. |
| G11 documentation integrity | PASS | The exact configured workflow's file-presence and merge-marker checks passed locally; no Actions were run. |

## Regression and project boundaries

At this final tree, `python -m unittest discover -s kernel/scripts -p 'test_*.py' -v` passed 121 tests when `S01_FIXTURE_DIR` was pointed at the existing tracked manifest and fixtures in `docs/retro/evidence/r2-def077725242f37141cbbfadfc116fcc93f80c7e/regressions/s01/`. The same discovery without that environment setting reproduces the missing external-cache import error; the fixture itself is present in the repository. The `tools`, `tools/retro` and `kernel/tests` host suites were rerun after the GUI-22R changes: 78 pass, 33 pass/1 skip and 34 pass. GUI-20 7/7, GUI-21 7/7 and R11 10/10 Windows/QEMU suites were rerun at source `12727eb65a75a5ee71fc6446746c7540483d0a57`; the final code changes after that SHA modify only the GUI-22 specimen runner/fixture/validator, not those component runtime paths. The existing desktop verifier passed QMP desktop interactions and native Calculator/Editor tests at the same source. All raw evidence is retained under `gui22r/`. The final GUI-22R run additionally builds/runs GUI-22 and a cold main M-01 baseline.

Documentation integrity was executed locally using the workflow's own rules: all six required files were non-empty, and no conflict markers were found in `AGENTS.md` or top-level `docs/*.md`. No GitHub Actions were invoked. The local M-01 cold boot passed; no bare-metal/physical, RAM efficiency, power, latency or throughput claim is made.

This work follows AD-005/AD-009's prototype workflow and AD-008's core/auxiliary boundary. It does not change the charter, decision register or permanent contracts. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. G04 also requires a second distinct live context; current R11 accepts one image, runs one protected context and exits QEMU after cleanup, so foreign-resource attempts across task contexts cannot be exercised without a multi-context lifecycle. These are the remaining technical blockers to full GUI-22 acceptance, not failures of the exercised DOS/DPMI specimen paths. The PR remains draft for independent review and is not merged.
