# Kernel Third-Party Dependency Notices

The primary BIOS image uses the `bootloader` and `bootloader_api` crates. The locked build graph also includes transitive dependencies used by the boot-image tooling. See the generated [release dependency license inventory](../docs/release/DEPENDENCY-LICENSE-AUDIT.md) for exact locked crate versions and Cargo license expressions.

The rust-osdev bootloader repository revision validated by M-00 was `ec8a8b4b59bd94f3c0280adc1bcdae530251b003`. Crate versions are pinned by `Cargo.lock`. The dependency inventory is disclosure evidence only: it does not determine which dependency code is incorporated into the distributed image, supply full license texts, or establish project-wide redistribution approval. Those items must be reviewed before a binary release.
