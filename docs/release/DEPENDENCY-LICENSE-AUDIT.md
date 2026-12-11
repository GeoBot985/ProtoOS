# Locked release build dependency license inventory

Generated from the locked `kernel` workspace graph for `kernel/gui` on `x86_64-unknown-none` using `cargo metadata --format-version 1 -Z bindeps --locked --features kernel/gui --filter-platform x86_64-unknown-none`. This is a package-metadata inventory, not legal advice or a completed redistribution approval. It includes the build-time boot-image tool graph; each component still needs to be classified by whether its code is incorporated into the released image or runs only on the build host.

The workspace metadata contains **34 registry packages**. This is intentionally broader than the normal production image dependency closure. Cargo license expressions indicate available license choices; they do not replace full license texts or attribution notices.

## Normal GUI image classification

The accepted build is `m01-image` with `kernel/gui` for `x86_64-unknown-none`. The generated QEMU disk image contains the BIOS bootloader and kernel. `cargo tree` for this package shows:

| Component | Normal GUI release disposition | License evidence |
|---|---|---|
| `bootloader` 0.11.17 | Build-host build dependency whose generated BIOS boot code is included in `ProtoOS.img` | `MIT OR Apache-2.0`; include both available full texts and retain attribution |
| `bootloader_api` 0.11.17 | Linked into the kernel image | `MIT OR Apache-2.0`; include both available full texts and retain attribution |
| `llvm-tools` 0.1.1 | Transitive build-host tooling; not included in the disk image or ZIP | `MIT/Apache-2.0`; source inventory and candidate full texts retained |
| Other registry packages in the 34-package workspace inventory | Not present in the normal GUI `m01-image` normal/build dependency tree inspected for this release profile; some belong to other workspace tools, members, or test graphs | Candidate full texts retained as conservative source/build disclosure; confirm against final tagged lockfile/build profile |

This is a source/build-graph classification, not a legal opinion. The package builder includes the indexed third-party license-text directory, and QEMU itself is a host prerequisite rather than a bundled dependency.

## Other package contents inspected

- The demo FAT image is generated from the repository's authored fixture text. Its manifest records the accepted image hash.
- DOS examples included in the GUI are small repository-authored fixtures; commercial Doom shareware content is excluded.
- The GUI uses its original built-in bitmap font and drawing code; no external font or icon asset was found in the normal image asset path inspected.
- Portfolio screenshots and the ProtoOS wordmark/social preview are original project presentation assets; no third-party desktop artwork is intentionally included.

These observations support owner review but do not replace it. The project-wide license is still undecided, and the owner must confirm the final component/content scope and applicable notices before any binary redistribution.

| Crate | Version | Cargo license expression |
|---|---:|---|
| `anyhow` | 1.0.104 | `MIT OR Apache-2.0` |
| `bincode` | 1.3.3 | `MIT` |
| `bitflags` | 1.3.2 | `MIT/Apache-2.0` |
| `bitvec` | 1.1.1 | `MIT` |
| `bootloader` | 0.11.17 | `MIT OR Apache-2.0` |
| `bootloader_api` | 0.11.17 | `MIT OR Apache-2.0` |
| `bootloader-boot-config` | 0.11.17 | `MIT OR Apache-2.0` |
| `byteorder` | 1.5.0 | `Unlicense OR MIT` |
| `fastrand` | 2.5.0 | `Apache-2.0 OR MIT` |
| `fatfs` | 0.3.6 | `MIT` |
| `funty` | 2.0.0 | `MIT` |
| `itoa` | 1.0.19 | `MIT OR Apache-2.0` |
| `llvm-tools` | 0.1.1 | `MIT/Apache-2.0` |
| `log` | 0.4.35 | `MIT OR Apache-2.0` |
| `mbrman` | 0.5.4 | `MIT OR Apache-2.0` |
| `memchr` | 2.8.3 | `Unlicense OR MIT` |
| `once_cell` | 1.21.4 | `MIT OR Apache-2.0` |
| `proc-macro2` | 1.0.107 | `MIT OR Apache-2.0` |
| `quote` | 1.0.47 | `MIT OR Apache-2.0` |
| `radium` | 0.7.0 | `MIT` |
| `serde` | 1.0.229 | `MIT OR Apache-2.0` |
| `serde_core` | 1.0.229 | `MIT OR Apache-2.0` |
| `serde_derive` | 1.0.229 | `MIT OR Apache-2.0` |
| `serde_json` | 1.0.154 | `MIT OR Apache-2.0` |
| `serde-big-array` | 0.5.1 | `MIT OR Apache-2.0` |
| `syn` | 2.0.119 | `MIT OR Apache-2.0` |
| `syn` | 3.0.10 | `MIT OR Apache-2.0` |
| `tap` | 1.0.1 | `MIT` |
| `tempfile` | 3.27.0 | `MIT OR Apache-2.0` |
| `thiserror` | 1.0.69 | `MIT OR Apache-2.0` |
| `thiserror-impl` | 1.0.69 | `MIT OR Apache-2.0` |
| `unicode-ident` | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` |
| `wyz` | 0.5.1 | `MIT` |
| `zmij` | 1.0.23 | `MIT` |
