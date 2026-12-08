# ProtoOS Retro R5 — DOS Execution Feasibility Report

**Result:** G0–G5 PASS for the bounded `.COM` specimen

**Branch:** `codex/retro-r5-dos-feasibility`

**Authorized base:** `36f7a6b5aca3095ed31d96d37b6db3e5ce92aba8`

**Tested implementation SHA:** `9a71c0727e22c9c7d16132623315c61b5be0ff9b`
**Environment:** Native Windows / QEMU 11.1 experimental acceptance evidence. No GitHub Actions, WSL or hosted CI was used.

## Outcome

The independently assembled 53-byte DOS `.COM` program executed inside the booted ProtoOS QEMU guest through the R5 bounded 16-bit interpreter. It performed its real instruction sequence, used the implemented DOS output and termination interrupts, emitted the expected captured text and exit code, returned to the R5 kernel entry, and left measured resource counters unchanged.

This demonstrates only the selected specimen under the implemented subset. The guest instructions were interpreted by kernel code in 64-bit supervisor mode; they did not execute natively in CPU real mode and did not run at CPL3. No general DOS, DOS4GW, BIOS, graphics, filesystem or application compatibility is claimed.

## Gate results

| Gate | Status | Evidence |
|---|---|---|
| G0 — Feasibility | **PASS** | [R5-DOS-FEASIBILITY.md](R5-DOS-FEASIBILITY.md) compares native real mode, a bounded interpreter and DOSBox components; selects the isolated interpreter without a permanent contract. |
| G1 — Independent executable | **PASS** | NASM 2.16.01 reassembles the committed `ORG 0x100` specimen identically. `ndisasm -b 16 -o 0x100 specimens/retro-r5/hello.com` captured at [specimen-disassembly.txt](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/R5-9a71c07/specimen-disassembly.txt). |
| G2 — Runtime | **PASS** | `protoos-dos16` implements the specimen's decoded instructions, segmented bounded memory, PSP, stack, DOS calls, output bound and instruction budget. Thirteen host tests passed. |
| G3 — ProtoOS guest integration | **PASS** | Feature-gated `r5` entry loads actual bytes using existing QEMU `fw_cfg`. Three cold positive boots reached R5 result/return markers; no permanent ABI/interface was added. |
| G4 — Acceptance | **PASS** | Three positive cold boots and nine separate negative guest cases passed strict output, exit status, marker, result and resource-counter checks. The full legacy regression matrix passed as listed below. |
| G5 — Evidence | **PASS** | Source-attributed structured runs, embedded serial transcripts, separate QEMU stdout/stderr files, specimen disassembly, environment/toolchain provenance and SHA-256 manifest are in [evidence/R5-9a71c07](evidence/R5-9a71c07), checked by the [review evidence manifest](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/R5-9a71c07/review-evidence-manifest.json). |

## Toolchain and artifacts

| Tool | Version / path | SHA-256 where captured |
|---|---|---|
| Host | Windows 11, build `10.0.26300.9711`, x64 | — |
| Rust | `nightly-2026-11-08`; rustc `1.102.0-nightly (f5cedb83a 2026-11-07)`; Cargo `1.102.0-nightly (c07ac2c4d 2026-11-06)` | Active toolchain executables under `%USERPROFILE%\.rustup\toolchains\nightly-2026-11-08-x86_64-pc-windows-msvc\bin`; rustc `4266d242d601dc3a96cd6cb35b2bb2d407edcdf7544146e34803d5bd69e537b5`; cargo `a8050a57544ae602ce1a0e80f3cc93aabaaf65075de94bf3683767d35dd13e00` |
| NASM | 2.16.01, `C:\Users\Geo\AppData\Local\ProtoOS\tools\nasm-2.16.01\nasm.exe` | `edd81d22451246758450f1d5bd7f4c64937ed6cee06f3c2bbbba82401b32c6d4` |
| QEMU x86-64 | 11.1.0 (`v11.1.0-12130-ge470268ff4`), `C:\Program Files\qemu\qemu-system-x86_64.EXE` | `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd` |
| Python | 3.13.17, `C:\Users\Geo\AppData\Local\Programs\Python\Python313\python.exe` | — |
| Clang / LLD | 23.1.5, `%LOCALAPPDATA%\Programs\LLVM\bin\clang.exe` / `ld.lld.exe` | Clang `b25538bfa8868ca51d99b0a6b90e21c2052bd14f42cc374d47ad2c10038b83e8`; LLD `efa3313117ad50954f2545fa00883237b3aff7741a82dd4285f065f46c66d75f` |

