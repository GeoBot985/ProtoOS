# GUI-20 QEMU Evidence

**Tested source:** `40d8ef084181fb72a99a8931b7d5e3b1db7df160`  
**Evidence commit:** to be recorded in the implementation report after this
directory is committed.  
**Environment:** Native Windows, QEMU 11.1.0, TCG single-thread, one vCPU,
256 MiB, `-nic none`, `-snapshot`, no host shares or passthrough.

`summary.json` records the seven GUI-20 scenario outcomes, fixture hashes,
kernel hashes, QEMU commands, exit codes, elapsed run times, and serial-log
hashes. `verification-results.txt` records verifier conclusions. Each
scenario has a self-authored `.fixture.le` and the corresponding generation,
QEMU stdout/stderr, and raw `.serial.log` transcript. `build.stdout.log` and
`build.stderr.log` preserve build output.

`regressions/` contains a source-pinned R11 positive transcript and GUI-18
positive and selector-privilege transcripts. The R8 runner was attempted but
stopped before guest execution because it requires QEMU 8.2.2 and the host has
QEMU 11.1.0; no R8 result is claimed.

`SHA256SUMS.txt` lists SHA-256 hashes for every other regular file in this
directory, including this README. The manifest itself is excluded because it
cannot contain its own stable hash. Verify each listed value against the
committed Git blob, not just a local worktree file.
