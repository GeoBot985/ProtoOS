# GUI-21 — DOS Service Integration Assessment (G0)

**Baseline source:** `ca04209b17d93b8b34c23b55bf5e91f1dec4c103`  
**Specification-first commit:** `22c01d79b7b4947fb45de3acc612cf5daae2629a`  
**Assessment status:** Source audit complete; protected-mode INT 21h plus the existing S-01 RAM disk is feasible without a new filesystem subsystem. This assessment is not runtime acceptance evidence.

## Existing source findings

### Protected-mode execution and exception return

- `kernel/core/src/arch/x86_64/r11.rs` loads the bounded LE plan, maps its code RX and data RW/NX, allocates a private one-page RW/NX stack, checks guard pages, activates a private CR3, and enters the application through `r2::enter_r11`.
- R11 uses the existing 32-bit compatibility code selector at CPL3 and flat user data selector `0x1b`. The application frame is assembled in `kernel/core/src/arch/x86_64/exceptions.rs`; its common R2 trap frame contains saved general registers, vector, synthetic/architectural error slot, RIP, CS, RFLAGS, RSP and SS. `r11::dispatch` verifies CPL3 selectors, private CR3, stack and instruction address before accepting a resumable trap.
- GUI-20 installs temporary R2 gates for `#GP(13)`, `#PF(14)` and CPL3 completion vector 132. `R2IdtSnapshot` currently saves exactly those three entries; `restore_r2_vectors` restores them after the application returns. The normal IDT has DPL3 gates at vectors 128/129; other unassigned vectors are not exposed to CPL3.
- `Gate::interrupt` constructs a DPL0 interrupt gate. The GUI-21 path therefore needs a feature-local vector-33 gate with DPL3 attributes and a no-error ISR stub. The CPU-saved RIP for this software interrupt is already the address after the `INT` instruction, so the DOS handler must not increment it. Only vector 33 is to be exposed; unrelated software interrupts remain unauthorized and terminally contained by the existing R11 exception path.
- `R2_ACTIVE_KERNEL_RSP` and the entry assembly preserve the interrupted kernel continuation. On a resumable result, the common entry restores the application frame with `iretq`; on terminal return it restores the saved kernel register/flags context and returns into R11 cleanup. R11 restores the temporary IDT snapshot before final application unmapping/lease release.

### Extended state and registers

- GUI-20's `ExtendedState` buffers are 512 bytes and 16-byte aligned. `prepare_extended_state` checks CPUID FXSR/SSE, CR0/CR4 requirements, keeps OSXSAVE clear, saves the kernel image, and its R2 entry saves application FXSAVE state before Rust dispatch and restores it before `iretq`.
- The assembly's compile-time extended-state switch and R11 setup currently key off GUI-20. GUI-21 must select this already tested FXSAVE subset for its resumable INT path, including terminal kernel-state restoration. No AVX/XSAVE facility is needed or authorized.
- The existing `gui20::CompatTrapFrame` documents the 22-slot saved frame and compile-time offsets. R11's dispatcher also reads the frame's saved EAX and ESI directly. A GUI-21 service dispatcher must use the same saved frame and modify only its explicitly documented result-register fields and saved CF bit.

### Filesystem and file-reader path

- `fat/src/lib.rs` is a `no_std`, `forbid(unsafe_code)` read-only FAT16/FAT32 parser. It provides a `BlockRead` boundary, `Volume::mount`, `open_file`, `ReadFile::seek`, and bounded `ReadFile::read`; FAT12 is explicitly unsupported. Existing host tests cover FAT geometry, bounds and malformed structures.
- `kernel/core/src/arch/x86_64/s01_fs.rs` implements the existing RAM-disk `BlockRead` adapter over the S-01 supervisor-only alias at `0x0000_0200_0000_0000`. Sector reads are checked against the bootloader-reported volume length and copied from that mapped image. Its directory and GUI file-read functions mount the shared parser and read actual file contents.
- `kernel/image/build.rs` already accepts `S01_RAMDISK_PATH` and calls the bootloader's `set_ramdisk`. `paging.rs` validates the RAM disk's physical reservation, bounds it to 64 MiB, and maps it read-only/NX at the fixed S-01 address. `r10.rs` seeds R11's private root from the supervisor root and preserves PML4 entry 4 (the RAM-disk mapping) without its user bit; the app cannot read the filesystem directly, while the trusted R11 handler can use the existing `s01_fs::RamDisk` adapter.
- GUI-07's Explorer/document functions call `s01_fs::gui_list` and `gui_read_file_chunk`, which use `Volume` and `ReadFile` rather than an in-memory filename table. This is a direct precedent for using the same parser and mapped volume in GUI-21.
- The parser's `ReadFile` borrows its `Volume`, so the simplest bounded application-handle representation is feature-local metadata (owner CR3, approved 8.3 name, file size and current offset). Each open/read can mount and reopen through the existing parser and seek to the saved offset. The per-call read and destination staging remain bounded. This adds no second parser or permanent filesystem handle API.
- A reproducible self-authored FAT16 test image can be supplied through `S01_RAMDISK_PATH`; QEMU uses only the generated boot image and no host folder shares or physical disk. Thus genuine FAT-backed data is available without building another storage subsystem. Runtime readability through the R11 root remains a GUI-21 acceptance item.

