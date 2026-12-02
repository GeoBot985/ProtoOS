# GUI-22 Implementation Report — Protected DPMI Memory and Descriptors

**Status: PARTIAL — isolated memory, LDT and INT 31h slice implemented; GUI integration and two compatibility boundaries remain open.**

## Result

GUI-22 adds a bounded protected-mode INT 31h handler for DPMI discovery, descriptor, and linear-memory services. Memory blocks use ProtoOS frame leases and real user page-table mappings. Descriptors live in a hardware-loaded LDT and become present only after their base and limit are configured and validated against the task's live allocation. Calls are accepted only from the active R11 task's CPL3 frame and CR3.

The source implementation is the isolated branch `codex/gui-22-dpmi-memory-descriptors`, based on GUI-21R commit `33943a24fb5149c94a7e13838b7a95f9555cf99a`. Tested kernel source SHA: `c49d3e16f76de6e65a258d3fa502890860f8c79a`. The final branch SHA is the draft PR head reported in the completion record. This work did not modify `main`.

## Implemented register contract

| AX | Behavior |
|---|---|
| `0000h` | Allocate 1–15 contiguous LDT entries; return selector in AX. New entries are not-present and expose no range. |
| `0001h` | Free an application-owned LDT selector; clear matching DS/ES/FS/GS registers before invalidating the entry. |
| `0003h` | Return selector increment 8 in AX. |
| `0006h` | Return segment base in CX:DX for a live owned selector. |
| `0007h` | Set base from CX:DX; reject bases outside the task's live allocations. |
| `0008h` | Set limit from CX:DX; reject limits above 1 MiB, 32-bit overflow and spans outside the allocation. |
| `0400h` | Return the bounded compatibility profile, version 1.0, without advertising unimplemented capabilities. |
| `0501h` | Allocate nonzero linear memory; input size BX:CX, return base BX:CX and generation-tagged handle SI:DI. |
| `0502h` | Release the task-owned generation-tagged handle in SI:DI. Invalid and stale handles are rejected. |

Unsupported calls return carry set and `AX=8001h`. Invalid selector/value and insufficient-memory errors return `8022h`, `8021h`, and `8012h` respectively; descriptor exhaustion returns `8011h`. Per task the implementation bounds blocks to four, each to 16 pages, and total dynamic memory to 32 pages. Dynamic memory is zeroed by the native frame allocator before CPL3 mapping; mappings are user, writable and NX. The DPMI arena and LDT state are experiment-local and do not establish a permanent ProtoOS ABI.

## Evidence and results

The exact-source Windows/QEMU acceptance package is [`docs/gui/evidence/gui-22/acceptance/`](evidence/gui-22/acceptance/). It includes the boot image and disk hashes, source-attributed build output, fixture-generator output, protected-mode fixtures, full serial logs, QEMU output, and validator results. The original feasibility artifacts remain in [`docs/gui/evidence/gui-22/dynamic-memory-baseline/`](evidence/gui-22/dynamic-memory-baseline/).

- Combined DOS/DPMI fixture: QEMU exit 33. The application executes INT 31h at CPL3, writes and reads the mapped pages, performs real FS segment-relative reads/writes against the same memory, reads `TEST.TXT` through GUI-21 INT 21h into that block, verifies both access paths, and exits with status 46. A spare allocation and selector are deliberately left outstanding; kernel cleanup restores free/owned/mapped counters to their initial baseline.
- Released-page negative: QEMU exit 33 after CPL3 reads a DPMI address after release; the recorded page fault has user/read error 4, CR2 inside the dynamic arena, and an absent leaf mapping. GUI-21 and GUI-22 resources return to baseline.
- Stale-selector negative: after loading an owned LDT selector into DS, the guest frees it and then executes a DS-relative load. The kernel clears DS before invalidating the entry; QEMU records a CPL3 page fault at linear address zero (error 5), and task resources return to baseline.
- The unchanged main M-01 baseline build and cold QEMU boot pass at the tested source SHA, exit 33, with `M02|BOOT|PASS` and `M01|BOOT|PASS`; see `main-baseline-build.log` and `main-baseline.serial.log`.
- Segment-range negative: QEMU exit 33 after an access at offset 4096 with a configured 4095 limit. The observed outcome is a user page fault on the deliberately unmapped adjacent page, followed by complete cleanup. The trace does **not** establish that the CPU enforced the segment limit; it proves paging contained this access. QEMU's interrupt trace shows the loaded data descriptor's base and 4095-byte limit. A definitive segment-limit #GP remains an acceptance gap.
- Descriptor negative coverage: descriptor exhaustion, reserved/unallocated selector operations, kernel-memory base, excessive limit and unsupported functions are rejected. Memory negatives cover zero size, 17-page and maximum-32-bit requests, budget exhaustion, invalid handles and stale handles.
- Normal termination and two fatal protection exits return memory counters to their task-start baseline. The normal case leaves one block and one selector outstanding for kernel cleanup.
- QEMU command/tool versions and fixture/boot image SHA-256 values are machine-checked by `kernel/scripts/verify_gui22_qemu.py`; its output is in `validator-output.json`.
- GUI-21 protected DOS/file regressions: 7/7 pass. GUI-20 protected execution regressions: 7/7 pass. The full R11 matrix passes 10/10. These suites ran against source `0e2560a1fdd38ce3a3d0cefda1310f8a5a8ae6ff`; the later commits change only GUI-22 code/specimens and do not compile in their GUI-20, GUI-21 or R11 modes. Their logs and source identities are recorded under `gui20-regression/`, `gui21-regression/`, and `r11-regression/`.
- Host suites on the final tree: 78 `tools` tests pass; 33 `tools/retro` tests pass with one skipped; 34 `kernel/tests` tests pass. `kernel/scripts` discovery ran 113 tests but one S-01 evidence test could not import because the external cache manifest `C:\Users\Geo\.cache\protoos-s01\fixtures\manifest.json` is absent; see `test-kernel-scripts.log`.
- No RAM, power, latency or throughput claim is made beyond the configured 32-page task bound and frame-count evidence.

