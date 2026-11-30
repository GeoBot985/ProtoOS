# GUI-04D evidence

**Tested implementation source:** `f7bdc9a52ff95f1fa4a6567f45169a722651ea44`
**Execution label:** Native Windows / QEMU 11.1 experimental acceptance evidence.

- `environment.json`: Windows build, executable paths/versions/hashes and pinned Rust toolchain record.
- `host-tests-transcript.txt`: final-format, 59 GUI tests, host and pinned freestanding checks, 4 GUI validator tests, and FAT host/freestanding checks.
- `native-qemu/`: actual QEMU scenario JSON, commands, captured serial/stdout/stderr and guest framebuffer screenshots; the headless baseline and GUI run use this tested source SHA.
- `regressions/`: source-attributed structured results and raw logs for M-01/M-02, M-03, M-04/rollback, S-01, and Retro R5/R6/R7.
- `SHA256SUMS.txt`: checksums for every file in this package, except the manifest itself.

QEMU execution and test semantics are those of the repository validators. GitHub Actions were not run. Build outputs, fixture images, caches, and tool installations remain outside the repository. Earlier setup-order failure for the FAT host suite is described in `GUI-04D-ACCEPTANCE-REPORT.md`; the final configured run passed.
