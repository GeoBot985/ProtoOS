# ProtoOS Component Architecture

![ProtoOS component architecture diagram](PROTOOS-COMPONENT-DIAGRAM.svg)

This reference describes the active implementation in the repository. It is a source map for learning and review, not a complete future architecture or a statement that every module is part of the normal desktop build. The SVG groups major responsibilities and labels build-time, runtime and verification relationships.

## Overall architecture

The current boot path packages a selected `kernel/core` build into a BIOS image. The kernel's common entry and service logic dispatch into x86-64 mechanisms for boot, memory, exceptions, interrupts and devices. In GUI profiles, those mechanisms connect a framebuffer and input devices to the separate Rust GUI crate. The GUI crate owns desktop/window behavior and built-in application models.

Storage and executable-format crates provide bounded parsing logic used by selected kernel paths. DOS compatibility is divided between a bounded instruction emulator, GUI session code and protected execution in the x86-64 kernel. Feature flags select many milestone and compatibility paths; their presence in the tree does not mean they all run together in the normal desktop.

Build tools, tests, fixtures and documentation support development and verification but are not kernel runtime components. `tools/` invokes compilers and QEMU; `tests/` validates selected host and emulated behaviors; `docs/` records scope, decisions, status and evidence.

## Major subsystem boundaries

- **Boot image and kernel:** `kernel/image/` is a build-time packager. `kernel/core/` contains the `no_std` kernel and its feature-selected entry and execution paths. The image builder uses the bootloader crate and a kernel artifact; it is not itself runtime code.
- **Kernel and platform:** common kernel responsibilities are organized under `kernel/core/`, while the current hardware implementation lives in `kernel/core/src/arch/x86_64/`. This is an x86-64 QEMU implementation path, not a replaceable ARM64 or physical-device implementation. The diagram does not infer a driver process or IPC design.
- **GUI and platform integration:** `gui/` is an optional toolkit with windows, rendering, input routing, shell state and application dispatch. The current QEMU desktop's framebuffer and hardware event handling are wired through x86-64 kernel code. The GUI library is experimental and does not define a permanent OS ABI.
- **Storage:** `fat/` contains bounded read-only FAT parsing. The kernel RAM-disk and GUI storage adapters connect it to File Explorer and document reads. Writable persistent storage and a general storage service are not represented as implemented.
- **Compatibility and formats:** `dos16/` provides bounded real-mode DOS instruction/service behavior. Protected DOS/DPMI execution is implemented in selected x86-64 kernel paths, with GUI session support in `gui/`. `elf64/` and `pe32/` are parser crates; LE parsing is in the kernel's R10 module. These are limited profiles, not general ELF, Windows, DOS or DPMI compatibility claims.
- **QEMU payload discovery:** `fwcfg/` parses a bounded QEMU `fw_cfg` directory. It is a host-specific mechanism used by selected kernel application-loading paths, not a portable storage or firmware abstraction.
- **Applications:** built-in Calculator, Text Editor, File Explorer and other desktop apps are defined by `gui/src/applications.rs` and its application modules. The root `apps/` C sources are native execution specimens for tests, not the built-in desktop catalogue.
- **Development infrastructure:** Python and PowerShell build/launch utilities live in `tools/`; host checks, QEMU validators and test fixtures live in `tests/` and related fixture/specimen directories. Rust unit tests also remain next to implementation modules. These paths do not execute as kernel services.

## Component reference

### Boot / image packager

- **Name:** BIOS image packager
- **Path:** `kernel/image/`, especially `kernel/image/build.rs`
- **Purpose:** Consume the built kernel artifact and produce a BIOS boot image with the bootloader crate.
- **Main dependencies:** `bootloader` build dependency and the `kernel` artifact.
- **Main consumers:** `tools/kernel/build.py` and launch/test workflows that need a boot image.
- **Current role:** Build-time image packaging for the current x86-64 QEMU flow.
- **Notes / limitations:** This does not establish another boot protocol, architecture or physical-hardware path.

