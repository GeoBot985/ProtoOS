# Locked dependency license text index

These are the full license texts carried with the normal `kernel/gui` demonstration. The set covers 34 registry packages in the locked `x86_64-unknown-none` workspace metadata plus four additional native Windows build-host packages. Host-only tools are not included in `ProtoOS.img`; they are listed here to make build provenance auditable. Cargo expressions and upstream URLs come from the locked metadata and crate manifests. ProtoOS-authored code is licensed separately under the root MIT license.

| Crate | Version | Cargo expression | Included text files | Upstream |
|---|---:|---|---|---|
| `anyhow` | 1.0.104 | `MIT OR Apache-2.0` | anyhow-1.0.104-Apache-2.0.txt, anyhow-1.0.104-MIT.txt | https://github.com/dtolnay/anyhow |
| `bincode` | 1.3.3 | `MIT` | bincode-1.3.3-MIT.txt | https://github.com/servo/bincode |
| `bitflags` | 1.3.2 | `MIT/Apache-2.0` | bitflags-1.3.2-Apache-2.0.txt, bitflags-1.3.2-MIT.txt | https://github.com/bitflags/bitflags |
| `bitvec` | 1.1.1 | `MIT` | bitvec-1.1.1-MIT.txt | https://github.com/bitvecto-rs/bitvec |
| `bootloader` | 0.11.17 | `MIT OR Apache-2.0` | bootloader-0.11.17-Apache-2.0.txt, bootloader-0.11.17-MIT.txt | https://github.com/rust-osdev/bootloader |
| `bootloader-boot-config` | 0.11.17 | `MIT OR Apache-2.0` | bootloader-boot-config-0.11.17-Apache-2.0.txt, bootloader-boot-config-0.11.17-MIT.txt | https://github.com/rust-osdev/bootloader |
| `bootloader_api` | 0.11.17 | `MIT OR Apache-2.0` | bootloader_api-0.11.17-Apache-2.0.txt, bootloader_api-0.11.17-MIT.txt | https://github.com/rust-osdev/bootloader |
| `byteorder` | 1.5.0 | `Unlicense OR MIT` | byteorder-1.5.0-Unlicense.txt, byteorder-1.5.0-MIT.txt | https://github.com/BurntSushi/byteorder |
| `cfg-if` | 1.0.5 | `MIT OR Apache-2.0` | cfg-if-1.0.5-MIT.txt, cfg-if-1.0.5-Apache-2.0.txt | https://github.com/rust-lang/cfg-if |
| `fastrand` | 2.5.0 | `Apache-2.0 OR MIT` | fastrand-2.5.0-Apache-2.0.txt, fastrand-2.5.0-MIT.txt | https://github.com/smol-rs/fastrand |
| `fatfs` | 0.3.6 | `MIT` | fatfs-0.3.6-MIT.txt | https://github.com/rafalh/rust-fatfs |
| `funty` | 2.0.0 | `MIT` | funty-2.0.0-MIT.txt | https://github.com/myrrlyn/funty |
| `getrandom` | 0.4.3 | `MIT OR Apache-2.0` | getrandom-0.4.3-MIT.txt, getrandom-0.4.3-Apache-2.0.txt | https://github.com/rust-random/getrandom |
| `itoa` | 1.0.19 | `MIT OR Apache-2.0` | itoa-1.0.19-Apache-2.0.txt, itoa-1.0.19-MIT.txt | https://github.com/dtolnay/itoa |
| `llvm-tools` | 0.1.1 | `MIT/Apache-2.0` | llvm-tools-0.1.1-Apache-2.0.txt, llvm-tools-0.1.1-MIT.txt | https://github.com/phil-opp/llvm-tools |
| `log` | 0.4.35 | `MIT OR Apache-2.0` | log-0.4.35-Apache-2.0.txt, log-0.4.35-MIT.txt | https://github.com/rust-lang/log |
| `mbrman` | 0.5.4 | `MIT OR Apache-2.0` | mbrman-0.5.4-Apache-2.0.txt, mbrman-0.5.4-MIT.txt | https://github.com/rust-disk-partition-management/mbrman |
| `memchr` | 2.8.3 | `Unlicense OR MIT` | memchr-2.8.3-Unlicense.txt, memchr-2.8.3-MIT.txt | https://github.com/BurntSushi/memchr |
| `once_cell` | 1.21.4 | `MIT OR Apache-2.0` | once_cell-1.21.4-Apache-2.0.txt, once_cell-1.21.4-MIT.txt | https://github.com/matklad/once_cell |
| `proc-macro2` | 1.0.107 | `MIT OR Apache-2.0` | proc-macro2-1.0.107-Apache-2.0.txt, proc-macro2-1.0.107-MIT.txt | https://github.com/dtolnay/proc-macro2 |
| `quote` | 1.0.47 | `MIT OR Apache-2.0` | quote-1.0.47-Apache-2.0.txt, quote-1.0.47-MIT.txt | https://github.com/dtolnay/quote |
| `radium` | 0.7.0 | `MIT` | radium-0.7.0-MIT.txt | https://github.com/bitvecto-rs/radium |
| `serde` | 1.0.229 | `MIT OR Apache-2.0` | serde-1.0.229-Apache-2.0.txt, serde-1.0.229-MIT.txt | https://github.com/serde-rs/serde |
| `serde-big-array` | 0.5.1 | `MIT OR Apache-2.0` | serde-big-array-0.5.1-Apache-2.0.txt, serde-big-array-0.5.1-MIT.txt | https://github.com/est31/serde-big-array |
| `serde_core` | 1.0.229 | `MIT OR Apache-2.0` | serde_core-1.0.229-Apache-2.0.txt, serde_core-1.0.229-MIT.txt | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.229 | `MIT OR Apache-2.0` | serde_derive-1.0.229-Apache-2.0.txt, serde_derive-1.0.229-MIT.txt | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.154 | `MIT OR Apache-2.0` | serde_json-1.0.154-Apache-2.0.txt, serde_json-1.0.154-MIT.txt | https://github.com/serde-rs/json |
| `syn` | 2.0.119 | `MIT OR Apache-2.0` | syn-2.0.119-Apache-2.0.txt, syn-2.0.119-MIT.txt | https://github.com/dtolnay/syn |
| `syn` | 3.0.10 | `MIT OR Apache-2.0` | syn-3.0.10-Apache-2.0.txt, syn-3.0.10-MIT.txt | https://github.com/dtolnay/syn |
| `tap` | 1.0.1 | `MIT` | tap-1.0.1-MIT.txt | https://github.com/myrrlyn/tap |
| `tempfile` | 3.27.0 | `MIT OR Apache-2.0` | tempfile-3.27.0-Apache-2.0.txt, tempfile-3.27.0-MIT.txt | https://github.com/Stebalien/tempfile |
| `thiserror` | 1.0.69 | `MIT OR Apache-2.0` | thiserror-1.0.69-Apache-2.0.txt, thiserror-1.0.69-MIT.txt | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 1.0.69 | `MIT OR Apache-2.0` | thiserror-impl-1.0.69-Apache-2.0.txt, thiserror-impl-1.0.69-MIT.txt | https://github.com/dtolnay/thiserror |
| `unicode-ident` | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` | unicode-ident-1.0.27-Apache-2.0.txt, unicode-ident-1.0.27-Unicode-3.0.txt, unicode-ident-1.0.27-MIT.txt | https://github.com/dtolnay/unicode-ident |
| `wyz` | 0.5.1 | `MIT` | wyz-0.5.1-MIT.txt | https://github.com/myrrlyn/wyz |
| `windows-link` | 0.2.1 | `MIT OR Apache-2.0` | windows-link-0.2.1-MIT.txt, windows-link-0.2.1-Apache-2.0.txt | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.61.2 | `MIT OR Apache-2.0` | windows-sys-0.61.2-MIT.txt, windows-sys-0.61.2-Apache-2.0.txt | https://github.com/microsoft/windows-rs |
| `zmij` | 1.0.23 | `MIT` | zmij-1.0.23-MIT.txt | https://github.com/dtolnay/zmij |
