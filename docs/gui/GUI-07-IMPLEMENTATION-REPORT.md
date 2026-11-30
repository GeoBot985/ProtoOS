# GUI-07 — Filesystem Explorer and Document Access Implementation Report

**Result:** PASS for the bounded GUI-07 specification
**Branch:** `codex/gui-07-file-explorer`
**Base:** GUI-06R `d66a1baf33496cff6d0af83b9a55b96b6b8c0ba7`
**Native tested implementation:** `7eedb1731cff0867884b9f6167100f7802ea9995`
**Code baseline used by earlier regression matrix:** `711559f550e45b137c22a8020a1ce5dbe967a47e`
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

The exact changed-path list is available from the branch commit history. The persistent evidence package is `docs/gui/evidence/gui-07/` and includes raw serial/QEMU outputs, screenshots, manifests and SHA-256 checksums. The final GUI, large-document and unavailable-media runs are all attributed to `7eedb1731cff0867884b9f6167100f7802ea9995`.

## Verification

| Activity | Result |
| --- | --- |
| GUI model/runtime host tests | PASS — 88 tests, including bounded resize/framebuffer guard checks and runtime-exhaustion recovery |
| GUI-07 QEMU transcript-validator tests | PASS — 5 tests, including duplicate/missing marker rejection and CRLF handling |
| Shared GUI QEMU validator tests | PASS — 8 tests |
| S-01 QEMU validator tests | PASS — 9 tests |
| FAT host integration suite | PASS — 8 tests (6 fixture tests, 2 bounded mutation tests) |
| Combined GUI + mounted FAT16 scenario | PASS — exact-line serial assertions and framebuffer checks passed; no timeout. QEMU was intentionally terminated after the interaction loop, so a guest shutdown/exit status is not claimed |
| Large text streaming scenario | PASS — 13,320-byte file; second 4096-byte chunk verified at offset 4096 |
| Missing ramdisk / invalid FAT guest cases | PASS — both cases retained a working desktop and visible error state |
| S-01 QEMU suite | PASS — 21 cases × 3 cold boots (63 runs); full-matrix source attribution is explained in the evidence package, followed by a 3-cold-boot FAT16 smoke on the exact committed implementation SHA |
| M-01 baseline | PASS — 3 complete native QEMU runs |
| M-02 memory lifecycle | PASS — 3 source-attributed native QEMU runs; ownership, same-PFN reuse, zero-before-reuse, protections and cleanup validated |
| M-03 scheduling/event lifecycle | PASS — 3 cold boots for standard, idle and fault modes (9 runs) |
| M-04 application execution | PASS — 4 modes × 3 cold boots (12 runs); six real rollback-injection QEMU boots also passed |
| GitHub Actions | NOT RUN — prohibited by the GUI-07 specification |
| Retro R5–R11 | NOT RUN — GUI-07 changed no retro loader/host code and the GUI-07 specification requires only relevant regressions |

The final focused rerun at tested source `7eedb1731cff0867884b9f6167100f7802ea9995` passed 88 GUI host tests, 8 FAT host tests, 22 combined GUI/S-01 validator controls and Python syntax compilation. The reproduction commands and two corrected ad-hoc invocation mistakes are transparently recorded in `evidence/gui-07/host/final/commands-and-results.txt`. The code-changing S-01 feature-gating correction is commit `711559f550e45b137c22a8020a1ce5dbe967a47e`. The complete S-01 matrix was launched from its immediate parent with that one uncommitted change present; the change was committed unchanged as `711559f`. Its runner-recorded parent SHA and the commit/diff hash are preserved in `regressions/s01-full/attribution.json`. The exact `711559f` source then passed the unchanged FAT16-raw case for three cold boots.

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

