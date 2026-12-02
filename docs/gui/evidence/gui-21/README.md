# GUI-21 Evidence Package

**Tested source:** `364566f8febe321c0132298b5a11131f4e5a37fc`

This package records the bounded GUI-21 protected-mode DOS service experiment and its focused regressions. `runtime/summary.json` describes the seven native Windows/QEMU scenarios; each case has its raw serial transcript and captured QEMU stdout/stderr. `runtime/fixtures/` contains the self-authored LE test fixtures and their generation records. The FAT16 volume was generated outside Git, independently read back, and removed after the run; its exact content hashes and geometry are in the runtime summary and `fat-volume-manifest.json`.

`host-tests/` contains the GUI-21 model, evidence-validator, FAT builder and existing FAT parser test logs. `regressions/` contains the GUI-20, R11, R2 and S-01 focused regression transcripts and summaries. No commercial binaries or generated game volume are included.

`SHA256SUMS.txt` covers every regular file in this directory except itself. Paths are relative to this directory and use forward slashes. The final Git-tree verification is reported in `docs/gui/GUI-21-IMPLEMENTATION-REPORT.md`.