### Kernel core

- **Name:** Kernel core
- **Path:** `kernel/core/`; entry and mode selection in `kernel/core/src/main.rs`
- **Purpose:** Provide boot-time setup, memory and execution foundations, exception/service dispatch and selected runtime profiles.
- **Main dependencies:** `bootloader_api`, `elf64/`, `fwcfg/` and `fat/`; optional feature dependencies include `pe32/`, `dos16/`, `gui/`, `kernel/legacy-mediator/` and `kernel/gui21-model/`.
- **Main consumers:** `kernel/image/` packages its artifact; x86-64 modules implement its current platform path; selected desktop and application profiles use its services.
- **Current role:** Privileged `no_std` kernel with separately selected baseline, GUI, native-application and compatibility modes.
- **Notes / limitations:** The codebase contains many milestone-specific feature paths. It does not provide a general process ABI or prove all profiles are concurrently available.

### x86_64 platform support

- **Name:** x86-64 platform and device mechanisms
- **Path:** `kernel/core/src/arch/x86_64/`
- **Purpose:** Implement boot entry, paging, contexts, exceptions, interrupts, timer handling, input devices, framebuffer drawing and QEMU-oriented integrations.
- **Main dependencies:** Kernel core state and x86-64 CPU/device mechanisms; selected modules use `fwcfg/`, `fat/`, and `gui/`.
- **Main consumers:** Kernel profile dispatch and the current QEMU desktop/runtime paths.
- **Current role:** The implemented hardware-facing path for the bounded x86-64 QEMU target.
- **Notes / limitations:** ARM64, Raspberry Pi 5 and physical-machine operation are not established by this directory or its QEMU tests. Device/process placement beyond the current source structure remains an architectural question.

### GUI foundation

- **Name:** GUI toolkit and desktop
- **Path:** `gui/`
- **Purpose:** Model windows, events, input, software rendering, shell state, widgets and application lifecycle.
- **Main dependencies:** Rust core/library facilities; optional `dos16/` dependency for DOS console functionality.
- **Main consumers:** The optional GUI kernel profile and hosted tests/examples.
- **Current role:** Shared desktop and window foundation with an optional shell and built-in applications.
- **Notes / limitations:** The library describes its APIs as experimental; the current kernel display/input backend is x86-64-specific. GUI-less kernel profiles remain available.

### Built-in applications

- **Name:** Desktop applications
- **Path:** `gui/src/applications.rs`, `gui/src/applications/`, and related GUI application modules
- **Purpose:** Implement built-in application definitions and state, including Calculator, Text Editor, File Explorer, Notes, Document Viewer, About and DOS views.
- **Main dependencies:** GUI window, event, rendering and filesystem-request models.
- **Main consumers:** GUI desktop dispatch and the kernel's GUI integration.
- **Current role:** In-process built-in desktop application models.
- **Notes / limitations:** These are not isolated executable processes. `apps/` contains native execution specimens used in test profiles, not these built-ins.

### Storage / FAT

- **Name:** Read-only FAT and desktop storage adapter
- **Path:** `fat/`; kernel adapters in `kernel/core/src/arch/x86_64/fat_ramdisk.rs` and `kernel/core/src/arch/x86_64/gui/storage.rs`
- **Purpose:** Parse FAT16/FAT32 metadata, read bounded files from a RAM disk, and answer GUI file/document requests.
- **Main dependencies:** The FAT crate is standalone; the kernel adapter uses `fat/` and `gui/` request structures.
- **Main consumers:** Selected kernel loading paths and File Explorer/document views.
- **Current role:** Read-only FAT-backed files in the tested desktop configuration.
- **Notes / limitations:** No writable filesystem or broad storage-device abstraction is established.

### DOS compatibility and DPMI

