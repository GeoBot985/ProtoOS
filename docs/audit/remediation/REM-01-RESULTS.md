# REM-01 results

Runtime candidate: `57d57aa18307424e76bb38aaba06e60e8c1330ca`. Git tree: `5bb78d714bcc5beb144e57a323be65f8e8797f2d`. The candidate was committed before building and the tracked tree was clean. The diff from audit baseline `e44d6407` contains only verification tooling, tests and the earlier README update. The report and evidence follow the candidate in a separate commit.

## F-03 — OPEN for REM-04

| Transition | Specimen observations | Kernel and host evidence |
| --- | --- | --- |
| Voluntary INT 82h yield and user resume | The fixture checks EAX and EBX against private data, low 32 bits of XMM0, and equality of x87 ST0/ST1. ECX drives the loop. | The kernel reports context IDs and witness markers. The host checks 200 ordered yields and switches, distinct CR3/LDT values, and per-context cleanup. |
| Timer interrupt and user resume during CPU-bound work | The fixture checks EDI, EBP, ESP, an FS-relative memory value, low 32 bits of XMM0 and x87 ST0/ST1 equality, then writes a witness word. | The kernel records a witness after seeing the guest word and positive progress. The host checks markers, hardware-origin reports, timer/EOI/switch counts, progress, resource counters and the disposition for each scenario. |
| Desktop context switch and return to desktop | The runner samples serial progress, lifecycle and input observations. | The host drives QMP input and compares the sampled PIC state with QMP. There is no independent desktop continuation register snapshot. |

The source for the specimen checks is `fixtures/retro-gui22-app.asm`. The existing markers cover selected values and control paths. They do not establish every GPR, segment, control register, xstate component, fresh context state, or kernel continuation state independently. The preemption summary explicitly identifies these as reported witnesses. REM-04 can attach host-readable before/after observations through the existing named raw output records and compare them using the explicit profile checks. Use separate context and transition identifiers and expected/observed values for each state component. Final state coverage and mutation acceptance remain with REM-04.

## Host verification

Eighteen targeted Python tests passed on the candidate: nine GUI-22 tests, one host-evidence attribution test, and eight existing M-02 evidence tests. The checks rejected a stale image, wrong source or build mode, tracked source and docs-fixture edits before launch, missing required preemption scenarios, missing desktop report or serial capture, corrupted execution artifacts, and modified FAT image and manifest. Missing M-02 host evidence produced NOT RUN or UNVERIFIED depending on whether the record itself was absent. The fresh M-02 host binary passed eight Rust tests. Three fresh baseline boots passed M-01/G4 and M-02 validation using the same baseline image retained with the direct package.

The historical GUI-22 preemption package also passed its behavioral profile. Its legacy FAT metadata remains UNVERIFIED. The historical desktop package lacks the new execution manifest and cannot establish exact-source build provenance under the new checks.

The offline CLI accepts a manifest path and the independently expected commit/tree IDs:

```text
python kernel/scripts/verify_gui22_provenance.py MANIFEST --source-sha COMMIT --source-tree TREE
python kernel/scripts/verify_gui22_qemu.py --evidence PACKAGE --source-sha COMMIT --profile preemption
python kernel/scripts/verify_gui22_qemu.py --evidence PACKAGE --source-sha COMMIT --profile desktop
```

Evidence captures support checking the stated bytes and metadata. The manifest is not a signature or an independent attestation of the build host. QEMU command strings preserve the original Windows paths. Reproducing the run requires setting paths for the new workspace. No additional architecture decisions were made. AD-011 governs evidence attribution and AD-021 bounds the tested GUI configuration. The open execution, memory and isolation questions remain open. Process memory counters in the desktop evidence describe the QEMU process in this run. They do not establish hardware power or resource efficiency.

## Fresh acceptance

| Finding | Status | Evidence |
| --- | --- | --- |
| F-01 | PASS | The fresh direct and desktop images matched the candidate commit, tree, build modes and image hashes. The standalone verifier accepted the fresh desktop manifest and rejected a temporary copy with modified serial bytes, exit code 1. The desktop manifest's build-time FAT hash matched the single retained FAT image. |
| F-02 | PASS | Offline validation passed all five direct specimens, both required preemption cases and the baseline. The desktop profile validated the newly generated run label and its execution manifest. |
| F-03 | OPEN | Scope and observation types are documented above. |
| F-04 | PASS | The fresh direct package passed separate FAT image and manifest checks. The fresh M-02 result reported host PASS from the recorded execution of eight tests and also validated all three guest runs. |

The QEMU 11.1.0 desktop run completed 20 terminations and 19 slot reuses, with 23 windows opened and closed, responsive keyboard and mouse input and a quiescent timer. Peak QEMU working set was 92,127,232 bytes. Maximum sampled QEMU private memory was 1,665,646,592 bytes. Both direct preemption cases recorded 240 timer IRQs and 221 involuntary switches. The direct segment-limit case used WHPX after the TCG diagnostic. Its TCG serial trace is retained alongside the accepted WHPX capture.

The first desktop setup stopped before QEMU because the default fixture path did not exist in this worktree. The accepted run used the tracked lifecycle fixture explicitly and supplied the FAT build input. See the raw observations and manifest in [the desktop evidence](rem-01-evidence/desktop/), the direct profile results in [the direct evidence](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/audit/remediation/rem-01-evidence/direct/summary.json), and [the M-02 results](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/audit/remediation/rem-01-evidence/m02/m02-results.json).

The retained evidence totals 26412993 bytes across the three packages and offline results. The failed setup image (4,686,848 bytes) was removed. The baseline image is retained once and referenced by hash from M-02. The disposable mutation directory was removed by the test. Two reusable build caches occupied 1,867,063,330 bytes at measurement, including their staging outputs. Allowance consumption was unavailable.
