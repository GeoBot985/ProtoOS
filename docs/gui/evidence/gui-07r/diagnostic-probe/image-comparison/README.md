# Controlled boot image comparison

These diagnostic runs isolate whether QEMU 11.1, its BIOS, the host runtime, or the supplied disk image explains the reported BIOS loading stall. Each run used a fresh QEMU process with `pc-i440fx-8.2`, `tcg,thread=single`, `qemu64`, one vCPU and 256 MiB. The exact command arrays, QEMU version, image hashes, serial output and screenshots are preserved in `standard-runs.json`; `traced-runs.json` contains the separate bounded IDE/QEMU trace runs.

| Image | SHA-256 | Expected and observed serial result | QEMU exit |
|---|---|---|---:|
| Previously verified GUI-07 boot image | `bd640076a7607442b471ee00764792530ba14594e5988482b1f59cc1018d6f27` | `M01|BOOT|PASS`, `GUI|START`, and `GUI|FILESYSTEM|S01_PARSER|PASS` | 0 after diagnostic QMP quit |
| GUI-07R diagnostic boot image | `397fb9f374224f8f414e3168433cb36e6e69ed7950b5f6f5ea20f397a7ae3bd1` | `M01|BOOT|PASS`, `GUI|START`, and `GUI|FILESYSTEM|S01_PARSER|PASS` | 0 after diagnostic QMP quit |
| Fresh minimal M-01 BIOS baseline | `8054fd90eaa56dcc35d421cb5a478c261b5d1e58268363bd62a2c1b5d6aa955a` | `M01|BOOT|PASS`; GUI markers are not expected for this baseline | 33 via `isa-debug-exit` |

Firmware was SeaBIOS `rel-1.17.0-0-gb52ca86e094d-prebuilt.qemu.org`, with BIOS SHA-256 `ae6f6aa973aaccc143f57aa960fb035fd9de4daee4ad0cd713322f8c259e7650` and VGA BIOS SHA-256 `e8fc9e55790dbe3cb31f019a3deb57206ba6c54f5e581adb2ab2677a9d391472`. QEMU was `11.1.0 (v11.1.0-12130-ge470268ff4)`, executable SHA-256 `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd`.

The initial failing verifier command instead supplied the separate 8 MiB FAT16 data fixture to BIOS. That image is not bootable. The verifier correction selects the build result `m01-bios.img`, verifies its SHA against the build record, and supplies the FAT16 image only as fixture data. Therefore the stall was a harness input-selection error; it did not require a BIOS, bootloader, or host configuration change.
