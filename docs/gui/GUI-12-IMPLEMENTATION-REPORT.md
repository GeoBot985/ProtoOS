# GUI-12 — Implementation Report

**Verdict:** PARTIAL — static inspection tooling and bounded public research are complete; Psycho Pinball-specific static inventory and runtime validation are blocked pending provenance confirmation.  
**Branch:** `codex/gui-12-psycho-recon`  
**Approved baseline:** `4506186016405a700d0995216e2a7ab70cff88f7`  
**Specification-first commit:** `be80b32ad3da946baceca28563ade9e15e4b18ab`  
**Tested implementation source SHA:** `dcfa951ff4b5a92d40b2436fdfe77cb5ae107fa9`  
**Evidence commits:** documentation and derived evidence follow the tested source snapshot; source hash above is unchanged by the evidence commit(s).

## What changed

Added `tools/dos_executable_inspector.py`, a host-only, read-only inspector for raw `.COM` candidates, DOS MZ headers and structurally chained NE/PE/LE/LX headers. It reports MZ file/header and load-image extents, relocations, initial registers, memory allocation fields, overlays and trailing data; validates bounded LE/LX fixed-header and table extents; records extender string matches only as signatures. It never executes input. Seven tests use synthetic fixtures and do not represent Psycho Pinball.

Added the reconnaissance report, compatibility matrix, feasibility roadmap, and synthetic inspector output. No game bytes or archive metadata were read or committed. A matching-named archive has unconfirmed provenance; it remains unopened and unhashed. As a result, the dependency graph and all game-specific format/runtime requirements remain unknown. The external DOSBox compatibility page is identified as a community report, not primary evidence about the owner's copy.

## Decisions and open questions

This work follows AD-005/AD-009's bounded evidence-first prototype process, AD-006's selective compatibility scope, AD-008's core/auxiliary boundary, AD-011's claim-specific evidence policy, and the existing isolation principles in AD-003. These decisions were respected: no loader, protected-mode DOS process, ABI, device contract or kernel mechanism was added or selected. AD-002 is relevant only insofar as the report compares with the existing shared GUI; no GUI changes were made.

Relevant open questions including OQ-3 (native execution/loading contract), OQ-4 (resource authority mechanics), OQ-6 (address-space details), OQ-23 (memory/driver implementation details) and OQ-30 (auxiliary placement/communication mechanics) remain open. GUI-12 does not resolve them. No new owner approval is required for this static tool or evidence analysis. A later implementation experiment or reference execution of the commercial binary requires separate scope/approval as stated in the roadmap.

## Acceptance gates

| Gate | Result | Evidence |
|---|---|---|
| G0 — Baseline and design | PASS | Branch/worktree is based on approved GUI-11 integration SHA; spec-first commit `be80b32…`; architecture files unchanged. |
| G1 — Static inspector | PASS (tool capability) | Seven focused tests; MZ/relocation checks; pointed LE/LX structures; LE 4-byte vs LX 8-byte map bounds; COM/extender heuristics; controlled malformed-file rejection. Synthetic inspection only. |
| G2 — Software inventory | PARTIAL / BLOCKED on provenance | Candidate archive has not been opened, hashed or inventoried. No game-specific binaries/dependencies are claimed. |
| G3 — Reference runtime | BLOCKED | No provenance-verified package; no DOSBox run or game execution. |
| G4 — Compatibility analysis | PARTIAL | ProtoOS present capabilities are compared with unknown game requirements; matrix marks unsupported observations as unknown. |
| G5 — Architecture comparison | PASS (comparison only) | Interpreter, isolated native guest, and hybrid candidates are compared without selecting a permanent design. |
| G6 — Roadmap | PARTIAL | Three bounded candidate experiments and dependency order are documented; implementation is not authorized. |
| G7 — Documentation/regression | PARTIAL | Reports, environment record, synthetic JSON and manifest are source-pinned. Focused host tests pass; GUI-11 was not changed, so GUI/QEMU regression was not indicated. Actions were not run. |

## Commands and results

Native Windows host, Python version recorded in `docs/gui/evidence/gui-12/environment.json`.

| Command | Result |
|---|---|
| `python -m unittest discover -s tools -p 'test_dos_executable_inspector.py' -v` | PASS — 7 tests |
| `python -m py_compile tools/dos_executable_inspector.py tools/test_dos_executable_inspector.py` | PASS |
| GUI-11 GUI host tests / native QEMU | Not run; no GUI/DOS execution code changed, and no game-specific runtime specimen was approved/available. |
| GitHub Actions | Not run |

## Resource, test and evidence limits

The inspector reads the explicitly supplied file into host memory; it does not claim a whole-disk scanner, sandbox, disassembler, loader or execution environment. Test inputs are small synthetic byte arrays. No ProtoOS RAM high-water, latency, power, frame-rate or game performance measurement was made. No copyrighted file was added. Evidence files under `docs/gui/evidence/gui-12/` include an explicitly synthetic MZ JSON record and Python environment information; they must not be mistaken for game evidence.

**NOT APPLICABLE — no kernel/boot path is in scope.** The GUI-11 QEMU boot path was not rerun because this milestone changed only host analysis tooling and documentation.