The exact environment record is in [environment.json](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/R5-9a71c07/environment.json). The build target was `x86_64-unknown-none` using the pinned nightly and the native Windows build adapter.

| Artifact | Size | SHA-256 |
|---|---:|---|
| `specimens/retro-r5/hello.com` | 53 bytes | `afc77cebd6f7058a29db432617e0abeb8404cea405772b38ef996d1aaa6a548e` |
| R5 BIOS image | 3,638,272 bytes | `9e52ddcf4acfc2c8e076f75d96ac52a3d6ac844951999979b096460da6c801d4` |
| R5 kernel ELF | — | `65ded9c5a95b62d29836d4243ea2fbfa9e719b9760f9e723eb3ec927f324f371` |

The BIOS image is 1,048,576 bytes larger than the 2,589,696-byte M-01 baseline image, matching the interpreter's 1 MiB private real-mode memory array. This is a measured image-size increase; no runtime RAM high-water measurement beyond `size_of::<Machine>()` and existing allocator counts is claimed. The static interpreter state measured 1,049,152 bytes including registers and the bounded 512-byte output buffer. QEMU was configured with 256 MiB guest RAM.

## R5 test results

Commands run from the repository root (PowerShell):

```powershell
rustfmt --edition 2024 --check kernel/core/src/main.rs kernel/core/src/arch/x86_64/r5.rs
cargo fmt --manifest-path dos16/Cargo.toml -- --check
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
$env:RUST_MIN_STACK = '8388608'
cargo test --manifest-path dos16/Cargo.toml
python -m py_compile kernel/scripts/verify_r5_qemu.py
python kernel/scripts/verify_r5_qemu.py --suite all --runs 3 --evidence-dir "$env:LOCALAPPDATA\ProtoOS\evidence\r5-9a71c07"
```

- Host/runtime unit tests: **13 passed, 0 failed**. `RUST_MIN_STACK=8388608` accommodates constructing the 1 MiB test machine on standard Windows test-thread stacks; this changes only the host test runner environment.
- NASM source reproduction and byte comparison: **PASS**. NASM output exactly matched the committed 53-byte specimen.
- Guest positive mode: **3/3 cold boots PASS**, each QEMU debug-exit 33 (guest writes `0x10` to the debug-exit device). The complete captured output block was exactly `Hello from ProtoOS DOS` with the specimen's CRLF followed by the serial framing newline. AX=`0x4c2a`, AL/exit=`0x2a`, nine guest instructions, one AH=09h and one AH=4Ch call, loaded-image byte match, returned-to-kernel marker, and equal resource counts were required.
- Guest negative modes: **9/9 PASS**, each QEMU debug-exit 35 (guest writes `0x11`). Cases: empty input (`INPUT_REJECTED`), unsupported service, unsupported interrupt, unsupported opcode, out-of-range segmented read, unterminated DOS string, 10,000-instruction loop budget, truncated immediate instruction and oversized image. The strict validator requires the specific rejection, no success marker, one rejection marker, no greeting, one measured cleanup-success marker and no cleanup-failure marker.
- QEMU duration was measured per run, approximately 1.91–2.02 seconds on this host. Per-run exact commands, exit values, timeouts, image/specimen hashes and serial transcripts are embedded in [suite-result.json](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/R5-9a71c07/suite-result.json); standard output and standard error were retained separately per run.

