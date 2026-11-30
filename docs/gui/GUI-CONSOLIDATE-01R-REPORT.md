# GUI-CONSOLIDATE-01R — Correction and Verification Report

**Source branch:** `codex/gui-07-file-explorer`

**Tested implementation source:** `33552fba87633949dd2f04c38fac734a3fe2b0fa`

**Staging branch:** `codex/gui-consolidate-01`
**Scope:** GUI-07 review corrections only; no architecture or `main` changes.

## Corrections and review findings

- Explorer and document rendering now use the compositor-provided client rectangle directly. This removes a second content inset while keeping hit testing based on window bounds. Focused tests cover first and subsequent row selection, toolbar alignment, client-area text placement, and Blue and Classic themes.
- Child `FsAction::Navigate` requests reset pagination to page zero. Tests cover a later-page parent, multi-page child, small child, and navigation back to the parent.
- File chunk handling rejects zero-byte progress while bytes remain, avoiding a retry loop. A focused regression verifies a UTF-8 scalar split at the normal chunk boundary. The existing filesystem reader rejects an incomplete scalar at physical EOF; the native scenario confirms the controlled `UNSUPPORTED_NAME_ENCODING` viewer error.
- `runtime.rs` formatting is clean under the pinned nightly. The filesystem comment was clarified; no filesystem behavior or FAT enumeration semantics changed.
- The two verifier marker-offset defects were harness-only. They were corrected without changing guest acceptance conditions. The first failed attempt's raw guest log is retained. A second attempt directory is retained; its captured `serial.log` is empty (0 bytes), so it is not represented as a useful raw transcript.

## Verification

All checks below ran locally on native Windows. GitHub Actions were not run.

| Activity | Command / evidence | Result |
|---|---|---|
| GUI library tests | `cargo test --manifest-path gui/Cargo.toml --locked --lib` | **PASS** — 99 passed, 0 failed. |
| GUI no-default compile | `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | **PASS**. |
| GUI verifier tests | `python -m unittest discover -s kernel/scripts -p 'test_verify_gui*.py' -v` | **PASS** — 20 tests. |
| GUI-07 verifier tests | `python -m unittest discover -s kernel/scripts -p 'test_verify_gui07*.py' -v` | **PASS** — 12 tests. |
| Python syntax | `python -m py_compile kernel/scripts/generate_gui07_fixture.py kernel/scripts/verify_gui_consolidate_01r.py` | **PASS**. |
| GUI formatting | `cargo +nightly-2026-11-08 fmt --manifest-path gui/Cargo.toml -- --check` | **PASS**. |
| Focused filesystem formatting | `rustup run nightly-2026-11-08 rustfmt --check --edition 2024 kernel/core/src/arch/x86_64/s01_fs.rs` | **PASS**. |
| Corrective patch whitespace | `git diff --check` | **PASS** for the corrective changes. |
| Native QEMU scenario | `python kernel/scripts/verify_gui_consolidate_01r.py` (the script builds before launch; exact QEMU invocation is recorded in `evidence/gui-consolidate-01r/result.json`) | **PASS** — all seven guest assertions passed. |

The QEMU run used QEMU `11.1.0 (v11.1.0-12130-ge470268ff4)`, machine `pc-i440fx-8.2`, TCG single-thread, `qemu64`, one CPU and 256 MiB RAM. The script ran the newly built BIOS image with a separate FAT16 guest-data fixture. The BIOS image SHA-256 was `065eb505dd5bfdc5f7ef5ac7876acadc7427782210f32d19bfe196a3a7dd437e`; the kernel ELF SHA-256 was `8eaaba70844828c6c60a5078f761ea63e7a968b2bb3fba1a0aade14e0dde5292`; the 8 MiB FAT16 fixture SHA-256 was `ff3600cc288327fd81b7e50863fac36159fdfed9f0108691cd7cbc0658003b3e`.

Guest checks passed for later-page row-zero selection and child navigation; child page-zero selection; child pagination forward/back; parent page reset; a three-entry child; and physical-EOF UTF-8 rejection with a controlled viewer error. The interactive QEMU process exited `1` because the verifier terminates the guest after its assertions; this is harness termination, not a guest shutdown result. QEMU stdout and stderr were empty. Raw serial, screenshots, command/version, hashes and structured results are in `docs/gui/evidence/gui-consolidate-01r/`; `SHA256SUMS.txt` covers the evidence files.

## Architecture and limits

The changes stay within GUI-07's approved implementation scope and do not change architectural contracts or decisions. AD-002's shared compositor coordinate contract and AD-020's read-only FAT direction remain respected. No GUI-08 work or full S-01, M-01–M-04, Retro or DISP-01 regression matrix was run. RAM, power and performance measurements were not in scope. The tested guest booted successfully through the current BIOS/QEMU path; this is one focused native scenario, not a broad boot-regression claim.

## Review and staging disposition

The corrected source is pushed to the existing GUI-07 branch. The associated PR #27 review threads are resolved only after source and test evidence support closure. The staging branch `codex/gui-consolidate-01` is refreshed additively from this branch; implementation files are checked against the corrected GUI-07 tree, while the staging-only premerge report is allowed as an extra file. `main` remains unchanged. This report records readiness for the owner's pre-merge approval gate; it does not authorize merging.
