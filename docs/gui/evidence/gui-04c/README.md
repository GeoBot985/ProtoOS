# GUI-04C evidence

**Tested source:** `4922c59062cb7081032129675f968a5b1062fed1`

- `result.json`: structured native Windows/QEMU GUI and unchanged headless baseline result.
- `commands.json`: machine-readable QEMU commands and interaction outline.
- `gui.serial.log`, `headless.serial.log`: raw guest serial transcripts.
- `gui-*.png`: actual QEMU framebuffer captures from the guest.
- `qemu-host-transcript.txt`: build/verifier stdout and stderr, ending in the structured PASS result.
- `host-tests-transcript.txt`: exact source SHA, format, 59 GUI tests, host no_std, pinned target no_std, verifier tests, Python compile, and whitespace-check results.
- `environment.json`: host/toolchain provenance and binary hashes.
- `failed-attempts/`: raw transcripts preserved for failures diagnosed and corrected before the final passing run.

The result is **native Windows / QEMU 11.1 experimental acceptance evidence**. It does not claim equivalence with Ubuntu/QEMU 8.2.2.
