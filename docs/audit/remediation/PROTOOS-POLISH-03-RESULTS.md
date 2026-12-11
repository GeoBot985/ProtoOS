# PROTOOS-POLISH-03 — Execution Correctness and Kernel Remediation Results

## Acceptance summary

**Result: PASS within the authorised bounded execution profiles.** GUI22 protected execution, cleanup, reuse, input responsiveness and timer quiescence are independently exercised on final implementation source `ef08b3197ec621be492f850e6f146b62ec6f29d8` (tree `2bd03afefdd675c9a0eca6c6de77bc49e2d1aea7`). The normal `gui22-desktop` production build on that source contains only `kernel/gui22-desktop`; the diagnostic `kernel/gui22-test` feature is excluded.

This result does not claim general process isolation, arbitrary untrusted application safety, distinct executable-image concurrency, a general application ABI, or verification of every CPU register and extended-state facility. Those remain outside the accepted GUI22 contract or beyond the measured state subset below. C-03/D-03 remain **DEFERRED — owner approval or architectural expansion required**.

## Recovered findings and dispositions

| Finding | Assessment and correction | Disposition |
| --- | --- | --- |
| REM-03 B-01 — contained user faults | A user-origin invalid saved RIP or RSP could leave a protected context and owned resources active. User-origin protection faults now go through context termination and owned-resource cleanup; kernel-origin negative controls remain fatal. | **PASS** — invalid-RIP and invalid-RSP QEMU relaunch cases, final source; faulted peer cleanup and relaunch pass. |
| REM-03 D-01 — bounded request exhaustion and lifecycle | The 129th DPMI request needed terminal cleanup, independent peer progress and safe slot reuse. Terminal events now clear the associated DOS/DPMI resources, address-space/image mappings, scheduler slot and owner frame before relaunch. | **PASS** — final-source 129th-request case terminates, reports cleanup, relaunches context 1 and observes context-0 progress. The 20-cycle desktop case also records 20 terminations and 19 reuse launches. |
| REM-04 C-01/C-02 — protected switch and fresh/reused x87/SSE state | FXSAVE state was not reliably refreshed for the kernel continuation and fresh/reused contexts needed a known baseline. Kernel state is captured and restored around protected switches; new and reused context images are initialized to the sanitized FXSAVE profile. | **PASS** for GUI22's implemented x87/SSE profile — state is observed for both contexts; final-source checks report zero kernel-return sentinel failures over 1,540,890 context-0 and 245,350 context-1 checks. |
| REM-04 F-03 — independent CPU-state witnesses | The earlier audit left a verification gap: the shared timer specimen used identical state values in both contexts. The timer specimen now seeds different EBX, EDI, EBP, XMM0/XMM1 low-dword and x87 stack values per context and checks them in guest code after timer-driven resumes. The kernel independently checks its own x87 control-word and MXCSR sentinel after return. | **PASS** for the stated GPR/SSE/x87 witnesses and tested switch paths. Not every GPR bit, flags pattern, segment register, XMM upper lane, AVX/XSAVE component or all kernel continuation state is independently verified. AVX/XSAVE was not enabled. |
| REM-05 — execution boundaries and isolation | Existing bounded GUI22 profiles provide separate CR3 roots/LDT state, context-private mappings, invalid-memory and protection-fault cases, cleanup and surviving-peer progress. Creation/activation invariants and rollback paths remain checked by kernel and GUI host tests. | **PASS** for the existing two-context model and tested cases. No claim is made for built-in GUI applications as isolated processes or for arbitrary untrusted software. |
| REM-05 C-03/D-03 — broader lifecycle/resource model and distinct-image concurrency | Resolving these by adding a broader lifecycle, loader, IPC, ABI or distinct-image mechanism would expand approved architecture and exceed this task's constraints. GUI22 continues to use its existing shared image plan. | **DEFERRED — owner approval or architectural expansion required.** No architecture choice was made. |
| REM-06 E-01 — input queue producer/consumer correctness | The interrupt producer synchronization assumption is explicit: `push_from_irq` is unsafe and requires a serialized single interrupt producer. The bounded queue now accounts for overflow and maintains queue state across wraparound. | **PASS** — host tests cover 4,096 wrap rounds, sustained producer/consumer activity and explicit overflow/recovery. Final desktop run handled 138 pointer events from 2,016 mouse IRQ bytes with zero dropped events; keyboard IRQ and routed key event passed while protected contexts ran. |
| REM-02 D-02 — fixture/runtime separation | Protected execution no longer relies on the removed runtime-injected specimen data marker. | **PASS retained** — current-source fixtures and the explicit test feature are used; the normal build excludes diagnostic behavior. |
| REM-01 F-01/F-02/F-04 | Exact-source evidence and the existing direct, preemption and desktop validators remain in force. | **PASS retained and extended** — final-source GUI22 runs have source/build/artifact provenance; desktop and input checks use the existing validator without acceptance-criteria changes. |

