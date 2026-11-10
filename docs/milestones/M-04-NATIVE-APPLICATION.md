# M-04 — Native Application Loading and Execution Foundation

**Status:** Local implementation and QEMU acceptance complete; hosted CI and integration pending.
**Authority:** AD-019, APPROVED — SCOPE ONLY, plus the owner's separately issued M-04 goal.
**Branch:** `milestone/m04-native-application`
**Implementation commit:** `9d59628a70bb242e5a66b6dc892d31cce5c07c4d`
**Starting `main`:** `f8530c982fa3ae63f3890289d5a6b23724b7094e`
**Target:** QEMU 8.2.2, `pc-i440fx-8.2`, `qemu64`, one TCG vCPU, 256 MiB.

## Scope and decisions

The implementation exercises only AD-019's fixed task-A loading/execution path and existing fixed task-B peer. It adds no third task, dynamic process creation, general process manager, permanent native ABI/syscall table, filesystem, general firmware interface, Linux ABI, Wine/Windows loader, dynamic page-table allocator, or M-05 work. Architecture Decisions and Open Questions were not changed or closed. AD-001, AD-003–AD-012, AD-014–AD-019 apply as documented; AD-019's three safeguards are implemented and tested.

The owner separately issued M-04 after AD-019 was registered and documentation-integrity CI passed. The implementation began from the exact starting revision above in an isolated Linux worktree and branch. Founding and milestone instructions, R-04, and the M-01/M-02/M-03 contracts were read before implementation.

## Executable format and independently built specimens

The kernel accepts only ELF64, little-endian, version 1, x86-64 `ET_EXEC`, fixed-address static images no larger than 64 KiB. It accepts at most four `PT_LOAD` segments and sixteen distinct load pages. Load `p_offset` and `p_vaddr` must both be 4 KiB aligned. `p_align` is accepted only when it is 1 or 4096; page alignment is still required in either case, and nontrivial alignment must satisfy ELF offset/address congruence. Program headers are allowlisted to `PT_NULL`, `PT_LOAD`, and non-executable `PT_GNU_STACK`.

The shared `no_std` parser validates all header/table/segment bounds with checked arithmetic; `p_filesz <= p_memsz`; file and virtual ranges; page-rounded non-overlap; supported permissions; no writable-executable page; the fixed task-A window; stack/guard separation; and an entry in file-backed bytes of exactly one executable, non-writable segment. It rejects interpreter, dynamic, TLS, PHDR and other unapproved program headers. Section headers are ignored; relocation sections are not inspected and runtime relocation is not performed. A fully linked static image is required. A zero-file-size, nonzero-memory BSS segment is supported and tested.

`scripts/m04/build_apps.sh` independently builds the specimens with Ubuntu Clang 18.1.3 (`1ubuntu1`), Rust-bundled LLD 23.1.5, freestanding x86-64 flags, and `apps/linker.ld`. The applications use no libc, dynamic loader, imported shared libraries, or runtime relocations. The app binaries are kept outside the tracked tree.

| Specimen | Purpose/result | Size | SHA-256 |
|---|---|---:|---|
| A1 | Sum 1..1000 = 500500; checks zero-initialized BSS, writes and reads back its value | 8,736 bytes | `e0f807a1dc0a6d32fa88fb741d4fde21f4624ccfb75d01817e423402214b3402` |
| A2 | Independent recurrence, result 1,580,936,511,156,760 | 4,840 bytes | `1ae3ce4a7d0e9924cf28ac2a65c5ad7a6d5d97b1c0dc720399910d7c77b2ef34` |
| Fault | Reads a supervisor-only address supplied in initial RDI | 4,632 bytes | `302fb08297b5648aa460bf8d85660ae2edc08c43cdb92f021258575bb7c1231a` |

A1 and A2 were delivered separately with QEMU `-fw_cfg name=opt/org.protoos/application,file=<ELF>`. The same M-04 kernel ELF and BIOS image were used for each. The host runner hashes each input; the guest SHA-256 over the consumed payload matched that hash in every run.

## `fw_cfg` input and bounded load plan

The guest reader uses selector port `0x510`, data port `0x511`, signature selector `0`, and directory selector `0x19`. It requires `QEMU`, reads the big-endian count and 64-byte entries into a fixed 4,100-byte directory buffer, caps directory entries at 64, and locates exactly one `opt/org.protoos/application` entry. It rejects missing/duplicate entries, non-ASCII or unterminated names, reserved selectors, zero/oversized payloads and malformed directory sizes before loading. The payload buffer is fixed at 65,536 bytes.

QEMU may return zero bytes beyond an item's declared end, so the transport cannot report a short read independently. The guest reads the declared bounded length and then rejects truncated or malformed ELF structures in the shared parser. Host fixtures cover invalid signature, count overflow/cap, missing/duplicate target, name termination/ASCII, selector and length bounds. These fixtures are not represented as native QEMU cases.

