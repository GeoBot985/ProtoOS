# R0 — Retro Environment Report

**Status:** QEMU baseline PASS; Hyper-V qualification NOT TESTED (management access denied).

**Evidence source:** unmodified `experiment/retro-native-execution` at `417ace191bdbcc3abbcc4866775181d8c9c47467`.

**Integrated source reference:** `main` at `eee34b766e0f0015785f7e4ef7221185b6cafc5a`.
**Scope:** environment qualification only. No tracked kernel or architecture source was changed.

**Applicable boundary:** AD-005/AD-009 authorize bounded evidence-producing prototypes; OQ-7 permits only the already-approved M-01 through M-04 x86-64 QEMU configurations, and OQ-26 requires separate owner issuance for broader implementation. The existing QEMU regression configuration was reused exactly. No architecture or contract changed.

## Worktree and repository

- Remote Retro branch fetched from `https://github.com/GeoBot985/ProtoOS.git` at `417ace191bdbcc3abbcc4866775181d8c9c47467`.
- Working branch: `work/retro-r0-r1-bootstrap`, created in `C:\Users\Geo\Documents\Codex\ProtoOS.worktrees\retro` from that remote branch. The task began with a clean worktree.
- `git ls-remote origin refs/heads/experiment/retro-native-execution refs/heads/main` returned the two SHAs above. `gh api user --jq .login` returned `GeoBot985`; GitHub access is available without exposing credentials.
- Original Windows checkout was not modified. Generated builds, images, and logs are in the WSL Linux filesystem under `/home/geo/.cache/protoos-retro/`, outside the repository.

## Host and tools observed

Windows host: Windows 11 Pro x64, build `10.0.26300`; AMD Ryzen 9 8945HS with Radeon 780M. Windows CIM reported virtualization firmware enabled. The CPU product specification lists AMD-V support. These facts do not by themselves demonstrate that nested SVM is exposed to a guest.

| Tool | Windows | WSL Ubuntu 24.04.5 |
|---|---|---|
| Rust / Cargo | stable 1.99.1, `x86_64-pc-windows-msvc` | `nightly-2026-11-08`, rustc/cargo 1.102.0-nightly; `x86_64-unknown-none` installed |
| MSVC | VS 2022 Build Tools; compiler 19.44.35229, linker 14.44.35229; SDK 10.0.26100.0 | N/A |
| GCC / Clang / linker | Clang/LLD 23.1.5 | GCC 13.3.0; Clang 18.1.3; `ld.lld` not installed |
| CMake / Ninja | 4.4.4 / 1.13.2 | 3.28.3 / 1.11.1 |
| Git / GitHub CLI | Git 2.55.0.windows.5; `gh` 2.103.3, authenticated as GeoBot985 | Git 2.43.0; `gh` not installed |
| QEMU / qemu-img | 11.1.0 | 8.2.2 |
| Python | 3.13.17 | 3.12.3 |
| Debugger / assembler | LLDB 23.1.5; GDB/CDB/WinDbg not found on PATH | GDB and NASM installed; LLDB not installed |
| Linux environment | WSL2, Ubuntu-24.04 default; kernel `6.18.58.1-microsoft-standard-WSL2` | user `geo` |

Windows `VsDevCmd.bat -arch=x64` initialized the installed MSVC environment. A temporary C source outside the repository was compiled with `/W4 /WX`, linked, and run, printing exactly `MSVC_LINK_PASS` and exiting 0. The smoke source was `#include <stdio.h>` and `int main(void) { puts("MSVC_LINK_PASS"); return 0; }`; the build command was `cl /nologo /W4 /WX smoke.c /Fe:smoke.exe && smoke.exe` after `VsDevCmd.bat -arch=x64`. The existing Linux environment was reused; nothing was installed, no Windows feature was enabled, and the host was not restarted. In WSL, Cargo's `~/.cargo/bin` must be added to `PATH` in a login shell as described in `docs/DEVELOPMENT_ENVIRONMENT.md`. WSL printed `Failed to detect nested virtualization support, error ERROR_INVALID_DATA`; `/proc/cpuinfo` did not expose `svm`. Nested virtualization is therefore **NOT DEMONSTRATED**, not asserted impossible.