## GUI22 baseline failure and root cause

The PROTOOS-CLOSE-01 paired-window baseline timed out waiting for `GUI22|DESKTOP|PROGRESS|CONTEXT-1`. Instrumentation showed the desktop remained responsive and context 1's launch path reached its marker, but the old default cycle fixture still depended on a runtime-injected data marker removed by REM-02. The fixture therefore failed its former specimen gate before producing the progress marker. This was a stale fixture/runtime assumption, not evidence of a scheduler or timer interrupt defect.

The failure was reproduced and retained under [baseline evidence](../../evidence/PROTOOS-POLISH-03/baseline/). A regenerated current-source fixture with the required FAT volume passed the existing lifecycle acceptance without changing the validator or its timeout. Two later diagnostic timeouts at the same marker were traced to incomplete test setup: the first final-source test images omitted the FAT RAM disk (manifest `ramdisk_sha256: null`). With the recorded approved FAT image restored (`ea8fd0d53635bd4efb13dba168ec768a8d671be1978aeccde29c926b3931cfc6`), the identical test profile passed. Those incomplete runs remain clearly labeled and are not acceptance evidence.

## Implementation changes

- Corrected CPL3 user-fault and over-budget termination through a single ownership cleanup path, preserving kernel-fault handling and accepted terminal outcomes.
- Preserved/restored FXSAVE state across protected switches and initialized fresh/reused contexts to the bounded sanitized x87/SSE image.
- Added raw initial-state observations and a kernel x87/SSE return sentinel; added per-context distinct GPR, XMM low-dword and x87 canaries to the GUI22 timer specimen.
- Corrected GUI20 feature gates so GUI22 dispatch is not pulled into a GUI20-only profile. Added test-only `cfg` gates around both GUI22 desktop quiescence marker references; this fixed the normal GUI22 production build without enabling test behavior.
- Made the IRQ queue's serialized single-producer assumption explicit in the API's unsafe contract; added sustained wraparound and accounted-overflow cases.
- Corrected the GUI22 budget observer ordering so relaunch cannot outrun observation of the prior termination; acceptance thresholds were not changed.
- Deferred C-03/D-03 rather than adding architecture or compatibility scope.

No charter, architecture-decision, or contract document was changed. No GUI-23, new ABI/IPC, distinct-image loader, storage write path, compatibility target or hardware target was added.

## Final-source evidence

Final implementation source SHA is `ef08b3197ec621be492f850e6f146b62ec6f29d8`. Final source tree is `2bd03afefdd675c9a0eca6c6de77bc49e2d1aea7`. Build and run evidence is in [`docs/evidence/PROTOOS-POLISH-03/`](../../evidence/PROTOOS-POLISH-03/README.md).

