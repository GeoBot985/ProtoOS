# GUI-07R evidence

Correction source commit: `fa7582653459898ea2190e03349f69253785657c`.
Prior GUI-07 positive acceptance remains attributed to `7eedb1731cff0867884b9f6167100f7802ea9995`.

The host suite and native GUI kernel build passed. The required double-click and streaming scenarios were both launched with the deterministic 8 MiB FAT16 image, but QEMU timed out before kernel serial initialization. No GUI interactions were executed. The per-scenario JSON records the complete QEMU argument vector, the 45-second timeout, harness process exit status, and serial/stdout/stderr hashes. The QEMU process exit code 1 is from harness termination; it is not a guest exit status.

`diagnostic-probe/` contains the screen capture and QMP/CPU evidence. QEMU remained in BIOS real mode at “loading kernel…”; the same installed QEMU also stalled on a previously successful GUI-07 image. This is a pre-kernel startup blocker, not a GUI-07R PASS.

`fixture/LARGE.TXT` and `fixture/manifest.json` are the exact deterministic large-document source and generated FAT image manifest. The 8 MiB image itself stays in the external fixture cache; `verify_gui07r_qemu.py` regenerates it using the pinned available FAT tools.

Full regression suites explicitly excluded by GUI-07R were not rerun. GitHub Actions were not run. See `../GUI-07-IMPLEMENTATION-REPORT.md` for findings and limitations.