## QEMU baseline: three independent cold boots

The baseline was built and run with the scripts already in the Retro branch. The target cache and artifacts remained under Linux `$HOME`, not `/mnt/c` and not the checkout.

The source was fetched into a detached Linux-filesystem worktree at the exact pinned commit; the unrelated `/home/geo/Documents/Projects/ProtoOS` checkout was behind and was not used. The test source tree is `/home/geo/.cache/protoos-retro/source-417ace191bdbcc3abbcc4866775181d8c9c47467`; build/cache/output are separately under `/home/geo/.cache/protoos-retro/r0-verified-417ace191bdbcc3abbcc4866775181d8c9c47467`.

```sh
cd /home/geo/.cache/protoos-retro/source-417ace191bdbcc3abbcc4866775181d8c9c47467
export PATH="$HOME/.cargo/bin:$PATH"
export M01_CACHE_DIR="$HOME/.cache/protoos-retro/r0-verified-417ace191bdbcc3abbcc4866775181d8c9c47467"
export M01_EVIDENCE_DIR="$M01_CACHE_DIR/evidence"
export PROTOOS_M01_SOURCE_SHA=417ace191bdbcc3abbcc4866775181d8c9c47467
python3 kernel/scripts/build.py --mode baseline
python3 kernel/scripts/run_qemu.py --runs 3 --timeout 20
```

**Result: PASS.** Build exit code 0; target `x86_64-unknown-none`; raw BIOS image size 2,589,696 bytes. The existing strict G4 validator passed exactly three runs. Every run was a non-timeout and exited with the expected QEMU debug-exit code 33; all 12 ring-3 probes, fault provenance and peer continuation were validated. QEMU 8.2.2 used `pc-i440fx-8.2`, TCG single thread, `qemu64`, one vCPU, 256 MiB, serial-to-file, no display/monitor, no NIC, raw IDE image, and `isa-debug-exit` at port `0xf4`. The exact command and complete serial output are recorded in `g4-runs.json`.

| Artifact | Linux path | SHA-256 |
|---|---|---|
| Raw BIOS image | `/home/geo/.cache/protoos-retro/r0-verified-417ace191bdbcc3abbcc4866775181d8c9c47467/artifacts/m01-bios.img` | `1f92ac45f4aba7a9dd1dcf9812f920d20a0a6b7511f634bb5d786cf580b53973` |
| Kernel ELF | same directory, `kernel.elf` | `6f0c7fa4d70d1dfeb7824b36aa1e87b08b542e815e1efc5f3dc395595b0b7403` |
| Build result JSON | same directory, `build-result.json` | `d04d42b22adf9efff7ed47da21375483b66cb47617fcd538408cd5c1db10e30c` |
| Build log | `.../evidence/build.log` | `e40382d14ec8d7da14b85b2f62861c331385396f787fc2df2c790020220f2ff1` |
| Three-run JSON | `.../evidence/g4-runs.json` | `807cf63a326022bb4a1fd9fd81ee80a0973a8b6a0ca1802bfb5cd041b33b11bd` |
| Validator log | `.../evidence/qemu-validator.log` | `ae0f6498ec8bfb082de98c74301e795adc78f655b077d2144fd23a3e42e5a4d3` |
| Serial run 1 / 2 / 3 | `.../evidence/g4-run-{1,2,3}.serial.log` | `748d6ec17a65dbed268dcdfb36275fb2843635565a378ef75f876c2e381b28cd` / `16f1fcb9cd58a41f69b414c02bc4f29046fb77ab988e82fa7656fc6fe4bad5a9` / `b461f96772dcf6aaa9171ccf5fd29040c45e977ddb5edd75ef44425f5e6bb50b` |