| Gate | Source | Result |
| --- | --- | --- |
| Kernel host tests | `ef08b319…` | **176 passed** (`kernel-host-tests-ef08.log`). |
| GUI host tests | `ef08b319…` | **110 passed** (`gui-host-tests-ef08.log`). |
| GUI formatter check | `ef08b319…` | **FAIL**: three rustfmt-only hunks in `gui/src/applications/dos.rs` lines 35, 195 and 207; file is unrelated to this remediation and was not modified. |
| GUI22 direct and timer-preemption package | `ef08b319…` | **PASS**: baseline, combined, segment-limit, released-page, stale-selector, fault-with-open-file, preempt-kernel-termination and preempt-fault-containment. Each timer case observed 240 timer IRQs; involuntary switches were 221 and 117. The package validator alone reports its desktop gate as partial; the separate final-source desktop gate below passes the same G08 lifecycle scope. |
| GUI22 desktop normal build | `ef08b319…` | **PASS**; effective features contain only `kernel/gui22-desktop`. Artifact SHA-256 `f48db144b6e33414921b1de3d5041325ab8dd5198db7f0bb93b041184ba57df6`. |
| GUI22 desktop test build | `ef08b319…` | **PASS**; features are explicitly `kernel/gui22-desktop,kernel/gui22-test`, with approved FAT image hash above. |
| GUI22 20-cycle lifecycle and CPU-state test | `ef08b319…` | **PASS**: concurrent progress; context 1 terminated 20 times and slot relaunched 19 times; 23 windows opened/closed; keyboard IRQ and key decoding pass; pointer handled 138 events/2,016 IRQ bytes, 0 drops; kernel-state checks 0 failures; 0.5-second timer quiet interval and unchanged timer count. Peak QEMU working set 92,577,792 bytes; guest static machine model 1,049,224 bytes, guest RAM 1 MiB. |
| Invalid saved RIP, invalid saved RSP, 129th DPMI call | `ef08b319…` | **PASS**, each with cleanup, context-1 relaunch and surviving-peer progress. |
| M-01/M-02/M-03/M-04, normal GUI and FAT desktop, GUI07–11, GUI20/21, R11, rollback/negative cases | `1936c01cd1aed9a5081493e896f712bfc535f02b` | **PASS** as the integrated regression matrix before the final specimen-only dual-pattern addition and production cfg-gate correction. The final-source GUI22-specific suite, production build and host suites above cover those last changes. M-04 app bytes match the approved artifact hashes; its WSL fixture environment could not mount a missing `ext4.vhdx`, so the exact binaries were rebuilt with local Clang/LLD and independently hash-checked. |

The ordinary x86-64 QEMU boot baseline also passed inside the final-source GUI22 package. The direct package's report states that its host-side validator checks markers and metrics rather than CPU register snapshots; the desktop guest specimen performs the distinct per-context CPU-state comparisons, and the state-observation validator independently checks raw initial and kernel-return state. These are host/QEMU results only; no physical hardware or calibrated energy measurement was performed. No performance-efficiency conclusion is drawn from the QEMU working-set sample. REM-01 F-03 remains open for architectural state outside the explicit witnesses in this report.

## Approved decisions and open questions

Work respected AD-003 (memory isolation and authority), AD-005/AD-009 (evidence-led incremental work), AD-008 (bounded core/auxiliary boundary), AD-010 (resource ownership/lifecycle), AD-011 (source-attributed evidence), AD-012 (responsive/fair scheduling), AD-018 (bounded execution lifecycle) and AD-021 (bounded GUI22 profile). No decision was silently reinterpreted and no architecture approval was needed for the scoped fixes. The existing open questions on broader execution, lifecycle, IPC, ABI and isolation remain open (including OQ-3/4/5/6/23/30).

## Recommendation for POLISH-04

Keep POLISH-04 limited to approved desktop quality, typography and display integration. Begin from the normal production GUI profile and current desktop acceptance, measure visual/layout changes at the supported QEMU modes, and retain the GUI22 test/production feature separation. Keep GUI-23 suspended unless the owner separately approves its scope. Obtain calibrated energy or physical-device measurements before making power-efficiency claims.
