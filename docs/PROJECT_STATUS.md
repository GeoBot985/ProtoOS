# ProtoOS — Project Status Index

**Updated:** 2026-11-08 (E-01A completion)  
**Status:** Documentation/architectural discovery only. **No ProtoOS kernel or OS implementation is claimed by this status file.**

## Current development stage

- **Plan:** Approved three-phase iterative strategy; experiment details and build milestones still proposed.
- **Phase 1 (feasibility):** E-01A documented; native Windows and Wine 11.0/Ubuntu WSL2 baselines pass.
- **Phase 2 (bootable skeleton):** Not started.
- **Phase 3 (contracted modules):** Not started.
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

## Reporting convention

This file is a **navigation aid only** and not independent proof. For each future milestone, attach: **commit SHA**, code paths, test command/results, CI artifact/log location, target architecture, and unresolved questions. The owner can request direct code and CI review via `INDEPENDENT_REVIEW.md`.

## E-01A update (2026-11-08)

- Phase 1 feasibility: E-01A source investigation documented; Windows x64 specimen build, PE import inspection, and native execution PASS. See `docs/experiments/E-01A-WINE-DEPENDENCIES.md` and adjacent CSV/source/script.
- Wine-on-Linux baseline: **NOT TESTED**; Wine, WSL, Docker and Podman are unavailable. No Wine port or ProtoOS compatibility is claimed.
- GitHub independent review: private repository `GeoBot985/ProtoOS`, `main`; this status is updated in the E-01A completion commit.

