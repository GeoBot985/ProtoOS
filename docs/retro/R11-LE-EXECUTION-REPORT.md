# ProtoOS Retro R11 — Controlled LE Application Execution

- **Result:** PASS for the bounded generated LE specimen and the R11 acceptance matrix.
- **Implementation source SHA:** `a84b5278c89fd7763f2441be285a9d5487bbc08d`
- **Branch:** `codex/retro-r11-le-execution`
- **Base:** accepted R10 `ebdbda6528a3efd070a10f655aefb27d7269b690`
- **Evidence:** [evidence/r11-le-execution/](evidence/r11-le-execution/)
- **Evidence label:** **Native Windows / QEMU 11.1 experimental acceptance evidence.** This does not claim equivalence with Ubuntu/QEMU 8.2.2.

R11 loads the tracked generated LE fixture through the R10 parser and enters its actual entry point in CPL3 32-bit compatibility mode. The application reads initialized data through a loader-relocated OFFSET32 pointer, calculates 17 + 25, writes the result and witness to its private data object, and returns through the existing temporary `int 0x84` completion trap. ProtoOS verifies the execution origin, result, data write, kernel sentinel and resource cleanup. This is an experiment-specific path; it does not implement DOS, DOS/4GW, DPMI, a general executable ABI, or a public syscall contract.

## Gates

| Gate | Result | Evidence |
|---|---|---|
| G0 — inspect accepted implementation and contracts | **PASS** | [architecture-integration.md](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r11-le-execution/architecture-integration.md) identifies the R2/R8 transition, private mappings, M-02 frame leases and cleanup reuse. No architecture contract changed. |
| G1 — isolate R11 and preserve R10 | **PASS** | `r11` and each R11 mode are separately feature-gated; R10 still has its load/inspect path. R10’s full unchanged QEMU suite passed. |
| G2 — generated executable LE fixture | **PASS** | [fixture manifest](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r11-le-execution/fixture-manifest.json), tracked NASM source, generated specimen and 3 fixture host tests. The OFFSET32 relocation supplies the runtime pointer used to read 17 and 25. |
| G3 — load through R10 mechanisms | **PASS** | R11 serial transcript records parser acceptance, image load, relocation, mappings, then handoff to the separate controller. R10’s unchanged 11-case suite passed. |
| G4 — private CPL3 context | **PASS** | RX code, RW/NX data and stack PTEs; supervisor-only lower mapping; absent guard leaves; compatibility selector `0x3b`; data selector `0x1b`; private CR3. |
| G5 — execute the loaded entry | **PASS** | Positive serial transcript shows EIP `0x40000000`, CPL3, CS `0x3b`, descriptor compatibility mode, stack top `0x40021000`, CR3 `0x001055000`, and CPL3 completion at EIP `0x40000016`. |
| G6 — verify result and origin | **PASS** | Application completion trap vector `0x84`, CPL3, EAX/result `42`, data result `42`, app witness, intact supervisor sentinel. Wrong-result case reported `43` and was rejected. |
| G7 — hardware isolation | **PASS** | Code write, supervisor read, supervisor write, and NX data execution each produced the expected CPL3 page fault. Invalid relocation, OFFSET16 and invalid entry were rejected before a runnable mapping. |
| G8 — termination and cleanup | **PASS** | Normal completion, controlled faults and post-map failure injection returned to the kernel root, cleared mappings, released image/stack leases and restored allocator counts. |
| G9 — native QEMU acceptance | **PASS** | [qemu/summary.json](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r11-le-execution/qemu/summary.json): ten cases, ten passes, exit 33, no timeouts, raw per-case serial/stdout/stderr and artifact hashes. |
| G10 — evidence provenance and validation | **PASS** | Tool paths/versions/hashes in [environment.json](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r11-le-execution/environment.json); raw outputs and SHA-256 manifest included. Strict transcript validator negative controls passed. |

## Acceptance matrix

Each row is a separate native QEMU invocation from the final implementation source SHA. All had the expected debug-exit status `33`, no timeout, and exactly one accepted result marker.

| Case | Observed outcome |
|---|---|
| Positive | CPL3 compatibility execution from loaded LE entry; relocated pointer `0x40010008`; private-data result `42`; controlled completion and cleanup. |
| Wrong result | Completion carried `43`; result validation rejected it; cleanup passed. |
| Code-page write | Vector 14, CPL3, CR2 `0x40001000`, error `0x7` (present user write); code remained protected. |
| Kernel read | Vector 14, CPL3, CR2 matched the recorded supervisor sentinel address, error `0x5`; sentinel remained intact. |
| Kernel write | Vector 14, CPL3, CR2 matched the supervisor sentinel, error `0x7`; sentinel remained intact. |
| Data-page execute | Vector 14, CPL3, CR2 `0x40010000`, error `0x15` (present user instruction fetch from NX data). |
| Invalid relocation | Rejected as `RELOCATION-TARGET` before allocation or execution. |
| OFFSET16 | Rejected as `OFFSET16-UNSUPPORTED` before allocation or execution. |
| Invalid entry | Rejected as `ENTRY` before allocation or execution. |
| Fail after map | Injected termination after mapping, before user entry; rollback and allocator counts passed. |

## Test record

Final R11 matrix command, from the isolated worktree:

