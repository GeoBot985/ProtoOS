# M-01 — Integrated Kernel Bootstrap and Isolation Foundation

**Status:** M-01 INTEGRATED ON MAIN — G0–G6 PASS LOCALLY AND IN HOSTED CI
**Authorisation:** AD-016 on main at 1a14efd16b30c1a99edd1efb2f89880b198513bd, followed by the owner’s separately issued conditional M-01 goal
**Initial main:** 1a14efd16b30c1a99edd1efb2f89880b198513bd
**Implementation branch:** milestone/m01-kernel-foundation
**Target:** x86-64 QEMU, pc-i440fx-8.2, qemu64, one TCG vCPU, 256 MiB

## Goal and boundaries

M-01 establishes the first integrated Rust-first no_std ProtoOS kernel foundation for the approved x86-64 QEMU target. It covers boot into ProtoOS-controlled code, supervisor page tables, GDT/TSS/IDT and exceptions, two fixed CPL3 contexts with separate roots and private code/data/stack pages, hardware-enforced memory permissions, bidirectional continuation after peer faults, and automated regression verification.

The fixed trap numbers, context handoffs, page layouts and probe payloads exist only to test this foundation. They do not select a permanent syscall ABI, process abstraction, scheduler, resource/capability representation, IPC, service model or native application contract.

AD-003, AD-005, AD-007, AD-009, AD-010, AD-011, AD-012, AD-013, AD-014, AD-015 and AD-016 apply. The pre-existing open questions remain open except for the M-01 scope selections already recorded by AD-016 in OQ-7, OQ-25 and OQ-26. No decision register or architecture contract was changed during implementation.

## Reference provenance and adaptation

M-00 reference branch: milestone/m00-native-bootstrap-isolation, final report/evidence commit 12614a86f02bf650d1c797276f1a7494e0820380; the tested reference source commit recorded by its report is 825e44dc898157072da46c6244a55ac903593eb8.

P-09 reference branch: prototype/p09-native-service-boundary, final evidence commit 238f5f801913cf1eaab4c79bf421c9dd0d66c06d; its three-run source commit is dc14253a686bf27a0aecf7fc19e47d03bcf01f86. M-01 uses M-00 only as reviewed reference code for the bootloader transition, page-table construction, GDT/TSS/IDT, exception entry and fixed user probe mechanics. P-09 was reviewed as evidence but its service/authority mechanisms were not imported. Neither branch was merged, and no prototype branch history was brought into main.

The adapted code is organized under kernel/core/src/arch/x86_64/. The central test flow remains small and invokes this backend directly; no unused cross-platform abstraction was added. The kernel and BIOS image builder are separate workspace packages under the top-level kernel/ tree.

## Implemented capabilities

- A locked Rust nightly no_std x86-64 kernel binary and pinned rust-osdev BIOS boot-image builder.
- COM1 serial diagnostics and QEMU isa-debug-exit with success status 33.
- A ProtoOS-owned CR3 root with supervisor-only kernel, physical-memory and stack mappings; CR0.WP is enabled and its root read back.
- GDT, TSS, ring-0 and double-fault stacks, IDT exception entries, privilege transition and fixed completion/probe traps.
- Two static isolated address spaces with separate CR3 roots, six distinct private code/data/stack frames, supervisor-only inherited mappings, and executable/read-only code plus writable/NX data and stack.
- Per-context authorised private reads and writes, cross-context read/write denial and supervisor-page read/write denial.
- Exact page-fault provenance validation in the guest, followed by protected peer continuation in each direction and sentinel checks.

This is fixed test execution under one supervisor-directed sequence. It is not a production scheduler, dynamic task manager, general allocator or process-creation system.

## Source layout and dependency provenance