The combined run reported 127 filesystem read operations and 65,024 bytes read. The input queue high-water mark was 81 events with zero drops; the finite scenario recorded 2 full-screen repaints, 465 damage repaints, 66 idle compose calls, and 47,150,096 pixels written. The final flow result contains 49 host-clock samples. Measured from the verifier timestamp immediately before the associated QMP event sequence to the selected guest serial response, median was 748.721 ms, p95 2,465.969 ms and maximum 6,308.613 ms (closing viewer `0x101`). This interval includes host QEMU TCG, event delivery, guest GUI work, serial reporting and host polling; it is not filesystem-device latency or a calibrated hardware responsiveness measurement. The largest sample is retained and reported rather than filtered. The 13,320-byte document scenario separately reports the verified chunk offset/size and image-derived content hash.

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

GUI-07 is isolated for review on `codex/gui-07-file-explorer`, based on GUI-06R. No PR has been merged and `main` remains unchanged. Final tested source is `7eedb1731cff0867884b9f6167100f7802ea9995`; the final-flow JSON, QEMU serial log, stdout/stderr, screenshots and build result identify this SHA. The documentation/evidence closeout commit may be newer but does not change executable source. The review PR will target `codex/gui-06-desktop-infrastructure`; no merge or Actions run is authorized.

## Reproduction commands

From the repository root in PowerShell, with the pinned native toolchain already installed:

```powershell
$env:PROTOOS_NATIVE_WINDOWS = "1"
$env:M01_CACHE_DIR = "$env:LOCALAPPDATA\ProtoOS\gui07-build-stream"
$env:GUI07_FIXTURE_DIR = "$env:LOCALAPPDATA\ProtoOS\gui07-fixtures-stream"
$env:GUI07_EVIDENCE_DIR = "$env:LOCALAPPDATA\ProtoOS\gui07-evidence\final-ui-latency"
python kernel/scripts/verify_gui07_qemu.py
$env:GUI07_LARGE_EVIDENCE_DIR = "$env:LOCALAPPDATA\ProtoOS\gui07-evidence\final-large-document"
python kernel/scripts/verify_gui07_large_document.py
$env:GUI07_NEGATIVE_EVIDENCE_DIR = "$env:LOCALAPPDATA\ProtoOS\gui07-evidence\final-negative"
$env:GUI07_NEGATIVE_BUILD_CACHE = $env:M01_CACHE_DIR
python kernel/scripts/verify_gui07_unavailable.py
```

The scripts verify the pinned QEMU version and exact clean source SHA, generate/cross-check the external FAT fixture, preserve raw run evidence, and validate the observed guest results. S-01 host tests require `S01_FIXTURE_DIR` to point to the generated S-01 fixture directory. See `docs/gui/GUI-07-TEST-MATRIX.md` for focused test commands and outcome classification.

## GUI-07R — Explorer timing and bidirectional document corrections

**Correction status: COMPLETE — native scenarios passed; ready for independent review**

**Original correction source:** `fa7582653459898ea2190e03349f69253785657c`

**Final tested source:** `76c414963419c5fb12ddbe69c268ca69570775ed`

**Prior GUI-07 implementation evidence remains attributed to:** `7eedb1731cff0867884b9f6167100f7802ea9995`

### Corrections implemented

- Explorer mouse activation now starts with selection only. A matching second press activates only after a release and within the existing five PIT-tick interval. A late press starts a new interval; other rows replace the pending row. Listing changes, refresh/navigation, toolbar interactions, close, `InputReset`, outside-list presses and desktop focus loss cancel pending activation. Enter continues to activate immediately.
- Explorer instances participate in the existing bounded desktop double-click timer. The timer remains active only while an icon or visible Explorer has pending work; ticking does not invalidate the view or create a polling/redraw loop.
- Document viewers now issue forward and backward chunk requests against their own runtime window and path. The private GUI/S-01 adapter uses bounded FAT seek/read operations to select a UTF-8-safe preceding chunk; each response is validated against the live viewer request before replacing its visible buffer. The fixed 4,096-byte document buffer remains in place.
- A chunk boundary split across CRLF is retained in source bytes and avoids rendering the next chunk's leading LF as a separate blank line. Failed reads invalidate the current viewer content and stop further requests; reopening the file is the safe recovery path.
- The backward FAT read now limits each read to the requested end offset. This fixes a reproduced `OUT_OF_RANGE` when returning from the second chunk to a first chunk shorter than the 4,096-byte viewer capacity.
- Native verification waits for guest input-completion markers after each keyboard event and click, avoiding QMP acknowledgement being mistaken for guest input processing. The two immediate clicks in the positive double-click test remain queued together to preserve the existing timing requirement.

