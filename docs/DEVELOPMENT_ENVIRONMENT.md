# ProtoOS — Development Environment

**Recorded:** 2026-11-08
**Scope:** Windows host toolchain preparation only. No ProtoOS kernel, application, or OS skeleton was created.

## Host configuration

- Windows 11 Pro, 64-bit, OS build `10.0.26300`.
- AMD Ryzen 9 8945HS, x64 host architecture.
- Visual Studio 2022 Build Tools `17.14.37827.9` were already installed. Their MSVC x64 tools are `14.44.35207`; Windows SDK `10.0.26100.0` is present. `cl.exe` and `link.exe` are not normally on a plain shell PATH; the verification script initializes them through `VsDevCmd.bat`.

## Tools installed or reused

| Tool | Version / location | Status and evidence |
|---|---|---|
| Rustup | `1.29.3` | Installed from the official Winget `Rustlang.Rustup` package. |
| Rust | `1.99.1`, stable `x86_64-pc-windows-msvc` | Installed with Rustup. Only the native x64 target is installed. |
| Cargo | `1.99.1` | Rustup-managed. Offline native host test and executable both passed. |
| MSVC | VS Build Tools `17.14.37827.9`; compiler/linker tools `14.44.35207` | Reused. A temporary C program compiled with `cl.exe`, linked with `link.exe`, and ran successfully. |
| Windows SDK | `10.0.26100.0` | Reused with the MSVC x64 toolchain. |
| LLVM Clang | `23.1.5` | Installed per-user from the official LLVM release MSI. Clang compiled a Windows x64 object successfully. |
| LLD | `23.1.5` (`lld-link`) | Installed with LLVM. Linked the Clang object into a native executable, which ran successfully. |
| LLDB | `23.1.5` | Available with LLVM; `lldb --version` passed. A live debugging session was not tested. |
| CMake | `4.4.4` | Reused. Configured a temporary native C project. |
| Ninja | `1.13.2` | Installed per-user from the official Ninja release ZIP. CMake/Ninja build and executable passed. |
| QEMU | `11.1.0` | Installed from the Winget `SoftwareFreedomConservancy.QEMU` package. Both x86-64 and AArch64 executables report their versions and enumerate supported machines. No guest OS was booted. |
| Python | `3.13.17`, `3.12.10`, `3.11.9` | Reused. The Python launcher defaults to 3.13.17; `python` resolves to 3.11.9 in the Visual Studio developer environment. |
| Git | `2.55.0.windows.5` | Reused. `origin/main` is reachable. |
| GitHub CLI | `2.103.3` | Reused. Authenticated to `github.com` as `GeoBot985`; the verification script prints no token data. |

LLVM and Ninja Winget downloads returned HTTP 504. Their official release assets were fetched through GitHub’s API and checked against the release SHA-256 digests before installation. The LLVM MSI digest was `288ab326377157a9e02e6fb9724914cc2b55963882d493a405f31dc66e837c12`; the Ninja ZIP digest was `07fc8261b42b20e71d1720b39068c2e14ffcee6396b76fb7a795fb460b78dc65`. QEMU was installed through Winget, which verified its manifest installer hash. No duplicate Python, CMake, Git, GitHub CLI, or Visual Studio installation was added.

User PATH entries are configured for Rustup, LLVM, Ninja, QEMU, and GitHub CLI. Open a new terminal after installation if it does not see updated PATH entries.

## Verification

Run from the repository root:

```powershell
pwsh -NoProfile -File tools/verify-development-environment.ps1
```

The script does not install software. It initializes the existing MSVC environment, checks versions and GitHub access, and creates minimal Rust, C, and CMake test inputs under `%TEMP%`. It removes only the uniquely named test directory it created after checking that the resolved path is under `%TEMP%`.

Verified on this host:

- Rust/Cargo: one offline native unit test passed; the native executable also ran successfully.
- MSVC: temporary C source compiled, linked with `link.exe`, and ran successfully.
- Clang/LLD: temporary Windows x64 source compiled and linked; the executable ran successfully.
- CMake/Ninja: temporary native project configured and built; the executable ran successfully.
- QEMU: x86-64 and AArch64 versions and machine enumeration succeeded.
- GitHub: `gh auth status` succeeded for `GeoBot985`; `git ls-remote origin refs/heads/main` succeeded.

These checks validate the development tools, not ProtoOS. There is no kernel image to boot and no QEMU OS boot test has been performed.

## WSL2 Ubuntu Wine environment

Ubuntu 24.04.5 LTS is installed as the `Ubuntu-24.04` WSL2 distribution and runs as regular user `geo`. WineHQ's explicitly pinned `winehq-stable=11.0.0.0~noble-1` package is installed; `wine --version` reports `wine-11.0`. Linux development tools are recorded in `docs/LOCAL_WSL_WINE.md`. This setup did not enable Windows features or require a restart; the distro and WSL2 were already operational.

The E-01A executable was built and run in that Linux filesystem. Repeatable commands and captured stdout/stderr are in `docs/experiments/E-01A/verify-wsl-wine.sh` and `docs/experiments/E-01A/wine-11.0-run-2026-11-08/`. Wine execution does not constitute a Wine port to ProtoOS.

## Not installed / outstanding

- Wine is not installed natively on Windows; use the Ubuntu 24.04 WSL2 environment for Wine work.
- Vulkan, Proton, Raspberry Pi-specific packages and additional Rust targets remain intentionally uninstalled until needed.
- **WinDbg, CDB, GDB:** Not found on PATH. LLDB is available. No extra debugger package was installed because it is not needed for the current native host and QEMU toolchain checks.
- **Additional Rust targets:** None installed; only `x86_64-pc-windows-msvc` is present. No ARM target was selected or installed.
- Vulkan, Proton, Raspberry Pi-specific dependencies, and heavyweight IDEs were not installed.

## Project decision boundaries

This host setup follows AD-001 (Rust-first, not Rust-only), AD-005 (iterative, evidence-producing verification), and AD-007 (portable targets remain a goal). It does not select the first QEMU machine, kernel architecture, ABI, or other matters in `docs/OPEN_QUESTIONS.md`, especially the first kernel target and native build/boot contracts. No architectural contract was changed.
