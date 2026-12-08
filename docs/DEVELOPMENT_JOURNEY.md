# ProtoOS — Development journey

## Why build an operating system?

ProtoOS is a learning project with two complementary goals: understanding operating-system engineering and learning to manage a complex software project as a single developer using AI assistance.

It should be substantial enough to be functional, yet simple enough to see the moving parts. A learner should be able to follow a key press from hardware input to an application, a window update from state to pixels, a file read from the desktop to FAT, and an application lifetime from loading to termination. Functionality without comprehensibility would miss the purpose of the project.

Classic systems such as Windows 3.1 provide inspiration for practical functionality and resource awareness. The Windows 7 desktop is a visual reference, not an architectural dependency. ProtoOS is not yet comparable in feature completeness or measured hardware requirements to those systems.

## Development method

The human owner chooses goals, approves architecture and evaluates results. ChatGPT assists with research, design alternatives, scoped specifications and independent review of pushed source and test evidence. Codex implements and runs tests. Compiler checks, scripts, hashes and QEMU observations provide evidence beyond agent narratives.

The project evolved through three broad stages: independent feasibility experiments; a real bootable foundation and bounded interfaces; incremental implementation and integration. The cycle remains Explore → Decide → Design → Implement → Validate → Reassess.

## From experiments to a working desktop

| Stage | Contribution |
| --- | --- |
| Feasibility portfolio | Isolated research into compatibility, storage, execution and platform questions; not all experiments became OS code. |
| M-01–M-04 | Bootable kernel, frame ownership, execution lifecycle and bounded native application loading. |
| S-01 | Shared read-only FAT16/FAT32 implementation and RAM-disk integration. |
| GUI and retro tracks | Software rendering, keyboard/mouse interaction, windows, native accessories and selected DOS/legacy executable experiments. |
| GUI-22 | Bounded two-context protected DOS/DPMI desktop; historical acceptance included a 20-cycle lifecycle run. |
| AUDIT-01, REM-01, REM-02 | Independent review, stronger source/artifact attribution, explicit acceptance profiles and separation of specimen behaviour from ordinary runtime. Remaining findings are not closed. |
| Desktop usability | Normal GUI startup restored, FAT-backed Explorer, keyboard Calculator input and Windows launcher. |
| CLEAN-01–03 | One active branch and checkout, archived historical material, separation of Python from Rust, clearer source modules and removal of local generated outputs. |

## Where to study the moving parts

- Boot: `kernel/core/src/main.rs` and `kernel/image/`.
- Platform mechanisms: `kernel/core/src/arch/x86_64/`.
- Desktop state and interaction: `gui/src/desktop.rs`; rendering: `gui/src/desktop/view.rs`.
- Applications: `gui/src/applications.rs` and `gui/src/applications/`.
- File access: `fat/src/lib.rs`, kernel FAT RAM-disk integration and GUI storage adapter.
- Compatibility: `dos16/`, `elf64/`, `pe32/` and bounded kernel legacy-execution paths.
- Build and verification: `tools/` and `tests/`.

The [source inventory](CLEAN-02.md) records module responsibilities and dependencies. The [founding charter](FOUNDING_CHARTER.md) and [approved decisions](ARCHITECTURE_DECISIONS.md) remain authoritative.

## What the measurements mean

About 35,000 production-classified Rust lines include retained experiment profiles, comments, blank lines and build-time Rust. The GUI is about 11,400 lines. The active tracked tree shrank from approximately 321.7 MB to 27.6 MB during CLEAN-01, excluding Git history. This reflects archival and organisation, not a comparable reduction in runtime memory. CLEAN-02 reorganised code without materially reducing line count.

The normal desktop runs in a QEMU guest configured with 256 MiB RAM. This is a configuration, not a minimum requirement. Host QEMU working-set measurements include emulator overhead. No physical-machine performance or power benchmark has been established.

## Continuing principles

Keep the code readable, use straightforward component boundaries, preserve functioning behaviour, keep test code and tooling distinct from runtime implementation, and test meaningful increments. Work directly on main, retain essential fixtures and archive historical evidence outside the active checkout. Do not trade correctness for smaller line counts.

The project remains experimental. Current functionality, limitations and open remediation are listed in [project status](PROJECT_STATUS.md). Educational value comes from understanding both what works and what has not yet been solved.