No charter, architecture decision, permanent ABI, FAT parser, application-runtime architecture, or other contract changed. The adapter remains GUI-feature-gated and uses the existing read-only FAT implementation.

### Boot-stall diagnosis

The reported “loading kernel…” stall was caused by the verifier passing the separate 8 MiB FAT16 data fixture to BIOS as the boot disk. QEMU correctly rejected that non-bootable image. The verifier now SHA-checks and boots the build-produced `m01-bios.img`, while the FAT16 fixture remains the bootloader-provided filesystem input. The controlled comparison used QEMU 11.1, `pc-i440fx-8.2`, `tcg,thread=single`, `qemu64`, one vCPU and 256 MiB, with a fresh QEMU process and `-snapshot` for each image. The prior GUI-07 image (`bd640076a7607442b471ee00764792530ba14594e5988482b1f59cc1018d6f27`) and the diagnostic GUI-07R image (`397fb9f374224f8f414e3168433cb36e6e69ed7950b5f6f5ea20f397a7ae3bd1`) both reached `M01|BOOT|PASS`, `GUI|START` and `GUI|FILESYSTEM|S01_PARSER|PASS`; a freshly built minimal M-01 image (`8054fd90eaa56dcc35d421cb5a478c261b5d1e58268363bd62a2c1b5d6aa955a`) reached `M01|BOOT|PASS` and exited through its expected debug-exit path. Each comparison QEMU process exited 0 after diagnostic QMP quit except the minimal baseline, which exited 33 via `isa-debug-exit`. Raw serial captures and exact per-run QEMU argument arrays are preserved in `diagnostic-probe/image-comparison/standard-runs.json`; traced runs are retained alongside them. This localizes the original failure to the verifier's image selection, not firmware, disk corruption, bootloader allocation or host runtime.

The installed QEMU was `C:\Program Files\qemu\qemu-system-x86_64.exe`, version `11.1.0 (v11.1.0-12130-ge470268ff4)`, SHA-256 `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd`. SeaBIOS was `rel-1.17.0-0-gb52ca86e094d-prebuilt.qemu.org`; `bios-256k.bin` SHA-256 was `ae6f6aa973aaccc143f57aa960fb035fd9de4daee4ad0cd713322f8c259e7650`, and `vgabios-stdvga.bin` was `e8fc9e55790dbe3cb31f019a3deb57206ba6c54f5e581adb2ab2677a9d391472`. Exact QEMU commands and final image hashes are in `docs/gui/evidence/gui-07r/result.json`.

### GUI-07R verification