- **Name:** DOS emulator and protected execution
- **Path:** `dos16/`, `gui/src/dos_catalog.rs`, `gui/src/dos_execution.rs`, `kernel/core/src/arch/x86_64/r10.rs`, `kernel/core/src/arch/x86_64/r11.rs`, `kernel/core/src/arch/x86_64/gui20.rs`, `kernel/core/src/arch/x86_64/gui21.rs` and `kernel/core/src/arch/x86_64/gui22.rs`
- **Purpose:** Provide selected real-mode DOS behavior, GUI sessions, LE loading, protected-mode transitions, memory/descriptor services and bounded scheduling.
- **Main dependencies:** DOS execution uses `dos16/`; protected paths use kernel paging/context management, `elf64/`-independent LE code, and optional `kernel/legacy-mediator/` or `kernel/gui21-model/` feature paths.
- **Main consumers:** DOS demonstrations and selected GUI-20 through GUI-22 compatibility profiles.
- **Current role:** Deliberately limited compatibility demonstrations, including the accepted bounded GUI-22 x86-64 QEMU scope.
- **Notes / limitations:** Only selected instructions and services are covered. GUI-22 uses a bounded two-context design; concurrent execution of two different application images is not established. This is not a general DOS, DPMI, Windows or Linux userspace environment.

### Legacy mediator

- **Name:** Legacy instruction mediator
- **Path:** `kernel/legacy-mediator/`
- **Purpose:** Decode and bound a small set of legacy I/O instruction semantics without performing hardware I/O itself.
- **Main dependencies:** Rust core library only.
- **Main consumers:** Optional kernel GUI-20 / protected compatibility dispatch.
- **Current role:** Small compatibility helper; kernel code retains privileged I/O, pointer, exception and cleanup responsibilities.
- **Notes / limitations:** It is feature-specific and is not a generic device or driver framework.

### GUI-21 state model

- **Name:** GUI-21 model
- **Path:** `kernel/gui21-model/`
- **Purpose:** Hold feature-local bounded service state used by the GUI-21 path.
- **Main dependencies:** Rust core library only.
- **Main consumers:** The optional `kernel/gui21` feature.
- **Current role:** Experimental model crate in the kernel workspace.
- **Notes / limitations:** Its source explicitly says it does not define a ProtoOS handle or syscall ABI; it is not a general application service.

### Executable format components

#### ELF64

- **Name:** Bounded ELF64 parser
- **Path:** `elf64/`
- **Purpose:** Parse bounded static ELF64 executable layouts and expose load plans and hashing helpers.
- **Main dependencies:** Rust core library only.
- **Main consumers:** Kernel M-04 application loading and related validation paths.
- **Current role:** Parser used by selected native-application profiles.
- **Notes / limitations:** M-04 supports a restricted static executable profile, not a general dynamic ELF environment.

#### PE32

- **Name:** Bounded PE32 parser
- **Path:** `pe32/`
- **Purpose:** Parse selected PE32 layouts and import metadata for bounded compatibility demonstrations.
- **Main dependencies:** Rust core library only.
- **Main consumers:** Optional kernel R3/R4 profiles and the developer inspection utility.
- **Current role:** Experimental parser used by selected x86-64 QEMU modes.
- **Notes / limitations:** Parsing and selected import demonstrations do not establish a Windows runtime, Wine port or broad application compatibility.

#### LE

- **Name:** LE loader and relocation logic
- **Path:** `kernel/core/src/arch/x86_64/r10/le32.rs` and related `r10.rs` / `r11.rs` modules
- **Purpose:** Inspect and load a bounded subset of LE images and apply selected relocations for protected execution experiments.
- **Main dependencies:** Kernel paging, memory leases and protected execution code.
- **Main consumers:** Selected GUI-18 through GUI-22 protected compatibility modes.
- **Current role:** Kernel-local format path; there is no standalone LE crate.
- **Notes / limitations:** Object, page, fixup and image capacities are fixed and narrow. Do not treat it as a general LE loader.

### QEMU fw_cfg reader