### Application-memory validation and ownership

- R11 keeps image leases in the R10 controller through the entire user execution and unmaps/revokes/releases them in `r10::cleanup_r11`. The private image currently has two object slots and one dedicated one-page guarded stack. Completion/fault paths already validate the active CR3 and user selectors.
- `gui20::owned_readable_data` currently validates one byte in the data-object range and checks the leaf PTE. It is deliberately insufficient for GUI-21's full strings and read destinations. No reusable full-span checked copy-in/copy-out API was found in the R11 path.
- GUI-21 therefore needs feature-local checked spans: overflow-safe end calculation; containment in the application's approved data or stack region; page-by-page present/user/writable/NX checks as appropriate; expected active CR3; and no supervisor, guard, unmapped, or executable/read-only destination pages. Copy-in/out must happen only after whole-span validation. A 1,024-byte local staging buffer supports read failure atomicity.
- File references are to be tagged with the single active R11 application CR3 and feature-local ownership identity. Numeric DOS handles are local to this experiment and cannot expose kernel pointers or another application's resources. The experiment must not claim generation-based stale-handle protection unless it implements it.

### Existing DOS semantics

- `dos16/src/lib.rs` has an interpreter-level `INT 21h` dispatch, including AH=09h `$`-terminated output and AH=4Ch exit; it also models selected interactive input. This runs under an emulated 16-bit machine and its callbacks, not through a protected-mode kernel gate.
- The interpreter does not provide the required six-function service surface as a reusable protected-mode service. It has no demonstrated file-backed AH=3Dh/3Fh/3Eh flow or AH=30h version response in the audited dispatch. Its semantics are reference knowledge only; no interpreter implementation is reused as the native boundary.

## GUI-21 integration decision within the authorized experiment

Proceed with a feature-local `gui21` execution mode layered on the existing R11/R2 transition. Install and later restore only the temporary CPL3 DPL3 vector-33 gate in addition to the existing R2 vectors. Route the gate to a bounded six-function dispatcher, validate saved-frame provenance, keep actual IF/IOPL policy unchanged, reuse GUI-20's supported FXSAVE path, and return to the native LE frame without additional RIP advancement.

For file access, reuse `protoos-fat-ro` through the already mapped read-only S-01 boot RAM disk, staged via the existing `S01_RAMDISK_PATH` build interface. Store only feature-local application handle metadata and reopen/seek through the parser per operation to avoid a self-referential persistent `ReadFile` borrow. Restrict the namespace to one root directory and DOS 8.3 names. Use temporary test-only register conventions and internal state; do not promote them to public contracts.

This path is source-supported but still requires QEMU proof for vector privilege/provenance, cross-page checked spans, real FAT reads, continuation, file/IDT/xstate cleanup and all requested negative cases. If implementation reveals that preserved PML4 entry 4 is absent/unsafe under R11, that full-span mappings cannot be validated, or that FAT reads cannot be performed transactionally, stop at that gate and report the blocker rather than bypassing it.

## Applicable governance

This bounded experiment follows AD-003 (application isolation), AD-005 and
AD-009 (focused evidence-led work), AD-006 (selected compatibility only),
AD-008 (no reflexive core expansion), AD-010 and AD-015 (ownership/lifecycle
and authority constraints), AD-011 (claim-specific verification), and
AD-014 (no unapproved permanent service placement). OQ-3, OQ-4, OQ-6,
OQ-23 and OQ-30 remain open; GUI-21's fixed LE frame, temporary service gate,
per-app table and tested volume path are experimental only and do not settle
those questions.
