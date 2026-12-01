# GUI-15 — LE Image Layout and Loading Feasibility

**Outcome:** PASS for the bounded static load-plan subset; real Psycho Pinball image is structurally assessed but remains unsupported for complete loading because fixup records are not decoded or applied.

## Commit pins

- Starting/remote `main` baseline: `b61d18d2a364b940232b097e29bc33baf3f4325b`.
- Specification-first commit: `0b35dc355c419a15ff1aa0ed5de0296546821d3d`.
- Initial implementation commit: `d73895d7b1fc9ece88b9a333f59c8b157bd573d3`.
- **Final tested source SHA:** `a09e873be3ff5a14ead7f7c991b93e8e9267aff1`.
- Evidence/report commits follow the tested source and contain no parser or test implementation changes.

## What changed

Added `tools/le_image_layout.py`, a deterministic JSON load-plan validator layered on `tools/dos_executable_inspector.py`. It reuses the existing MZ/LE recognition and input-size limit. The new module validates LE object ranges, page-map entries, file-page bounds, implicit/explicit zero-fill, preferred-layout entry/stack references, and fixup section/page-offset metadata. It does not allocate guest memory, construct executable mappings, apply relocations, or execute code. LX parsing and the existing inspector output are unchanged.

Added a self-authored, inert two-object specimen plus generator and independent bounds verifier under `tools/fixtures/`. Added 17 focused LE tests.

## GUI-15 gates

| Gate | Result | Evidence |
|---|---|---|
| G0 baseline/spec/branch | PASS | GUI-14 baseline preserved; spec committed first; no contract changes. |
| G1 synthetic LE | PASS | Independent fixture extent checks; one- and two-object cases, sparse address ranges, partial page, explicit and implicit zero-fill, entry and one-past stack. |
| G2 malformed inputs | PASS | Truncation, out-of-range object/page/entry/stack references, overflow and virtual-size limits, overlap and configured input limit. |
| G3 fixup metadata | PASS for metadata only | Fixup section/page table bounds and monotone bounded per-page record ranges are checked; no record semantics or relocation are claimed. |
| G4 real executable | PASS static assessment | `_P_.EXE` hash matched; full object/page/entry/stack and fixup metadata recorded outside execution. |
| G5 existing compatibility | PASS | Existing 13 DOS inspector tests pass; inspector JSON behavior is unchanged. |
| G6 evidence | PASS | Source-pinned reports/JSON, host output and SHA-256 manifest. |
| G7 architecture discipline | PASS | No guest execution, memory mapping, GUI/kernel/DOS16 change or new contract. |

## Host verification at the final tested source SHA

- `py -m unittest discover -s tools -p 'test_le_image_layout.py' -v` — 17 tests, PASS.
- `py -m unittest discover -s tools -p 'test_dos_executable_inspector.py' -v` — 13 tests, PASS.
- `py tools/fixtures/verify_le_specimen.py` — independent fixture bounds PASS; plan status `VALID_SUPPORTED_LAYOUT`.
- `py tools/le_image_layout.py <temp>/_P_.EXE --output <temp>/psycho-pinball-le-load-plan.json` — exit 0; status `VALID_WITH_UNSUPPORTED_FEATURES`.
- `git diff --check` — clean before evidence commit.
- No QEMU run was required or performed. No GitHub Actions workflow was run.

Raw focused-test output is in `docs/gui/evidence/gui-15/host-tests.txt`; complete JSON plans are source-pinned in the same directory.

## Decisions, open questions and limits

The work follows AD-003 (isolation intent), AD-005/AD-009 (bounded evidence-led prototype), AD-006 (selective compatibility), AD-008 (no implied component placement), and AD-011 (claim-specific verification). OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. This experiment selects no permanent executable ABI, process-memory representation, loader placement or service model.

The result is a metadata plan, **not a loadable process**. For `_P_.EXE`, the non-empty fixup record area is range-checked but not decoded; imports, relocation application, object allocation, final protections, rollback, selectors, protected-mode execution, DOS/4GW services, and DOS I/O remain outside the supported subset. See `docs/retro/LE-IMAGE-LAYOUT-FEASIBILITY.md` and `docs/retro/PSYCHO-PINBALL-LE-LAYOUT-REPORT.md`.

RAM/performance: parser input is capped by the existing 64 MiB inspector limit; metadata limits are recorded in `environment.json`. No guest image memory is allocated, and no runtime, RAM, power or performance benchmark was performed. **NOT APPLICABLE — no kernel/boot path is in scope.**
