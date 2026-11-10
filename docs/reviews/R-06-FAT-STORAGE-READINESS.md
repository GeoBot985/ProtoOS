# R-06 — Shared FAT16/FAT32 Storage Foundation Readiness

**Status:** Review complete; implementation not authorised by this review
**Repository baseline:** `5c4bb1d42d3ce5e85699d4bfe81453070115c490`
**Review branch:** `review/r06-shared-fat-storage`
**Review scope:** Readiness, proposed AD-020, and two separately issuable implementation goals
**Disposition:** Ready for owner decision, subject to the S-01 ramdisk mapping gate

## Executive finding

ProtoOS has no filesystem implementation or guest block-device driver. The current x86-64 QEMU test machine is a 256 MiB, one-vCPU system. Its runner attaches one IDE disk containing the BIOS boot image. The pinned bootloader already supports embedding a separate ramdisk file in that boot image, reports its mapped address and length through BootInfo, and records the ramdisk's physical pages as bootloader-reserved memory. This is the smallest practical S-01 input path: generate a FAT image independently, embed it as a read-only bootloader ramdisk, and expose it to a shared parser through a bounds-checked RAM-backed sector reader. It avoids writing an IDE, ATA, PCI, or virtio driver.

There is one real integration gate. The current kernel replaces the bootloader's page tables with its own fixed tables. Those tables preserve the kernel mapping, a stack mapping, a 256 MiB identity map, and the physical-memory-offset top-level mapping; they do not explicitly preserve the bootloader's separately configured ramdisk virtual mapping. S-01 must establish and test a safe read-only mapping for the ramdisk before it claims guest access. It must not simply dereference BootInfo.ramdisk_addr after the CR3 switch. The bootloader source confirms that BootInfo.ramdisk_addr is the virtual mapping address, while the bootloader separately tracks the physical start.

The recommended split is a portable, allocation-bounded, no_std FAT library plus thin hosted and guest block-source adapters. S-01 is strictly read-only; S-02 adds explicit writes, flush behavior, and failure injection as a separate owner-issued goal. The review proposes primary MBR partitions alongside raw FAT volumes in S-01, with GPT and extended partitions excluded. FAT12 remains unsupported.

## G0 — Baseline and authority

### Authoritative revision

The branch was based on the fetched origin/main revision exactly:

```text
git fetch origin --prune
git rev-parse origin/main
5c4bb1d42d3ce5e85699d4bfe81453070115c490
```

The review worktree was created at that commit on `review/r06-shared-fat-storage`. The original checkout's unrelated untracked path and its active M-04 documentation branch were left untouched.

### Required project context read

The review read AGENTS.md, the Founding Charter, Architecture Decisions, Open Questions, Development Plan, Project Status, Independent Review protocol, and the M-01 through M-04 milestone reports.

### Applicable decisions and unresolved questions

- **AD-008:** Storage is an essential core capability; device-specific implementation and the core/auxiliary boundary do not decide that every storage implementation belongs in the privileged kernel. This review proposes no placement decision.
- **AD-010:** Resource ownership, access, lifetimes, cleanup, stale-reference rejection, and distinct failures remain requirements. A mounted-volume reference in S-01 must not outlive its image backing.
- **AD-011:** Hosted parser tests are hosted evidence only. The S-01 guest claim requires QEMU boot evidence from the same shared parser code. Neither constitutes physical-hardware evidence.
- **AD-014:** Isolated replaceable higher-level services are preferred; justified low-level mediation may be privileged. This review keeps parsing and device access separate and leaves final placement open.
- **AD-015:** Authority policy is approved, while permanent IPC and service communication mechanisms remain open. No application ABI, IPC, handle, or service placement is proposed here.
- **AD-005/AD-009:** S-01 and S-02 are independent, bounded portfolio milestones. Do not combine them or prematurely integrate them into DOS services.
- **AD-019:** Its bounded M-04 loader and temporary execution conventions do not define a storage ABI or enlarge the M-02 allocator's scope.
- **OQ-15:** Filesystem sequencing, crash consistency, and related storage policy remain open. The review proposes an ordered experiment, not a blanket decision to implement general storage or NTFS.
- **OQ-2/OQ-4/OQ-6/OQ-23/OQ-29/OQ-30:** Permanent contracts, resource representation, memory policy, isolation implementation, essential capability granularity, and communication mechanisms remain open.

