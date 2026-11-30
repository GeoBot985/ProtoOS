# Captured corrected regression

Reproduced after the final local matrix from implementation commit `0a0751c1f57edeeb1cdcbb396a39ef8c9c5bfdf7` in a detached, external Linux worktree. Command: `python3 kernel/scripts/build.py --mode baseline` with the pinned nightly and `PROTOOS_M01_SOURCE_SHA` set to that full SHA. Result: exit 1; the linker rejected unconditionally included R2 assembly because it referenced R2-only symbols (`R2_RESTORED_RFLAGS`, `R2_SAVED_DS`, `R2_SAVED_ES`, and `R2_SAVED_SS`) absent from the baseline feature build.

This failure was corrected in `def077725242f37141cbbfadfc116fcc93f80c7e` by gating the R2 assembly behind the R2 feature. On that final implementation source, the unchanged M-01/M-02 validation and M-03/M-04/S-01 regressions pass; see sibling evidence directories. This is intentionally retained failure evidence, not a failure of the final source.
