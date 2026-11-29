# GUI-07 — Filesystem Explorer and Document Access Implementation Report

**Result:** PASS for the bounded GUI-07 specification
**Branch:** `codex/gui-07-file-explorer`
**Base:** GUI-06R `d66a1baf33496cff6d0af83b9a55b96b6b8c0ba7`
**Native tested implementation:** `711559f550e45b137c22a8020a1ce5dbe967a47e`
**Execution environment:** Native Windows 11, pinned Rust nightly, native LLVM 23.1.5 and QEMU 11.1.0. This is not Ubuntu/QEMU 8.2.2 evidence.

## Outcome

ProtoOS booted with a real deterministic FAT16 image and the runtime-managed Explorer navigated its root and nested folders. It opened two distinct text files into independent viewers, verified the first document bytes against the fixture, scrolled the document, and closed viewers without closing the Explorer. Two Explorer instances retained separate paths and lifecycle state. The same run exercised page navigation, binary-file rejection, Explorer move/resize/minimize/restore/close/reopen, theme switching, Calculator 2 + 3 = 5, and an unchanged framebuffer while idle.

The viewer's 4096-byte buffer also opened a 13,320-byte FAT text file, verified the first chunk, requested a second chunk at offset 4096, checked its bytes against the disk-image source, and observed a changed framebuffer. Separate guest runs verified a missing ramdisk and invalid FAT image leave the desktop usable and present a visible error state.

## Source changes

- `gui/src/file_explorer.rs`: bounded Explorer/page and document-viewer models, fixed path/name limits, UTF-8/binary validation, chunk-aware scrolling and safe rendering tests.
- `gui/src/applications.rs`, `gui/src/desktop.rs`, `gui/src/shell.rs`: register Explorer and viewer with the existing experimental application runtime, route requests/results by owning instance, and expose Explorer through desktop/Start UI.
- `kernel/core/src/arch/x86_64/gui.rs`: connect runtime signals to read-only S-01 requests and return bounded file chunks.
- `kernel/core/src/arch/x86_64/s01_fs.rs`: implement GUI-gated calls into the existing S-01 parser. GUI-specific symbols are feature-gated so non-GUI S-01 builds remain independent.
- `kernel/scripts/generate_gui07_fixture.py`, `verify_gui07_qemu.py`, `verify_gui07_large_document.py`, `verify_gui07_unavailable.py`, and `measure_gui07_state.py`: deterministic external fixture, strict native guest scenarios and resource measurement.

The exact changed-path list is available from the branch commit history. The persistent evidence package is `docs/gui/evidence/gui-07/` and includes raw serial/QEMU outputs, screenshots, manifests and checksums.

## Verification

| Activity | Result |
| --- | --- |
| GUI model/runtime host tests | PASS — 88 tests, including bounded resize/framebuffer guard checks and runtime-exhaustion recovery |
| GUI-07 QEMU transcript-validator tests | PASS — 5 tests, including duplicate/missing marker rejection and CRLF handling |
| Shared GUI QEMU validator tests | PASS — 8 tests |
| S-01 QEMU validator tests | PASS — 9 tests |
| FAT host integration suite | PASS — 8 tests (6 fixture tests, 2 bounded mutation tests) |
| Combined GUI + mounted FAT16 scenario | PASS — QMP interaction ended after the acceptance flow; strict serial assertions and framebuffer checks passed; no timeout |
| Large text streaming scenario | PASS — 13,320-byte file; second 4096-byte chunk verified at offset 4096 |
| Missing ramdisk / invalid FAT guest cases | PASS — both cases retained a working desktop and visible error state |
| S-01 QEMU suite | PASS — 21 cases × 3 cold boots (63 runs); full-matrix source attribution is explained in the evidence package, followed by a 3-cold-boot FAT16 smoke on the exact committed implementation SHA |
| M-01 baseline | PASS — 3 complete native QEMU runs |
| M-02 memory lifecycle | PASS — 3 source-attributed native QEMU runs; ownership, same-PFN reuse, zero-before-reuse, protections and cleanup validated |
| M-03 scheduling/event lifecycle | PASS — 3 cold boots for standard, idle and fault modes (9 runs) |
| M-04 application execution | PASS — 4 modes × 3 cold boots (12 runs); six real rollback-injection QEMU boots also passed |
| GitHub Actions | NOT RUN — prohibited by the GUI-07 specification |
| Retro R5–R11 | NOT RUN — GUI-07 changed no retro loader/host code and the GUI-07 specification requires only relevant regressions |