## Existing regression matrix

The established native verification path `tools/verify-r4-windows.ps1` completed with exit code 0 on source commit `1e00ca53b30d62230327e94921e2c7b23511b23d` (parent of the final R5 hardening commits). Its full raw logs are at:

`C:\Users\Geo\AppData\Local\ProtoOS\evidence\r5-regressions-1e00ca5\1e00ca53b30d62230327e94921e2c7b23511b23d`

| Regression | Result |
|---|---|
| Rust formatting and Python syntax | **PASS** |
| PE32 host tests and no-std target check | **PASS** |
| R2 six modes | **PASS**, 3 cold boots each (18 total) |
| R3 nine modes | **PASS**, 3 cold boots each (27 total) |
| R3 entry-page-boundary case | **PASS**, 3 cold boots |
| R4 | **PASS**, 36 cold boots across 12 modes |
| M-01 | **PASS**, 3 full runs; 12 ring-3 probes per run |
| M-02 host tests and validator | **PASS** |
| M-03 | **PASS**, 9 cold boots (standard, idle and fault: 3 each) |
| M-04 | **PASS**, 12 native boots; rollback injection **6/6** |
| Python validator tests | **PASS**, 34 tests |
| S-01 G0 | **PASS**, 3 cold boots |
| S-01 storage/corruption matrix | **PASS**, 21 cases × 3 cold boots |
| S-01 host tests and no-std target check | **PASS** |
| Whitespace and worktree check | **PASS**, regression commit worktree clean |

After that full matrix, final R5-only changes strengthened resource-counter assertions for failure paths, corrected pinned-tool provenance capture and removed nonexistent Cargo feature names from the isolation guard. They do not change the compiled code paths used when R5 is disabled. The final `9a71…` source was then run through all thirteen R5 host/guest cases. The complete legacy matrix was not repeated on this final source SHA; that provenance difference is explicit here.

## Failures and test-harness corrections

Earlier harness attempts are preserved under `%LOCALAPPDATA%\ProtoOS\evidence\r5-dev*` and `r5-74d5b13*`. A repeated per-run QEMU `--version` subprocess hung after a completed guest transcript; the verifier now obtains QEMU's version once per suite. A first invocation through Windows PowerShell 5.1 failed while piping Cargo's stderr progress; rerunning the unchanged verification script in PowerShell 7 completed. These attempts did not change test criteria. The regression run emitted warnings for nonexistent `m04-fail-*` Cargo feature labels in the initial R5 compile guard; those labels were removed because M-04 failure injection is environment-driven and those Cargo features do not exist.

## Architecture and scope review

The experiment is isolated to `codex/retro-r5-dos-feasibility`, is based on authorized goal commit `36f7a6b5aca3095ed31d96d37b6db3e5ce92aba8`, and changes no `main` branch or permanent architecture contract. Existing R2, R3, R4, M-01–M-04 and S-01 paths passed the regression evidence above. This is **NOT APPLICABLE — no kernel/boot-path change is in scope for the permanent main branch**; the bounded R5 experiment itself ran only as a feature-gated ProtoOS QEMU boot.

AD-003, AD-005 through AD-011, AD-014, AD-015 and AD-019 remain unchanged. The experiment does not decide any open question about process/service placement, IPC, permanent DOS service policy, or untrusted guest isolation. There is no claim of cycle accuracy, general DOS support, DOS4GW compatibility, real hardware performance, graphics or sound.

## Recommendation

R5 answers the narrow feasibility question affirmatively: this ProtoOS guest can interpret a genuine DOS `.COM` program and emulate two DOS output/exit services within a bounded private machine. Independent review should focus on the interpreter's instruction/flag/address semantics and on the explicit limitation that the guest is interpreted in supervisor context. Any CPL3 isolation, real-mode CPU execution or DOS4GW expansion requires a separate design and owner-issued goal.