Committed text/JSON evidence is available in [`docs/retro/evidence/r0-baseline-417ace191bdbcc3abbcc4866775181d8c9c47467/`](evidence/r0-baseline-417ace191bdbcc3abbcc4866775181d8c9c47467/); the manifest records each file's SHA-256. The disk images and Cargo build cache remain outside Git.

The raw evidence and JSON are deliberately local artifacts, not Git-tracked binaries. The pinned source SHA is part of every reproduction command and the validator refuses to run without it. Build output included existing compiler warnings; build and all three boots passed without source changes.

## Hyper-V checks and VHD

The Hyper-V PowerShell module commands `Get-VM` and `Get-VMHost` are present, Hyper-V VMMS was observed running, and Windows reported `HypervisorPresent=True`. However, `Get-VM`, `Get-VMHost`, and `Get-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V-All` were denied in the current non-elevated session. As a result, installed-feature state, management-plane readiness and existing VM state could not be queried. No VM was created, no Windows feature was changed, and no restart was performed.

**R0.4/R0.6/R0.7: NOT TESTED; blocked by Windows management permissions.** The repeatable next check, from an appropriately elevated PowerShell session, is `Get-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V-All; Get-VMHost; Get-VM`. Only if Hyper-V is already enabled and usable should a separate bounded session create the named isolated Gen 1 VM and capture its COM output. Do not enable a feature or restart as part of this report.

The validated 2,589,696-byte raw image was converted with QEMU 8.2.2:

```sh
qemu-img convert -f raw -O vpc -o subformat=fixed m01-bios.img m01-bios-fixed.vhd
qemu-img info -f vpc --output=json m01-bios-fixed.vhd
qemu-img convert -f vpc -O raw m01-bios-fixed.vhd m01-bios-vhd-roundtrip.img
cmp -n 2589696 m01-bios.img m01-bios-vhd-roundtrip.img
sha256sum m01-bios.img m01-bios-fixed.vhd m01-bios-vhd-roundtrip.img
```

**Conversion/prefix integrity: PASS.** Explicit `-f vpc` reports VPC format, virtual size 2,611,200 bytes, actual allocation 471,040 bytes, and `dirty-flag=false`. The footer cookie is `conectix` and its disk-type field is `00 00 00 02` (fixed disk). The original raw prefix compares byte-for-byte with the round-trip; `cmp -n 2589696` exits 0. The VHD is 2,611,712 bytes on disk including VPC footer; round-trip raw is 2,611,200 bytes because VPC geometry rounds the original raw image. Raw SHA-256 is `1f92ac45f4aba7a9dd1dcf9812f920d20a0a6b7511f634bb5d786cf580b53973`; VHD SHA-256 is `93ab042c6387619b085ddaf4cd0e7b6dc83f39e4aa57985efc0966fbfeab6a0d`; round-trip SHA-256 is `11f3386376a46a0916bab3bbe523162fcd61923a9e2fefd7db6b7c38f3073309`. The original boot sector ends in signature bytes `55 aa` at offsets 510–511. `qemu-img check -f vpc` reports that this format does not support checks, so a format-level check is unavailable; do not describe it as passed. No VM boot was attempted because Hyper-V management access was denied.

## Outcome

- Worktree and source preservation: **PASS**.
- Existing required toolchain: **PASS** for the QEMU baseline; MSVC compile/link/run smoke test also **PASS**.
- Three strict cold QEMU baseline boots: **PASS**.
- Raw-to-VPC conversion and complete source-image prefix comparison: **PASS**.
- Hyper-V state query, VM creation, and native Hyper-V boot: **NOT TESTED** due denied management permissions.
- Windows features/reboot: **NOT changed/performed**.
- RAM/power/performance measurement: **NOT APPLICABLE**; no Retro implementation was added and no comparative runtime benchmark was run.

The baseline proves only that the existing ProtoOS source boots in the pinned QEMU configuration. It is not evidence that DOS/Windows legacy applications execute on ProtoOS.
