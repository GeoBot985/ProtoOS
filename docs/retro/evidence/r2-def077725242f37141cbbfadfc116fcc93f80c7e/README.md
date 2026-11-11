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

The local archive above preserves the original implementation evidence. The final implementation including the independent-review correction is commit `147328cd47f352127a55ea7ab4ed71e6d00cabf7`. Its hosted six-mode R2 matrix (three cold boots per mode, including actual rejected-entry state checks) is available as [artifact 13862430177 from run 43032046536](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046536/artifacts/13862430177). The same final source passed the combined S-01 and unchanged M-01–M-04 regression in [artifact 13863229118 from run 43032046601](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046601/artifacts/13863229118). These hosted artifacts are the evidence for final-source behavior; they are distinct from the archived local run data above.
