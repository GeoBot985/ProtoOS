# GUI-21 Evidence Package

**Tested source:** `ff63e0b6767b5de70273810479e44dc006a2abfd`

This package records the bounded GUI-21R protected-mode DOS service experiment and focused regressions. `runtime/summary.json` describes the seven native Windows/QEMU scenarios; each case has its raw serial transcript and captured QEMU stdout/stderr. `runtime/fixtures/` contains self-authored LE fixtures and generation records. The FAT16 volume was generated locally, independently read back, and removed after the run; hashes and geometry are recorded in the runtime summary and FAT volume manifest.

`host-tests/` contains the model, strengthened evidence-validator, FAT builder, and parser test logs. `regressions/gui20-focused/` and `regressions/r11-focused/` contain the required positive controls rerun against this tested source. Earlier focused GUI-20, R11, R2 and S-01 evidence is retained in the sibling directories. No commercial binaries or generated game volume are included.

`SHA256SUMS.txt` covers every regular file in this directory except itself. Paths are relative to this directory and use forward slashes. Hashes are verified against committed Git blob bytes.
