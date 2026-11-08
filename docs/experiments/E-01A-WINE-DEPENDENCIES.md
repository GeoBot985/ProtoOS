# E-01A — Wine dependency discovery

**Status:** Source investigation and native specimen validation complete. The local Linux Wine 11.0 execution baseline is **PASS**; no ProtoOS implementation or Wine port is demonstrated.

## Scope and decisions

Read `AGENTS.md`, charter, architecture decision register, open questions, development plan and independent review protocol before work. Applicable: AD-001 (Rust-first, not exclusive), AD-005 (evidence-led experiments), AD-006 (Wine target, no general Linux app ABI), AD-007 (portability goal), AD-008 (core capability vs auxiliary boundary is conceptual only). Relevant open question: OQ-13, Wine host semantics, with OQ-1/2/4/5/6 for process/memory/concurrency. No kernel/service placement is selected or implied here. No approved decision was changed.

## Source pin and environment

- Upstream: official Wine GitLab repository, `https://gitlab.winehq.org/wine/wine`
- Tag: `wine-11.0` (annotated tag object `ce295733f9a67970b7f60d7af201f2ac16441a50`)
- Peeled source commit: `db11d0fe6a169c457e23d007e20404643d067aa8`
- Checkout: `%TEMP%\ProtoOS-E01A\wine`, outside tracked tree, detached at the peeled commit.
- Retrieval: `git clone --depth 1 --branch wine-11.0 https://gitlab.winehq.org/wine/wine.git $env:TEMP\ProtoOS-E01A\wine`; `git -C $env:TEMP\ProtoOS-E01A\wine rev-parse HEAD` → above SHA.
- Host is Windows. At initial plain-PowerShell probe, developer tools were not on PATH; `tools/import-vs-environment.ps1` resolves VS via `vswhere` and captures only the installed Build Tools environment through `VsDevCmd.bat`; the verifier does not run unrelated environment tests. Wine/wineserver, Docker and Podman are unavailable; `wsl --status` reports WSL is not installed. No WSL feature was enabled and no Linux distribution or Wine runtime was installed.

## Test specimen

`minimal_win64.c` calls `GetStdHandle`, `WriteFile`, `VirtualAlloc`, `VirtualFree`, `QueryPerformanceFrequency`, `QueryPerformanceCounter`, and `ExitProcess`. It has no intentional CRT calls. Intended imports are from `KERNEL32.dll`; actual imports were inspected from the built PE. Observed imports: `KERNEL32.dll` only, with `GetStdHandle`, `WriteFile`, `VirtualAlloc`, `VirtualFree`, `QueryPerformanceCounter`, `QueryPerformanceFrequency`, and `ExitProcess`; no CRT DLL import appeared. The source and `verify.ps1` are provided; script emits to a temp folder, builds with MSVC `cl` + Windows SDK, runs `dumpbin /imports`, asserts exact DLL/function imports and exact stdout/status, validates the CSV schema, then runs natively (or with `-RunWine`).

Baseline results:

| Activity | Result | Evidence |
|---|---|---|
| Compile PE32+ x86-64 specimen | PASS | `docs/experiments/E-01A/verify.ps1`; VS 2022 Build Tools 17.14.37827.9 / MSVC 14.44.35207; output `%TEMP%\ProtoOS-E01A-test\e01a.exe` |
| Inspect imports/runtime dependencies | PASS | `dumpbin /imports`; KERNEL32.dll only, seven intended Win32 imports listed above; no CRT DLL |
| Run on Windows | PASS | Native execution printed `E-01A: stdout, allocation, timing, exit`; return code 0. Program checked allocation/write/free APIs, wrote/read its allocation, and required a nondecreasing performance counter with successful frequency query. |
| Run under Wine 11.0 on WSL2 Ubuntu | PASS | Three runs; exact stdout (CRLF normalized), exit status 0; raw outputs under `docs/experiments/E-01A/wine-11.0-run-2026-11-08/` |
| Observe host syscalls | NOT TESTED | No execution or tracing environment |

No Wine, WSL, compiler toolchain or large dependency was installed. Wine baseline remains blocked by absence of a Linux environment. Smallest practical non-invasive route is an already-provisioned Linux VM/container runner with Wine 11.0 packages or a pre-existing Linux host; this host has neither Docker/Podman nor WSL. Enabling WSL/Windows features or installing a VM stack is outside this task without approval.

## Source-backed execution path (bounded)

