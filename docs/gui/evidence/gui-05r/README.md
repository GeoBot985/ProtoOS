# GUI-05R audit evidence

Correction branch: `codex/gui-05-usability`.

- Pre-fix reproduction: `pre-fix-regression.txt`; it records the expected failing logical-line assertion at base `6d3157fa32a05abe47485ed8c9c854cea033da6c`.
- Host checks: exact commands and outputs under `host/`, run against corrected implementation `252b2da3af3c68e9a427439aa1c4bc072b663ac5`.
- Native verification: `native-qemu/` contains the actual QEMU 11.1.0 result, commands, guest serial logs, QEMU output, verifier transcript, and guest framebuffer screenshots. The native GUI run and unchanged headless baseline passed at the corrected implementation source SHA.
- Tool versions and executable hashes: `toolchain.txt`.
- `SHA256SUMS.txt` covers the files in this GUI-05R evidence directory except the manifest itself. Run `./verify-evidence.ps1` in PowerShell to verify every entry.

No full M-01–M-04, S-01, or Retro matrix was rerun; those remain attributed to the prior GUI-04D tested source in `GUI-04D-ACCEPTANCE-REPORT.md`.
