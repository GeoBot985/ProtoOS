# M-02 — Memory Ownership and Lifecycle Foundation

**Status:** Implementation and local verification complete; hosted CI and main integration pending.

**Authority:** AD-017 registered on main at `218943dfb267dd035aab617e4b57aac637adec93`, followed by the owner's separately issued M-02 goal.

**Implementation branch:** `milestone/m02-memory-lifecycle`

**Starting main:** `218943dfb267dd035aab617e4b57aac637adec93`
**Target:** x86-64 QEMU 8.2.2, `pc-i440fx-8.2`, `qemu64`, one TCG vCPU, 256 MiB.

## Outcome and boundary

M-02 adds a bounded physical-frame ownership and lifecycle mechanism to the existing M-01 kernel test foundation. The implementation discovers allocatable 4 KiB frames from the bootloader map, tracks internal owners and generations, zeroes a frame before returning it, maps it into the existing two fixed CPL3 contexts, invalidates the translation before release, and demonstrates same-frame reuse without stale access or data disclosure.

This is specific to the approved single-CPU QEMU configuration and the two M-01 test contexts. It does not add a public memory API, permanent mapping ABI, process manager, dynamic page-table allocator, service, scheduler, syscall or general virtual-memory policy. No M-03 work is included or authorized.

Applicable decisions: AD-003, AD-005, AD-007, AD-010, AD-011, AD-014, AD-015, AD-016 and AD-017. The implementation preserves hardware-enforced isolation, the bounded M-01 boot and fault-containment baseline, and AD-017's conservative ownership, revocation-before-reuse and source-attributed verification safeguards. The data structures and test owner IDs remain private M-02 implementation details.

## Implementation

### Memory discovery and reservations

The kernel copies the bootloader memory-map entries and the required boot metadata before replacing the bootloader page tables. The source API is pinned by the existing `bootloader_api = 0.11.17` lock entry. Ranges are half-open. Only complete pages contained in `Usable` regions become candidates; all `Bootloader`, BIOS/UEFI unknown and other non-usable classifications clear every overlapping candidate. An overlapping restriction wins.

The bounded physical index covers `[0, 256 MiB)`, or 65,536 frame indices. Any usable region extending beyond that supported range, malformed range, memory-map capacity overrun, reserved-range arithmetic overflow, or reserved-range capacity overrun fails initialization before allocation is enabled. The implementation explicitly excludes the kernel image, boot stack pages, ProtoOS page tables, both contexts' page tables and static code/data/stack frames, the supervisor sentinel page, and allocator metadata. It also conservatively reserves the first MiB because the QEMU BIOS map describes low conventional memory as usable even though legacy interrupt-vector and BIOS-data areas occupy it. Bootloader-owned, firmware, framebuffer, device and unknown ranges remain unavailable; no bootloader memory is reclaimed.

The three actual guest boots reported these memory-map classifications:

| Physical range | Bootloader classification | Allocator treatment |
|---|---|---|
| `0x00000000–0x0009fc00` | Usable | Explicitly reserved low memory |
| `0x0009fc00–0x00100000` | Unknown | Unavailable |
| `0x00100000–0x01000000` | Usable | Candidate, excluding recorded static reservations |
| `0x01000000–0x014c1000` | Bootloader | Unavailable |
| `0x014c1000–0x0ffe0000` | Usable | Candidate, excluding recorded static reservations |
| `0x0ffe0000–0x10000000` and higher firmware/device ranges | Unknown | Unavailable |

The actual initial eligible-frame count was 64,032 for this boot image. The runtime log records every region's start, end and classification. The M-02 validator also recomputes that the selected frame lies wholly in a usable region and overlaps no non-usable region.

### Allocation, ownership and errors

`kernel/core/src/frames.rs` is the shared allocator state machine used by the no-std guest and host tests. It has a free-frame bitmap and scan cursor, a mapping bitmap, one owner byte and one `u32` generation per frame, plus free/live/high-water counters. Only fixed test-owner IDs A and B are accepted. Generation values advance on allocation; a frame at generation exhaustion is retired rather than wrapped. The bounded exhaustion case is tested with a two-frame host fixture and is reported as fixture exhaustion, not physical-RAM exhaustion.

Defined errors distinguish invalid ranges/capacity, unsupported physical bounds, exhaustion, invalid/reserved frame, wrong owner, stale generation, already released, still mapped and invalid mapping operations. Rejected ownership/state transitions leave allocator counters and page-table state unchanged. The allocator metadata occupies **344,104 bytes** in the compiled kernel, including structure padding. This is about 336.0 KiB (0.128% of 256 MiB configured guest RAM); it is statically reserved, so initialization does not allocate from the allocator being initialized.

### Mapping, protection and revocation