```powershell
$env:PATH="$env:USERPROFILE\.cargo\bin;$env:LOCALAPPDATA\ProtoOS\tools\nasm-2.16.01;$env:PATH"
$env:RUSTUP_TOOLCHAIN='nightly-2026-11-08'
$env:M01_CACHE_DIR="$env:LOCALAPPDATA\ProtoOS\cache\r11-final"
python kernel/scripts/verify_r11_qemu.py --source-sha a84b5278c89fd7763f2441be285a9d5487bbc08d --evidence-dir docs/retro/evidence/r11-le-execution/qemu --timeout 40
```

Observed QEMU: `QEMU emulator version 11.1.0 (v11.1.0-12130-ge470268ff4)`. Each invocation used `pc-i440fx-8.2`, `qemu64`, TCG single-thread, one vCPU and 256 MiB RAM. The QEMU executable SHA-256 and exact argument vectors are recorded per run in `qemu/summary.json`. The generated specimen SHA-256 is `c08946462245422e7e73453bdcb232df9c808a523620384be3abd6878ba3688a` (8,545 bytes). Kernel image size was 2,589,696 bytes; the ELF size and hashes for every mode are in the summary.

Additional regressions, all built from the same source SHA:

- R10 unchanged suite: **PASS, 11 cases** (positive, nine parser negatives, cleanup injection).
- R8 unchanged suite: **PASS, 2 cases** (positive and code-write fault).
- R2 unchanged suite: **PASS, 6 modes × 3 cold boots = 18 boots**.
- R3 and R4 positive compatibility-entry paths: **PASS, 3 cold boots each**. These extra focused regressions cover the shared R2 compatibility transition used by both loaders.
- Host verification: **PASS, 52 Python validator/fixture tests** across R11, R2, R3, R4 and M-04 test modules; **PASS, 10 R10 LE parser tests** compiled and run with `rustc --edition=2024 --test`.
- Documentation-integrity checks matching `.github/workflows/docs-integrity.yml`: **PASS** (required files present, no merge-conflict markers).
- Each R11 QEMU run also passed existing M-01 boot/memory isolation and M-02 allocation/ownership boot probes. R2’s 18 boots independently checked those base markers too.
- Full M-03, M-04 guest and S-01 suites were **NOT RUN**: R11 does not modify their scheduling, application-loader, or storage implementations/contracts. The M-04 host evidence validator tests were run as an additional host-side check.

The first R8 verifier invocation exited before build because its native Windows mode was not selected and it enforced the Linux QEMU 8.2.2 pin. It was rerun with `PROTOOS_NATIVE_WINDOWS=1` and passed; no pins or acceptance rules were changed. No GitHub Actions were triggered.

## Resource observations and limitations

The LE image maps four 4-KiB frames (two 8-KiB objects) and the execution controller leases one 4-KiB stack frame. The positive boot transcript reports allocator free frames returning to `0xf99c`, owned/mapped frames returning to zero after R11 teardown, and R11 cleanup passing. These figures describe this QEMU configuration, not target-system performance. The verifier’s roughly 1.3–1.4 second elapsed times include full QEMU startup and boot; they are not application latency measurements. No power measurement was taken.

The experiment is single-threaded and uses fixed LE object/stack windows, two objects, one supported OFFSET32 relocation, one completion trap and expected page faults only. Guard mappings are verified absent, but no separate user-stack-overflow execution case was added. The compatibility transition sets DS/ES to the user data selector and clears general-purpose registers; FS/GS selectors/bases are not part of this specimen’s tested contract and the specimen does not use FS/GS. There is no multitasking, DOS/4GW, DPMI, filesystem integration, device service, arbitrary LE support, or Linux/QEMU 8.2.2 reproduction claim.

Approved architecture decisions and open questions were left unchanged. No permanent ABI or kernel-wide process abstraction was introduced. The normal boot behavior remains outside the R11 feature gate. RAM/power/performance claims beyond the bounded frame accounting above are not made.

## Review handoff

The implementation code tested by the evidence is commit `a84b5278c89fd7763f2441be285a9d5487bbc08d` on `codex/retro-r11-le-execution`. This report and its evidence are committed separately after that tested source revision; the final branch HEAD is reported in the handoff. See `evidence/r11-le-execution/SHA256SUMS.txt` for evidence checksums. The branch is isolated for independent source review; it has not been merged, no PR was opened, and GitHub Actions were not run. R12 remains unauthorized.

### Independent-review evidence closeout

Independent review found that the 252-entry checksum manifest included raw logs and build artifacts omitted from the Git tree because `.gitignore` excludes `*.log`, `*.elf`, `*.img`, `*.obj` and `*.lib`. At the reviewed HEAD `07f478bcc850597d433b44b4cb57071ae51b2c39`, 187 manifest paths were untracked; all 187 original files were present locally and matched their recorded SHA-256 values. They were added verbatim with explicit force-staging. No logs were regenerated or modified. After this packaging correction, all 252 manifest entries resolve to committed files and verify against the manifest. The QEMU summary remains 10/10 PASS, and the tested implementation commit remains `a84b5278c89fd7763f2441be285a9d5487bbc08d`. No QEMU, regression, host-test, or GitHub Actions jobs were rerun for closeout.

The evidence directory now has a scoped .gitattributes rule (* -text) so Git preserves the original evidence bytes despite the host's core.autocrlf=true setting. The closeout re-stages the original files unchanged and validates SHA-256 against Git blob contents, not only the working tree.
