# ProtoOS Retro R8 — Native 32-bit Execution Proof

- **Status:** Complete for the bounded R8 experiment; isolated for independent review
- **Branch:** `codex/retro-r8-native-execution`
- **Base:** reviewed R7 HEAD `c432ed93eed79cc6323d81cc19479f40356b817e`
- **Tested implementation source:** `ec7d49d4513495eb8de50145bfdc78e4c35f3787`
- **Evidence:** [`evidence/r8-ec7d49d/`](evidence/r8-ec7d49d/)

## Result

An independently assembled, 52-byte 32-bit specimen was supplied to the guest through QEMU `fw_cfg` and executed natively at CPL3 in x86-64 compatibility mode. It wrote a value to its private user page, read it back and passed its address to one experimental `int 0x84` host-service trap. The 64-bit kernel validated the trap frame and read the value through its own mapping; the test then re-entered the specimen after the service trap and observed its separate controlled-termination trap. The code page was user-readable/executable and read-only; data and stack pages were user-writable/NX. A separate specimen attempted to write the code page and produced a user write-protection page fault at the expected address and with error code 7.

This is a bounded single-application execution proof built on R2's compatibility transition. It is not a DOS extender, DOS ABI, general application loader, service ABI or DOS-game execution result.

## Implementation and reusable pieces

- R8 is an isolated Cargo feature and entry path. It adds a private page-table root, PDPT, PD and PT, plus code/data/stack pages (28 KiB of static page/table storage). Its specimen payload uses the existing bounded `fw_cfg` reader and fixed name `opt/org.protoos/application`; it does not depend on filesystem writes.
- R2's existing compatibility descriptor, `iretq` transition, exception entry, kernel-stack restoration and private test vector are reused. The R8 exception dispatch checks selector `0x3b`, CPL3, user data selector `0x1b`, reserved/IOPL flag conditions, stack bounds and specimen instruction bounds before handling a trap. Trap CS, CPL and vector are captured in the raw serial output.
- The first `int 0x84` is only a temporary experiment call: EAX selects the one operation and EBX must equal the fixed private data address. The kernel reads the known data word through its supervisor mapping. The guest resumes at the saved post-interrupt EIP/ESP. The next private trap ends the specimen and returns to the kernel test path. No public number, structure or service placement is established.
- Existing M-01 and M-02 boot tests run before the R8 entry in both QEMU cases. One independent R2 positive boot was also run with the existing R2 strict validator.

## Graphics and keyboard bridge investigation

R7's Mode 13h path is a DOS interpreter model: `INT 10h` changes interpreter state, writes go to its bounded modeled VGA aperture, and the presenter converts those indexed bytes for the existing framebuffer. R6's keyboard path polls the emulated PS/2 controller and returns a small DOS-oriented key set. R8 executes native 32-bit instructions; it does not trap DOS BIOS interrupts, expose physical video memory, or permit CPL3 port I/O. Therefore R7's guest-facing BIOS calls cannot be reused directly.

The reusable pieces are the existing framebuffer presenter and the existing bounded keyboard polling path. A future experiment could mediate a single temporary service trap for either (a) presenting a bounded user-owned indexed pixel buffer or (b) returning a normalized key event. That would require argument validation and an explicit temporary buffer/operation layout, and would prove only the tested bridge. Direct VGA access, DOS `INT 10h`/`INT 16h`, DPMI callbacks and general device semantics remain missing. No R8 graphics/keyboard bridge was implemented and no permanent API is proposed.

## DOS4GW and DPMI implications