Each fixed context receives one pre-reserved scratch leaf slot. The internal checked request path accepts only that exact aligned, canonical user address, a current matching live lease and one of two supported protections: user read/write/NX or user read-only/NX. Other addresses and permission combinations reject before PTE mutation. A second mapping into an occupied slot rejects without changing the PTE. The existing static page-table hierarchy is retained; no page-table tree allocation or additional user alias is introduced.

Unmapping checks the current lease and expected PFN, clears the exact PTE, activates that context's CR3 at CPL0, executes `invlpg` for the scratch VA, restores the kernel CR3 and only then clears allocator mapping state. Startup verifies EFER.NXE is enabled and CR4.PCIDE is disabled. The single-CPU TCG result does not prove SMP shootdown or PCID behavior.

### Executed lifecycle and fault evidence

For every run, context A received PFN `0x100` (physical address `0x00100000`) with owner 1 and generation 1. CPL3 wrote a nonzero 64-bit pattern and read it back successfully. A premature release was rejected. After unmapping and invalidating, a CPL3 read from A's old VA `0x00008001007000` faulted with vector 14, CPL 3 and error code `0x4` (non-present user read).

Context B then received the **same PFN `0x100`** with owner 2 and generation 2. The old A lease was rejected, B read zero before writing, and A could not read B's scratch VA `0x00008002007000` (vector 14, CPL 3, error `0x4`). A write to B's read-only page faulted with error `0x7`; instruction fetch from B's NX page faulted with error `0x15`. The validator checks the exact vector, CPL, CR2, error code and ordering for all five M-02 faults. B was unmapped and released, double release was rejected, and final free/owned/mapped counts reconciled exactly with initial counts (64,032 / 0 / 0). Peak live allocation was one frame.

The original M-01 suite still ran first and retained its twelve isolation probes, eight fault-provenance cases, sentinel check and success marker. Its original acceptance validator passed on each M-02 guest boot.

## Verification commands and local results

Executed from Ubuntu 24.04 / WSL2 with Rust `nightly-2026-11-08` (rustc `1.102.0-nightly`, commit `f5cedb83a788ea9581097abc36a2a8503a7f541c`) and QEMU `8.2.2`:

```bash
find kernel -type f -name '*.rs' -print0 | xargs -0 rustfmt +nightly-2026-11-08 --edition 2024 --check
rustc --edition 2024 --test kernel/tests/m02_frames_host.rs -o /tmp/protoos-m02-frames-tests
/tmp/protoos-m02-frames-tests
python3 -m unittest discover -s kernel/tests -v
python3 kernel/scripts/build.py
python3 kernel/scripts/run_qemu.py --runs 3 --timeout 20
python3 kernel/scripts/verify_m02.py
```

The repeatable build and QEMU commands use `M01_CACHE_DIR=/home/geo/.cache/protoos-m02`, outside the source tree, and require `PROTOOS_M01_SOURCE_SHA` to identify the exact tested Git revision.

Local results for the exact pushed source revision `f3578451ba85e86c9cd41a8bec2543048c86a718`: eight shared allocator state-machine tests passed; all 25 Python validator tests passed (17 M-01 and eight M-02 positive/negative controls); the locked kernel/image build passed; all three independent QEMU boots passed the M-01 and M-02 validators and exited with debug-exit status 33. The local image was 2,589,696 bytes with SHA-256 `2bb2c67763465e79fe573e09099284f500bfd14d0d5e12a2f78780538fbd4c63`. Earlier exploratory runs temporarily labeled the starting revision; they are superseded by this exact-source local run and the hosted workflow evidence recorded below.

Raw serial, QEMU stdout/stderr, build logs, source/tool metadata and structured per-run results are written beneath the cache evidence directory. The GitHub Actions job uploads them as a 30-day artifact. The strict verifier rejects missing/duplicate/out-of-order markers, fabricated success, unexpected faults, bad fault provenance, different-PFN reuse, owner/generation errors, nonzero readback before B's write, false cleanup counts, missing performance samples, wrong exit status, timeout and panic/failure markers.

### Performance observations

Five bounded samples per operation were recorded using `lfence; rdtsc` under QEMU TCG. Values below are TSC cycles from the first local three-run evidence set; use the source-matched workflow artifact as authoritative after hosted execution.

| Operation | Median cycles | Maximum cycles |
|---|---:|---:|
| Allocator selection/ownership | 3,720 | 6,120 |
| Zeroing 4 KiB | 6,520 | 9,400 |
| Mapping | 11,840 | 77,320 |
| Unmapping plus CR3 activation and `invlpg` | 30,560 | 93,080 |
| Release | 4,040 | 72,520 |

These are noisy QEMU TCG observations, not calibrated hardware latency, physical energy or power evidence. The TCG-hosted measurements are retained to make the tested workload and results reproducible; they are not performance claims.

## Gate record

