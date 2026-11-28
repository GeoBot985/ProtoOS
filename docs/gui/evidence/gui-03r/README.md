# GUI-03R evidence package

This evidence is from code/test source commit `86996d1174132b1132769ebe5af70bf033c40180` on `codex/gui-03r-consolidation`. It records **native Windows 10.0.26300 x64 / QEMU 11.1.0 experimental verification**, not Ubuntu/QEMU 8.2.2 equivalence.

- `final/result.json` records the source SHA, pinned Rust build records, exact QEMU arguments, headless and GUI outcomes, artifact hashes, serial hashes, GUI metrics and Counter acceptance.
- `final/headless.serial.log` and `final/gui.serial.log` are raw guest transcripts. Baseline status 33 is the expected `isa-debug-exit` encoding and the unchanged validator passes; GUI QMP shutdown status is 0.
- `final/gui-01` through `final/gui-04` PNG files are QMP framebuffer captures at initial, moved-window, theme-changed and Calculator-closed states.
- `final/verification-console.log` retains the full native verifier/build output. `final/cargo-test.log` and `final/cargo-no-std-check.log` record focused host validation; `verification-commands.txt` records the reproducible commands.
- `final/toolchain.json` records pinned versions and the installed QEMU executable SHA-256. `final/commands.json` records the build and QMP sequence.
- `failed-attempt-01/gui.serial.log` is a partial, non-passing transcript retained from verifier debugging. It records the stale generic-marker ordering issue; it is not acceptance evidence.
- `SHA256SUMS.txt` at this directory root lists hashes for every package file other than itself.

The verifier uses one QEMU vCPU, TCG, 256 MiB, `pc-i440fx-8.2`, and no NIC. It requires a clean Git worktree to bind run records to an exact source revision. GitHub Actions was not run.