- kernel/core/src/main.rs — boot orchestration and the fixed M-01 verification sequence.
- kernel/core/src/arch/x86_64/boot.rs — CPU mode checks, x86 serial output and QEMU exit.
- kernel/core/src/arch/x86_64/paging.rs — supervisor and user page-table setup.
- kernel/core/src/arch/x86_64/exceptions.rs — descriptors, interrupt/exception entry and fault dispatch.
- kernel/core/src/arch/x86_64/contexts.rs — fixed context frames and probe instructions.
- kernel/image/ — BIOS disk-image packaging.
- kernel/scripts/ and kernel/tests/ — repeatable build/QEMU harness and acceptance validator.
- kernel/THIRD_PARTY_NOTICES.md — pinned bootloader versions and license information.
- kernel/Cargo.lock and kernel/rust-toolchain.toml — dependency and toolchain pins.

The bootloader and bootloader_api are both 0.11.17, MIT OR Apache-2.0. The M-00 report records the validated upstream bootloader source commit ec8a8b4b59bd94f3c0280adc1bcdae530251b003. No external source tree or generated binary is checked in.

## Safety review and limitations

Reviewed unsafe boundaries include CR0/CR3/CR2/MSR access; GDT/IDT loads; ISR stack and register preservation; iretq entry; fixed page-table pointers; physical address translation through the bootloader mapping; packed descriptor access; and page-aligned static frames. The fixed execution assumes one CPU, interrupts disabled during test transitions, static frame lifetimes for the full boot, the pinned BootInfo mapping offsets, and no concurrent mutation. The kernel validates required bootloader mapping entries and stack bounds before replacing CR3, checks the new CR3 root, uses supervisor U/S permissions for inherited mappings, and verifies expected user page permissions before entry.

This QEMU result does not establish SMP/TLB shootdown, DMA/IOMMU isolation, physical hardware behavior, firmware variation, speculative/side-channel safety, resource-exhaustion handling, arbitrary address-space configurations, complete memory safety or a production hostile-code security proof. No scheduler, resource manager, permanent syscall ABI, IPC, shared-memory service, general driver framework, filesystem, networking, GUI, Wine support, ARM64/Pi support or physical-device support is implemented.

## Verification procedure

Run from kernel/ on Ubuntu 24.04/WSL2 with the pinned nightly-2026-11-08 toolchain, x86_64-unknown-none, QEMU 8.2.2 and Python 3.12:

- export PATH="$HOME/.cargo/bin:$PATH"
- set PROTOOS_M01_SOURCE_SHA to the exact Windows Git revision being built
- python3 scripts/build.py
- python3 -m unittest discover -s tests -v
- python3 scripts/run_qemu.py --runs 3 --timeout 20

The build script uses cargo -Z bindeps build --locked --release, verifies the pinned rustc commit and target, and writes Cargo target data and the BIOS image beneath /home/geo/.cache/protoos-m01 by default. The QEMU runner requires exactly three runs, caps each timeout at 60 seconds, and enforces QEMU 8.2.2. It captures the command/configuration, image SHA-256, raw serial transcript, raw QEMU stdout and stderr, exit status and structured JSON outside the source tree. The committed positive-control transcript is kernel/tests/fixtures/m01-g4-run.txt; it came from an actual QEMU guest run.

The validator checks required markers exactly once and in sequence, two distinct CR3 roots, distinct private/supervisor frames, all 12 test IDs exactly once in order, all eight expected vector-14/CPL3/CR2/error tuples, user completion order B/A/A/B after the corresponding faults, sentinel integrity, no failure/panic marker, and QEMU debug-exit 33. Seventeen host-side unit tests cover the captured positive case and negative controls for missing/duplicate/fabricated success, wrong exit status, wrong fault address/error/CPL, duplicate frames, missing peer continuation, reordering, premature completion, panic and timeout.

## Local verification observed

The local repeatable build and three-run verification used Ubuntu 24.04.5 under WSL2, Rust rustc 1.102.0-nightly (f5cedb83a 2026-11-07), Cargo 1.102.0-nightly, and QEMU 8.2.2 (Ubuntu package 1:8.2.2+ds-0ubuntu1.18). The configured guest was pc-i440fx-8.2/qemu64/TCG, one vCPU, 256 MiB, with no network. A clean Linux-filesystem Cargo cache build produced a 2,589,696-byte BIOS image with SHA-256 ec7cc4fe613755023b0d0be0cb7040c3e8a97fd735f576f55c7865e7a525d20d. All three runs passed and exited with status 33. All 17 validator tests passed. The current test transcript and JSON/run logs are reproducible with the commands above; generated artifacts remain outside the tracked source tree.