Open Watcom's DOS/4GW documentation describes DOS/4GW as a 32-bit DOS extender. Its linear executable is launched by a stub which locates `DOS4GW.EXE`; the guide also separates the DOS API (`INT 21h`), the extender's `INT 31h` DPMI services, real-mode access and its VMM. It notes that under an external DPMI host, that host supplies DPMI and possibly virtual memory. The supported DPMI service categories include LDT descriptor/selector management, real-mode segment mapping, DOS memory blocks, interrupt vectors and exception handlers, simulated real-mode interrupts, version/memory queries and linear memory allocation. The guide documents DOS/4GW's DOS/4GW-specific subset, so a real target must be traced to find which services it actually uses. References: [Open Watcom C/C++ Programmer's Guide — DOS/4GW and DPMI](https://open-watcom.github.io/open-watcom-v2-wikidocs/cpguide.html) and the [DPMI 1.0 specification](https://open-watcom.github.io/open-watcom-1.9/devel/dpmi10.pdf).

**Reusable from R2/R8:** a 32-bit compatibility-mode entry, bounded user page mappings, privilege-checked trap to a 64-bit kernel and controlled return/termination. These are only execution primitives; they do not implement a DOS extender or meet DPMI behavior.

**Still missing for DOS4GW-class games:** an MZ/DOS startup path and DOS environment/PSP semantics; the DOS4GW stub/runtime and LE linear-executable loading/initialization; the DPMI host services the selected runtime/game requests (including descriptors, memory, interrupt reflection and real-mode simulation); DOS file/process/device calls; and workload-required video, keyboard, timer, sound or input services. R7/R6 provide isolated interpreter-side graphics and keyboard models, not the native/DPMI path. The amount of required DOS/DPMI functionality is game-specific. Implementing DOS4GW, LE loading or DPMI was explicitly out of scope and none was attempted.

## Verification

All runtime results below are **native Windows / QEMU 11.1 experimental evidence**. They are not an Ubuntu/QEMU 8.2.2 reproduction. QEMU used `pc-i440fx-8.2`, TCG single-thread, `qemu64`, one vCPU and 256 MiB guest RAM. The verifier retains each exact command, build and specimen hash, binary size/hash, QEMU exit/timeout, raw serial transcript, QEMU stdout/stderr and structured verdict in the evidence directory.

| Activity | Result | Actual outcome |
|---|---|---|
| Rust formatting (`rustfmt --edition 2024 --check` on changed Rust files) | **PASS** | All changed Rust files formatted. |
| Python syntax checks (`py_compile` for build, R8 verifier and its tests) | **PASS** | All three scripts compiled. |
| R8 host validator controls (`python kernel/scripts/test_verify_r8.py -v`) | **PASS** | 4 passed, including duplicate/missing marker, bad exit/timeout and wrong page-fault address controls. |
| `r8-positive` build and QEMU execution | **PASS** | QEMU exit 33; strict marker order/count, two CPL3 vector-132 traps, service observation, controlled termination, return and M-01/M-02 markers passed. Specimen SHA-256 `9d07c195f9ae3c0e166c588023be05686cca34cdb9e95e11eecb395db1d15d8f`; BIOS image SHA-256 `085168eb9a32104943598ca66e4c057f93e3954d838156cfcafe36ea33b2686b`. |
| `r8-fault-code-write` build and QEMU execution | **PASS** | QEMU exit 33; one CPL3 vector-14 trap, CR2 `0x40001000`, page-fault error `7`; expected success path absent. |
| Targeted R2 positive compatibility regression | **PASS** | One cold QEMU boot using the unchanged R2 validator: exit 33, CS `0x3b`, CPL3, result `0x14599ee3`, restoration and kernel/sibling integrity markers passed. This is one targeted boot, not the full six-mode/three-boot R2 suite. |
| Full R2 / R3 / R4 / M-01–M-04 / S-01 matrices | **NOT RUN** | R8 changed only feature-gated Retro execution/build tooling; the authorized R8 plan called for focused tests and relevant targeted regressions. M-01/M-02 boot paths passed within each R8 guest run, but this does not substitute for their complete suites. |
| GitHub Actions | **NOT RUN** | The owner directed that Actions remain disabled; no hosted workflow was started. |

The exact host/tool paths and hashes are in [`environment.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r8-ec7d49d/environment.json). The pinned NASM 2.16.01 executable was absent from this shell's PATH, so the official NASM Windows ZIP was unpacked under `%LOCALAPPDATA%\ProtoOS\tools\nasm-2.16.01` without changing machine PATH or installing a system package. Archive SHA-256: `029eed31faf0d2c5f95783294432cbea6c15bf633430f254bb3c1f195c67ca3a`; executable SHA-256: `edd81d22451246758450f1d5bd7f4c64937ed6cee06f3c2bbbba82401b32c6d4`. Rust nightly `2026-11-08`, QEMU `11.1.0` and Python `3.13.17` were reused. Build caches stayed outside the tracked source tree.

Repeat from the repository root in PowerShell with the same tools:

```powershell
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
$env:RUST_MIN_STACK = '8388608'
$env:PROTOOS_M01_SOURCE_SHA = (git rev-parse HEAD)
$env:M01_CACHE_DIR = "$env:LOCALAPPDATA\ProtoOS\cache\r8"
$env:R8_CACHE_DIR = $env:M01_CACHE_DIR
$env:PROTOOS_NASM = "$env:LOCALAPPDATA\ProtoOS\tools\nasm-2.16.01\nasm.exe"
python kernel/scripts/verify_r8_qemu.py --source-sha $env:PROTOOS_M01_SOURCE_SHA `
  --evidence-dir "$env:LOCALAPPDATA\ProtoOS\evidence\r8-repro" --timeout 40
```

The committed run's corresponding command used source SHA `ec7d49d4513495eb8de50145bfdc78e4c35f3787` and evidence directory `docs/retro/evidence/r8-ec7d49d/`.

## Scope and disposition

This feature remains on the isolated R8 branch; `main` is unchanged. No architecture decision, open question or permanent contract was edited. In particular, native ABI/loading policy, service/IPC policy and the timing/degree of retro support remain open. AD-003, AD-005/AD-009, AD-011 and AD-014/AD-015 are respected. The result establishes one selected x86-64-machine compatibility-mode path only. No DOS4GW runtime, DOS API, general DPMI host, filesystem, DOS game, audio, physical hardware or other-ISA support is demonstrated.

The next useful owner-selected research question would be to identify one actual DOS4GW game and inventory its LE loader metadata, DPMI calls and graphics/input/audio calls before choosing any new execution work. This report does not authorize that follow-on work. No kernel/boot-path change was made to `main`; the bounded R8 image itself booted and executed under QEMU as recorded above.