The complete immutable plan is produced before frame allocation or task registration. It records each segment's source offset, destination, file/memory lengths, permissions, entry and distinct page count. A failed parse is rejected before allocation and before CPL3 entry. The native invalid case changes the ELF machine field to i386 and is rejected by ProtoOS before loading.

## Task-A mappings and execution lifecycle

The loader reuses task A's existing root/intermediate/page tables, owner ID 1 and generation-checked M-02 leases. It pre-validates every target PTE slot, clears only task A's three static user leaf mappings, acquires zeroed frames, copies file-backed bytes under supervisor access, leaves BSS zero-filled, installs final user permissions, and verifies each final leaf's physical frame, U/S, writable and NX bits. Text is user-readable/executable and not writable; data/BSS and stack are user-readable/writable and non-executable. One 4 KiB stack is mapped; the adjacent 4 KiB guard remains absent. No user-writable executable alias is installed. Existing upper-level U/S bits and supervisor-only mappings are preserved and pre-validated.

Task A is not made runnable until the complete image and entry frame pass validation. Initial RIP is the parser-validated entry. Initial RSP is `stack_top - 8` (8 mod 16, matching the selected C entry convention); selectors and RFLAGS are checked. RDI is the actual supervisor-only test address, RSI and the other general registers are zero. The guest emits `M04|TASK|A|FRAME_VALIDATED|PASS` only after checking the constructed frame.

The existing task-B peer remains fixed and protected. M-03 timer preemption switches from the CPU-bound application to task B; task B continues and reports its completion before task A can terminate. A temporary private DPL3 vector `0x83` supports only one result report and an exit status. M-03's vector `0x82` is unchanged. Normal exit revokes every application PTE, invalidates translations by activating task A's CR3 and issuing `invlpg`, clears allocator mapped state, releases leases, and verifies zero-before-reuse. The fault specimen's CPL3 supervisor read is contained as a page fault with vector 14, CPL3, the dynamically recorded supervisor frame address and error code 5; task B continues, task A is terminated, and cleanup/accounting pass.

Six additional QEMU builds inject failure at frame acquisition, image copy, page mapping, permission validation, initial entry-frame preparation, and task registration. Each actual QEMU boot verified that completed mappings were revoked before release, task A did not enter CPL3, its static mappings were restored, allocator counts returned to baseline, and QEMU exited with the expected debug-exit code. The permission-stage injection occurs after the final leaf is written and before final permission validation, exercising rollback of an installed mapping.

## Verification and source-attributed results

Local toolchain: Rust `1.102.0-nightly` (`f5cedb83a788ea9581097abc36a2a8503a7f541c`), Cargo `1.102.0-nightly`, Clang 18.1.3, LLD 23.1.5, QEMU 8.2.2. All output and caches were stored outside tracked project paths.

| Activity | Result | Evidence/command |
|---|---|---|
| Shared ELF64 parser/load plan | PASS — 32 tests | `CARGO_TARGET_DIR=… cargo test --manifest-path elf64/Cargo.toml` |
| Shared `fw_cfg` directory parser | PASS — 13 tests | `CARGO_TARGET_DIR=… cargo test --manifest-path fwcfg/Cargo.toml` |
| Strict transcript mutation controls | PASS — 15 tests | `python3 kernel/scripts/test_verify_m04.py` |
| Native M-04 acceptance | PASS — 12/12 boots; 3 each A1, A2, invalid ELF, protection fault | `python3 kernel/scripts/verify_m04.py --runs 3 --timeout 20` |
| Partial-load/lifecycle rollback injection | PASS — 6/6 QEMU boots | `python3 kernel/scripts/verify_m04_rollback.py` |
| M-01/M-02 | PASS — three M-01 boots; M-02 validator and host tests | `build.py --mode baseline`, `run_qemu.py --runs 3`, `verify_m02.py`, `rustc --test kernel/tests/m02_frames_host.rs`, `python3 -m unittest discover -s kernel/tests -v` |
| M-03 | PASS — 9/9 boots, three each standard, idle and fault | `python3 kernel/scripts/verify_m03.py --runs-per-mode 3 --timeout 20` |
| Rust formatting | PASS | `find kernel elf64 fwcfg -type f -name '*.rs' -print0 | xargs -0 rustfmt --edition 2024 --check` |
| Hosted M-04 CI / artifact upload | Pending | Manual/push/PR workflow added at `.github/workflows/m04-native-application.yml`; final hosted run will be recorded here |