The code-changing S-01 feature-gating correction is commit `711559f550e45b137c22a8020a1ce5dbe967a47e`. The complete S-01 matrix was launched from its immediate parent with that one uncommitted change present; the change was committed unchanged as `711559f`. Its runner-recorded parent SHA and the commit/diff hash are preserved in `regressions/s01-full/attribution.json`. The exact `711559f` source then passed the unchanged FAT16-raw case for three cold boots.

The preceding S-01 build failures are also retained. They exposed the GUI crate being imported by a non-GUI S-01 build and GUI counters being referenced without the GUI feature. Both were fixed by gating those symbols on the already approved GUI feature; the complete existing S-01 matrix then passed without validator changes.

## Resource and performance measurements

The GUI-06R baseline was rebuilt from `d66a1baf33496cff6d0af83b9a55b96b6b8c0ba7`; the GUI-07 kernel was built at the implementation SHA. Native `llvm-size -A` measured:

| ELF section/size | GUI-06R | GUI-07 | Delta |
| --- | ---: | ---: | ---: |
| `.text` | 306,831 B | 414,127 B | +107,296 B |
| `.data` | 3,968 B | 3,968 B | 0 B |
| `.bss` | 668,624 B | 770,592 B | +101,968 B |
| ELF file | 658,536 B | 875,032 B | +216,496 B |

Using the pinned Rust nightly on the native host, `InteractiveDesktop` measures 14,032 B at GUI-06R and 102,880 B at GUI-07 (+88,848 B). The fixed GUI-07 application enum is 4,520 B; the configured runtime reserves 21 app slots and occupies 100,056 B. This capacity reservation dominates the measured desktop state and is a material memory cost for review. It is bounded, but should be reconsidered before treating this in-process runtime as a production design.

| GUI-07 model/buffer | Bytes |
| --- | ---: |
| Explorer instance | 4,516 |
| One directory page (8 entries) | 4,232 |
| One entry | 528 |
| DocumentViewer instance (includes its text array) | 4,464 |
| Text buffer per viewer | 4,096 |
| Filesystem request | 266 |
| Persistent shared directory cache | 0 |
| GUI read counters | 16 |

The two active-document scenario retains up to 8,192 bytes of actual text across its two viewers. The runtime's 21 reserved enum slots are separate from the 8 MiB FAT image/ramdisk; that image is not counted as Explorer application memory. The guest framebuffer was 1280×720 RGB888 (2,764,800 bytes).

The combined run reported 127 filesystem read operations and 65,024 bytes read. The input queue high-water mark was 81 events with zero drops; the finite scenario recorded 2 full-screen repaints, 465 damage repaints, 66 idle compose calls, and 47,150,096 pixels written. Before adding latency instrumentation, elapsed time was not reported because the QEMU guest TSC was uncalibrated. A final host-clock measurement is being captured in the verified result JSON; it represents host QMP-to-guest response under QEMU TCG and is not device latency.

No calibrated hardware, physical power, ARM64, storage-device performance or hostile-app isolation measurements are implied. Peak kernel stack use was not instrumented.

## Architecture, scope and integration

The implementation reuses the approved FAT parser and existing GUI runtime and compositor. The only new link is a private experimental adapter inside the existing GUI feature. AD-002, AD-003, AD-005, AD-009, AD-014, AD-015 and AD-020 remain unchanged. No kernel-memory ownership, process, service-placement, syscall, IPC or filesystem contract decision was made.

`main` and all existing review branches remain untouched. This branch is not merged. No GitHub Actions were run. No GUI-08, S-02 or filesystem write support was started.

## Remaining limitations

- Only the deterministic QEMU FAT16 image is mounted in the GUI demonstration. FAT32/MBR behavior is regression-tested in S-01, not exposed through the GUI.
- GUI request paths currently require ASCII; arbitrary Unicode path opens are unsupported.
- Only bounded UTF-8 text is displayed. Binary, invalid UTF-8 and filesystems with unsupported metadata/encodings remain unavailable.
- The native display is 1280×720 because the pinned bootloader limits the available VESA mode. GUI-07 does not change the bootloader.
- The Explorer and viewer remain in-process and have no isolation from the desktop kernel task.
- Native Windows/QEMU 11.1 acceptance does not reproduce Ubuntu/QEMU 8.2.2 behavior.

## Review status

GUI-07 is isolated for review on `codex/gui-07-file-explorer`, based on GUI-06R. No PR has been merged and `main` remains unchanged. The final source SHA, GitHub PR URL and final QEMU latency sample will be filled in after the final verifier run and push.