## Acceptance gates

| Gate | Result | Evidence / limitation |
|---|---|---|
| G01 — required INT 31h subset | PASS | All nine listed services; unsupported calls fail predictably. |
| G02 — real CPL3 memory access | PASS | Real user mappings; guest patterns, zeroing, DOS reads and resource counters. |
| G03 — hardware descriptor execution | PASS | `LLDT`, LDT selectors and actual CPL3 segment-relative access. |
| G04 — ownership enforcement | PASS WITH SCOPE LIMIT | CR3-bound dispatch, native task-owned leases and allocation-bounded descriptors. A second concurrent task was not available in this R11 runner for foreign-handle/selector attempts. |
| G05 — negative/boundary cases | PARTIAL | Most boundaries pass. Segment-range access was stopped by paging; hardware segment-limit enforcement was not demonstrated. Foreign-task handles/selectors were not guest-tested. |
| G06 — normal and abnormal cleanup | PASS FOR TESTED PATHS | Normal exit with outstanding resources and two fatal faults restore counters. Other task-lifecycle termination paths remain outside this runner. |
| G07 — combined INT 21h/31h | PASS | File read into DPMI memory and both linear/segment verification. |
| G08 — DOS window/desktop | NOT TESTED | The accepted R11 runner boots straight into one DOS specimen and has no DOS-window launch/desktop interaction path. It cannot establish responsiveness, output routing, close/terminate behavior or relaunch. |
| G09 — existing regressions | PARTIAL | GUI-20 7/7, GUI-21 7/7 and R11 10/10 are recorded. The broad script discovery has one missing external S-01 fixture-cache prerequisite. GUI desktop/QMP interaction and native application suites were not run as part of this direct-boot acceptance. |
| G10 — exact-source QEMU evidence | PASS | Source SHA, image/fixture/log hashes and validator output are recorded. |
| G11 — documentation/integrity | PARTIAL | This report and service matrix describe the bounded experiment; repository-wide documentation integrity was not run because the only configured checker is a GitHub Actions workflow and GUI-22 explicitly forbids running Actions. |

## Decisions, scope and remaining work

The work follows AD-005 and AD-009's evidence-driven prototype strategy, AD-008's core/auxiliary boundary, and the approved GUI-22 specification. It keeps the existing CPL3 execution and native memory manager authoritative. No charter, ADR, permanent system contract, desktop feature, or mainline code was changed. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. The version query and bounds are compatibility-profile restrictions, not a claim of complete DPMI 0.9/1.0 support.

Two requirements remain unsatisfied for full GUI-22 acceptance: prove segment-limit denial in the actual CPU execution mode (the separate test currently reaches a page fault from the unmapped adjacent page), and connect the specimen to the live DOS-window/desktop launch lifecycle. The R11 direct-boot harness does not supply that integration path. No GUI widgets, scheduler redesign, new IPC model or broad compatibility layer was introduced to bridge it. The draft PR is for independent review of the completed bounded slice and its explicit gaps; it must not be treated as full GUI-22 acceptance.

No GitHub Actions were invoked. No production GUI-22 kernel/boot architecture decision was added. **RAM/power/performance evidence:** frame counters only; no power, latency or throughput conclusion is made. The main M-01 QEMU boot path remains operational at the tested source SHA; bare-metal and physical-device behavior were not tested.
