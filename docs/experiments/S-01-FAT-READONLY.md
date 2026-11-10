# S-01 — Shared Read-Only FAT16/FAT32 Foundation

**Authority:** owner-issued implementation goal; AD-020 remains the scope authority.  
**Starting main:** `d1bbc9b6b9cf7b9a2f3c207413fccd8b8fad78f8`.  
**Implementation branch:** `milestone/s01-shared-fat-readonly`.  
**Initial implementation commit:** `96ac64a01bb787462b790a877921d2681207daeb`.
**Review-correction source commit:** `dfa7aaed80cace94e842f853f600bc46a0a74b55`.
**Review/evidence commit:** `abececb3c13202822c8102b8a9590525137b7a23`.
**Integrated source head:** `904cdfb853ea1af5bad339362180fa28e9224f47`.
**Integration:** PR #11 merged on 2026-11-10 as `1746d7fa79ae117ff502722aa94ad9c61f06aacc`.
**State:** integrated into `main`; the existing integrated-main M-01–M-04 regression suite passed on the merge commit. S-02 remains unauthorized.

## Scope and architecture

This milestone adds one internal, bounded, allocation-free, `no_std`, read-only FAT16/FAT32 parser shared by host tests and the existing x86-64 QEMU test kernel. The only device contract is `BlockRead`, which supplies 512-byte sectors and exact all-or-error reads. It has no write method. The kernel adapter reads from a temporary bootloader ramdisk through a bounded supervisor-only read-only/NX virtual mapping.

AD-020 and the existing architecture boundaries are preserved. This does not establish a permanent filesystem API, a storage service or driver placement, persistent disk support, Linux ABI, a general heap, or a production filesystem policy. S-02 remains unauthorized. The implementation only accepts raw FAT volumes or an explicitly selected MBR primary partition; it rejects FAT12, GPT/extended partition schemes, invalid or overlapping partitions, malformed geometry and corrupt chains.

## G0 — ramdisk mapping and isolation gate

The pinned bootloader source is `bootloader 0.11.17`. Inspection of the BIOS/common RAM-disk path and the bootloader mapping code confirmed that `BootInfo.ramdisk_addr` is a virtual mapping and its leaf mappings are writable and NX. The memory map identifies the ramdisk backing as reserved. Before replacing CR3, the implementation translates every backing page using the old page tables, requires a contiguous physical extent inside the bounded 256 MiB QEMU RAM view, validates the rounded extent as reserved, and verifies its own page-table pool is physically contiguous. Only scalar address/length values are used after CR3 changes; the old BootInfo pointer is not dereferenced.

The new S-01 alias is supervisor-only, read-only and NX, and writes/fetches are checked using actual page-fault error codes. CPL3 read and write attempts are denied using the existing M-01 user-context mechanism. M-02 frame ownership checks confirm every ramdisk frame is unavailable and cannot be leased or released. Boundary bytes are translated and read through both views.

**Writable-alias limitation:** existing supervisor identity and physical-offset mappings remain writable. The test makes and restores a byte through the identity alias and observes it through the physical-offset alias. Therefore the backing frames are **not physically immutable**. S-01 exposes the parser only through a read-only API and uses a RO/NX alias; it does not claim hardware-wide immutability. This is the measured M-01/M-02 experimental boundary, not a broader memory-policy decision.

The standalone G0 harness uses an 8,193-byte deterministic specimen, checks the page boundary, reserved ownership, effective permissions, CPL3 faults, and three cold QEMU boots. Guest filesystem access is ordered after this gate in the verification workflow.

## G1 — parser selection

The local pinned source audit covered `rafalh/rust-fatfs` 0.3.6, upstream source revision `3290f78d73b80e60cf18a6f5a0931fdcfe5b82d3` (MIT). The library can be built without `std`, but its volume traits require `Read + Write + Seek`; directory/LFN implementation uses `Vec` behind allocation support and its public API includes formatting/writes. Those are not an appropriate internal boundary for this bounded, no-write, caller-buffer API. S-01 therefore uses a small internal parser with `#![forbid(unsafe_code)]`; only the guest RAM-disk adapter is unsafe.

## Parser behavior

- Validates sector size, BPB geometry, FAT capacity, volume/partition bounds and derived cluster counts with checked arithmetic.
- Selects FAT16 or FAT32 from geometry, rejects FAT12, validates FAT32 FSInfo/backup boot metadata, and honors active-FAT and mirror settings.
- Handles FAT16 fixed roots and FAT32 cluster roots; iteratively traverses bounded nested paths, validates short names and LFN sequence/checksum, falls back to the short alias for malformed LFNs, and uses caller-provided UTF-16 scratch space. `Volume::enumerate_directory` provides bounded root/nested directory enumeration with caller-owned name storage and callback-based early stop.
- Supports file open/read/seek/EOF, empty files, sector and cluster boundaries, fragmented chains, bounded cycle detection, and explicit classifications for free/reserved/bad/EOC/out-of-range/mirror conflict.
- Supports raw volumes and explicitly selected MBR primary partitions 0–3; does not write, format, repair, or edit partition metadata.

