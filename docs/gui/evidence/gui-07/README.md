# GUI-07 Evidence Package

The files in this directory are source-attributed to a bounded GUI-07 implementation. Primary combined, large-document and unavailable-filesystem runs were executed at `7eedb1731cff0867884b9f6167100f7802ea9995`, using native Windows 11 and QEMU 11.1.0. QEMU/guest logs are raw run output; JSON files contain the validators' structured outcomes and hashes. Screenshots are taken from the running guest through QMP.

`regressions/s01-full/attribution.json` explains that the 21-case × 3-cold-boot S-01 suite was launched at parent `bd515f4de736f5f737394df3d5ac91d645279165` with the one-path S-01 GUI feature guard present as an uncommitted diff. It was committed unchanged as `711559f550e45b137c22a8020a1ce5dbe967a47e`, then the exact commit passed the unchanged FAT16 raw smoke for three cold boots. M-01–M-04 captured regressions also used `711559f...`; GUI-specific final flow and follow-up modes were rerun at `7eedb173...`.

The 8 MiB FAT image, compiler outputs, QEMU binaries, caches and machine installation are intentionally excluded. The package contains the fixture manifest and payload hashes, not a duplicate disk image. Failed initial S-01 feature-build attempts are preserved in `failed-attempts/feature-isolation/`; they led to feature-gating corrections and were followed by the passing unchanged S-01 suite.

All committed evidence files other than this checksum list are listed by relative path and SHA-256 in `SHA256SUMS.txt`. The evidence is experimental native Windows/QEMU 11.1 proof; it does not establish Ubuntu/QEMU 8.2.2 equivalence, physical hardware behavior, power usage, kernel stack peak, process isolation for GUI apps, or filesystem writes.