No decision or open-question document was edited. AD-020 below is only a draft for owner review.

### Existing regression evidence

The integrated-main M-04 workflow at the exact baseline completed successfully:

- M-04 workflow run [42808879947](https://github.com/GeoBot985/ProtoOS/actions/runs/42808879947): success on baseline SHA; its documented run includes the M-01/M-02/M-03 regression suites.
- Documentation-integrity workflow run [42808879901](https://github.com/GeoBot985/ProtoOS/actions/runs/42808879901): success on baseline SHA. This workflow checks required project documents and conflict markers only; it is not an OS build or boot test.
- The M-04 report records its detailed artifact, measurements, and the retried M-03 validation. No new kernel regression was run during this documentation-only review.

## G1 — Existing storage and memory paths

### Current tree boundaries

- `kernel/core` is a `no_std` kernel crate. The workspace also contains `kernel/image`.
- Top-level `elf64` and `fwcfg` are shared Rust libraries and are already consumed by the kernel using path dependencies.
- `kernel/core/src/frames.rs` implements M-02's bounded 4 KiB frame state for a 256 MiB experiment. It tracks allocation, ownership, mapping, and generation. This is test-specific machinery, not a reusable filesystem cache or general volume allocator.
- M-04's fw_cfg reader has a private 64 KiB maximum payload for one executable. That limit is not a disk-image limit and must not be reused as one.
- The current QEMU runner uses `-machine pc-i440fx-8.2`, `-m 256M`, one TCG vCPU, and `-drive format=raw,file=<BIOS image>,if=ide`. A second QEMU drive would still require guest device enumeration and an IDE/ATA driver before the guest could read sectors.

### Input choices

| Input route | Advantages | Required guest work / limits | Review |
|---|---|---|---|
| Bootloader ramdisk | Existing pinned bootloader builder accepts a ramdisk file; BootInfo reports address/length; no guest disk controller driver; image remains independently generated | Must preserve or reconstruct a safe mapping after the current CR3 switch; whole test image consumes guest RAM | **Recommend for S-01** |
| Independent QEMU `-drive` volume | Natural block device shape; later useful for persistent writes and host interoperability | Current guest has no IDE/ATA driver; attaching the drive alone does not make sectors available to the filesystem parser | Defer until a separately scoped block-driver experiment |
| Minimal virtual block device | Can present reads and later writes without emulating a physical disk; can isolate a test transport | Still requires a guest-visible transport/driver and its own memory, event, and lifecycle rules; not present today | Avoid for initial S-01 |
| fw_cfg file | Existing QEMU input path is proven for M-04 | Existing implementation treats one bounded executable payload with a 64 KiB cap; it is not a general block interface or large-media path | Do not extend or reinterpret M-04 for storage |

The pinned bootloader 0.11.17 has `BiosBoot::set_ramdisk`. Its API exposes `BootInfo.ramdisk_addr` and `ramdisk_len`, and its config has a ramdisk mapping. Upstream implementation identifies the BootInfo ramdisk address as a virtual address and separately tracks the physical ramdisk extent; bootloader-reserved pages are represented in its memory map. Its own tests cover a 16 MiB ramdisk. See the source links at the end.

The existing ProtoOS page-table builder drops ordinary bootloader mappings when it installs its own CR3. It retains the kernel subtree, the stack, an identity region, and the physical-memory mapping, but has no dedicated ramdisk mapping path. S-01 G0 must first test translation, lifetime, reserved-range handling, and a supervisor read-only/NX mapping for ramdisk bytes. Do not infer that the existing M-02 allocator can safely manage or expose the ramdisk. If safely preserving the mapping cannot be achieved within a narrow, bounded S-01 change, stop S-01 and return for a scope decision.

### Image delivery and memory bounds

Generate the filesystem on the host with independent tooling, then pass the completed raw image as the bootloader ramdisk. The FAT reader should see only a logical sector source with an explicit sector count. It should not know about BIOS, MBR boot code, IDE ports, fw_cfg, or DOS interrupts.

The QEMU target has 256 MiB RAM. FAT32's cluster-count classification requires at least 65,525 data clusters, so a valid FAT32 specimen with 512-byte sectors is necessarily about 32 MiB or larger before metadata. Use an externally generated 64 MiB FAT32 image as the conservative initial upper bound (25% of this guest's configured RAM), and a small independently generated FAT16 image for the second format. Record actual image sizes and bootloader memory-map ranges. This is a prototype resource cap only; it is not a permanent filesystem capacity contract. Do not copy the whole volume into another buffer; the bootloader-loaded image is already the RAM backing.

The S-01 parser itself should stream sector reads through fixed buffers. A planning envelope is 2–8 logical-sector buffers (1–32 KiB for 512–4096-byte sectors), a fixed directory-entry/name buffer of at most roughly 1 KiB, and no recursion on untrusted directory trees. These are estimates, not measured values. Measure the resulting release artifact and peak static memory before claiming fit. The image's RAM cost dominates and must be reported separately from parser scratch memory.

For code size, reserve an initial planning envelope of **32–128 KiB optimized guest text** for the S-01 parser plus its small adapters, with low confidence because no ProtoOS FAT code has been built. This is a budget for the experiment, not measured evidence or a permanent size limit. A library with broad read/write features may land outside it. S-01 must record the actual target \`.text\`/image-size delta with exact compiler profile and feature set, then explain any increase rather than stripping acceptance behavior to meet the estimate.

## G2 — Proposed shared boundaries

### Portable parser crate

Create a top-level shared crate such as `fat` (name provisional), depending only on `core` for the S-01 build. It owns:

- FAT BPB/geometry parsing and checked volume-relative arithmetic.
- FAT16 fixed-root and FAT32 root-cluster traversal.
- FAT entry decoding and chain traversal.
- Directory-entry validation, short-name lookup, optional validated VFAT long-name interpretation.
- Read-only open, sequential read, seek, and enumeration APIs.
- Structured corruption, unsupported-format, not-found, and source-I/O errors.

It does not own a controller, device discovery, DOS INT 21h behavior, process execution, path namespace, public application ABI, IPC protocol, service placement, filesystem formatting, or memory allocator.

### Proposed sector-source boundary

The smallest internal interface is conceptually:

```text
BlockRead
  sector_size_bytes() -> Result<u32>
  sector_count() -> u64
  read_blocks(first_lba: u64, output: &mut [u8]) -> Result<()>
```

For S-01, a read must be all-or-error, output length must be an exact multiple of the declared sector size, and checked arithmetic must prove the requested LBA range lies inside the source. The first supported source is a borrowed immutable RAM span. A hosted file/image adapter can satisfy the same trait for tests. This is an internal Rust boundary, not a stable kernel ABI.

For S-02, extend or pair it with a separate writable interface:

```text
BlockWrite
  write_blocks(first_lba: u64, input: &[u8]) -> Result<()>
  flush() -> Result<()>
```

Do not make writes available through an S-01 mount. Keep the read-only type/API incapable of mutation. A test backend should inject short transfers, write failures, flush failures, and power-loss points.

### Library reuse recommendation

Audit upstream `rafalh/rust-fatfs` before deciding to adapt or implement. It is MIT-licensed and advertises FAT12/16/32, LFN, file/directory operations, and basic `no_std` support. Its documented configuration says to disable default features for `no_std`; its `alloc` feature is needed for APIs returning `String`. That makes it a serious candidate, but not yet an adopted dependency: S-01 must pin an exact source revision, review malformed-input behavior and required allocation paths, measure compiled size, and show that the sector adapter can bound reads. Keep a small wrapper around it so ProtoOS callers do not inherit its traits or API. If it cannot satisfy no-heap bounded LFN and corruption requirements without broad changes, use it as a reference/test oracle and write a narrow parser in the same shared crate.

Recommended module layout:

```text
fat/                         shared no_std parser and host tests
  src/
    volume.rs                BPB, geometry, FAT type, volume bounds
    fat.rs                   FAT16/FAT32 entry and chain logic
    directory.rs             fixed-root, cluster directory, 8.3/VFAT
    file.rs                  bounded read/seek
kernel/core/.../storage_test.rs
                             S-01-only ramdisk mapping and guest smoke path
tools/fat-fixtures/          external-tool fixture generation and hashes
```

The final crate layout is a design proposal, not an authorized contract. The hosted and guest builds must call the same parser code. Guest-specific unsafe mapping stays in a thin kernel adapter, never in the portable FAT parser.

## G3 — Proposed FAT behavior matrix

| Area | S-01 read-only proposal | S-02 writable proposal |
|---|---|---|
| FAT type | FAT16/FAT32 only, selected from calculated data-cluster count; reject FAT12 | Same |
| Boot sector/BPB | Validate signature, supported bytes/sector, sectors/cluster, reserved sectors, FAT count/size, total sectors, root geometry, and checked derived ranges | Revalidate before enabling writes; never repair silently |
| Sector size | Start with power-of-two 512–4096 bytes; reject unsupported values; test 512-byte fixtures first | Same, with write alignment constraints |
| Cluster size | Require nonzero power-of-two sectors/cluster; stream data rather than allocate whole cluster; enforce format's range and checked byte products | Same; allocation strategy respects the mounted geometry |
| Root | FAT16 fixed root-entry region; FAT32 root cluster chain | Same, with directory growth only in S-02 |
| FAT copies | FAT16 mirrored copies and FAT32 mirrored mode: compare entries used for traversal and return inconsistency on disagreement. If FAT32 mirroring is disabled, validate ExtFlags and use only the selected active FAT | Update copies in a specified order; detect/report incomplete divergence |
| FAT32 FSInfo | Not needed for read-only enumeration or reads; validate location/bounds/signatures when present, but do not trust free-count hints for correctness | Treat free counts as hints; update valid primary/backup FSInfo consistently, with tests for unknown counts |
| Backup boot sector | If BPB names an in-reserved-region backup, bounds-check and compare critical geometry; reject contradictory valid copies or report a defined degraded-volume error | Preserve/update both copies under an explicit order; failures surfaced |
| Cluster values | Distinguish next, EOC, free, reserved, and bad; validate data-cluster bounds; bound chain steps by calculated cluster count; reject cycles and early EOC for nonempty files | Allocate only free clusters; never expose reserved/bad values as data |
| Files | Empty, contiguous, fragmented, sector-spanning and cluster-spanning; file size limits reads; defined seek behavior | Create, overwrite, append, truncate, delete, rename, free/reclaim |
| Names | 8.3 names with ASCII case-insensitive matching. Read LFN only when sequence and checksum validate; fixed caller-provided UTF-16 output buffer; malformed LFN falls back to valid short entry. Unicode folding/OEM codepage conversion remain out of scope unless tested | Preserve valid LFN and short-name aliases; update entry sets atomically as far as block ordering allows |
| Paths | Nested relative paths, bounded component count and caller-provided name/path buffers; no mount namespace or symlink semantics | Same path bounds |
| Corruption | Typed errors, no panic/UB, no out-of-volume read, no unbounded loops or recursion; don't silently recover or repair | Same plus explicit partial-write/flush failure outcomes |

FAT type is determined using the calculated cluster count, not the OEM name or the `FAT16`/`FAT32` text field. For the Microsoft FAT specification's thresholds, 4,085 through 65,524 clusters is FAT16 and 65,525 or more is FAT32; below 4,085 is FAT12 and must be rejected. Also check all fields needed by the selected variant rather than trusting variant-specific labels.

The initial sector-size support should be explicit and tested. The proposal supports 512, 1024, 2048, and 4096-byte logical sectors where all image and parser constraints hold; each read adapter translates byte ranges to exact source blocks without overflow. Do not assume 512-byte sectors merely because the current QEMU IDE image uses them.

VFAT support is read-only in S-01. Each long-name sequence must have valid ordinal/termination structure, attribute/type fields, zero cluster field, and checksum matching its following short entry. If any part is malformed, do not return the long name; the short entry can still be exposed if valid. S-02 may write only name encodings accepted by independent host tools.

## G4 — Raw and MBR image scope

Both raw FAT volumes and MBR primary-partitioned disk images fit S-01 with a small partition resolver. For the initial proposal:

- Accept a valid raw FAT BPB at source LBA 0.
- Otherwise, if an MBR signature and primary entries are valid, allow a caller-selected primary partition index 0–3, validate its start/length with checked arithmetic, and mount the FAT volume within that partition's bounds.
- Do not infer filesystem type only from the MBR type byte. Validate the partition's FAT BPB and calculated FAT type.
- Reject overlaps, out-of-source ranges, extended/logical partitions, protective MBR/GPT, and ambiguous auto-selection using typed errors.
- No partition editing, formatting, volume manager, GPT, extended partition chain, or physical disk driver.

For an S-01 fixture set, include at least one raw FAT16 volume, one raw FAT32 volume, and one MBR-partitioned volume. The FAT32 partitioned fixture may serve the MBR case; mount its partition using explicit selection. All fixtures must be created with independent tooling such as `mkfs.fat`/mtools, not synthesized by the parser under test. Record tool versions, full commands, image sizes, and SHA-256 hashes. Keep generated images outside tracked source unless tiny test fixtures are intentionally reviewed and checked in.

## S-01 — Separately issuable implementation goal

### S-01: Shared read-only FAT16/FAT32 foundation

**Authority:** Requires a separate owner-issued implementation goal after AD-020 is approved. This review does not issue it.
**Starting point:** The then-current owner-approved main SHA.
**Purpose:** Implement a shared read-only FAT16/FAT32 parser usable by host tests and the existing x86-64 QEMU test kernel.
**Scope:** A new shared no_std FAT crate, a bounded BlockRead adapter, independently generated images, and the minimum S-01-only guest ramdisk mapping and test entry path needed to exercise the same parser in QEMU.

#### Required sequence

1. Verify the approved AD-020 wording, current main, repository instructions, and M-01 through M-04 baseline evidence. Use an isolated worktree.
2. Resolve the ramdisk mapping gate first. Test the pinned bootloader's ramdisk placement, BootInfo address and length, memory-map reservation, translation across page boundaries, and access after the kernel CR3 switch. Add only a bounded, supervisor-only, read-only, NX mapping for this experiment. If it cannot be established without broadening permanent memory contracts or weakening M-01/M-02 safeguards, stop and return for owner review.
3. Audit and pin exact upstream `rust-fatfs` source/version or record why it cannot meet bounded no_std/no-heap requirements. Do not silently change licenses or import a large unreviewed source tree.
4. Add the smallest shared `no_std` crate and a checked sector-read boundary. Keep all unsafe address handling in the guest adapter.
5. Implement FAT16/FAT32 validation, root and nested directory traversal, validated 8.3/VFAT lookup, bounded cluster chains, file open/read/seek and enumeration. FAT12 and writes must return explicit unsupported errors.
6. Generate independent raw FAT16, raw FAT32 and MBR-partitioned fixtures with known text and binary payloads, empty and fragmented multi-cluster files, nested paths, absent paths, and corrupt variants. Record generator versions, exact commands, image hashes, and fixture manifest.
7. Run host tests and parser fuzz/property tests for arithmetic overflow, invalid geometry, out-of-range LBAs, malformed directory entries, FAT mirror disagreement, invalid cluster values, early EOC, bad clusters, cycles, and truncation. A failed mount/read returns an error without panic or kernel exit.
8. Run the actual shared parser in QEMU on externally generated FAT16 and FAT32 images. Verify mount, enumeration, text/binary content hashes, cross-sector/cluster reads, fragmentation, missing paths, and corrupt-image rejection.
9. Perform at least three cold QEMU boots for each essential FAT mode and each corrupt-image mode needed to demonstrate deterministic failure handling. Save raw serial output, QEMU stderr, commands, image hashes, and validator result per run.
10. Rerun M-01, M-02, M-03, and M-04 regression workflows unchanged. Preserve the existing three safeguards: independent M-01 isolation/boot checks, M-02 frame-owner and stale-generation checks, and M-03/M-04 lifecycle and cleanup regression conditions as recorded in their reports. Any regression failure blocks completion.
11. Measure optimized parser code size, static memory/scratch bounds, ramdisk bytes, boot memory-map reservation, and QEMU guest configuration. Label QEMU measures as emulator evidence only.
12. Commit the implementation and evidence on an isolated branch; request review before integration. Do not enter S-02 under the S-01 authorization.

#### S-01 acceptance

- Shared parser builds with `no_std`; host and guest call the same parser logic.
- FAT16 and FAT32 are classified by geometry and mount correctly. FAT12 and unsupported BPBs fail with explicit errors.
- Raw and primary-MBR fixtures mount within source bounds.
- Directory enumeration and lookup cover root and nested directories, 8.3 names, valid checksum-verified LFNs, and malformed LFN fallback.
- Empty, fragmented, multi-sector, multi-cluster text and binary files read correctly; seek/read boundaries and EOF are defined.
- Chain traversal detects free/reserved/bad/out-of-range values, premature EOC, corruption, cycles, and mirror inconsistency without panic, infinite loop, or out-of-volume read.
- FAT32 active-FAT selection follows validated ExtFlags. FSInfo is not used as a required read path. Backup boot data is bounded and checked when declared.
- Guest mount uses an explicit, bounds-checked, read-only/NX RAM mapping whose lifetime is bounded by the test. No ATA/virtio driver is implied.
- At least three cold guest runs per required positive format/mount mode and three per corrupt-image rejection mode pass with saved raw evidence and image hashes.
- All M-01–M-04 regressions pass unchanged. Documentation-integrity CI passes.
- No S-01 write path, formatter, general heap, public application ABI, permanent mount namespace, DOS interrupt handler, Linux ABI, or production driver is added.

## S-02 — Separately issuable implementation goal

### S-02: Controlled FAT16/FAT32 read/write foundation

**Authority:** Requires a separate owner-issued implementation goal after S-01 is independently reviewed and integrated and after any needed write-policy decisions are approved. This review does not issue it.
**Purpose:** Add bounded write operations to the reviewed S-01 FAT16/FAT32 implementation without claiming crash-safe transactions.
**Dependency:** Exact integrated S-01 main SHA and owner-issued S-02 goal.
**Scope:** A separate writable-block interface, controlled FAT metadata/data changes, failure-injected hosted testing, and host/guest image interoperability evidence. Any use of a persistent guest block driver is a distinct scope decision.

#### Required behavior and verification

1. Keep read-only mounts possible and make write authority explicit in the Rust types/API. No write-capable handle is created from S-01's immutable source.
2. Add create file/directory, write, overwrite, append, truncate, delete, rename, cluster allocate/reclaim, directory size/entry update, FAT-copy synchronization, and FAT32 FSInfo handling.
3. Specify and test write/flush order for data, FAT entries, directory entries, backup boot metadata if changed, and FSInfo. On failure, return which operation failed and whether in-memory state may have diverged; do not claim rollback or transaction guarantees without proof.
4. Test full media, no free clusters, invalid write ranges, short writes, write errors, flush errors, duplicate names, directory capacity, FAT16 root capacity, and FAT32 directory growth.
5. Inject interruption after each durable-write boundary. Reopen every resulting image using the same library and independent host tools; verify that outcomes are bounded and understandable. Do not require every interrupted state to preserve the latest contents unless a separate durability contract is approved.
6. Verify host-to-guest and guest-to-host interchange using `fsck.fat`, mtools, or an equivalent independent implementation. Check filesystem consistency and hashes of changed file contents after remount.
7. Clearly distinguish a RAM-backed test from persistence. Mutations in a bootloader ramdisk disappear when QEMU exits unless the harness explicitly exports the modified bytes. A genuine persistence test must write to a host-backed disk image and prove changes remain after a cold VM restart; this requires a guest write transport/driver and separate S-02 scope. A saved post-run RAM image is an exported snapshot, not proof of crash-safe or device-persistent writes.
8. Report RAM usage, code size, write amplification/flush counts, and timing; don't infer whole-system power efficiency from QEMU timing.
9. Preserve and rerun M-01–M-04 regressions unchanged. Store failure-injection logs, before/after hashes, exported images, independent checker output, and exact commands.
10. Commit and request review on an isolated branch. Do not merge automatically or begin a volume manager, journal, formatter, GPT, physical storage driver, or DOS services.

#### S-02 acceptance

- Write APIs cannot be invoked through an immutable S-01 source.
- Each required mutation produces a valid volume readable by ProtoOS and at least one independent host tool.
- Full-disk and injected write/flush/interruption failures return defined errors and never panic or issue out-of-bounds writes.
- Both FAT copies and FAT32 FSInfo behavior match the documented, tested policy.
- Reopen/remount content hashes match expected results for completed operations.
- The report labels RAM-only, exported snapshot, host-backed persistence, and crash-consistency claims separately.
- M-01 through M-04 regression suites pass unchanged.
- No claim of transaction atomicity, power-loss safety, or persistent-device semantics exceeds the evidence.

## G5 — QEMU and evidence requirements

The guest test must mount images with the same parser crate as the host suite. QEMU image attachment or bootloader delivery alone is not a filesystem test. For every run, save:

- Exact source SHA, tool versions, QEMU command, test mode, and exit status.
- Source volume SHA-256, byte size, FAT type/geometry, raw or MBR mode, and partition bounds.
- Guest serial output and QEMU stderr.
- Expected versus observed path listing, file lengths, contents or content hashes, and error codes.
- Cold-boot index and run validator result.
- M-01–M-04 regression workflow links and artifact identifiers.

Three cold boots are required per essential native verification mode; a single host unit test or one QEMU boot is insufficient. A hosted parser pass is Level 2 evidence. A guest parser run is Level 3 for the stated QEMU configuration only. Neither implies physical x86-64 or Raspberry Pi support.

## Security, failure, and compatibility risks

- BPB, partition, directory, FAT, LFN, file-size, and cluster-chain fields are untrusted. Use checked arithmetic before every byte/LBA calculation and validate each range against both partition and backing source.
- Chain cycles can hang a kernel if the parser relies on eventual EOC. Bound every chain walk by the validated data-cluster count; preferably use a hop budget rather than an allocation-backed visited set.
- Never recurse through directory trees. Use iterative traversal and bounded path-component/name storage.
- A malformed LFN must not change the short entry it is attached to. Verify checksums and ordinal ordering before returning a long name.
- FAT mirrors may disagree. S-01 must reject disagreement on entries it relies upon or explicitly select only the valid active FAT when mirroring is disabled; it must not silently combine copies.
- FSInfo counts are hints and may be unknown/stale. S-01 reads do not depend on them; S-02 must not allocate based on unchecked hints.
- The bootloader ramdisk address/mapping has a lifetime and CR3-transition hazard. Never retain an unchecked pointer or writable alias. Make the guest view immutable and ensure its frames stay reserved.
- The 64 MiB specimen cap is a resource bound for this QEMU experiment, not the max supported production volume. The M-02 256 MiB allocator bound and M-04 64 KiB payload bound do not become filesystem limits.
- Microsoft FAT behavior has historical compatibility edge cases. Independent tools and generated images are necessary; parser-generated fixtures alone can encode the same bug as the parser.
- S-01 must fail closed on unsupported FAT12, GPT, extended partitions, unsupported geometry, and ambiguous volumes. No silent repair or format-on-mount.
- S-02 may expose inconsistent media after an injected interruption. Without a separately approved durability model, neither the file system nor report may claim transactions or crash safety.

## Proposed AD-020 — Owner decision required

**AD-020 — Shared FAT16/FAT32 Storage Foundation**
**Status: PROPOSED — OWNER APPROVAL REQUIRED**

ProtoOS may develop a shared FAT16/FAT32 implementation in a portable no_std library separate from hardware transports, DOS compatibility behavior, and privileged execution mechanisms. It should begin with a strictly read-only S-01 using a bounded block-read source and independently generated images. The initial native QEMU transport may use an immutable bootloader-provided ramdisk after safe mapping across the kernel page-table transition is demonstrated. S-01 may support raw FAT volumes and explicitly selected primary MBR partitions; FAT12, GPT, extended partitions, formatting, and physical disk drivers are excluded.

Write capability is a later, separate S-02 decision and implementation goal. S-02 must define write/flush ordering, FAT-copy and FSInfo updates, interruption behavior, host interoperability, and the distinction between RAM snapshots and persistent media. No crash-safe transaction semantics are implied.

This proposal does not decide permanent kernel/service placement, application ABI, IPC, volume naming, global mount policy, filesystem capacity, cache policy, or future NTFS/exFAT support. It does not amend AD-008, AD-010, AD-011, AD-014, AD-015 or OQ-15. Approval of AD-020 alone would not issue either implementation goal; S-01 and S-02 each require a separate owner-issued goal.

## Readiness and approvals

**Disposition: Ready for owner decision; not implemented.**

The bootloader API and existing QEMU flow provide a bounded candidate input mechanism without a storage controller driver. Before S-01 guest code is written, its G0 must prove how to retain the bootloader-provided ramdisk mapping after the current CR3 transition while respecting reserved frames and read-only access. The owner must approve AD-020 and separately issue S-01. S-02 remains dependent on integrated S-01 review and its own separate authorization.

No architecture decision changed. No production kernel source, prototype source, M-01–M-04 code, or project-status record changed during this review. No FAT implementation, block driver, DOS behavior, public ABI, or storage service was created.

## Sources

- Microsoft, *Microsoft Extensible Firmware Initiative FAT32 File System Specification*, version 1.03, 2000-12-06: [Microsoft-hosted specification](https://download.microsoft.com/download/1/6/1/161ba512-40e2-4cc9-843a-923143f3456c/fatgen103.doc). Use the FAT type determination, BPB, directory, long-name, and FAT32 FSInfo/backup-boot sections as the format reference.
- Pinned bootloader API source, v0.11.17: [BootInfo fields](https://github.com/rust-osdev/bootloader/blob/v0.11.17/api/src/info.rs), [ramdisk virtual mapping configuration](https://github.com/rust-osdev/bootloader/blob/v0.11.17/api/src/config.rs), [BIOS builder API](https://docs.rs/bootloader/0.11.17/bootloader/struct.BiosBoot.html), [ramdisk test](https://github.com/rust-osdev/bootloader/blob/v0.11.17/tests/ramdisk.rs), [bootloader mapping implementation](https://github.com/rust-osdev/bootloader/blob/v0.11.17/common/src/lib.rs).
- Candidate library upstream: [rafalh/rust-fatfs](https://github.com/rafalh/rust-fatfs) and its documented [no_std feature guidance](https://github.com/rafalh/rust-fatfs#no_std-usage). No revision was adopted or vendored during this review.
- Current baseline evidence: [M-04 workflow run 42808879947](https://github.com/GeoBot985/ProtoOS/actions/runs/42808879947) and [documentation-integrity run 42808879901](https://github.com/GeoBot985/ProtoOS/actions/runs/42808879901), both completed successfully on `5c4bb1d42d3ce5e85699d4bfe81453070115c490`.
