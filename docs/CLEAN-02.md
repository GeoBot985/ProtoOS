# CLEAN-02 source simplification

Starting revision: `7239612d744adb4e58839fa557aa5aeb2a56542d`.
Tested implementation: `06466015f13796e41cd3f38cc8dbc5a8e2e4ba4a`.

## Rust inventory

Counts are physical lines including comments and blanks. The test column
includes standalone test files and trailing inline test modules. Examples
are counted separately. A few test-gated helpers outside those modules
are counted with their implementation file. Counts include retained
feature profiles and build-time Rust.

| Component | Files before → after | Production before → after | Test before → after | Example lines after | Largest file after (lines) |
| --- | ---: | ---: | ---: | ---: | --- |
| `dos16` | 1 → 1 | 996 → 996 | 400 → 400 | 0 | `dos16/src/lib.rs` (1,396) |
| `elf64` | 1 → 1 | 274 → 274 | 283 → 283 | 0 | `elf64/src/lib.rs` (557) |
| `fat` | 3 → 3 | 1,120 → 1,120 | 491 → 491 | 0 | `fat/src/lib.rs` (1,120) |
| `fwcfg` | 1 → 1 | 88 → 88 | 102 → 102 | 0 | `fwcfg/src/lib.rs` (190) |
| `gui` | 28 → 32 | 11,407 → 11,431 | 4,601 → 4,595 | 429 | `gui/src/dos_execution.rs` (1,807) |
| `kernel/core` | 29 → 30 | 19,439 → 19,434 | 354 → 354 | 0 | `kernel/core/src/arch/x86_64/r11.rs` (2,672) |
| `kernel/gui21-model` | 1 → 1 | 374 → 374 | 188 → 188 | 0 | `kernel/gui21-model/src/lib.rs` (562) |
| `kernel/image` | 2 → 2 | 37 → 37 | 0 → 0 | 0 | `kernel/image/build.rs` (34) |
| `kernel/legacy-mediator` | 1 → 1 | 222 → 222 | 169 → 169 | 0 | `kernel/legacy-mediator/src/lib.rs` (391) |
| `kernel/tests` | 2 → 2 | 0 → 0 | 159 → 159 | 0 | `kernel/tests/m03_lifecycle_host.rs` (155) |
| `pe32` | 2 → 2 | 944 → 944 | 486 → 486 | 0 | `pe32/src/lib.rs` (1,307) |
| `tests` | 1 → 1 | 2 → 2 | 0 → 0 | 0 | `tests/kernel/r10_le32_tests.rs` (2) |

Largest remaining implementation files by production lines:

- `kernel/core/src/arch/x86_64/r11.rs` (2,672)
- `kernel/core/src/arch/x86_64/m03.rs` (2,004)
- `gui/src/desktop.rs` (1,759)
- `kernel/core/src/arch/x86_64/exceptions.rs` (1,526)
- `gui/src/dos_execution.rs` (1,451)
- `kernel/core/src/arch/x86_64/gui.rs` (1,333)
- `gui/src/applications.rs` (1,130)
- `fat/src/lib.rs` (1,120)

## Component responsibilities and dependencies

