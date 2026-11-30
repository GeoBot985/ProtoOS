# GUI-07R final evidence

Final tested executable source: `76c414963419c5fb12ddbe69c268ca69570775ed`.
Private review branch: `codex/gui-07-file-explorer`, PR #27. `main` is unchanged.

Both requested native Windows/QEMU 11.1 scenarios passed on the same source and built BIOS image. Scenario A verified click selection, rejection of a late second click, one valid double-click open, and one immediate keyboard Enter open. Scenario B verified five forward/backward transitions against source bytes and independently opened a second viewer. Exact results, QEMU command arrays, toolchain provenance, fixture/image hashes, guest serial output and screenshot hashes are recorded in `result.json` and `SHA256SUMS.txt`.

The original BIOS stall was a harness defect: the verifier supplied the FAT16 data fixture as BIOS boot media instead of the bootable build artifact. The verifier now SHA-checks and boots `m01-bios.img`. A separate reproduced backward-read `OUT_OF_RANGE` at the 4,094-byte first-chunk boundary was corrected by bounding the read slice to its requested end offset. Earlier failed runs are retained under `failed-attempts/`; `diagnostic-probe/` records the earlier misleading pre-kernel probe.

The 8 MiB FAT image is generated outside the tracked project tree. The specimen source and manifest are included under `fixture/`. No QEMU or OS build artifacts are committed; their hashes and build provenance are recorded.

Only focused verifier tests, the native GUI build and the two GUI-07R scenarios were run. The S-01, M-01–M-04, full GUI-07, Retro and DISP-01 regression matrices and GitHub Actions were not rerun. See `../GUI-07-IMPLEMENTATION-REPORT.md` for the complete diagnosis, limitations and verification report.