1. `loader/main.c:main` is Wine's Unix launcher entry. It establishes loader state and reserves address ranges; x86-64 loader setup is not equivalent to simply opening a PE as a native process.
2. `dlls/ntdll/unix/loader.c:__wine_main` initializes the Wine process, loads native/Unix modules, invokes `server_init_process`, completes initialization via `server_init_process_done`, then enters PE startup. The latter calls `signal_init_process`.
3. `dlls/ntdll/unix/server.c:wine_server_call` marshals request/reply messages to wineserver. `server_init_process` creates/attaches the Unix-domain socket and startup handshake; `server_init_process_done` installs signal support and reports completion. `server/main.c:main`, `server/process.c:new_process` and `init_process_done` are server-side lifecycle counterparts. This means process/thread/handle semantics cannot be reduced to the four app APIs.
4. Windows API calls in the app are expected to route through KERNEL32/KERNELBASE to NT APIs: `WriteFile` → `NtWriteFile` (`dlls/ntdll/unix/file.c`); `VirtualAlloc/Free` → `NtAllocateVirtualMemory/NtFreeVirtualMemory` (`virtual.c`); performance counter calls → `NtQueryPerformanceCounter` (`sync.c`); `ExitProcess` → process termination (`process.c:NtTerminateProcess`). KERNELBASE wrappers are in `dlls/kernelbase/file.c`, `memory.c`, and process/time modules. The Windows/MSVC build import table is verified by the focused Windows script; the separate MinGW/Wine build has its own recorded import listing.
5. Memory needs page-aligned address-space allocation, reservation/commit and protection, not merely a heap allocator. Wine's loader also uses host VM mappings for its own image/address layout.
6. Console output is a Windows handle write. Wine backs host objects with file descriptors and server-managed handles; host output requires byte writes, partial/error handling, inherited standard-handle setup, and correct lifetime. A bare `write(1,...)` is not a sufficient contract for all Wine files/console modes.
7. `NtQueryPerformanceCounter` requires monotonic high-resolution counter behavior and frequency conversion. Correct sleeps/timeouts elsewhere additionally depend on timer and wait semantics; this specimen does not exercise them.
8. x86-64 `signal_init_process` (`signal_x86_64.c`) installs handlers for SIGINT, SIGFPE, SIGSEGV, SIGILL, SIGTRAP, SIGBUS, SIGUSR1 and others, uses `sigaction` and alternate signal stacks (`sigaltstack` in server startup), and maps host fault context into Windows exception behavior. A fault-free specimen still starts under this machinery. This signal path is one of the most expensive incompatibilities to replace.
9. Startup creates an initial process/thread, stack, PEB/TEB, TLS, loader structures, waits/notifications and server objects. The normal runtime therefore requires more host facilities than the test's explicit API surface.

### Dependency conclusions

The structured inventory is `E-01A-WINE-DEPENDENCIES.csv` (12 data rows; fixed 10-column schema). Unavoidable for the selected observable behavior: PE/DLL loading, process address space with protection, output handles, monotonic timing, and process termination/exit status. Runtime startup additionally requires threads/stacks/TLS, IPC or an equivalent object/lifecycle service, synchronization/waits, and exception/fault handling. libc, ELF dynamic loading, POSIX signal APIs and Unix sockets are **Wine implementation dependencies in this revision**, not approved ProtoOS ABI requirements. Replacing them is possible in principle but expensive; mapping semantics, not syscall names, is the work. The hardest areas appear to be x86-64 exception/SEH integration, process/thread lifecycle and wineserver-equivalent handle/object behavior. This is a source-based estimate, not porting evidence.

## E-01B proposal (not implemented)

Smallest meaningful experiment: build one isolated Wine `ntdll`/kernelbase path on the existing supported POSIX host with a narrow compile-time host-call shim for only the specimen's output, VM reserve/commit/release, monotonic counter and current-process exit. Run the unmodified specimen under Wine and compare exact output, allocation contents/protection/release, counter monotonicity and exit status against the ordinary Wine backend. Keep wineserver and full signal/process startup unchanged initially; instrument which calls reach the shim. This exercises real Wine wrapper/NT code and measures the true boundary.

Acceptance: pinned source SHA; reproducible build command; same binary and input; test records backend path and each shim call; exact stdout and exit code; allocation is writable only while committed and is released; counter nondecreasing with reported frequency; ordinary Wine baseline agrees. A required unshimmed host call must be listed as a discovered dependency, not silently forwarded. E-01B would **not** prove operation on ProtoOS, eliminate Linux ABI dependencies in Wine's remaining runtime, replace wineserver/signals/threading, validate arbitrary Windows programs, or establish kernel-vs-service placement. A truly ProtoOS-host execution would be a later experiment after an actual host adapter exists.

## Reproduction commands and limitations

`./docs/experiments/E-01A/verify.ps1` (from normal PowerShell) initializes the existing Build Tools environment through the repository verification script, compiles, inspects imports and executes natively. Observed command output: build/import/native execution PASS; exit status 0. CSV schema validation: `Import-Csv` confirmed 12 rows and 10 columns; a field-name/count assertion passed. `git diff --check` passed. `./docs/experiments/E-01A/verify.ps1 -RunWine` is expected to stop with Wine unavailable on this host.

From a Visual Studio Developer PowerShell with Windows SDK:

```powershell
.\docs\experiments\E-01A\verify.ps1
# Later, only where Wine is installed and configured:
.\docs\experiments\E-01A\verify.ps1 -RunWine
```

The script places EXE/OBJ under `%TEMP%\ProtoOS-E01A-test`, not the production tree. No syscall tracing was performed. No RAM, power or performance claim is made. Main QEMU boot path: **NOT TESTED**; no kernel code was changed and the repo has no OS boot path at this stage.

## Validation summary

- Source revision checkout: PASS (detached checkout at pinned commit).
- Required project docs read: PASS.
- Specimen compilation/import verification: PASS (KERNEL32.dll only; seven imports).
- Windows execution: PASS (expected stdout; checked API return conditions; exit status 0).
- Wine execution baseline: PASS (Wine 11.0 exact, three repeated runs). Host syscall tracing remains NOT TESTED.
- ProtoOS compatibility/port: NOT TESTED; no claim made.
- E-01B: proposal only, not implemented.
