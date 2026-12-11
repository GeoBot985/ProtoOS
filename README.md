<p align="center">
  <img src="docs/assets/protoos-wordmark.svg" alt="ProtoOS" width="440">
</p>

<h1 align="center">ProtoOS</h1>
<p align="center"><strong>A real operating system, small enough to understand.</strong></p>

<p align="center">
  <a href="https://github.com/GeoBot985/ProtoOS/releases"><img alt="Release" src="https://img.shields.io/github/v/release/GeoBot985/ProtoOS?include_prereleases&label=release"></a>
  <img alt="Primary language Rust" src="https://img.shields.io/github/languages/top/GeoBot985/ProtoOS">
  <a href="https://github.com/GeoBot985/ProtoOS/actions/workflows/docs-integrity.yml"><img alt="Documentation integrity" src="https://github.com/GeoBot985/ProtoOS/actions/workflows/docs-integrity.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/GeoBot985/ProtoOS/actions/workflows/m01-qemu-regression.yml"><img alt="M-01 QEMU regression workflow" src="https://github.com/GeoBot985/ProtoOS/actions/workflows/m01-qemu-regression.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
</p>

ProtoOS is an original, Rust-first operating system and graphical desktop, developed as an educational project. It is a real x86-64 kernel booted in QEMU, not a Linux distribution or a Windows skin. The current implementation is a bounded educational preview, not a general-purpose daily-use OS.

> **Educational Preview:** v0.1.0 is a QEMU demonstration release. ProtoOS-authored code is licensed under MIT; third-party components retain their original licenses and notices.

![ProtoOS v0.1.0 educational preview social image](docs/assets/protoos-social-preview.png)

## What you can explore

- BIOS boot into a Rust `no_std` x86-64 kernel with memory management, interrupt handling and a software-rendered desktop.
- A windowed shell with Start menu, taskbar, theme switching, focus, move/resize, minimize/restore and close.
- Built-in Calculator, Text Editor, Notes Viewer, Document Viewer and File Explorer.
- Read-only FAT-backed files and the verified DOS Hello, Console, VGA and Compatibility Lab demonstrations.
- An experimental bounded protected DOS execution research path, documented separately from the normal desktop.

The accepted QEMU display mode is 1280×720 BGR888. Higher native resolutions, real hardware and Raspberry Pi support have not been established.

## Screenshots

All images below are genuine 1280×720 captures from the native Windows/QEMU acceptance runs. The desktop UI is original ProtoOS artwork and bitmap rendering.

| Desktop and shell | Multiple native windows |
|---|---|
| ![ProtoOS desktop with Start menu and taskbar](docs/screenshots/start-menu.png) | ![ProtoOS Text Editor, Notes Viewer and Calculator](docs/screenshots/multiple-native-windows.png) |

| File Explorer | Alternate classic theme |
|---|---|
| ![ProtoOS File Explorer showing project documents](docs/screenshots/file-explorer-projects.png) | ![ProtoOS desktop in the alternate classic theme](docs/screenshots/classic-theme.png) |

| Document Viewer | Desktop and Quick Settings |
|---|---|
| ![ProtoOS Document Viewer showing project documentation](docs/screenshots/document-viewer.png) | ![ProtoOS desktop showing the Welcome and Quick Settings windows](docs/screenshots/desktop-clean.png) |

| DOS Hello demonstration |
|---|
| ![Hello.COM running inside the ProtoOS DOS Compatibility Lab](docs/screenshots/dos-hello.png) |

The DOS Hello image above is a genuine capture from the normal GUI-11 profile; the native DOS Hello, Console, VGA and Compatibility Lab demonstrations are covered by QEMU acceptance. See the [POLISH-04 evidence index](docs/evidence/PROTOOS-POLISH-04/README.md) for the broader acceptance record.

## Try the preview