- **Name:** Firmware configuration reader
- **Path:** `fwcfg/`
- **Purpose:** Validate and parse a bounded QEMU `fw_cfg` directory to locate a named application payload.
- **Main dependencies:** Rust core library only.
- **Main consumers:** Selected kernel M-04 and compatibility loading paths.
- **Current role:** QEMU-specific payload discovery helper.
- **Notes / limitations:** This is not a portable firmware or filesystem API.

### Development tools

- **Name:** Build, launch and development utilities
- **Path:** `tools/`, especially `tools/kernel/`, `tools/fat/`, `tools/retro/` and `tools/fixtures/`
- **Purpose:** Build the image, prepare fixtures, launch QEMU and collect or inspect evidence.
- **Main dependencies:** Python standard library, PowerShell, Cargo/Rust toolchains and external QEMU/compiler tools as needed.
- **Main consumers:** The developer and test runners.
- **Current role:** Host-side development infrastructure, separate from Rust OS implementation.
- **Notes / limitations:** Tool success is not itself proof of kernel behavior; claims require the associated runtime evidence.

### Tests and fixtures

- **Name:** Host and integration verification
- **Path:** `tests/host/`, `tests/kernel/`, `tests/retro/`, `tests/fixtures/`; related payloads are in `fixtures/`, `specimens/` and `apps/`
- **Purpose:** Exercise library logic, build/verification tooling and selected QEMU runtime profiles with attributable fixtures.
- **Main dependencies:** The implementation crates, `tools/` runners, Python and QEMU for relevant scenarios.
- **Main consumers:** Project maintainers and independent reviewers.
- **Current role:** Targeted host checks and runtime validators. Rust unit tests also live beside implementation source.
- **Notes / limitations:** A validator covers only its declared profile and acceptance scope. Fixtures and specimens are inputs, not normal runtime applications.

### Documentation

- **Name:** Project, architecture and implementation records
- **Path:** `docs/`, `README.md` and `AGENTS.md`
- **Purpose:** Explain project intent, approved and open decisions, current status, milestone specifications, evidence and development history.
- **Main dependencies:** Source, commits and cited test evidence.
- **Main consumers:** The owner, contributors and independent reviewers.
- **Current role:** Human navigation and review context, not an executable source of truth.
- **Notes / limitations:** Status pages and reports do not replace source inspection or test artifacts; archived external material is intentionally omitted from this map.

## Runtime components versus development infrastructure

The runtime areas are the kernel, its current x86-64 implementation, optional GUI, storage and format libraries, and selected compatibility paths. `tools/`, test runners, fixtures and documentation support building and checking those areas; they are not loaded as ProtoOS services. Some feature-specific code and test hooks are compiled into deliberately selected kernel profiles, so a repository path alone does not establish that it is present in the normal desktop image.

## Relationship summary

| From | Relationship | To | Scope |
| --- | --- | --- | --- |
| `kernel/image/` | packages | `kernel/core/` | Build-time BIOS image creation |
| `kernel/core/` | uses | `kernel/core/src/arch/x86_64/` | Current platform implementation |
| x86-64 GUI integration | hosts | `gui/` | Optional current QEMU desktop |
| Kernel RAM-disk adapter | reads | `fat/` | Bounded read-only file access |
| Kernel loaders | loads | `elf64/`, `pe32/`, kernel LE code | Feature-selected image formats |
| GUI desktop | hosts | built-in apps | In-process application models |
| GUI compatibility views | runs | DOS/DPMI paths | Selected bounded profiles |
| `tools/` | builds | `kernel/image/` | Host-side build and launch |
| `tests/` | verifies | selected runtime profiles | Host and QEMU scope only |

## Reading the diagram

The SVG is intentionally grouped by subsystem rather than listing every Rust module. Component boxes give repository paths and responsibilities; the colors and line styles distinguish runtime flow, build-time production and verification/context links. The dotted outline identifies the experimental GUI-21 state model. Zoom the vector image for detailed labels.
