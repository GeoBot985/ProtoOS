# ProtoOS — Current Project Status

Updated: 2026-12-11. **Portfolio checkpoint published:** [v0.1.0 Educational Preview](https://github.com/GeoBot985/ProtoOS/releases/tag/v0.1.0), tag source `1647673864e417178c396d4d47be8feed914db96`. Accepted normal GUI runtime implementation: `cfd564deea57a5550470d54d85225a5599e9be75`. This is a navigation and status record; detailed commands and artifact hashes are in the linked acceptance reports.

## Current implementation

| Area | Status and evidence |
| --- | --- |
| Boot, memory and native execution | Integrated bounded x86-64 QEMU foundations: [M-01](milestones/M-01-KERNEL-FOUNDATION.md), [M-02](milestones/M-02-MEMORY-LIFECYCLE.md), [M-03](milestones/M-03-EXECUTION-LIFECYCLE.md), [M-04](milestones/M-04-NATIVE-APPLICATION.md). |
| FAT | Read-only [S-01](experiments/S-01-FAT-READONLY.md); normal desktop opened TEST.TXT on supplied FAT16 fixture. |
| Normal GUI | Runs without test-only features at 1280×720; typography, menu, focus, Calculator, Text Editor, Notes and multiple-window behavior passed native QEMU acceptance. Higher requested modes remain capped by BIOS Stage 2. |
| Display polish | [POLISH-04](audit/remediation/PROTOOS-POLISH-04-RESULTS.md) improves desktop text sizing and layout, records comparable repaint/idle evidence, and verifies 1280×720. Exact-source GUI-07 FAT Explorer/Viewer navigation, document scrolling, and final screenshots pass; higher requested modes remain capped by BIOS Stage 2. |
| Protected DOS/DPMI | [GUI-22](gui/GUI-22-IMPLEMENTATION-REPORT.md) integrated; [POLISH-03](audit/remediation/PROTOOS-POLISH-03-RESULTS.md) restored and independently verified bounded two-context execution, cleanup/reuse, CPU-state witnesses, input responsiveness and timer quiescence on QEMU. |
| Compatibility | Bounded DOS interpreter, DOS services, executable-format and legacy execution experiments. No general compatibility claim. |
| Physical hardware | Not verified. Raspberry Pi 5 and physical x86 remain future targets. |

Latest exact-source desktop integration revision: `61b9760ae5e14d0ae716ad0475d3107ab0d5f5e1` (GUI-07 on the same runtime sources as `1485b262fbc343450eece64bc8b4138b21ae5b26`). POLISH-04 records 112 GUI library tests, 131 DOS-console-feature GUI library tests, 176 kernel tests, native GUI/GUI-07/GUI-10/GUI-11 QEMU acceptance, GUI22 lifecycle regression and the explicit higher-resolution limit. Earlier protected-execution implementation remains at `ef08b3197ec621be492f850e6f146b62ec6f29d8`; [CLEAN-02](CLEAN-02.md) records its historical test and build counts.

## v0.1.0 portfolio publication checkpoint

**State: COMPLETE — Educational Preview published; active development suspended at this checkpoint.** No further feature or architecture development is authorized by this release.

- Public release: [ProtoOS v0.1.0 — Educational Preview](https://github.com/GeoBot985/ProtoOS/releases/tag/v0.1.0). The annotated tag resolves to `1647673864e417178c396d4d47be8feed914db96`; accepted normal desktop runtime implementation is `cfd564deea57a5550470d54d85225a5599e9be75`.
- [Download ZIP](https://github.com/GeoBot985/ProtoOS/releases/download/v0.1.0/ProtoOS-v0.1.0-QEMU-Demo.zip) · [SHA-256 sidecar](https://github.com/GeoBot985/ProtoOS/releases/download/v0.1.0/ProtoOS-v0.1.0-QEMU-Demo.zip.sha256). ZIP SHA-256: `efe4459d4e84bad63b27b8e38e1b5cf433024a4d07985d7e8eaf40028afaafe2`; guest image SHA-256: `3cba162b9e936219a40285c9c218b65e3edf72d16e84dce37a617c73623945fc`.
- The downloaded ZIP/sidecar matched, extracted image checksum matched, all 69 indexed third-party license texts were present, and the downloaded package launcher reached the desktop in QEMU. It uses the tested 256 MiB configuration, snapshot disk and disabled networking; 256 MiB is not a measured minimum.
- Native QEMU and hosted M-01–M-04 acceptance and exact run IDs are in the [publication results ledger](release/PUBLISH-01-RESULTS.md). The documentation-integrity job is explicitly not OS build/boot evidence. The [license audit](release/DEPENDENCY-LICENSE-AUDIT.md) records owner-approved MIT for ProtoOS-authored code and preservation of third-party terms and notices.
- GUI22 remains documented experimental research with no downloadable package. The release makes no claims of physical hardware, ARM64, higher native resolutions, writable storage, networking, general application isolation, full CPU-state verification, or general DOS/Windows compatibility.
- The public README contains seven genuine QEMU screenshots. The repository description and topics are set. The 1280×640 social-preview asset is ready at `assets/protoos-social-preview.png`; GitHub’s upload control did not expose local-file selection, so its manual setup path is recorded in the [publication results ledger](release/PUBLISH-01-RESULTS.md).
- [LinkedIn-ready material](release/LINKEDIN-DRAFT.md) is prepared with the release link and screenshot captions; no post was published.

This publication closes the authorized checkpoint. The development plan records possible future work without creating an outstanding commitment.

## Remediation and outstanding work

| Item | Status |
| --- | --- |
| REM-01 | Integrated PR #43; F-01, F-02 and F-04 accepted within tested scope. F-03 remains open. |
| REM-02 / REM-02R | Integrated PR #44; D-02 accepted within bounded scope. Normal GUI-22 builds exclude test features. Distinct-image concurrency not tested; current loader uses one image plan. |
| REM-03 | B-01 and D-01 **PASS** within bounded GUI22 profiles; contained fault/budget cleanup and relaunch verified. |
| REM-04 | **PASS** for tested GPR, x87/SSE, fresh/reused-context and timer/cooperative switch paths; broader REM-01 F-03 state coverage remains open. |
| REM-05 | Existing two-context address-space and fault-containment boundaries **PASS**; C-03/D-03 remain **DEFERRED — owner approval or architectural expansion required**. |
| REM-06 | E-01 **PASS** for the documented single serialized IRQ producer model; wraparound, sustained activity, overflow accounting, and desktop input responsiveness verified. |
| GUI-23 | Suspended. |
| Writable storage and general application ABI | Not established; new architectural scope requires owner approval. |

See [REM-01](audit/remediation/REM-01-RESULTS.md), [REM-02](audit/remediation/REM-02-RESULTS.md), [POLISH-03 results](audit/remediation/PROTOOS-POLISH-03-RESULTS.md), [POLISH-03 evidence](evidence/PROTOOS-POLISH-03/README.md), [POLISH-04 results](audit/remediation/PROTOOS-POLISH-04-RESULTS.md), [POLISH-04 screenshots and measurements](evidence/PROTOOS-POLISH-04/README.md), and the [historical audit documents](https://github.com/GeoBot985/ProtoOS/tree/dabb98860c95756be9d3568d16113249affec69c/docs/audit).

## Repository and workflow

The owner approved direct development on main with small tested commits. One local branch, one remote branch and one checkout were reported after consolidation. Foundational milestones, GUI-08, GUI-22, REM-01 and REM-02 are integrated. Earlier GUI-03–07 branch-specific work is archived; not all historical implementations have been established as integrated or compatible. Do not infer present functionality solely from those reports.

CLEAN-01 reorganised the repository, separated Python tooling and tests from OS components, and archived historical evidence. CLEAN-02 separated GUI painting, DOS views and storage adapter code, clarified naming and corrected feature gates. CLEAN-03 was local housekeeping with no source changes: owner reported 461 tracked files, 26.4 MiB checkout excluding Git metadata, no ignored/untracked files, 38.9 GiB recovered on the local drive and successful Git integrity verification.

See [CLEAN-01](CLEAN-01.md), [CLEAN-02](CLEAN-02.md) and [development journey](DEVELOPMENT_JOURNEY.md).

## Historical records

Earlier milestone details, original branch names, source revisions and test references are preserved in the [previous status index](https://github.com/GeoBot985/ProtoOS/blob/5955f77a6a70bc50616eaec98ee6ed30760241ae/docs/PROJECT_STATUS.md). Those entries describe their historical state, not live branches or current acceptance. Archive recovery is documented in CLEAN-01. No architecture decision is superseded by this status refresh.