| Gate | Result | Evidence |
|---|---|---|
| G0 — Authority and baseline | PASS | AD-017 is on main at the stated starting revision. The owner separately issued M-02. The isolated worktree/branch is based on current main. R-02 is read at `bbe75c9a7e38bfc29540f2fce3720729db0052ec`. The latest pre-M-02 hosted M-01 regression passed at `566e78aa8f21f7464707bed83364c54024a1b694` (workflow run 42638555156); current M-02 runs also execute the M-01 validator. |
| G1 — Physical discovery/reservations | PASS locally | Actual boot map captured; complete-page usable normalization, low-memory and explicit static reservations, overlap restrictions, unsupported-bound failure and capacity checks implemented; allocator frame eligibility checked by the strict runtime validator. |
| G2 — Allocation/ownership/errors | PASS locally | Eight host state-machine tests cover boundaries, overlaps, unknown/reserved frames, overflow, capacities, exhaustion, ownership, generation, mapping state, release and rejected-operation invariants. |
| G3 — Mapping/protection/revocation | PASS locally | CPL3 read/write, read-only write protection, NX instruction fault, cross-context denial and post-unmap stale-address fault observed with exact fault tuples; the invalidation path is exercised before release/reuse. |
| G4 — Release/reuse/failure atomicity | PASS locally | A-to-B same-PFN reuse is verified, generation advances, B reads zero before write, stale lease and double release reject, malformed mapping/PTE requests leave state unchanged, and accounting reconciles. |
| G5 — M-01 regression/isolation | PASS locally | Existing M-01 validator passed in each of the three QEMU boots without relaxing its markers or fault checks; supervisor and private-frame protections remain enforced. |
| G6 — Verification/evidence/measurements | PASS locally | Locked build; eight allocator tests; 25 combined positive/negative validator tests; three independent QEMU boots, raw outputs and structured results; metadata and five-sample operation timings recorded. |
| G7 — Review/integration | PASS | Scope and diff reviewed against AD-017 and R-02; exact pushed source `f3578451ba85e86c9cd41a8bec2543048c86a718` passed M-02 and M-01 hosted workflows on the PR, was fast-forwarded to main without rewriting history, and passed both workflows again on integrated main. |

## Hosted CI and integration record

The exact implementation SHA `f3578451ba85e86c9cd41a8bec2543048c86a718` was fast-forwarded from `milestone/m02-memory-lifecycle` to `main`; the integrated main SHA is identical. The PR is [#2](https://github.com/GeoBot985/ProtoOS/pull/2).

- PR M-02 workflow: [run 42685343268](https://github.com/GeoBot985/ProtoOS/actions/runs/42685343268) — PASS; formatting, eight allocator tests, 25 Python validator tests, locked build, three independent QEMU boots, strict M-02 evidence validation and artifact upload.
- PR M-01 regression: [run 42685343075](https://github.com/GeoBot985/ProtoOS/actions/runs/42685343075) — PASS; existing M-01 validation and three independent QEMU boots.
- PR documentation integrity: [run 42685343720](https://github.com/GeoBot985/ProtoOS/actions/runs/42685343720) — PASS.
- Integrated-main M-02 workflow: [run 42685967794](https://github.com/GeoBot985/ProtoOS/actions/runs/42685967794) — PASS with the same full M-02 suite and three QEMU boots. The 30-day artifact is `m02-memory-lifecycle-f3578451ba85e86c9cd41a8bec2543048c86a718` (artifact ID `13704826500`, SHA-256 `0bf1a96d788d76d0d967dfdb2c39c75cdc7951aaa9198e5a73b47b5e0d880741`).
- Integrated-main M-01 regression: [run 42685967462](https://github.com/GeoBot985/ProtoOS/actions/runs/42685967462) — PASS; original validation and three QEMU boots.
- Integrated-main documentation integrity: [run 42685967842](https://github.com/GeoBot985/ProtoOS/actions/runs/42685967842) — PASS. This check is documentation-only and is not counted as build or boot evidence.

An initial M-02 workflow attempt failed before creating a job because `runner.temp` was referenced from a job-level environment block. The path setup was moved into step shell commands; the corrected PR and integrated-main workflow runs above completed successfully. No failed attempt is represented as a passing test.

## Limitations and open questions

This result is limited to the pinned one-vCPU QEMU configuration, 256 MiB physical index bound, fixed A/B contexts, one scratch page per context, static intermediate page tables, and PCID-disabled local TLB invalidation. It does not prove physical-hardware behavior, SMP synchronization/shootdown, universal allocator suitability, general page-table allocation, bootloader reclamation, memory pressure, DMA/IOMMU safety, ARM64 behavior, or calibrated resource costs.

OQ-3, OQ-5, OQ-23, OQ-27 and OQ-30 remain open. OQ-4 and OQ-6 are resolved only to AD-017's bounded internal M-02 slice; general resource representation and memory architecture remain open. OQ-25/OQ-26 remain limited to the approved M-01/M-02 baselines and scopes. No public memory-management contract or later milestone is authorized.