The clean committed-source run (`9d59628a70bb242e5a66b6dc892d31cce5c07c4d`) stored native guest evidence at `/home/geo/.cache/protoos-m04/final/evidence/m04-native-runs.json`, rollback evidence at `evidence/rollback/rollback-results.json`, resource measurements at `evidence/resource-measurements.json`, and M-01/M-02/M-03 evidence under `final/regressions`. Each M-04 run records source revision, complete QEMU command, QEMU stdout/stderr and serial log hashes, exit status, timeout, kernel/BIOS/application hashes, and marker validation. These local files are not committed; the workflow uploads the same evidence as a GitHub artifact.

**Committed-source M-04 build identities:** kernel ELF `34d9fca7aa6f206ac77c581263d0f76a8e6a22cdd3ee9df423c2cc556d78fb90`; BIOS image `bbd5bbfd8d3db6061cab4bfd9837c01742656fb7afc2ce6c7abdc5ac398cfb06`; rejected i386 mutant `fcf00097be5120a0ba829c00cc696ab3da23e04d3916e8efbc51ab5975efd8a7`. The evidence records `worktree_dirty_during_run=false` and source SHA equal to the implementation commit.

## Measured resources and limits

Using GNU `size -A` on same-source M-03 standard and M-04 kernel ELF outputs, M-04 adds 51,136 bytes of `.text` and 131,108 bytes of total ELF sections (including 69,672 bytes `.bss`, 3,400 `.data.rel.ro`, 808 `.got`, 5,856 `.rela.dyn`, 2,908 `.rodata`, and a 2,672-byte decrease in `.relro_padding`). The M-04 BIOS image is 2,589,696 bytes.

Guest-observed static staging is 65,536 bytes for payload and 4,100 bytes for directory. `LoadedImage` is 728 bytes, its 17-entry `Option<Lease>` array is 272 bytes, the maximum application lease count is 17 frames (16 image plus stack), and stack/guard reservations are each 4,096 bytes. The observed A1 allocator high-water count is four leases (three application pages including stack plus task B's peer scratch); A2 is three. Normal cleanup returns counts to baseline. Each of the six valid application boots observed one timer IRQ and three context switches. No second TSC sample interval was available in these committed-source runs; no latency value is claimed. All counters are QEMU TCG observations.

This is a restricted loader, not a hostile-binary security certification. It has no general process creation, dynamic linking, relocation processing, TLS, heap, demand paging, or stack growth. The private traps are temporary and not a permanent syscall ABI. `fw_cfg` is a QEMU test transport, not a filesystem or native application-delivery contract. The fixed bounded memory model, static page-table hierarchy and task-A identity remain. Existing kernel stack sentinels are not general hardware guard pages. QEMU does not demonstrate physical-device operation, real power/battery behavior, calibrated timing, or ARM64 compatibility.

## Gate matrix

| Gate | Result | Basis |
|---|---|---|
| G0 authority and baseline | PASS | AD-019, separate owner issuance, exact starting SHA, isolated worktree and baseline checks |
| G1 independent applications | PASS | Two independent binaries, different results, same kernel/BIOS identities, guest payload hashes |
| G2 bounded `fw_cfg` | PASS | Guest QEMU input; bounded reader and 13 host parser tests |
| G3 restricted ELF64 | PASS | Shared parser, 32 tests and native BSS-bearing A1 image |
| G4 protected mappings and rollback | PASS | Leaf permissions/guard validation; six failure-stage QEMU injections; normal cleanup |
| G5 execution and scheduling | PASS | CPL3 entry-frame validation, A1/A2 results, timer preemption and peer continuation |
| G6 rejection/fault cleanup | PASS | 3 invalid-image and 3 contained-fault cold boots |
| G7 host negative controls | PASS | Parser/reader tests and 15 transcript mutation controls |
| G8 native matrix | PASS | 12/12 cold boots, three per required scenario |
| G9 preserved regressions | PASS locally | M-01/M-02/M-03 commands above on clean committed source `9d59628a70bb242e5a66b6dc892d31cce5c07c4d` |
| G10 CI/provenance | PARTIAL | Local source-attributed evidence complete; hosted CI/artifact still pending |
| G11 measurements/limits | PASS locally | Section delta, storage/frame/timer counters and limitations above; structured measurement generated by script |
| G12 reviewed integration | NOT COMPLETE | Requires push, PR CI, final commit-matched evidence, review and merge |

## Remaining integration evidence

The focused workflow is manually triggerable and also runs for relevant PR/push changes. It pins QEMU 8.2.2 and the Rust nightly, verifies Clang/LLD versions, runs host tests, M-04 native and six rollback boots, then independently runs M-01/M-02/M-03 regressions and uploads raw artifacts. Hosted run URL, artifact URL, PR and merged `main` SHA will be recorded after those gates pass. No architecture decision or open question is modified by this report.