Download the [ProtoOS v0.1.0 QEMU demonstration](https://github.com/GeoBot985/ProtoOS/releases/download/v0.1.0/ProtoOS-v0.1.0-QEMU-Demo.zip) and [verify its SHA-256](https://github.com/GeoBot985/ProtoOS/releases/download/v0.1.0/ProtoOS-v0.1.0-QEMU-Demo.zip.sha256). Extract the archive, install a compatible QEMU build with GTK display support, and run `Launch-ProtoOS.cmd`. No Rust compiler or build tools are needed. QEMU is not bundled.

For now, you can build from source on Windows with the pinned Rust toolchain, Python and QEMU installed:

```powershell
pwsh -File tools/kernel/launch_desktop.ps1
```

That development launcher builds the GUI image locally and starts QEMU with 256 MiB configured guest RAM, no guest networking and a temporary snapshot disk. The 256 MiB value is the tested configuration, not a measured minimum. See the build notes below for reproducible source builds.

## How it is put together

The current BIOS image packages the feature-selected kernel from `kernel/core/`. Its implemented platform path is x86-64; the GUI profile connects framebuffer and input handling to the separate Rust `gui/` crate. That crate provides software rendering, desktop/window state and in-process built-in applications. `fat/` supplies bounded read-only FAT parsing and the GUI storage adapter serves files from the boot image's RAM disk.

The `dos16/` interpreter and selected protected DOS paths support specific compatibility demonstrations. GUI22 research uses a bounded two-context model and does not support distinct concurrently loaded images. It is not included as a release download in this preview. Neither the DOS work nor any Windows-inspired styling implies general DOS, Windows, Linux application or Win32 compatibility.

![ProtoOS component architecture](docs/architecture/PROTOOS-COMPONENT-DIAGRAM.svg)

The [component architecture guide](docs/architecture/PROTOOS-COMPONENT-DIAGRAM.md) distinguishes the integrated desktop, feature-selected kernel paths, experimental compatibility work and verification tooling. The [development journey](docs/DEVELOPMENT_JOURNEY.md) explains the evidence-led milestones.

## Engineering and verification

The owner defines project objectives, architectural decisions and acceptance requirements. AI development tools assist with research, implementation, testing and review; the owner remains the architectural authority.

The four desktop polish milestones improved native applications and bitmap typography, recovered and bounded protected DOS execution, corrected execution/kernel edge cases, and verified display/input behavior. Results are scoped to their recorded source revisions and QEMU configuration.

- POLISH-04 GUI library tests: 112 default-feature tests; 131 tests with `dos-console` enabled. These are two configurations with overlapping coverage, not 243 distinct tests.
- POLISH-04 kernel/Python regression suite: 176 tests passed with `S01_FIXTURE_DIR=tests/fixtures/s01`.
- Native Windows/QEMU runs accepted the normal GUI, GUI-07 filesystem/application behavior, GUI-10 VGA behavior, GUI-11 DOS compatibility demonstrations and GUI22 lifecycle research at their recorded source revisions.
- The accepted GUI-07 workload observed no idle framebuffer changes, and the specified input workload recorded zero dropped events.
- A resolution probe confirmed 1280×720; requests above that were capped by the pinned BIOS boot path.

These results do not establish physical-machine compatibility, general application isolation, complete CPU-state verification, minimum RAM, power efficiency, or a rendering performance gain. QEMU host CPU samples are emulator measurements, not physical energy results. Acceptance details and hashes are in the [POLISH-04 report](docs/audit/remediation/PROTOOS-POLISH-04-RESULTS.md) and [evidence index](docs/evidence/PROTOOS-POLISH-04/README.md). The local POLISH-03 raw evidence archive remains an owner-machine archive and is not a public download.

## Known limits

- Experimental x86-64 QEMU target; no validated physical hardware or ARM64 boot.
- Supported display configuration is 1280×720 BGR888; no native 1440p/4K claim.
- Storage is read-only in the preview; no writable persistent filesystem.
- Built-in applications are part of the desktop process, not separate isolated applications.
- The native ELF convention and protected DOS contexts are bounded experiments, not a stable public application ABI or a general safety boundary for untrusted programs.
- DOS compatibility covers selected demonstrations only; GUI22's tested register and x87/SSE subset leaves broader CPU-state findings open.
- No Linux userspace ABI, Windows application runtime, networking or broad device support.

## Build from source

Install the pinned Rust nightly from [`kernel/rust-toolchain.toml`](kernel/rust-toolchain.toml), Python, and a compatible QEMU release. From a clean checkout, point the normal GUI build at the checked-in demo FAT volume:

```powershell
$env:PROTOOS_M01_SOURCE_SHA = (git rev-parse HEAD).Trim()
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:S01_RAMDISK_PATH = (Resolve-Path 'tests/fixtures/desktop/fat-volume.img').Path
python tools/kernel/build.py --mode gui
```

For the interactive development flow, use `pwsh -File tools/kernel/launch_desktop.ps1`. The build script verifies the source SHA and the pinned compiler. The architecture map starts at [`kernel/core/src/main.rs`](kernel/core/src/main.rs); see the [source guide](docs/architecture/PROTOOS-COMPONENT-DIAGRAM.md) for subsystem pointers.

## Licensing and third-party material

ProtoOS-authored code is licensed under the MIT License in [`LICENSE`](LICENSE), approved by the project owner for this release. Third-party components retain their original terms. The distribution includes applicable full license texts and attribution in [`THIRD_PARTY_NOTICES.md`](kernel/THIRD_PARTY_NOTICES.md) and [`docs/release/THIRD_PARTY_LICENSES`](docs/release/THIRD_PARTY_LICENSES/INDEX.md). QEMU is an external prerequisite and is not included.

## Project status

This checkpoint prepares the v0.1.0 educational preview. It is not a commitment to continue feature development. Active development will be suspended at the portfolio checkpoint after a compliant, verified release is published. Read [`docs/PROJECT_STATUS.md`](docs/PROJECT_STATUS.md), the [founding charter](docs/FOUNDING_CHARTER.md), [architecture decisions](docs/ARCHITECTURE_DECISIONS.md), [open questions](docs/OPEN_QUESTIONS.md), [development plan](docs/DEVELOPMENT_PLAN.md) and [independent review guide](docs/INDEPENDENT_REVIEW.md) for current scope and authority.

See the [v0.1.0 changelog](CHANGELOG.md), [release notes](docs/release/RELEASE-NOTES-v0.1.0.md), [LinkedIn project draft](docs/release/LINKEDIN-DRAFT.md) and [publication status](docs/release/PUBLISH-01-RESULTS.md) for the checkpoint materials.
