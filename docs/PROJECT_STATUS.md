# ProtoOS — Current Project Status

Updated: 2026-12-08. Implementation baseline: [5955f77](https://github.com/GeoBot985/ProtoOS/commit/5955f77a6a70bc50616eaec98ee6ed30760241ae). This is a navigation and status record, not a new acceptance run.

## Current implementation

| Area | Status and evidence |
| --- | --- |
| Boot, memory and native execution | Integrated bounded x86-64 QEMU foundations: [M-01](milestones/M-01-KERNEL-FOUNDATION.md), [M-02](milestones/M-02-MEMORY-LIFECYCLE.md), [M-03](milestones/M-03-EXECUTION-LIFECYCLE.md), [M-04](milestones/M-04-NATIVE-APPLICATION.md). |
| FAT | Read-only [S-01](experiments/S-01-FAT-READONLY.md); normal desktop opened TEST.TXT on supplied FAT16 fixture. |
| Normal GUI | Builds and runs without test-only features; menu, focus, Calculator, Text Editor and Explorer smoke-tested. |
| Protected DOS/DPMI | [GUI-22](gui/GUI-22-IMPLEMENTATION-REPORT.md) integrated; historical two-context runtime acceptance. Latest protected builds passed, runtime not rerun. |
| Compatibility | Bounded DOS interpreter, DOS services, executable-format and legacy execution experiments. No general compatibility claim. |
| Physical hardware | Not verified. Raspberry Pi 5 and physical x86 remain future targets. |

Latest tested implementation revision: `06466015f13796e41cd3f38cc8dbc5a8e2e4ba4a`. [CLEAN-02](CLEAN-02.md) records 103 default, 118 DOS Hello and 122 DOS console GUI test executions, four successful build configurations and normal desktop interaction. These are not 343 distinct tests.

## Remediation and outstanding work

| Item | Status |
| --- | --- |
| REM-01 | Integrated PR #43; F-01, F-02 and F-04 accepted within tested scope. F-03 remains open. |
| REM-02 / REM-02R | Integrated PR #44; D-02 accepted within bounded scope. Normal GUI-22 builds exclude test features. Distinct-image concurrency not tested; current loader uses one image plan. |
| REM-03 | Suspended; B-01 and D-01 outstanding. |
| REM-04 | Outstanding; CPU-state correctness and F-03 verification. |
| REM-05 | Outstanding; application execution boundaries and consideration of distinct-image loading, subject to owner approval. |
| REM-06 | Outstanding; input queue correctness. |
| GUI-23 | Suspended. |
| Writable storage and general application ABI | Not established; new architectural scope requires owner approval. |

See [REM-01](audit/remediation/REM-01-RESULTS.md), [REM-02](audit/remediation/REM-02-RESULTS.md) and the [historical audit documents](https://github.com/GeoBot985/ProtoOS/tree/dabb98860c95756be9d3568d16113249affec69c/docs/audit).

## Repository and workflow

The owner approved direct development on main with small tested commits. One local branch, one remote branch and one checkout were reported after consolidation. Foundational milestones, GUI-08, GUI-22, REM-01 and REM-02 are integrated. Earlier GUI-03–07 branch-specific work is archived; not all historical implementations have been established as integrated or compatible. Do not infer present functionality solely from those reports.

CLEAN-01 reorganised the repository, separated Python tooling and tests from OS components, and archived historical evidence. CLEAN-02 separated GUI painting, DOS views and storage adapter code, clarified naming and corrected feature gates. CLEAN-03 was local housekeeping with no source changes: owner reported 461 tracked files, 26.4 MiB checkout excluding Git metadata, no ignored/untracked files, 38.9 GiB recovered on the local drive and successful Git integrity verification.

See [CLEAN-01](CLEAN-01.md), [CLEAN-02](CLEAN-02.md) and [development journey](DEVELOPMENT_JOURNEY.md).

## Historical records

Earlier milestone details, original branch names, source revisions and test references are preserved in the [previous status index](https://github.com/GeoBot985/ProtoOS/blob/5955f77a6a70bc50616eaec98ee6ed30760241ae/docs/PROJECT_STATUS.md). Those entries describe their historical state, not live branches or current acceptance. Archive recovery is documented in CLEAN-01. No architecture decision is superseded by this status refresh.
