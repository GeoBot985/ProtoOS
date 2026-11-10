# ProtoOS — Project Status Index

**Updated:** 2026-11-10
**Status:** AD-018 is registered on main at `008d70d9135e42c1e63f02433e5ef013f7cd7972`. The owner separately issued M-03. Bounded M-03 implementation and local G0–G10 validation are complete on `milestone/m03-execution-lifecycle` at tested source `2a97de1f69665b3b2037b8c2b4e6813bc1572a89`; hosted CI, review and main integration remain pending.

## Current development stage

- **Approved architecture:** AD-016 records the bounded M-01 foundation; AD-017 approves the bounded M-02 memory-lifecycle scope; AD-018 approves only the bounded M-03 two-task execution/event experiment. Each implementation required its separate owner-issued goal; broader architecture questions remain open.
- **Prototype Portfolio:** Independent host experiments and R-01 evidence synthesis remain isolated from production source.
- **M-00:** Completed x86-64 QEMU bootstrap/isolation experiment on milestone/m00-native-bootstrap-isolation. Not a production kernel.
- **P-09:** Completed hosted native service-boundary experiment on prototype/p09-native-service-boundary. Not a production service/IPC implementation.
- **M-01:** Completed on main at `2bf463556d68ef157042bf03d58352e4ae04c3b1`. Local and hosted build, validator and three QEMU runs pass; final main regression run [42637280996](https://github.com/GeoBot985/ProtoOS/actions/runs/42637280996) and documentation-integrity run [42637281007](https://github.com/GeoBot985/ProtoOS/actions/runs/42637281007) passed.
- **M-02:** Completed under AD-017 at implementation commit `f3578451ba85e86c9cd41a8bec2543048c86a718` on `main`. Local and hosted G0–G7 evidence, including three integrated-main QEMU boots, is recorded in `docs/milestones/M-02-MEMORY-LIFECYCLE.md`. It adds no public memory API; M-03 has its separate AD-018 authority and owner-issued goal.
- **M-03:** AD-018 bounded implementation is locally verified on `milestone/m03-execution-lifecycle`; three cold QEMU boots each passed in standard, idle and fault modes, with independent M-01/M-02 local regressions passing. See `docs/milestones/M-03-EXECUTION-LIFECYCLE.md`. Hosted CI/review/integration are pending; no M-04 work is included.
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
| M-03 execution/event lifecycle | milestone/m03-execution-lifecycle at locally tested source `2a97de1f69665b3b2037b8c2b4e6813bc1572a89`; docs/milestones/M-03-EXECUTION-LIFECYCLE.md | G0–G10 local PASS; three boots per mode and M-01/M-02 regressions passed; hosted CI and main integration pending |
| Production QEMU boot on main | Same tested source SHA; hosted M-01 QEMU regression | PASS for the bounded M-01 x86-64 QEMU test path; not bare-metal evidence |

## M-01 scope boundary

The goal covers a Rust-first no_std x86-64 QEMU boot, supervisor page tables, GDT/TSS/IDT and exception handling, two fixed CPL3 test contexts, memory isolation, fault containment and automated regression checks.

It does not implement a production scheduler, dynamic processes, application loader, permanent syscall ABI, general resource manager, IPC/service system, driver framework, filesystem, networking, GUI, Wine host, ARM64 or physical-device support. M-02 remains bounded by AD-017 and M-03 by AD-018. No broader scheduler/process/API policy or M-04 work is authorized here.

## Reporting convention

This index does not prove a feature works. Use the exact source commit, workflow run/artifacts and reproducible commands in the milestone report. A documentation-integrity job is not OS build or boot evidence.
