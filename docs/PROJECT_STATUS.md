# ProtoOS — Project Status Index

**Updated:** 2026-11-26
**Status:** M-03, M-04 and S-01 are integrated on `main`; M-05 and S-02 remain unauthorized. ProtoOS Retro R3 is separately owner-authorized as an isolated experiment on `goal/retro-r2-compat32`, not as a production/main change. Hosted R3 G0–G5 evidence passed across R3 run `45774875484` and the affected S-01/M-01–M-04 regression run `45773626148`; the implementation PR is prepared for independent review. See the R3 execution report for tested SHAs, artifacts, limitations and review status.

## Storage readiness and owner authorization (2026-11-10)

- **R-06:** Review source `07f1825ccb33c567d209810d5a89e1e469a649bf`; documentation review complete, no FAT/kernel changes in that review.
- **AD-020:** Explicitly owner-approved on 2026-11-10, registered with the R-06 documentation package. Approval is scope only: portable, bounded read-only FAT16/FAT32 foundation, temporary ramdisk transport and mandatory CR3/reserved-frame/writable-alias safety gate.
- **S-01:** Owner-authorized from `d1bbc9b6b9cf7b9a2f3c207413fccd8b8fad78f8`; implementation branch `milestone/s01-shared-fat-readonly`. Final reviewed source head `904cdfb853ea1af5bad339362180fa28e9224f47` was integrated by [PR #11](https://github.com/GeoBot985/ProtoOS/pull/11) at merge commit `1746d7fa79ae117ff502722aa94ad9c61f06aacc`. The integrated-main M-01, M-02, M-03, and M-04 workflows passed on that exact merge SHA (runs [42888520650](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520650), [42888520605](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520605), [42888520824](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520824), [42888520656](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520656)); documentation integrity also passed ([42888520401](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520401)). M-03's first main run hit a noncooperative/event-order validator failure; attempt 2 passed on the same source SHA. Final-source and historical resource measurements are separately identified in the report. S-02 remains unauthorized.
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
- **Retro R2:** Owner-authorized, isolated 32-bit CPL3 compatibility-mode proof based on goal commit `d5da0e803432d1892558d724d39e84ebb1c8ef31`. The M-03 validator ordering correction and bounded Ubuntu package retry helper are in `d20964989174e8e4d707b3ba8a14099b9f445beb`; no pinned toolchain versions, kernel scheduling code, or acceptance requirements changed. Local R2 passed 18/18 boots; S-01 passed G0 3/3 and FAT/corruption 63/63; M-01 3/3, M-02 3/3, M-03 9/9 and M-04 12/12 plus 6/6 rollback injections passed. Final hosted PR-head `1e67e5e69290acc0cb6a859f4dbb4bacc2a5177d` passed [R2](https://github.com/GeoBot985/ProtoOS/actions/runs/43065614784), [S-01 and unchanged M-01–M-04 regressions](https://github.com/GeoBot985/ProtoOS/actions/runs/43065614467), standalone [M-01](https://github.com/GeoBot985/ProtoOS/actions/runs/43065614580), [M-02](https://github.com/GeoBot985/ProtoOS/actions/runs/43065614749), [M-03](https://github.com/GeoBot985/ProtoOS/actions/runs/43065614961), [M-04](https://github.com/GeoBot985/ProtoOS/actions/runs/43065614452) and [documentation integrity](https://github.com/GeoBot985/ProtoOS/actions/runs/43065614987); raw artifacts are attached to the R2 and S-01 workflow runs. Earlier Ubuntu mirror DNS failures were setup-only and are superseded by this completed passing matrix. The correction is confined to `goal/retro-r2-compat32`; `main` remains untouched. R3 is separately owner-authorized as a bounded PE32 execution experiment; no DOS, Windows API service, permanent PE/Win32 interface, or R4 is authorized. Full local raw evidence is indexed in `docs/retro/evidence/r2-def077725242f37141cbbfadfc116fcc93f80c7e/regressions/m03-order-correction/local-d209649/`. See `docs/retro/R2-COMPAT32-EXECUTION-REPORT.md` and `docs/retro/R2-COMPAT32-DECISION-DOSSIER.md`.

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
| S-01 shared read-only FAT16/FAT32 | Integrated on `main` at `1746d7fa79ae117ff502722aa94ad9c61f06aacc`; final reviewed source head `904cdfb853ea1af5bad339362180fa28e9224f47`; docs/experiments/S-01-FAT-READONLY.md | G0 and 21 × 3 QEMU cases passed on PR; integrated-main M-01–M-04 regression workflows and documentation integrity passed on merge SHA (runs 42888520650, 42888520605, 42888520824 attempt 2, 42888520656, 42888520401) |
| Retro R3 native PE32 execution | `codex/retro-r3-pe32-implementation`; docs/retro/R3-PE32-EXECUTION-REPORT.md | G0–G5 hosted evidence passed; final PR-head CI and independent review remain the integration gate |
| Production QEMU boot on main | Same tested source SHA; hosted M-01 QEMU regression | PASS for the bounded M-01 x86-64 QEMU test path; not bare-metal evidence |

## M-01 scope boundary

The goal covers a Rust-first no_std x86-64 QEMU boot, supervisor page tables, GDT/TSS/IDT and exception handling, two fixed CPL3 test contexts, memory isolation, fault containment and automated regression checks.

It does not implement a production scheduler, dynamic processes, permanent syscall ABI, general resource manager, IPC/service system, driver framework, filesystem, networking, GUI, Wine host, ARM64 or physical-device support. M-02 remains bounded by AD-017, M-03 by AD-018, and M-04 by AD-019 plus its separate owner-issued implementation goal. No broader scheduler/process/API policy or M-05 work is authorized.

## Reporting convention

This index does not prove a feature works. Use the exact source commit, workflow run/artifacts and reproducible commands in the milestone report. A documentation-integrity job is not OS build or boot evidence.
