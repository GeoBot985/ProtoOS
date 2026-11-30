# R7 evidence bundle

- `r7/environment.json`: source SHA, host/tool paths and versions, executable/image/specimen hashes.
- `r7/suite-result.json`: machine-readable top-level R7 PASS, including the full guest transcripts and both case results.
- `r7/interactive/`: exact QEMU arguments, QMP input/screenshot requests, QMP events, raw serial log, structured frame/screenshot bounds and exit result.
- `r7/unsupported-mode/`: raw serial log and structured invalid-mode result with expected QEMU exit 35.
- `r7/screenshots/`: lossless PNG conversions of QEMU PPM captures; raw PPM SHA-256 values are recorded in the interactive result.
- `r7/build.log`, `r7/nasm-build.json`: kernel build output and independently assembled specimen hashes.
- `r7/build.log` records a successful build with 103 warnings, primarily mode-specific unused-code warnings; there were no build errors.
- `r6-regression/`: final-source R6 G0 and interactive A/B regression outcome, environment record and serial/QMP evidence.
- `host-tests.txt`, `format-checks.txt`, `docs-integrity-check.txt`: actual local verification output.

All evidence refers to implementation source `9c1f8eb6a22282ea466553a643983a642924a359`. Generated image files and the toolchain remain outside the repository.