The kernel ELF section-size measurement from the local build was text=31,785 bytes, data=1,384 bytes, bss=134,288 bytes (total 167,457 bytes). The guest was configured with 256 MiB RAM. These are image/static-section measurements only; physical RAM use, idle wakeups, latency, power and energy were not measured.

The first compile attempts exposed a missing host image-package target and, after moving architecture-specific routines, a missing semicolon/import. Those ordinary build errors were corrected. Subsequent locked clean and incremental builds succeeded. No failure is being reported as a pass.

## Automated regression and integration record

The workflow is .github/workflows/m01-qemu-regression.yml. It is path-filtered for kernel and milestone-report changes; runs on relevant pull requests, pushes to milestone/m01-kernel-foundation and main, and manual dispatch; uses Ubuntu 24.04, pinned Rust/QEMU and action commit SHAs; has a 30-minute job timeout; runs locked build, all validator tests and three QEMU boots; and uploads image/build metadata plus raw logs for 30 days.

Hosted branch result: PASS on source SHA `1905bd0fa4c14363cd4650e8ea6d8fa2c94d04f7`, workflow run [42636225212](https://github.com/GeoBot985/ProtoOS/actions/runs/42636225212). Formatting, pinned locked build, all 17 validator tests, three independent QEMU boots, and evidence upload passed. The evidence-recording branch commit `2bf463556d68ef157042bf03d58352e4ae04c3b1` passed the same regression in [run 42636763581](https://github.com/GeoBot985/ProtoOS/actions/runs/42636763581). After final scope review, the branch was fast-forwarded to main. Integrated-main source SHA `2bf463556d68ef157042bf03d58352e4ae04c3b1` passed formatting, pinned locked build, all 17 validator tests, three independent QEMU boots and evidence upload in [run 42637280996](https://github.com/GeoBot985/ProtoOS/actions/runs/42637280996). Documentation integrity passed in [run 42637281007](https://github.com/GeoBot985/ProtoOS/actions/runs/42637281007); that workflow is not OS build/boot evidence.

## Gate status

| Gate | Current result | Evidence |
|---|---|---|
| G0 — Authority and source isolation | PASS | AD-016 present on main; owner separately issued the conditional goal; separate M-01 worktree; M-00 and P-09 branches unchanged. |
| G1 — Maintainable build and boot | PASS | Pinned locked build; clean Linux-cache image; three local QEMU boots; hosted regression passed on `1905bd0fa4c14363cd4650e8ea6d8fa2c94d04f7`. |
| G2 — Memory/privilege foundation | PASS locally | ProtoOS CR3/root check; supervisor U/S permissions; GDT/TSS/IDT; ring transitions; verified CPU fault provenance. |
| G3 — Two protected contexts | PASS locally | Distinct roots/frames; positive private operations; eight enforced negative accesses; sentinels intact. |
| G4 — Fault containment | PASS locally | A faults then B completes; B faults then A completes; both return to supervisor test control. |
| G5 — CI and evidence integrity | PASS | Local and hosted validation passed; hosted run 42636225212 uploaded raw build and boot artifacts. |
| G6 — Controlled main integration | PASS | Fast-forward only from authorized main baseline `1a14efd16b30c1a99edd1efb2f89880b198513bd` to `2bf463556d68ef157042bf03d58352e4ae04c3b1`; final main regression run 42637280996 passed. |

## Remaining questions and next integration

AD-016's x86-64 target, repository baseline and bounded scope remain the only approved M-01 choices. The permanent syscall/native ABI, process creation, scheduler, general allocator, resource/capability representation, IPC/service model, driver ABI and all subsequent platforms/subsystems remain open and out of scope.

M-01 is complete at the integrated main SHA above. Stop here; M-02 and later work require separate approval.
