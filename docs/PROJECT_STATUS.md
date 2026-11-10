# ProtoOS — Project Status Index

**Updated:** 2026-11-10
**Status:** AD-018 and AD-019 are registered on `main`; M-03 is integrated at `5ff90d29838008b060821b124c1e8cb9691a2f0c`. M-04 is integrated on `main` at `e4ad6db2a8742e481247f33f56f45a82e6cc0838`; its owner-authorised G0–G12 scope is complete with local and hosted evidence. M-05 is not authorised. See the M-04 milestone report for exact source revisions, workflow runs, artifact, and the retried M-03 validator-order failure.

## Storage readiness and owner authorization (2026-11-10)

- **R-06:** Review source `07f1825ccb33c567d209810d5a89e1e469a649bf`; documentation review complete, no FAT/kernel changes in that review.
- **AD-020:** Explicitly owner-approved on 2026-11-10, registered with the R-06 documentation package. Approval is scope only: portable, bounded read-only FAT16/FAT32 foundation, temporary ramdisk transport and mandatory CR3/reserved-frame/writable-alias safety gate.
- **S-01:** Owner-authorized from `d1bbc9b6b9cf7b9a2f3c207413fccd8b8fad78f8`; isolated branch `milestone/s01-shared-fat-readonly`. Initial implementation: `96ac64a01bb787462b790a877921d2681207daeb`. Review-correction source: `dfa7aaed80cace94e842f853f600bc46a0a74b55`; report/status evidence commit: `abececb3c13202822c8102b8a9590525137b7a23`. Hosted S-01 workflow passed on PR head `abececb3c13202822c8102b8a9590525137b7a23`, including G0, 21 × 3 QEMU cases, strict validator controls and unchanged M-01–M-04 regressions ([run 42872043948 and artifact](https://github.com/GeoBot985/ProtoOS/actions/runs/42872043948)). Dedicated M-01–M-03 and retried M-04 PR workflows passed. PR #11 remains open for independent acceptance; S-01 is not integrated. Final-source and historical resource measurements are separately identified in the report. S-02 remains unauthorized.
- **S-02:** NOT AUTHORIZED. Requires independently reviewed/integrated S-01 and a separate owner decision. No writable FAT code, physical block driver or persistent storage claim.

## Current development stage

- **Approved architecture:** AD-016 records the bounded M-01 foundation; AD-017 approves the bounded M-02 memory-lifecycle scope; AD-018 approves only the bounded M-03 two-task execution/event experiment. Each implementation required its separate owner-issued goal; broader architecture questions remain open.
- **Prototype Portfolio:** Independent host experiments and R-01 evidence synthesis remain isolated from production source.
- **M-00:** Completed x86-64 QEMU bootstrap/isolation experiment on milestone/m00-native-bootstrap-isolation. Not a production kernel.
- **P-09:** Completed hosted native service-boundary experiment on prototype/p09-native-service-boundary. Not a production service/IPC implementation.
- **M-01:** Completed on main at `2bf463556d68ef157042bf03d58352e4ae04c3b1`. Local and hosted build, validator and three QEMU runs pass; final main regression run [42637280996](https://github.com/GeoBot985/ProtoOS/actions/runs/42637280996) and documentation-integrity run [42637281007](https://github.com/GeoBot985/ProtoOS/actions/runs/42637281007) passed.
- **M-02:** Completed under AD-017 at implementation commit `f3578451ba85e86c9cd41a8bec2543048c86a718` on `main`. Local and hosted G0–G7 evidence, including three integrated-main QEMU boots, is recorded in `docs/milestones/M-02-MEMORY-LIFECYCLE.md`. It adds no public memory API; M-03 has its separate AD-018 authority and owner-issued goal.
- **M-03:** AD-018 bounded implementation is integrated on `main` by PR #4. Local and hosted checks passed: three cold QEMU boots each in standard, idle and fault modes, plus independent M-01/M-02 regressions. See `docs/milestones/M-03-EXECUTION-LIFECYCLE.md` for run/artifact links and limitations.
- **M-04:** AD-019 is registered as APPROVED — SCOPE ONLY; the owner separately issued implementation. M-04 is integrated on `main` (PR #7 implementation, PR #8 workflow correction). The hosted run on main SHA `e4ad6db2a8742e481247f33f56f45a82e6cc0838` passed 12/12 native boots, 6/6 rollback injections, M-01/M-02 regressions and 9/9 M-03 runs on retry; the artifact contains raw logs and structured evidence. G0–G12 are complete. See `docs/milestones/M-04-NATIVE-APPLICATION.md`.
- **Independent review:** Private GitHub repository GeoBot985/ProtoOS; inspect pushed commits and workflow artifacts directly.

## Evidence index

| Claim | Evidence | Status |
|---|---|---|
| Founding philosophy and approved architecture | docs/FOUNDING_CHARTER.md; docs/ARCHITECTURE_DECISIONS.md | Recorded |
| Development strategy and unresolved choices | docs/DEVELOPMENT_PLAN.md; docs/OPEN_QUESTIONS.md | Recorded; OQ details remain open |
| E-01A Windows specimen and Wine 11.0 Ubuntu baseline | docs/experiments/E-01A-WINE-DEPENDENCIES.md; docs/LOCAL_WSL_WINE.md | PASS; does not demonstrate a ProtoOS Wine host |
| P-01 DOS host | docs/experiments/P-01-DOS-HOST.md; prototypes/dos-host/ | PASS; isolated emulator experiment |
| P-02 through P-09 and R-01 | corresponding remote branches prototype/p02 through prototype/p09 and review/r01-portfolio-synthesis | Independent experiments/synthesis; not production integrations |
| M-00 x86-64 QEMU isolation | milestone/m00-native-bootstrap-isolation; docs/milestones/M-00-NATIVE-ISOLATION.md | PASS; isolated experiment |
| M-01 bootable kernel | main at `2bf463556d68ef157042bf03d58352e4ae04c3b1`; docs/milestones/M-01-KERNEL-FOUNDATION.md | G0–G6 PASS; final main regression run 42637280996 passed |
| M-02 memory ownership/lifecycle | main at implementation commit `f3578451ba85e86c9cd41a8bec2543048c86a718`; docs/milestones/M-02-MEMORY-LIFECYCLE.md | G0–G7 PASS; integrated-main M-02 run 42685967794 and M-01 regression run 42685967462 passed |
| M-03 execution/event lifecycle | main `5ff90d29838008b060821b124c1e8cb9691a2f0c`; docs/milestones/M-03-EXECUTION-LIFECYCLE.md | G0–G11 PASS; local, PR and main M-01/M-02/M-03 checks passed; artifacts retained |
| M-04 native application loading/execution | `main` at `e4ad6db2a8742e481247f33f56f45a82e6cc0838`; docs/milestones/M-04-NATIVE-APPLICATION.md | G0–G12 PASS; hosted M-04 12/12, rollback 6/6 and M-01/M-02/M-03 regression pass; artifact retained |
| S-01 shared read-only FAT16/FAT32 | `milestone/s01-shared-fat-readonly` review-correction source `dfa7aaed80cace94e842f853f600bc46a0a74b55`; report/evidence head `abececb3c13202822c8102b8a9590525137b7a23`; docs/experiments/S-01-FAT-READONLY.md | G0, 21 × 3 QEMU cases, strict marker controls and M-01–M-04 regressions PASS on hosted workflow [42872043948](https://github.com/GeoBot985/ProtoOS/actions/runs/42872043948); independent review pending in open PR #11; not integrated |
| Production QEMU boot on main | Same tested source SHA; hosted M-01 QEMU regression | PASS for the bounded M-01 x86-64 QEMU test path; not bare-metal evidence |

## M-01 scope boundary

The goal covers a Rust-first no_std x86-64 QEMU boot, supervisor page tables, GDT/TSS/IDT and exception handling, two fixed CPL3 test contexts, memory isolation, fault containment and automated regression checks.

It does not implement a production scheduler, dynamic processes, permanent syscall ABI, general resource manager, IPC/service system, driver framework, filesystem, networking, GUI, Wine host, ARM64 or physical-device support. M-02 remains bounded by AD-017, M-03 by AD-018, and M-04 by AD-019 plus its separate owner-issued implementation goal. No broader scheduler/process/API policy or M-05 work is authorized.

## Reporting convention

This index does not prove a feature works. Use the exact source commit, workflow run/artifacts and reproducible commands in the milestone report. A documentation-integrity job is not OS build or boot evidence.
