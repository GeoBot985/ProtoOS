# R2 source-attributed evidence

All implementation runs in this archive were built from source commit `def077725242f37141cbbfadfc116fcc93f80c7e`, based on requested goal commit `d5da0e803432d1892558d724d39e84ebb1c8ef31`. Each mode's structured JSON records the exact command, QEMU configuration, exit code, marker validation, source SHA and fixture/artifact hashes. Empty QEMU stdout/stderr files are retained where those streams were empty.

- `r2/`: six R2 modes, 18 cold-boot serial logs, per-run structured JSON, build logs, validator controls and tool versions.
- `g0-baseline/`: unmodified G0 M-01 build and three-boot baseline.
- `regressions/m01-m03/`: final-source M-01/M-02 evidence, M-03 nine-boot evidence and validator tests.
- `regressions/m04/`: final-source M-04 build, 12 application boots, six rollback injections, host tests and resource results.
- `regressions/s01/`: S-01 G0 plus fixture manifest and 21-case, 63-boot FAT/QEMU evidence with raw logs.
- `regressions/ci-workflow-validation/`: pinned actionlint 1.7.12 output showing the R2 workflow's original invalid job-level `runner.temp` context and the clean result after moving path setup into a job step.
- `regressions/implementation-failure/`: captured exit-1 M-01 link failure from the first implementation commit, reproduced on that exact commit and fixed in the tested source.

The archive excludes build images, Linux package payloads, compiler caches and credentials. Those remain outside the tracked repository. Reproduction commands and interpretation are in `docs/retro/R2-COMPAT32-EXECUTION-REPORT.md`.
