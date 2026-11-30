# GUI native QEMU evidence

This evidence records code source commit `26dfee2b47ea999e633c77168d08762085c22436` on `codex/gui-foundation`, before the later report-only closeout commit. Both `baseline_build` and `gui_build` in `result.json` name this same source SHA.

- `commands.json`: exact QEMU arguments and build command forms. The QMP TCP port is dynamically allocated per run.
- `headless.serial.log`: raw serial output accepted by the unchanged M-01 validator. Expected QEMU `isa-debug-exit` status: 33.
- `gui.serial.log`: raw GUI guest serial output. The host closes the GUI QEMU process with QMP after capture; QMP quit status: 0.
- `gui-desktop.png`: PNG converted from a QMP framebuffer capture. The capture is 1280×720 and was visually inspected.
- `result.json`: source SHA, build/artifact hashes, QEMU version, validation outcome, markers, framebuffer metadata and exit statuses.
- `toolchain.json`: Windows build host, pinned tool versions, target and SHA-256 hashes of the Rust compiler, Cargo, Python and QEMU executables.
- `hosted-examples.log`: output and exit status for the five runnable examples.
- QEMU stdout/stderr files are retained even though both stderr files and both stdout files are empty for these runs.

Reproduce from a clean checkout using the PowerShell command in [`GUI-01-RENDERING-REPORT.md`](../../GUI-01-RENDERING-REPORT.md). It stores build products and default evidence under the user's local cache, not under the source tree. The verification command does not install tools or start GitHub Actions.

`SHA256SUMS.txt` covers every file in this directory except itself.
