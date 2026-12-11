# Changelog

## v0.1.0 — Educational Preview (release candidate)

Prepared from the completed desktop polish checkpoint. The release is not published until the owner approves a project-wide license and all binary redistribution obligations are verified.

### Included

- BIOS boot for the bounded x86-64 QEMU profile, with kernel memory management and interrupt handling.
- Optional software-rendered desktop at the tested 1280×720 BGR888 mode.
- Window management, shell, theme switching, File Explorer, Text Editor, Document Viewer, Notes Viewer and Calculator.
- Read-only FAT demo content and selected DOS compatibility demonstrations.
- Documented GUI22 protected execution research, kept out of the normal desktop download.

### Limits

- No validated physical hardware, ARM64, higher display modes, writable storage, networking, general application ABI, general untrusted-app safety claim or broad DOS/Windows/Linux application compatibility.
- The 256 MiB QEMU configuration is the tested launch value, not a measured minimum requirement.
- GUI22 remains experimental; its tested x87/SSE and general-purpose register coverage is bounded, and distinct-image concurrent loading is not established.
