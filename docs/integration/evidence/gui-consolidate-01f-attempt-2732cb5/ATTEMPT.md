# GUI-CONSOLIDATE-01F Native Acceptance Attempt

- Branch: `codex/gui-consolidate-01`
- Tested source SHA: `2732cb56d6a1a4d8ca30f52b4658d5cc99586e9a`
- Host: Windows 11, native PowerShell; GitHub Actions NOT RUN
- QEMU: `qemu-system-x86_64` 11.1.0 (`v11.1.0-12130-ge470268ff4`), `C:\Program Files\qemu\qemu-system-x86_64.EXE`
- Guest memory: 256 MiB configured; peak/high-water measurement NOT captured because the GUI verifier aborted before completion.

## Commands and results

Focused tests and source checks:

```powershell
python -m unittest discover -s kernel/scripts -p 'test_verify_gui_qemu.py' -v
rustup run nightly-2026-11-08 rustfmt --check --config skip_children=true --edition 2024 kernel/core/src/main.rs
python -m py_compile kernel/scripts/verify_gui_qemu.py kernel/scripts/test_verify_gui_qemu.py
git diff --check
```

All PASS (9 unit tests; syntax, edited-file formatting and whitespace checks passed).

Full bounded acceptance invocation:

```powershell
$env:PROTOOS_ACCEPTANCE_ROOT = 'C:\Users\Geo\AppData\Local\ProtoOS\gui-consolidate-01-final-run-2732cb5'
python C:\Users\Geo\AppData\Local\ProtoOS\gui-consolidate-01-final-run-2732cb5\run_acceptance.py
```

Process exit: **1 (FAIL)**. The headless M-01 baseline completed and was accepted by the existing validator before the GUI mode ran. The GUI image built and booted, emitted the required boot/framebuffer/desktop markers exactly once, moved the Settings window, changed theme, opened the Start menu, and launched Counter window `0x100`. The verifier timed out waiting 35 seconds for `GUI|APP|COUNTER|VALUE|0000000000000001` after the scripted click. Serial records the application bounds and handled pointer input, but no counter activation marker. The verifier then terminated QEMU during cleanup; a natural guest exit status was not observed.

The orchestrator stopped at this first failure. Calculator, Editor, Notes, multi-instance independence, File Explorer/FAT16 navigation, pagination, timed double-click, document streaming, normal behavior after closing apps, GUI-07R, and GUI-CONSOLIDATE-01R were **NOT RUN** in this attempt.

Exact host orchestration command is recorded above. The headless QEMU command was:

```text
qemu-system-x86_64 -machine pc-i440fx-8.2 -accel tcg,thread=single -cpu qemu64 -smp 1,maxcpus=1 -m 256M -display none -monitor none -serial file:<evidence>/headless.serial.log -nic none -no-reboot -device isa-debug-exit,iobase=0xf4,iosize=0x04 -drive format=raw,file:<baseline-m01-bios>,if=ide
```

The GUI QEMU invocation used the checked GUI BIOS and these options (the QMP listener port was dynamically allocated and was not persisted by the failing verifier):

```text
qemu-system-x86_64 -machine pc-i440fx-8.2 -accel tcg,thread=single -cpu qemu64 -smp 1,maxcpus=1 -m 256M -display none -vga std -monitor none -qmp tcp:127.0.0.1:<ephemeral-port>,server=on,wait=off -serial file:<evidence>/gui.serial.log -nic none -no-reboot -snapshot -device isa-debug-exit,iobase=0xf4,iosize=0x04 -drive format=raw,file:<gui-bios>,if=ide
```

## Artifacts and marker counts

| Artifact | SHA-256 |
|---|---|
| Baseline BIOS image (2,589,696 bytes) | `d3703201e533299b8cb46a6e24fd5de4e13c35883ac2bfefb33d3ee45195dcab` |
| GUI BIOS image (3,638,272 bytes) | `9f802d13166a33501d305277e7d69772ec7f09e83928f5acf23228f2d710f0ae` |
| GUI kernel ELF (892,768 bytes) | `46871074402afd06735bc1c13b62992bc3bec36e1cfcd52aec24fca1334a6476` |
| GUI serial log (12,933 bytes) | `4f131db1bbf3254878da9a1582058dc0777b3e1279842431c1f4dff7153623bb` |
| Baseline serial log (10,804 bytes) | `c82bfb27da6f73b033ec58f31b7e6c73aa832e4e26e5d6912ff405cd18e1ba78` |
| Initial QMP screenshot PPM (1280×720, 2,764,816 bytes) | `7102af9653bf4fc7cb3fc87d66aff31f12c5bdea8daacd1f338bff6739109f54` |
| Window-moved QMP screenshot PPM | `738f28a18be1f2628fd14cf73c189d466db3adfb9ad3c9c1793a5c2694c6a4e6` |
| Theme-changed QMP screenshot PPM | `23947f5cbe214ed24da90793f684cf74f788279a2c624b8da5bfc7a3e4676ff4` |

Required serial marker counts in `gui.serial.log`: `M01|BOOT|PASS` 1; `M01|BOOT|SERIAL_OK` 1; `GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS` 1; `GUI|DESKTOP|READY|PASS` 1. GUI compiled with Rust `1.102.0-nightly` / LLVM `23.1.5`; QEMU machine `pc-i440fx-8.2`, TCG single-thread, CPU `qemu64`, one vCPU.

Screenshots committed here are PNG conversions of QMP PPM captures; original PPMs remain in the local run directory above. Raw serial logs, QEMU stdout/stderr, GUI build result and orchestrator log are preserved in this evidence directory. `SHA256SUMS.txt` covers every file in this directory except itself.

## Disposition

The authorized boot-marker correction is verified. **Consolidated acceptance is incomplete and does not pass.** The counter activation timeout is an unresolved interaction failure; available evidence does not yet distinguish a GUI guest defect from a QMP interaction-coordinate/harness issue. No further source behavior or acceptance criteria were changed. Do not integrate this candidate until the Counter scenario and remaining required scenarios pass against the same final source SHA.
