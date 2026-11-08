# Local WSL2 Ubuntu and Wine Environment

**Updated:** 2026-11-08. This documents the existing development machine setup; it does not change ProtoOS architecture.

## Host and distribution

- Windows 11 development PC; WSL reports `Ubuntu-24.04` running with WSL version 2.
- Ubuntu 24.04.5 LTS (Noble Numbat), Linux kernel `6.18.54.1-microsoft-standard-WSL2`, x86-64.
- Default Linux user is `geo` (uid 1000), not root.
- Workspace: `/home/geo/Documents/Projects/ProtoOS`, cloned from private `GeoBot985/ProtoOS`.
- Windows Git Credential Manager is reused through WSL interop. No token or password is stored in this repository. The WSL checkout was cloned successfully and clean at setup.
- WSL, Ubuntu and virtualization were already enabled; no restart or Windows feature change was needed.

## Installed and verified tools

| Tool | Version / result |
|---|---|
| Git | 2.43.0; authenticated private remote `git ls-remote` succeeded |
| GCC | 13.3.0 (Ubuntu 13.3.0-6ubuntu2~24.04.1) |
| Clang | 18.1.3 |
| CMake | 3.28.3 |
| Ninja | 1.11.1 |
| Python | 3.12.3 |
| MinGW-w64 x86-64 GCC | 13-win32 |
| GDB | 15.1 |
| WineHQ stable | package `11.0.0.0~noble-1`; `wine --version` → `wine-11.0` |

WineHQ's official signed Noble repository was used. i386 multiarch was enabled in Ubuntu because Wine's pinned i386 runtime package is a dependency. No WSL setup passwords or GitHub credentials were placed in files.

## E-01A local Wine test

From the Linux checkout:

```bash
cd /home/geo/Documents/Projects/ProtoOS
./docs/experiments/E-01A/verify-wsl-wine.sh
```

The script compiles `minimal_win64.c` with MinGW-w64 into a fresh `/tmp/protoos-e01a-wine.*` directory, inspects imports with `x86_64-w64-mingw32-objdump`, requires exactly `KERNEL32.dll` and the seven expected imported functions, then executes the same PE three times with Wine 11.0. It checks normalized CRLF stdout and exit status 0; the Windows test program itself checks standard output write count, `VirtualAlloc`, memory readback, performance counter/frequency success and monotonic order, and `VirtualFree`.

The Linux MinGW build uses a tiny `__main` shim created in `/tmp` because GCC emits a constructor-initialization reference even with `-nostdlib`; the specimen declares no constructors, and no C runtime DLL is imported. This does not change the tracked Windows source or the Windows API test behavior.

The 2026-11-08 run passed all three executions. Run 1 stderr contained only Wine's first-prefix creation notice; subsequent stderr files were empty. Raw import listing, Wine version, stdout and stderr files are committed under `docs/experiments/E-01A/wine-11.0-run-2026-11-08/`. Generated binaries and Wine prefixes stayed in `/tmp` and were not committed.

## Linux/Windows checkout synchronization

Keep each checkout's working tree clean before syncing. In Ubuntu, use `git fetch` and fast-forward only; in Windows, use `git fetch` and `git pull --ff-only`. Review `git status --short --branch` first. The WSL Git credential helper calls the already-installed Windows Git Credential Manager via WSL interop; it does not copy authentication tokens.

This is a local Wine execution environment, not E-01B's host-adapter experiment. No ProtoOS kernel or Linux application ABI was implemented.
