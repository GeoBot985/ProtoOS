# ProtoOS — Project Status Index

**Updated:** 2026-11-08 (P-01 DOS Host experiment completion)
**Status:** Documentation/architectural discovery only. **No ProtoOS kernel or OS implementation is claimed by this status file.**

## Current development stage

- **Plan:** AD-009 Prototype Portfolio approved. Independent hosted prototypes precede kernel design; individual new experiments and kernel milestones require separate authorisation.
- **Phase 1 (feasibility):** E-01A documented; native Windows and Wine 11.0/Ubuntu WSL2 baselines pass.
- **Evidence synthesis / architecture selection:** Not started; no kernel design approved.
- **OS construction / continuous integration:** Not authorised or started.
- **Independent review:** Private GitHub repository active; pushed main commits available to connected reviewer.

## Evidence index

| Claim | Evidence | Status |
|---|---|---|
| Founding philosophy captured | `docs/FOUNDING_CHARTER.md` | Documented |
| Decisions and open questions recorded | `docs/ARCHITECTURE_DECISIONS.md`; `docs/OPEN_QUESTIONS.md` | Documented |
| Development method captured | `docs/DEVELOPMENT_PLAN.md` | Documented |
| QEMU boot | None | **NOT TESTED / NOT IMPLEMENTED** |
| Raspberry Pi 5 boot | None | **NOT TESTED / NOT IMPLEMENTED** |
| Wine port to ProtoOS | None | **NOT TESTED / NOT IMPLEMENTED** (Wine-on-Ubuntu baseline passes; no ProtoOS port) |
| Linux driver adaptation | None | **NOT TESTED / NOT IMPLEMENTED** |
| P-01 DOS Host hosted specimen | `docs/experiments/P-01-DOS-HOST.md`; `prototypes/dos-host/` | **PASS — isolated emulator experiment, not a ProtoOS OS capability** |

## Reporting convention

This file is a **navigation aid only** and not independent proof. For each future milestone, attach: **commit SHA**, code paths, test command/results, CI artifact/log location, target architecture, and unresolved questions. The owner can request direct code and CI review via `INDEPENDENT_REVIEW.md`.

## E-01A update (2026-11-08)

- Phase 1 feasibility: E-01A source investigation documented; Windows x64 specimen build, PE import inspection, and native execution PASS. See `docs/experiments/E-01A-WINE-DEPENDENCIES.md` and adjacent CSV/source/script.
- Wine-on-Linux baseline: **PASS** (Ubuntu 24.04.5 under local WSL2, Wine 11.0, three runs); see `docs/LOCAL_WSL_WINE.md` and `docs/experiments/E-01A/wine-11.0-run-2026-11-08/`. No Wine port or ProtoOS compatibility is claimed.
- GitHub independent review: private repository `GeoBot985/ProtoOS`, `main`; this status is updated in the E-01A completion commit.

