# ProtoOS Retro R7 — VGA Mode 13h Graphics Feasibility

**Status:** G0–G5 passed; isolated for independent review

**Branch:** `codex/retro-r7-vga-graphics`

**Base:** R6 reviewed source `13950fe52309343fe9d8b6ea353e76324e4eef5a`

**Tested implementation source:** `9c1f8eb6a22282ea466553a643983a642924a359`

**Evidence:** [`evidence/r7-9c1f8eb/`](evidence/r7-9c1f8eb/)

## Result

An independently assembled 16-bit DOS `.COM` selected Mode 13h through `INT 10h`, cleared and drew in guest-modeled VGA memory at `A000:0000`, moved a 16×16 indexed-color square in response to QMP-injected QEMU keyboard events, and exited through Escape, text mode 03h and DOS `INT 21h/AH=4Ch`. ProtoOS presented the guest-owned indexed bytes through the existing native framebuffer. The positive QEMU process exited with expected status 33; unsupported mode 12h was rejected cleanly with expected status 35. Both paths reported clean memory-resource counters.

This demonstrates a narrow DOS graphics compatibility path under the existing bounded instruction interpreter. It does not demonstrate native real-mode execution, a VGA hardware emulator, or general DOS/game compatibility.

## Gates and evidence

| Gate | Result | Evidence |
| --- | --- | --- |
| G0 — safe modeled VGA memory and existing display | **PASS** | The existing 1 MiB bounded interpreter memory contains the `0xA0000..0xB0000` VGA aperture. Guest writes use the normal checked segment-addressed writer; the presenter receives only a borrow of that modeled region. No kernel mapping or ownership redesign was required. The existing R6 framebuffer mapping checks and final R6 G0 regression passed. |
| G1 — Mode 13h model | **PASS** | `INT 10h/AH=00h/AL=13h`, return to mode 03h, unsupported-mode rejection, 64 KiB aperture and 64,000 visible bytes. Palette conversion maps VGA-style six-bit channels to native eight-bit channels. |
| G2 — native framebuffer presentation | **PASS** | The 1280×720 BGR framebuffer metadata produced a centered 960×720 4:3 presentation area with black fill and nearest-neighbor scaling. The adapter respects reported stride, length, pixel format and bounds. No guest-visible native framebuffer pointer is provided. |
| G3 — guest-generated graphics | **PASS** | NASM 2.16.01 independently assembled `specimens/retro-r7/graphics.asm`; the verifier requires byte-for-byte equality with the committed `.com`. The program clears the visible guest memory and draws/erases/redraws the square through `REP STOSB` and supported register-only instructions. |
| G4 — keyboard interaction and exit | **PASS** | QMP sent `d,d,d,d,s,s,esc` through the emulated keyboard. The guest reported seven input events and seven frames. Guest sprite origins were `(152,92)`, `(156,92)` after four right moves, and `(156,94)` after two down moves. Each frame had 256 indexed sprite pixels and a distinct full-VRAM FNV-1a hash. Escape returned to ProtoOS. |
| G5 — focused verification | **PASS** | 20/20 DOS host tests; R7 interactive and invalid-mode QEMU cases; targeted R6 G0 plus positive A/B input runs; Rust formatting checks on changed Rust files, Python syntax checks and `git diff --check`. No historical R2/R3/R4/M/S regression matrix was repeated because R7 did not change those facilities. |

The interactive run used QEMU 11.1.0 on native Windows and exited 33 without timeout. The negative mode-12 run exited 35 without timeout and emitted the expected rejection, absent-success and clean-resource markers. Raw QEMU commands, serial transcripts, QMP commands/events, structured results, tool versions, binary hashes and build log are retained in the evidence directory. The R6 targeted regression used two independent QEMU runs, A and B; both exited 33, and R6 G0 passed. The R7 kernel build exited 0 with 103 compiler warnings, primarily unused-code warnings from mode-specific modules; the full output is preserved.

### Screenshots

Both screenshots are 1280×720 native framebuffer captures. The moving square is scaled from the guest's indexed VGA buffer; the acceptance checker also validates guest frame coordinates and full-buffer hashes.

![Mode 13h square at guest position 152,92](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r7-9c1f8eb/r7/screenshots/frame-0.png)

![Mode 13h square after four right moves at guest position 156,92](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r7-9c1f8eb/r7/screenshots/frame-4.png)

## Reproduction

From the repository root on the same native Windows machine, with the pinned tools already installed:

```powershell
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
$env:RUST_MIN_STACK = '8388608'
$env:R7_CACHE_DIR = "$env:LOCALAPPDATA\ProtoOS\cache\r7"
cargo test --manifest-path dos16/Cargo.toml -- --test-threads=1
python kernel/scripts/verify_r7_qemu.py --timeout 90 --evidence-dir "$env:LOCALAPPDATA\ProtoOS\evidence\r7-repro"
python kernel/scripts/verify_r6_qemu.py --suite positive --evidence-dir "$env:LOCALAPPDATA\ProtoOS\evidence\r7-r6-repro"
```

The R7 verifier builds the kernel, assembles both `.COM` fixtures, confirms the generated bytes match the committed fixtures, starts QEMU with the named fw_cfg specimen, injects keyboard input, captures two framebuffer screenshots, checks every guest frame and exit marker, then runs the unsupported-mode case. The exact tested commands and results are in the JSON evidence records.

## Host and resource record

- Windows host: build `10.0.26300.9711`, x86-64 MSVC target.
- Rust: `nightly-2026-11-08`; `rustc 1.102.0-nightly (f5cedb83a 2026-11-07)` and Cargo `1.102.0-nightly`.
- NASM: 2.16.01; QEMU: 11.1.0 (`v11.1.0-12130-ge470268ff4`). Exact executable paths and SHA-256 hashes are in [`environment.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/r7-9c1f8eb/r7/environment.json).
- The interpreter retains its existing approximately 1 MiB modeled memory; the 64 KiB VGA window is within it, not an additional graphics allocation. The existing 2,764,800-byte framebuffer mapping is reused. The guest success and rejection paths both reported unchanged memory leases. No timing, power or performance claim is made.

## Architecture, limits and remaining work

The work follows AD-002/AD-003 and the AD-005/AD-009 bounded-prototype approach. It does not alter permanent contracts, approved architecture or open questions, including OQ-16 graphics protocols and OQ-30 detailed service/communication mechanisms. The R6 framebuffer protections remain in place. R5/R6 behavior was preserved; the targeted R6 input and text regression passed.

The implementation supports only its small DOS instruction subset, BIOS video functions 00h for modes 03h/13h, one fixed 256-entry palette, the modeled visible page, and a limited keyboard character set. Unsupported scan codes are ignored by the R7 input adapter; key releases are ignored. Input is polled while the DOS program waits for a key, with the existing 15-second PIT timeout and 250,000-instruction guest budget; this experiment does not implement a timed VGA refresh or claim accurate refresh timing. VGA DAC programming, planar modes, VBE, direct hardware access and general DOS services remain out of scope. Kernel workspace-wide `cargo fmt` could not load the `kernel/image` artifact dependency through Cargo's formatting wrapper; direct `rustfmt --check` passed for each changed Rust file.

The evidence is **native Windows / QEMU 11.1 experimental evidence**. No GitHub Actions were triggered; repository Actions are disabled. This is an isolated Retro experiment and does not modify `main`. The normal production/main QEMU path is **NOT APPLICABLE** to this branch-only experiment; the R7 QEMU image did boot and execute the existing M-01/M-02 checks before entering R7. R8 has not begun.
