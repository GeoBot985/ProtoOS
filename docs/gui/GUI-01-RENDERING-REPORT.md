# ProtoOS GUI-01 — Rendering Foundation Report

**Status:** PASS for the bounded software-rendering and native framebuffer proof
**Implementation source:** `26dfee2b47ea999e633c77168d08762085c22436` (`codex/gui-foundation`)
**Base:** `0956a012e19eb6c5dbaf83d48842dcf85b2b1bf6`
**Evidence:** [`evidence/native-qemu/`](evidence/native-qemu/)

## Implementation

The new `gui/` Rust crate is platform-independent, dependency-free and builds with `no_std`. Its borrowed `Surface` validates dimensions, stride, pixel format and backing length. The renderer implements RGB888/BGR888/XRGB8888 addressing, clipping, clear, pixel, filled and stroked rectangles, horizontal/vertical/general lines, clipped blitting and a small ASCII bitmap font. It does not retain the borrowed surface or framebuffer pointer. Fixed-capacity damage, event and widget structures avoid heap allocation in the core library.

The GUI experiment is behind the `gui` kernel feature and is opt-in in `kernel/scripts/build.py --mode gui`. It uses the existing bootloader framebuffer and the existing post-CR3 mapping path. Before making a mutable slice, the adapter checks dimensions and overflow, a 64 MiB upper bound, physical translation, reserved-frame ownership and every page's supervisor/writable/NX permissions. Unsupported or absent formats fail explicitly. Default/headless mode remains independent.

## Verification

| Check | Result | Evidence |
|---|---|---|
| Hosted unit tests | PASS — 17 passed, 0 failed | `cargo test --manifest-path gui/Cargo.toml` |
| `no_std` library build | PASS | `cargo check --manifest-path gui/Cargo.toml --no-default-features` |
| Formatting and verifier syntax | PASS | `cargo fmt --manifest-path gui/Cargo.toml -- --check`; `python -m py_compile kernel/scripts/verify_gui_qemu.py` |
| Five runnable samples | PASS — Hello, calculator, editor, canvas, desktop | `cargo run --manifest-path gui/Cargo.toml --example <name>`; captured output in `evidence/hosted-examples.log` |
| Native ordinary/headless boot | PASS — original M-01 validator accepted; QEMU exit 33 is the expected `isa-debug-exit` encoding | `headless.serial.log`, `result.json` |
| Native GUI boot/render | PASS — QEMU 11.1; M-01 PASS precedes GUI; one exact-count supervisor/writable/NX and desktop success marker; QMP quit status 0 | `gui.serial.log`, `result.json`, `commands.json` |
| Framebuffer visual output | PASS — 1280×720 BGR, 3 bytes/pixel, 3840-byte stride, 2,764,800-byte mapped buffer; captured image is nonblank and visually inspected | `gui-desktop.png`, `result.json` |

The reproducible native command is:

```powershell
$env:RUSTUP_TOOLCHAIN = 'nightly-2026-11-08'
$env:PROTOOS_NATIVE_WINDOWS = '1'
$env:PROTOOS_M01_SOURCE_SHA = (git rev-parse HEAD).Trim()
$env:M01_CACHE_DIR = Join-Path $env:LOCALAPPDATA 'ProtoOS\cache\gui-foundation'
$env:GUI_EVIDENCE_DIR = Join-Path $env:M01_CACHE_DIR 'evidence'
python kernel/scripts/verify_gui_qemu.py --timeout 50
```

The verifier builds baseline and GUI images, runs unchanged M-01 validation on the headless image, starts GUI mode under QEMU, obtains a QMP screenshot, checks serial marker multiplicity and framebuffer/render metadata, converts the capture to PNG, and records commands, versions, hashes, exit results and verdict. Its default cache and evidence paths are outside the repository, so the clean-source precondition permits repeat runs.

## Measured resource behavior and limits

- QEMU guest RAM configured: 256 MiB; this is the emulator allocation, not measured guest GUI usage.
- The native framebuffer is 2,764,800 bytes. The GUI adds no second full-screen backbuffer; drawing targets the already mapped framebuffer.
- One full-screen paint, zero damage paints and zero idle paints were observed for the one-shot native frame. The hosted compositor test proves no scene draw occurs when clean and one partial draw follows damage.
- Hosted/core drawing uses borrowed buffers and fixed-capacity state; the shell/native path has no repeated redraw allocation. Wall-clock frame timing was not measured, so no latency or throughput claim is made.
- The bootloader selected 1280×720; the preferred 1024×768 was unavailable in this QEMU configuration. The surface adapts to the returned dimensions.
- Native keyboard/pointer input and a blocking event source are not integrated. After the initial desktop paint, the vCPU executes `cli; hlt`; hosted tests cover semantic event activation. No whole-system CPU/power claim is made.

This experiment is not a production GUI, application process runtime, permanent framebuffer API, public ABI, IPC protocol, input service or GPU backend. No architecture decision or open question was changed. Mainline and other milestone regressions were not run; the isolated change received focused crate checks and one headless M-01 integration boot plus one GUI boot.
