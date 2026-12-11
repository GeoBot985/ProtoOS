# LinkedIn project material — ProtoOS v0.1.0

Draft for owner use after the public release is available. Do not post automatically.

## Project title

ProtoOS — A real operating system, small enough to understand

## Short description

An educational, Rust-first operating system with an original x86-64 kernel, a software-rendered desktop, built-in applications, read-only FAT file access and carefully bounded DOS compatibility research.

## Longer technical description

ProtoOS is an original operating system project built around a real Rust `no_std` kernel and an optional graphical desktop. Its current educational preview boots in QEMU and demonstrates kernel memory management and interrupt handling, a software-rendered 1280×720 desktop, native in-process apps, read-only FAT-backed documents, and selected DOS execution paths.

The project is developed through explicit human-owned goals and architecture decisions, with AI tools assisting research, implementation, testing and review. The owner defines the architecture and acceptance criteria. Each milestone keeps its claims tied to source revisions and reproducible evidence. GUI22 protected execution remains a separate bounded research result; the project does not claim general application isolation, general DOS compatibility or physical hardware support.

## Skills

- Rust
- Operating system development
- Kernel and memory management
- Low-level systems programming
- Software architecture
- Graphics and desktop infrastructure
- QEMU-based verification
- Legacy application compatibility research

## Links

- Repository: https://github.com/GeoBot985/ProtoOS
- Release: https://github.com/GeoBot985/ProtoOS/releases/tag/v0.1.0

## Recommended images and captions

1. `docs/screenshots/start-menu.png` — “ProtoOS desktop shell running in QEMU: Start menu, taskbar and original window chrome.”
2. `docs/screenshots/multiple-native-windows.png` — “Three built-in ProtoOS applications open together: Text Editor, Notes Viewer and Calculator.”
3. `docs/screenshots/file-explorer-projects.png` — “File Explorer reading project documents from the preview’s read-only FAT volume.”

## Suggested post

I’ve prepared ProtoOS v0.1.0, an educational operating system project built around an original Rust-first kernel and desktop.

The preview boots in QEMU and includes a software-rendered desktop, built-in applications, read-only FAT file access and selected DOS compatibility demonstrations. The engineering work has focused on bounded milestones, native QEMU acceptance and honest documentation of what remains experimental.

ProtoOS is a human-directed, AI-assisted project: I define its goals, architecture and acceptance criteria, while AI development tools assist with research, implementation, testing and review.

Project: https://github.com/GeoBot985/ProtoOS

Release link to add after publication: https://github.com/GeoBot985/ProtoOS/releases/tag/v0.1.0
