# ProtoOS

ProtoOS is an original operating-system project exploring how to build a portable, resource-conscious system from first principles. It is Rust-first, while using C, C++ and assembly where existing components or hardware require them.

The project aims toward QEMU and real hardware, including Raspberry Pi 5, with native applications, a modular desktop, and carefully selected Windows compatibility. Linux application compatibility and a general Linux userspace are outside the project’s goals. Wine is a reference and possible source for selected Windows compatibility components; it is not a requirement to port Wine wholesale.

## What is here today

ProtoOS has working, bounded x86-64 QEMU implementation work on main, including the accepted GUI-22 desktop and protected DOS/DPMI execution milestone. That milestone demonstrates dynamic application launch, concurrent execution, independent termination, slot reuse, responsive keyboard and mouse input, and a 20-cycle desktop lifecycle within its tested QEMU configuration.

This is meaningful implementation evidence, but it is not a finished general-purpose operating system. The accepted scope is bounded to x86-64 QEMU. Raspberry Pi 5 and other physical hardware, a settled general application ABI, broader device and storage support, and a production-ready portable architecture remain future work or open decisions.

The project is currently in an independent architectural audit. Audit stages A through G have produced a findings register and remediation roadmap. AUDIT-01H, workspace cleanup, is only partially documented; cleanup has not completed. Remediation has not started, and feature development is suspended until the audit process and owner-approved gates allow it to resume. See [the audit handover](docs/audit/AUDIT-01-HANDOVER.md) and [the remediation roadmap](docs/audit/AUDIT-01-REMEDIATION-ROADMAP.md) for the detailed state and outstanding findings.

## How the project is developed

The project uses an evidence-led cycle:

1. Explore a narrow technical question with an isolated prototype or bounded implementation task.
2. Decide which findings justify an architectural choice; record approved choices and keep unresolved questions explicit.
3. Design a small, reviewable scope with acceptance criteria.
4. Implement only within the owner-authorized scope.
5. Validate against the exact source revision, using focused tests and QEMU evidence where appropriate.
6. Reassess before expanding the architecture or starting another milestone.

This workflow grew from independent host and QEMU experiments into selected, separately authorized implementation milestones. Each milestone has source-attributed reports and evidence where available. The current audit independently examines kernel and memory isolation, scheduling and lifecycle, compatibility boundaries, portability, verification integrity, and technical debt before further feature work proceeds.

## Project principles

- Portable contracts are the long-term foundation; current implementations do not yet prove all desired hardware targets.
- Protect system integrity and isolate applications, even though one human developer owns the machine.
- Load components when needed and measure memory, power and performance instead of assuming efficiency.
- Keep the graphical desktop optional and modular; headless operation matters too.
- Use selected compatibility work rather than recreating another operating system’s entire application environment.
- Owner approval governs architectural decisions and expansion of implementation scope.

## Start here

- [Founding charter](docs/FOUNDING_CHARTER.md): purpose, principles and scope boundaries.
- [Architecture decisions](docs/ARCHITECTURE_DECISIONS.md): decisions that have been approved and their limits.
- [Open questions](docs/OPEN_QUESTIONS.md): architectural choices that remain undecided.
- [Development plan](docs/DEVELOPMENT_PLAN.md): prototype-first workflow and implementation gates.
- [Project status](docs/PROJECT_STATUS.md): milestone index; treat it as navigation, not proof that a build or test passed.
- [Independent review guide](docs/INDEPENDENT_REVIEW.md): how to inspect source revisions and evidence.
- [Audit findings](docs/audit/AUDIT-01-FINAL-REPORT.md): consolidated independent findings.

The documentation-integrity workflow checks documentation consistency. A passing documentation check does not establish that ProtoOS builds, boots, or works on hardware.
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
