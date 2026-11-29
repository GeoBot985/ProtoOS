# GUI-06 Evidence Package

This package attributes all runtime results to tested implementation source `c02f72f8b3496bdf91bcdd94f09c1de08c648db7` (before documentation-only evidence packaging and the standalone resolution-probe helper were added). Native acceptance is labelled Windows/QEMU 11.1 experimental evidence.

- `native-qemu/result.json` and `commands.json` contain the source SHA, build/image/kernel hashes, complete QEMU arguments, validation summary, screenshot hashes, guest framebuffer metadata, and result statuses.
- `native-qemu/*.serial.log` are raw guest logs; QEMU stdout and stderr are preserved separately. `screenshots/` contains PNG conversions of actual QMP PPM framebuffer captures from the guest run.
- `resolution-probe/` contains the five-mode structured matrix and separate raw serial/stdout/stderr files. `1280x720.png` is converted from that probe's QMP-captured PPM. All requested mode boots exited 0 without timeout, but only 1280×720 was actually selected.
- `host/` contains raw focused test/check output.
- `failed-attempts/` keeps serial logs from two verifier-driver coordinate failures and identifies their exact source SHAs and corrections. They are not reported as acceptance passes.
- `toolchain.txt` records host and tool versions, paths, hashes and commands.
- `SHA256SUMS.txt` covers every file in this evidence folder except the checksum file itself. Run `./verify-evidence.ps1` in PowerShell to check it.

The native GUI baseline returned expected debug-exit status 33, no timeout. The GUI QMP run quit with status 0, no timeout. This is not hosted CI evidence, Linux/QEMU 8.2.2 parity, high-resolution mode acceptance, or a production OS GUI claim. GitHub Actions were not run.
