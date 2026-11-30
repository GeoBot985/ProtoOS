# GUI-03 Native Verification Evidence

All machine-readable evidence and screenshots in this directory are from tested source commit `a0d0cb538d90d9b7ca7c1ac6aa084e25f1a110b2`. The result is **native Windows / QEMU 11.1 experimental evidence**; it does not claim equivalence to Ubuntu/QEMU 8.2.2.

`result.json` contains build records, exact QEMU arguments, exit codes, serial hashes, framebuffer checks, metrics and the final verdict. `commands.json` records the build and QMP interaction sequence. The `.serial.log` files are raw guest logs. Four PNGs are the QEMU framebuffer captures at the described transitions. `console.log` preserves the complete local verifier output, including build diagnostics. Empty QEMU stdout/stderr files are omitted; their recorded run paths produced no QEMU stdout/stderr.

The GUI run uses one `qemu64` CPU with TCG, PS/2 devices, `pc-i440fx-8.2`, and QEMU 11.1. The verifier's GUI QEMU exit code is 0 (QMP shutdown); the headless baseline exits 33 by design through `isa-debug-exit`, with its existing validator reporting pass. Neither a GUI-only proof nor the headless smoke test is a full project regression matrix.

Reproduce from the repository root in PowerShell:

```powershell
$env:PROTOOS_NATIVE_WINDOWS='1'
$env:GUI_EVIDENCE_DIR='C:\Users\Geo\.cache\protoos-gui\evidence-final-a0d0cb5'
python kernel/scripts/verify_gui_qemu.py --timeout 45
cargo test --manifest-path gui/Cargo.toml
cargo check --manifest-path gui/Cargo.toml --no-default-features
python -m py_compile kernel/scripts/verify_gui_qemu.py
```

The verification script requires a clean worktree so the reported source SHA identifies the tested source. `SHA256SUMS.txt` records SHA-256 for every other file in this evidence directory.
