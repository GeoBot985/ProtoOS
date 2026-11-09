# Kernel Third-Party Dependency Notices

The locked image-build dependency graph is in Cargo.lock. Dependency license expressions below come from cargo metadata --locked; each listed expression permits an MIT or Apache-2.0 option where shown. Review exact crate source and license text before redistributing binaries.

| Crate | Version | Role | License expression | Upstream |
|---|---:|---|---|---|
| bootloader | 0.11.17 | BIOS boot-image builder (build dependency) | MIT OR Apache-2.0 | [rust-osdev/bootloader](https://github.com/rust-osdev/bootloader) |
| bootloader_api | 0.11.17 | BootInfo and boot entry interface | MIT OR Apache-2.0 | [rust-osdev/bootloader](https://github.com/rust-osdev/bootloader) |

The rust-osdev bootloader repository revision validated by M-00 was ec8a8b4b59bd94f3c0280adc1bcdae530251b003. Crate versions and full transitive dependency versions are pinned by the committed lockfile. No third-party source tree or binary is copied into this repository. Cargo metadata reports the transitive locked packages' license expressions; no package had a missing license field in the M-01 dependency graph checked during this milestone.
