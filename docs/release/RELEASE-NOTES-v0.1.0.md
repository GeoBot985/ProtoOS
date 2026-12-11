# ProtoOS v0.1.0 — Educational Preview

ProtoOS is an original Rust-first operating system and desktop project. This educational preview is built for QEMU's bounded x86-64 BIOS configuration.

## Run the desktop

1. Install a compatible QEMU build with GTK display support.
2. Extract `ProtoOS-v0.1.0-QEMU-Demo.zip` to a folder.
3. Run `Launch-ProtoOS.cmd`. No Rust compiler or build tools are needed.
4. Close the QEMU window to stop ProtoOS.

The launcher uses an isolated snapshot of `ProtoOS.img`, allocates 256 MiB to the guest, disables guest networking, and never opens a physical disk. The RAM setting is a tested configuration, not a minimum requirement. QEMU is not included in the archive.

## Demonstrated

- BIOS boot to the normal software-rendered desktop.
- Keyboard and mouse input, Start menu, taskbar, windows, focus, move/resize, minimize/restore, close and themes.
- Calculator, Text Editor, Notes Viewer, Document Viewer and File Explorer.
- Read-only FAT demo documents and selected DOS demonstrations.

The tested display mode is 1280×720 BGR888. The project has not established physical hardware, ARM64, higher native resolutions, writable storage, networking, a general application ABI, full CPU-state coverage or general DOS/Windows compatibility. Built-in applications are not isolated processes. GUI22 protected execution remains experimental and is not included in this package.

## Source and verification

The `v0.1.0` release tag identifies the exact source revision used for this distribution. Native Windows/QEMU acceptance and automated checks are documented in the repository's [POLISH-04 results](https://github.com/GeoBot985/ProtoOS/blob/v0.1.0/docs/audit/remediation/PROTOOS-POLISH-04-RESULTS.md) and [evidence index](https://github.com/GeoBot985/ProtoOS/blob/v0.1.0/docs/evidence/PROTOOS-POLISH-04/README.md). The hosted M-01, M-02, M-03 and M-04 regression workflows passed on the tagged revision; the documentation-integrity workflow checks documents only, not OS build or boot behavior.

## Redistribution and licensing

## License and acknowledgements

ProtoOS-authored code is licensed under the MIT License in `LICENSE`, approved by the project owner on 2026-12-11. Third-party components retain their original licenses. The distribution includes the indexed full license texts and attribution in `THIRD_PARTY_LICENSES/` and `THIRD_PARTY_NOTICES.md`. QEMU is a separate host prerequisite and is not included. The commercial Doom shareware fixture and GUI22 experimental package are excluded.