## Reproducible fixtures and tests

Independent fixtures are generated by `fat/scripts/generate_fixtures.py` using `dosfstools`/`mkfs.fat` and `mtools`; generated images and payloads are outside the repository. The manifest records exact tool versions, commands and image/payload SHA-256 hashes. Positive images cover raw FAT16, raw FAT32, MBR primary-0 FAT16, nested LFN paths, an empty file, and non-contiguous multi-cluster files (3.5 MiB FAT16 and 30 MiB FAT32). Negative images cover FAT12, boot signature/geometry/FSInfo/backup metadata, FAT free/reserved/bad/out-of-range/cycle/mirror cases, and MBR overlap/extended/out-of-range cases.

The host integration tests read complete payloads and verify deterministic byte patterns, seek behavior and no out-of-range block requests. They cover root/nested enumeration, missing paths, malformed-LFN short-name fallback, and an injected second-cluster I/O failure proving the file cursor remains retryable. A deterministic property-style test flips each of the 4,096 individual bits in the FAT16 boot sector and asserts no panic or out-of-range request; unsupported sector geometry is also rejected before I/O.

The QEMU validator runs three independent cold boots per case. Each run requires the debug-exit status, each required S-01/M-01/M-02 marker exactly once, the exact expected corruption marker, no unexpected failure/error/panic marker, and saved raw serial/stdout/stderr logs plus hashes. Nine validator negative controls reject duplicate/missing/extra markers and exit/mode mismatches. Commands pin QEMU 8.2.2 to `pc-i440fx-8.2`, TCG single-thread mode, one `qemu64` CPU and 256 MiB RAM. `kernel/scripts/verify_s01_g0.py` is the preceding G0-only gate; `kernel/scripts/verify_s01_qemu.py` runs the guest matrix.

## Results

### Initial implementation evidence (source `96ac64a01bb787462b790a877921d2681207daeb`)

These results and measurements describe the initial implementation before the independent-review corrections below. They are retained as historical evidence and are not attributed to the final corrected source.

| Activity | Result | Evidence |
|---|---|---|
| G0-only gate before guest filesystem access | **PASS** — three cold boots; every strict marker exactly once; debug-exit 33 | `evidence/g0-results.json`, `g0-run-*.serial.log` |
| Host parser tests | **PASS** — 6 integration/property tests; raw FAT16/FAT32, MBR, all corruption cases, 4,096 boot-sector mutations; zero out-of-range reads | `evidence/fat-host-tests.log` |
| `no_std` target check | **PASS** — `cargo check --manifest-path fat/Cargo.toml --locked --target x86_64-unknown-none` | `evidence/fat-no-std-check.log` |
| Guest FAT/corruption matrix | **PASS** — 17 cases × 3 independent cold boots = 51; expected errors, G0/M-01/M-02 markers and exit 33 in every run | `evidence/s01-qemu-results.json` and referenced raw serial/build logs |
| M-01 regression | **PASS** — 3 cold boots, existing isolation probes and debug-exit 33 | `evidence/m01-qemu.log` |
| M-02 regression | **PASS** — 3 source-attributed QEMU runs plus 8 host ownership tests | `evidence/m02-results.json`, `m02-host-tests.log` |
| M-03 regression | **PASS** — 3 standard, 3 idle and 3 fault-mode boots | `evidence/m03-qemu-evidence.json`, `m03-validation.log`, and raw `*-run-*.serial.log` files |
| M-04 application and rollback regression | **PASS** at clean follow-up source `7b6f8ef460c3226a9750f5d8322e459890ef708f` — ELF/fw_cfg host tests and validator controls passed; 12/12 native application boots and 6/6 real QEMU rollback injections passed; M-04 resource measurement passed. | `evidence/m04-m04-native-runs.json`, `m04-rollback-rollback-results.json`, `m04-m04-resource-measurements.log` and `m04-*.log` |

Reproduction on the pinned Ubuntu/WSL toolchain:

```bash
export PROTOOS_M01_SOURCE_SHA=96ac64a01bb787462b790a877921d2681207daeb
export M01_CACHE_DIR="$HOME/.cache/protoos-s01"
export M01_EVIDENCE_DIR="$M01_CACHE_DIR/evidence"
export S01_FIXTURE_DIR="$M01_CACHE_DIR/fixtures"
python3 fat/scripts/generate_fixtures.py
python3 kernel/scripts/verify_s01_g0.py
S01_FIXTURE_DIR="$S01_FIXTURE_DIR" cargo test --manifest-path fat/Cargo.toml --locked
cargo check --manifest-path fat/Cargo.toml --locked --target x86_64-unknown-none
python3 kernel/scripts/verify_s01_qemu.py
```

The earlier optimized BIOS size comparison for the initial implementation reported `.text +67,328` and `.bss +143,184` bytes. These values remain in `evidence/resource-measurements.json` with their original source attribution and must not be read as final-source measurements.

### Independent-review corrections