| Activity | Result |
| --- | --- |
| GUI host tests, no-default-feature check and Rust formatting | **PASS (earlier correction run)** — 95 GUI tests, no-default-feature check and formatting were recorded at correction source `fa7582653459898ea2190e03349f69253785657c`; they were not rerun during native verification recovery |
| GUI-07R verifier unit tests | **PASS** — 7 tests at final tested source |
| Existing GUI-07 verifier unit tests and shared GUI verifier tests | **PASS (earlier correction run)** — 5 and 8 tests respectively; not rerun during native verification recovery |
| Python syntax compilation and `git diff --check` | **PASS** — focused verifier syntax and whitespace checks at final tested source |
| Native Windows GUI kernel build | **PASS** — pinned nightly-2026-11-08; tested source `76c414963419c5fb12ddbe69c268ca69570775ed`; boot image SHA-256 `8d7adb3dc25dca8b7997a0480418f93480e4be340db7e1ee73140eabd77ded0f`; kernel ELF SHA-256 `5d07e44e5e4b69ed608c8ed50ec82d892df3ac070997661735d2fd0355e36f2b` |
| QEMU scenario A — click timing and keyboard activation | **PASS** — late click did not open; valid mouse double-click opened exactly one document; Enter opened the selected item once more; serial recorded exactly two total opens |
| QEMU scenario B — bidirectional FAT streaming and independent viewers | **PASS** — five source-verified transitions across offsets 0, 4,094, 4,096 and 8,190; backward return to the 4,094-byte first range passed; second viewer opened independently as window `0x103` |
| Kernel crate `cargo test --features gui` host harness | **NOT TESTED** — the no_std kernel binary cannot be built as a std test harness (`panic_impl` conflict; an existing `Vec` use is unavailable in its no_std test module). The focused GUI-07R Python suite and actual QEMU paths were used instead. |

Both final scenarios ran from the same tested source SHA and the same build-produced BIOS image, with the generated FAT16 image provided as data. The exact QEMU arguments, build and fixture provenance, serial/stdout/stderr hashes, scenario assertions and screenshot hashes are in `docs/gui/evidence/gui-07r/result.json`. The interactive guest is terminated by the harness after assertions; its QEMU process exit code `1` is the harness termination status and is not treated as a guest failure or success marker. QEMU stdout and stderr were empty; guest serial assertions and source-derived chunk hashes passed.

The backward-to-first-chunk defect was reproduced at source `a613a06f458791bdaf4633283651429b4b56fae0`: the guest reported `READ_FAILED / OUT_OF_RANGE` because the read helper requested 4,096 bytes even though the target range ended at byte 4,094. The bounded correction caps the read slice to `end_offset - candidate`; final QEMU evidence confirms a 4,094-byte read ending exactly at offset 4,094. Other failed verifier runs exposed and corrected harness-only whole-log marker counting, serial marker ordering, event pacing and built-image selection defects. The failed boundary run is retained under `docs/gui/evidence/gui-07r/failed-attempts/`.

### State size and evidence

Native Rust `size_of` measurements for `Explorer` (4,516 B), `DocumentViewer` (4,464 B) and `InteractiveDesktop` (102,880 B) match the earlier GUI-07 report, for a measured delta of 0 B in those structures. `DocumentReadRequest` is 336 B; the earlier report did not record a directly comparable value. These are host structure sizes, not guest peak-memory or stack measurements.

The correction's commands, focused tests, toolchain provenance, fixture source/manifest, final build results, failed diagnostic attempts, screenshots, raw serial logs and checksums are under `docs/gui/evidence/gui-07r/`. The custom 20,200-byte text specimen contains CRLF at a 4,096-byte boundary, a UTF-8 scalar at another chunk boundary, distinct region tags, and a long line. The final FAT image SHA-256 is `232c4291d86f91b55d6acbee46b5dc105fb442d89438233efd9c628f89217746`; the document SHA-256 is `ac32dd6e27e37a6c0861ffd17f13f0801c96e22f60b67ff45c858687d8906eba`. The FAT image is reproducibly generated outside the tracked source tree; the small source payload is committed as evidence.

During native verification recovery, only the focused GUI-07R verifier tests, required native GUI build, three-image boot diagnostic comparison and two GUI-07R QEMU scenarios were run. The 95 GUI tests and the existing GUI-07/shared verifier tests above are earlier results at the cited correction source, not new results from the recovery. The S-01 matrix, M-01–M-04, Retro R5–R11, full GUI-07 and DISP-01 matrices were deliberately not rerun. GitHub Actions were not run. No architecture decision or approved GUI contract changed. `main` was not modified; no branch was merged. PR #27 remains open for independent review with the initial boot-image mix-up, guest-input synchronization correction, bounded FAT correction and final passing evidence disclosed.
