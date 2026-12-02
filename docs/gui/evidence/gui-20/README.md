# GUI-20 QEMU Evidence

**Original tested source:** `40d8ef084181fb72a99a8931b7d5e3b1db7df160`  
**GUI-20R tested source:** `245ab5838f31f17443fc4db39533f85415d5ac6f`  
**Evidence commit:** pending documentation/evidence commit; source is unchanged.  
**Environment:** Native Windows, QEMU 11.1.0, TCG single-thread, one vCPU, 256 MiB configured guest RAM, `-nic none`, `-snapshot`, no host shares or passthrough.

The original `summary.json`, verifier output and per-case serial logs preserve
the initial GUI-20 7-scenario run. `review-hardening/` contains the GUI-20R
rerun, strengthened-validator results, x87/XMM/MXCSR positive-control
evidence, and focused R8 and R2 regressions. These later results are pinned to
GUI-20R tested source `245ab5838f31f17443fc4db39533f85415d5ac6f`.

The R8 default QEMU 8.2.2 version-pinned mode remains unchanged. The GUI-20R
R8 positive and code-write-fault scenarios used the explicitly selected
experimental native-Windows/QEMU 11.1 path. R2 positive and fault-read were
each run for 3 cold boots. M-03 was not rerun because its handler and shared
mechanisms were not changed or reused.

The mediator state is 36 bytes; two FXSAVE buffers total 1,024 bytes. The
synthetic application's before/after FXSAVE snapshots occupy another 1,024
bytes. These are separate measurements. QEMU's 256 MiB guest RAM is a
configuration value; total execution-environment memory was not measured.
The fixture checks x87, XMM0 and MXCSR sentinels by comparing complete aligned
512-byte legacy FXSAVE images. No AVX/YMM/ZMM or other XSAVE-managed state is
enabled.

Actual IF remains disabled in the application frame; CLI/STI change only
virtual IF. Resume EIP values are later application execution witnesses at a
subsequent trap or completion, not direct observations at immediate `iretq`.

`SHA256SUMS.txt` lists every other regular file under this evidence directory,
including this README. The manifest excludes itself. Verify listed values
against committed Git blobs, not just the local worktree.