| Component | Main responsibilities and dependencies | Feature paths |
| --- | --- | --- |
| kernel/core | x86-64 boot, paging, frame allocation, contexts, exceptions and dispatch. Uses bootloader_api, elf64, fat and fwcfg. Optional dependencies include gui, dos16, pe32, legacy-mediator and gui21-model. | Baseline headless path, GUI-only desktop and GUI-22 protected desktop. Explicit GUI-22 test features add controlled behavior. |
| kernel/image | Packages the kernel into a BIOS boot image. Uses the pinned bootloader build dependency and the kernel binary artifact. | Host build tool for the x86-64 QEMU boot path. |
| kernel/gui21-model | Bounded compatibility-call state and outcomes. Contains no external crate dependencies. | GUI-21 and later compatibility profiles. |
| kernel/legacy-mediator | Mediates bounded legacy execution operations. | R-11 and the later protected desktop profiles. |
| gui | Geometry, rendering, damage tracking, controls, window management, application dispatch and native desktop apps. PS/2 bytes become normalized UI events. DOS views use the optional dos16 crate. | Hosted std API, bare-metal no-std toolkit, DOS Hello and DOS console profiles. |
| dos16 | Bounded DOS instruction and service emulation with no external crate dependencies. | DOS demos and compatibility sessions. |
| fat | Read-only FAT volume parsing, traversal and reads. Kernel integration is in fat_ramdisk. No external crate dependencies. | Kernel service and host fixture tests. |
| elf64 | ELF64 parsing and load planning with no external crate dependencies. | Native kernel loader and host validation. |
| pe32 | PE32 parsing and import inspection with no external crate dependencies. | Library for optional kernel compatibility profiles, and a std inspection binary. |
| fwcfg | QEMU firmware configuration interface with no external crate dependencies. | QEMU boot and fixture inputs. |
| tests | Standalone Rust LE parser host harness. Python validators use the existing executable and evidence interfaces. | Host verification. |

M-02 through M-04, S-01 and R-series names identify bounded milestone
paths. Some are standalone historical specimen modes, while others supply
code to current profiles. R-10 LE parsing and R-11 protected execution
are examples of reused paths. The archived experiments and captures in
CLEAN-01 are outside the active implementation. No milestone profile
was removed based on desktop visibility or a compiler warning in one mode.

## Implementation changes

- Desktop state and event handling stay in desktop.rs. Desktop painting
  and shared hit-test geometry are in desktop/view.rs. Desktop and
  application unit tests are in neighboring tests.rs modules.
- DOS app views and input handlers moved to applications/dos.rs.
  Application registry, native apps and dispatch stay in applications.rs.
- Kernel GUI storage integration moved to gui/storage.rs. Explorer and
  Document Viewer share their existing byte hash calculation.
- Renamed s01_fs.rs to fat_ramdisk.rs. Removed gui_read_file, which had
  no callers across the tracked Rust tree. Supported reads use the
  chunk functions. Removed a redundant cursor theme argument and an
  unnecessary mutable scheduler binding.
- Corrected feature gates for the DOS Lab menu and hosted compatibility
  example. The Hello-only build can use the catalog internally. Existing
  public DOS console APIs remain available under the console feature.
- No dependencies, supported profiles, diagnostic markers, or production
  fixtures were removed. Python remains in tools and tests.

## Verification

- GUI host tests passed in all three configurations using the pinned
  nightly: default 103, DOS Hello 118, DOS console 122.
- Baseline, normal GUI, GUI-22 desktop and GUI-22 desktop with the
  explicit test feature built successfully. The protected variants were
  built here but did not receive a new acceptance run.
- The Windows launcher booted the normal desktop with the existing FAT
  image. Guest input via QEMU verified menu navigation, foreground focus,
  Calculator keyboard addition and Escape close, Text Editor entry, and
  Explorer opening and displaying TEST.TXT. QEMU remains running.
- Serial capture: desktop-20261208-153710.serial.log under
  %LOCALAPPDATA%/ProtoOS/clean01/logs. The guest was configured for
  256 MiB. The QEMU host working set sampled about 118 MiB. No performance
  comparison or power measurement was made.
- AD-002, AD-011 and the bounded x86-64 scope of AD-016 were preserved.
  No architectural decision or open question was resolved.

## Remaining opportunities

The desktop event controller still coordinates more behavior than the
view module. A future pass can evaluate extracting menu event routing and
taskbar interaction. Kernel GUI still joins hardware input, DOS sessions,
and the run loop. Separate these only after tracing the protected IRQ and
scheduling paths. The protected runtime and DOS workspace are still the
largest concentrations of responsibilities. Compiler warnings there
need feature-specific review. Historical verifier paths and serial
markers should change only alongside their consumers and evidence.