The review correction source is `dfa7aaed80cace94e842f853f600bc46a0a74b55`. It adds directory enumeration (including root and nested QEMU checks), transactional read-cursor updates on I/O failure, full-width FAT32 backup BPB comparison, strict exact-once QEMU markers and negative-control tests, malformed-LFN fallback and missing-path checks. The host suite injects a failure reading the second file cluster, checks the cursor remains at the original position, and retries successfully. Backup-sector corruption tests change higher bytes of bytes-per-sector, reserved-sector count, total-sector count and FAT size.

Final-source resource evidence was rebuilt from the exact authorized baseline and corrected source with the pinned `nightly-2026-11-08` compiler. `size -A` measured baseline `.text/.bss/total` as **87,439 / 524,464 / 638,530 bytes**, and corrected S-01 as **174,991 / 667,696 / 888,264 bytes**, for deltas of **+87,552 / +143,232 / +249,734 bytes**. The 34-page static ramdisk page-table pool remains **139,264 bytes**. Final ELF SHA-256 values, command invocations, ramdisk reservation observations and measurement limitations are recorded in `evidence/final-source-resource-measurements.json`. The initial-source measurements above are historical and separate.

Focused local verification on review-correction source `dfa7aaed80cace94e842f853f600bc46a0a74b55`:

| Activity | Result | Evidence |
|---|---|---|
| FAT host integration and bounded mutation tests | **PASS** — 8 tests; includes directory traversal, missing paths, malformed-LFN fallback, and injected mid-read I/O failure followed by successful retry | `cargo test --manifest-path fat/Cargo.toml --locked` |
| `no_std` target check | **PASS** | `cargo check --manifest-path fat/Cargo.toml --locked --target x86_64-unknown-none` |
| QEMU validator negative controls | **PASS** — 9 tests, including duplicate markers and incorrect results | `python3 kernel/scripts/test_verify_s01_qemu.py` |
| Corrected source G0, QEMU matrix, M-01–M-04 regressions | **PASS** — hosted S-01 workflow on PR head `abececb3c13202822c8102b8a9590525137b7a23`; G0 3 boots, 21 cases × 3 = 63 cold boots, and unchanged M-01–M-04 regressions all passed | [Actions run and artifact](https://github.com/GeoBot985/ProtoOS/actions/runs/42872043948); artifact `s01-fat-readonly-ad6e32c720e5379ca5f68a53d4eb56bfe2328a00` |
| Independent M-01/M-02/M-03/M-04 PR regressions | **PASS** after retry — dedicated M-01, M-02, and M-03 workflows passed; M-04 workflow retry passed 12 app boots, six rollback injections, M-01/M-02 and M-03 modes | [M-01](https://github.com/GeoBot985/ProtoOS/actions/runs/42872043925), [M-02](https://github.com/GeoBot985/ProtoOS/actions/runs/42872043975), [M-03](https://github.com/GeoBot985/ProtoOS/actions/runs/42872043979), [M-04 retry](https://github.com/GeoBot985/ProtoOS/actions/runs/42872044013) |

The GitHub Actions artifact records its workflow source as synthetic PR merge SHA `ad6e32c720e5379ca5f68a53d4eb56bfe2328a00`, built from PR head `abececb3c13202822c8102b8a9590525137b7a23` and the then-current base. It contains 21 case records, 63 successful cold-boot records, fixture hashes, build logs, raw serial/stdout/stderr logs, host-test output, the G0 evidence and the validator-control output. The separate M-04 PR workflow's first attempt reported one M-03 `standard-run-2` event-order validator failure; the dedicated M-03 run and S-01 integrated M-03 regression passed, and attempt 2 of that M-04 workflow passed. The earlier workflow on `a2a7fa10b369149408e9e43dda25a751f546c946` validates only the pre-review implementation.

## Integrated-main regression verification

PR #11 merged the final reviewed source head `904cdfb853ea1af5bad339362180fa28e9224f47` into `main` at `1746d7fa79ae117ff502722aa94ad9c61f06aacc`. The existing regression workflows then ran on that exact merge SHA:

| Activity | Result | Evidence |
|---|---|---|
| M-01 QEMU kernel regression | **PASS** | [Run 42888520650](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520650) |
| M-02 memory lifecycle regression | **PASS** | [Run 42888520605](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520605) |
| M-03 execution lifecycle | **PASS on attempt 2** — initial attempt failed with a noncooperative/event-order validation result; rerun passed all nine cold QEMU boots | [Run 42888520824](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520824) |
| M-04 native application foundation, rollback injections and M-01–M-03 regressions | **PASS** — 12 cold M-04 boots, six rollback injections, and included M-01/M-02/M-03 regressions | [Run 42888520656](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520656) |
| Documentation integrity | **PASS** | [Run 42888520401](https://github.com/GeoBot985/ProtoOS/actions/runs/42888520401) |

These post-merge results verify regression compatibility of the integrated source revision. They do not expand AD-020, establish a production storage service or writable filesystem, or authorize S-02. The source does not claim a physically writable storage device or physical hardware test.
