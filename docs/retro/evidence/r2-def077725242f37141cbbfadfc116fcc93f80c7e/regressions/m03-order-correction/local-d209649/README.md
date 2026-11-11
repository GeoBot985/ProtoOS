# Local correction-commit regression evidence

**Source:** `d20964989174e8e4d707b3ba8a14099b9f445beb`  
**Host:** WSL2 Ubuntu 24.04, x86-64; QEMU TCG, `pc-i440fx-8.2`, `qemu64`, one vCPU, 256 MiB  
**Pinned tools:** Rust/Cargo nightly `2026-11-08` (`rustc 1.102.0-nightly`, commit `f5cedb83a`); QEMU `8.2.2` (`1:8.2.2+ds-0ubuntu1.18`); NASM `2.16.01`; Clang `18.1.3`; LLD `23.1.5`.

## Results

| Area | Result |
|---|---|
| R2 fixture and host validator controls | PASS; 104-byte fixture reproduced at the expected SHA-256; 10/10 controls |
| R2 QEMU matrix | PASS; six modes × three cold boots = 18/18, each with expected debug-exit 33 |
| M-01 baseline | PASS; three complete QEMU runs, all 12 ring-3 probes and debug-exit 33 |
| M-02 | PASS; three source-attributed QEMU runs; PFN reuse, zeroing, protection, revocation and cleanup verified |
| M-03 host controls | PASS; 34/34 Python validator tests, 12/12 lifecycle-state tests, 8/8 frame-ownership tests |
| M-03 QEMU | PASS; standard, idle and fault modes, three cold boots each = 9/9 |
| S-01 G0 | PASS; three cold QEMU boots |
| S-01 FAT library | PASS; host tests 8/8, `x86_64-unknown-none` no-std check, formatting and 9/9 validator mutation controls |
| S-01 QEMU matrix | PASS; 21 FAT16/FAT32, MBR and corruption cases × three cold boots = 63/63 |
| M-04 host tests | PASS; ELF64 33/33, fw_cfg 13/13, strict validator controls 18/18 |
| M-04 application builds | PASS; all three freestanding ELF applications built and their ELF headers/program headers were checked |
| M-04 QEMU | PASS; 12/12 native application boots and 6/6 rollback-injection boots |
| M-04 measurement | PASS; resource measurement completed; raw measurement is retained without making an R2 performance claim |
| Package-helper installed-version path | PASS; QEMU, NASM and Clang exact versions were detected and APT was skipped |

Raw serial logs, QEMU stdout/stderr, JSON evidence and focused command logs are grouped in `r2/` and `s01-m01-m04/`. Build images, ELF outputs, Cargo caches and package caches remained under `/home/geo/.cache/protoos-r2-correction/`, outside the Git worktree.

For local S-01 fixture generation, official Ubuntu Noble `dosfstools 4.2-1.1build1` and `mtools 4.0.43-1build1` packages were downloaded with `apt-get download` and extracted into that Linux cache. No system packages were installed and no elevation was used. `apt-helper-verification.log` records the package helper's exact-installed-version path.

## WSL invocation notes

The checkout is a Windows Git worktree mounted under `/mnt/c`. Linux Git needed `GIT_DIR=/mnt/c/Users/Geo/Documents/Codex/ProtoOS/.git/worktrees/retro-r2` and `GIT_WORK_TREE=/mnt/c/Users/Geo/Documents/Codex/ProtoOS.worktrees/retro-r2` for M-04's direct `git rev-parse`; this was an invocation environment variable, not a repository change. `scripts/m04/build_apps.sh` has CRLF line endings in the Windows worktree, so the shell rejected `set -euo pipefail\r`. The same script content was copied with CR characters removed to a temporary Linux cache path, with its expected `apps/` input linked to this checkout; no tracked script was edited. The official workflow checks out LF-normalized Git files on Linux and does not need this local workaround.

The focused commands are the same validators used by the workflows: `build_r2_fixture.py`, `test_verify_r2_qemu.py`, `build.py` plus `verify_r2_qemu.py` for all six R2 modes; `verify_s01_g0.py`, `generate_fixtures.py`, FAT cargo test/check, `test_verify_s01_qemu.py`, `verify_s01_qemu.py`; then `run_qemu.py`, `verify_m02.py`, `verify_m03.py`, ELF/fw_cfg tests, `test_verify_m04.py`, `build_apps.sh`, `verify_m04.py`, `measure_m04_resources.py`, and `verify_m04_rollback.py`. Build and evidence paths were set under the Linux cache and source attribution was fixed to the commit above.
