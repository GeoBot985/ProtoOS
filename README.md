# ProtoOS

**A real operating system, small enough to understand.**

ProtoOS is an original, Rust-first operating system and an educational systems-engineering project. Its purpose is to understand how operating systems work and to explore how a single human developer can manage a complex software project with AI assistance.

The central idea is to build an OS substantial enough to be functional, yet simple enough that a learner can still see its moving parts: booting, memory management, application execution, input, graphics, windows and filesystem access. The goal is not merely to make these features work, but to understand how they work together.

ProtoOS boots its own kernel and runs a graphical desktop in x86-64 QEMU. It is not a Linux distribution or a Windows skin. Existing components, such as the bootloader, are reused selectively where appropriate.

## Try the desktop

On a Windows development host with Git, PowerShell 7, Python, the pinned Rust toolchain and QEMU installed:

```powershell
git clone https://github.com/GeoBot985/ProtoOS.git
cd ProtoOS
pwsh -File tools/kernel/launch_desktop.ps1
```

The launcher builds the normal GUI profile, verifies the bundled FAT16 image and opens QEMU with 256 MiB of configured guest RAM. Build artifacts and logs are stored outside the checkout by default. Close QEMU to exit. Minimum RAM requirements have not been measured.

## What is implemented today

| Component | Capability |
| --- | --- |
| Kernel | Boot, physical frame allocation, paging, exception handling, bounded native application loading and execution |
| Desktop | Software rendering, Start menu, taskbar, window controls, focus, themes and keyboard/mouse input |
| Built-in apps | Calculator, Text Editor, Counter, Notes Viewer, About, File Explorer and Document Viewer |
| Storage | Read-only FAT16/FAT32 parsing and file reads through a RAM disk; desktop FAT16 access demonstrated |
| DOS | Bounded instruction emulation, text console, windowed VGA demonstrations and selected DOS services |
| Executable formats | ELF64, PE32 and LE parsing/loading work in bounded profiles |
| Protected DOS/DPMI | Experimental two-context execution, separate address spaces, selected memory/descriptor services, timer scheduling and desktop lifecycle |

The normal desktop has been tested interactively after the latest source reorganisation. The protected desktop profiles were build-checked at that revision; their latest runtime acceptance predates the cleanup. These are bounded demonstrations, not claims of full DOS or Windows compatibility.

## How we developed it

The project is human-directed and AI-assisted. The owner defines the objectives, makes architectural decisions and sets acceptance criteria. ChatGPT assists with research, specifications and independent source/evidence review; Codex implements and tests. AI is an engineering aid, not the architectural authority.

We began with independent feasibility experiments, then established a minimal bootable kernel, integrated memory and execution foundations, storage and a desktop, and explored selected legacy application support. An independent audit prompted verification improvements and separation of runtime behaviour from test specimens. Repository consolidation and source simplification made the code easier to navigate.

Our working cycle is **Explore → Decide → Design → Implement → Validate → Reassess**. Development now takes place directly on `main` using small tested commits, exact-source evidence and independent review where warranted. Historical experiments and bulky captures are archived rather than cluttering the active checkout.

See [the development journey](docs/DEVELOPMENT_JOURNEY.md).

## A manageable codebase

At the December 8, 2026 cleanup baseline, the project contains approximately 35,000 physical lines of production-classified Rust (including experimental profiles and build-time Rust), of which about 11,400 belong to the GUI. The clean checkout measured 26.4 MiB excluding Git metadata, with 461 tracked files. These are source inventory and owner-reported checkout measurements, not runtime memory requirements.

CLEAN-02 recorded 343 passing GUI test executions across three feature configurations and four successful build configurations. CLEAN-01 recorded 282 passing Python tests and one skip. These are scoped test outcomes, not a complete release certification.

## Direction and limitations

The long-term aim is a portable, resource-conscious OS with an optional, familiar desktop, defined by stable contracts. Raspberry Pi 5 and physical x86 hardware remain future targets. Selected Wine components and Linux driver source may inform future compatibility work; a Linux userspace or wholesale Wine port is not a goal.

ProtoOS is experimental. Writable persistent storage, a general application ABI, distinct-image concurrent loading, broad hardware support and mature DOS/Windows compatibility are not established. Application lifecycle, CPU-state correctness and input queue remediation remain outstanding. GUI-23 remains suspended. No minimum-hardware, physical-platform or power-efficiency claim is made.

## Documentation

- [Current project status](docs/PROJECT_STATUS.md)
- [Development journey and educational purpose](docs/DEVELOPMENT_JOURNEY.md)
- [Component architecture diagram and reference](docs/architecture/PROTOOS-COMPONENT-DIAGRAM.md)
- [Founding charter](docs/FOUNDING_CHARTER.md)
- [Architecture decisions](docs/ARCHITECTURE_DECISIONS.md)
- [Open questions](docs/OPEN_QUESTIONS.md)
- [Development plan](docs/DEVELOPMENT_PLAN.md)
- [Independent review guide](docs/INDEPENDENT_REVIEW.md)
- [Repository cleanup](docs/CLEAN-01.md) and [source simplification](docs/CLEAN-02.md)
- [Verification remediation](docs/audit/remediation/REM-01-RESULTS.md) and [fixture separation](docs/audit/remediation/REM-02-RESULTS.md)

Historical reports retain their original revisions and paths. Archived artifacts can be recovered using the CLEAN-01 instructions. A passing documentation check does not establish that the OS builds or boots.

## Building and running

- `kernel/` contains the x86-64 kernel and boot image builder.
- `gui/` contains the desktop toolkit and native desktop applications.
- `fat/`, `dos16/`, `elf64/`, `pe32/` and `fwcfg/` contain filesystem,
  compatibility, executable format and firmware components.
- `tools/kernel/` holds the build and launch entry points.
- `tests/` holds host tests, QEMU validators and the desktop FAT fixture.
- `docs/` holds architecture, project status and milestone records.

On Windows, with the pinned Rust toolchain, Python and QEMU available:

    pwsh -File tools/kernel/launch_desktop.ps1

To build the headless baseline from a clean committed checkout:

    $env:PROTOOS_M01_SOURCE_SHA = (git rev-parse HEAD).Trim()
    python tools/kernel/build.py --mode baseline

## Source guide

Start in kernel/core/src/main.rs for boot and mode selection. The x86-64
directory contains paging, interrupt handling and the QEMU runtime.
kernel/image packages the BIOS image. The GUI library owns window state,
input routing, widgets and applications. Within gui/src, desktop.rs owns
desktop interaction, desktop/view.rs paints the scene, and applications/
contains DOS views and application tests. The kernel GUI storage adapter
connects File Explorer to the read-only RAM disk.

The individual component crates contain the FAT reader (fat), ELF64 and
PE32 parsers (elf64 and pe32), DOS emulation (dos16), and QEMU firmware
configuration (fwcfg). See [CLEAN-02](docs/CLEAN-02.md) for the feature map
and source inventory.
