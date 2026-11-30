# GUI-12R — Implementation Report

**Static reconnaissance: PASS for stated scope; game runtime: BLOCKED pending provenance assessment.**
**Branch:** `codex/gui-12-psycho-recon`
**PR:** #32, draft
**Approved baseline:** `4506186016405a700d0995216e2a7ab70cff88f7`
**Specification-first commit:** `be80b32ad3da946baceca28563ade9e15e4b18ab`
**Tested implementation source SHA:** `d33812b7c5ddc346c6ec9393360af072bad3a7f0`
**Evidence commit:** subsequent documentation/evidence commit; no source changes after the tested source SHA.

## What changed

Corrected MZ extended-header handling: the inspector reads the pointer candidate at `0x3c` only when the declared MZ header includes the full 64-byte layout, and only recognizes a chained format when a known signature is present at a bounded actual-file offset. It accepts a structurally pointed LE image located just beyond the MZ-declared DOS stub, as found in `_P_.EXE`; it treats ordinary MZ reserved-field values as ambiguous instead of rejecting the DOS image. It no longer labels an ordinary MZ load image as a DOS stub. Added the CLI/API `--max-input-size` limit (default 64 MiB; positive value configurable).

Statically inventoried the existing local ZIP (6,376,670 bytes; ZIP; SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`), listing all 120 entries after path/decompression checks. Extracted only text/config/help files and four executable candidates to a temporary location outside Git. The likely launch executable `_P_.EXE` is MZ + LE, with 386 CPU metadata and a DOS/4G string. `psycho.bat` directly invokes it after setting `BLASTER=A220 I5 D1`. A sibling `dos4gw.exe` is present, but the exact external extender relationship remains unresolved. No installer/game binary was executed, no game bytes were committed, and provenance remains unverified.

Updated the [reconnaissance](../retro/PSYCHO-PINBALL-RECONNAISSANCE.md), [compatibility matrix](../retro/PSYCHO-PINBALL-COMPATIBILITY-MATRIX.md), [feasibility roadmap](../retro/GUI-12-FEASIBILITY-ROADMAP.md), and structured evidence under `docs/gui/evidence/gui-12/`.

## Decision and open-question status

This work respects AD-003 (isolation), AD-005/AD-009 (bounded evidence-led prototype), AD-006 (selective compatibility), AD-008 (core/auxiliary boundary), and AD-011 (claim-specific evidence). AD-002 is unchanged; no GUI code changed. There is no new loader, DPMI, process, ABI, DOS filesystem, VGA, sound, or kernel implementation and no permanent architecture choice.

OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. Runtime work remains unperformed because the ZIP's source/release provenance is not established. No new architectural approval is required for the static inventory; an execution-architecture implementation is outside this task.

## Acceptance gates

| Gate | Result | Evidence |
|---|---|---|
| G0 — Baseline/design | PASS | Approved main baseline retained; spec-first commit retained; branch/worktree isolated. |
| G1 — Inspector | PASS | 13 focused tests cover ordinary short/full MZ, ignored reserved-field pointers, malformed/truncated chains, LE/LX extents, LE/LX page-map sizes, extender-string heuristics and API/CLI size limits. |
| G2 — Software inventory | PASS for static inventory | ZIP identity/hash, all 120 entries and four executable hashes/formats recorded. Provenance remains unverified; that is a separate limitation. |
| G3 — Reference runtime | BLOCKED | No installer/game execution or DOSBox-X run; provenance not established. |
| G4 — Compatibility analysis | PARTIAL | Launcher, format, 386 declaration, sound setup choices and packaged resources confirmed; runtime APIs, VGA, input, timing, DPMI and file access remain unknown. |
| G5 — Architecture comparison | PASS (analysis only) | Interpreter/native/hybrid candidates compared, none selected. |
| G6 — Roadmap | PASS for bounded static result | Provenance gate, DOSBox-X candidate configuration, and bounded follow-up observations documented. |
| G7 — Evidence/regression | PASS for static scope | JSON inventory, executable inspections, launcher graph, source-pinned test log and manifest. GUI-11 code untouched; no GUI/QEMU regression run. |

## Commands and results

Commands ran on native Windows. The host Python version and source SHA are recorded in `docs/gui/evidence/gui-12/environment.json`.

| Command | Result |
|---|---|
| `python -m unittest discover -s tools -p 'test_dos_executable_inspector.py' -v` | PASS — 13 tests |
| `python -m py_compile tools/dos_executable_inspector.py tools/test_dos_executable_inspector.py` | PASS |
| `python tools/dos_executable_inspector.py <external extracted candidate> --max-input-size 134217728` | PASS — `_p_.exe`, `dos4gw.exe`, `install.exe`, `PSYCHOTR.EXE`; JSON retained. No candidate executed. |
| Archive inventory/decompression/path validation script | PASS — 120/120 entries; 11,937,247 aggregate declared bytes; zero unsafe members; only selected text/executable analysis files extracted outside Git. |
| GUI-11 host tests / native QEMU | Not run — no GUI code changed; no game runtime is in scope until provenance is assessed. |
| GitHub Actions | Not run; repository Actions remain disabled. |

## Evidence, resources and limits

The ZIP expanded to about 11.4 MiB within the strict extraction limits; selected inspection inputs were well below the inspector's configurable 128 MiB per-entry limit. No RAM high-water, power, latency, frame-rate or game-performance measurement was made. The extracted temporary files remain outside the repository under a GUI-12R temporary directory. Evidence JSON contains only archive metadata, paths, hashes, parser fields and derived launcher facts; no commercial payload is committed.

`main` was not modified. The original unrelated untracked workspace artifact was not touched. All 11 GitHub Actions workflows remain disabled and no run was triggered. **NOT APPLICABLE — no kernel/boot path is in scope.** GUI-11's QEMU baseline was not rerun.
