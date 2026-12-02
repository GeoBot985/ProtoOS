# GUI-20 — Legacy Privileged Instruction Mediation

**Status:** Bounded experimental implementation; draft review requested  
**Baseline:** `59be25bd501961f522491954e32cd0a60432ee62`  
**Specification-first commit:** `a4838efd26c01015a6b35d9eddd69240bcb75f7b`  
**G0 assessment commit:** `c89b9d304888482fdeb17547d00b2269d6aec0b0`  
**Tested source commit:** `40d8ef084181fb72a99a8931b7d5e3b1db7df160`  
**Evidence commit:** `0d2aaf3423d142d86a00e74b990c6922ab99cf7c` (documentation/evidence only)

## Result

GUI-20 demonstrates bounded, resumable CPL3 `#GP(0)` mediation in the existing
R11 private address space. Accepted instructions update only the saved
application frame and a private virtual-device state; the CPU resumes the same
compatibility-mode application with `iretq`. Rejected instructions retain the
existing R11 terminal cleanup path. This is an experiment, not a DOS, DOS/4GW,
permanent ABI, general instruction emulator, or hardware virtualization
facility.

The implementation is limited to `CLI`, `STI`, `IN AL,imm8`, `IN AL,DX`,
`OUT imm8,AL`, `OUT DX,AL`, and `OUTSB` without prefixes. Input is the fixed
byte `0x5a`; output is a private 32-byte buffer. The per-application mediation
budget is 64 successful operations. No physical port I/O is issued. OUTSB is
accepted only for a flat data selector, clear direction flag, and a complete
source span inside the application's user-readable owned object. State and
register updates are atomic on rejection.

R11 regression review uncovered a feature-wiring defect: `r11.rs` contains
references to the GUI-20 dispatcher and mediator while ordinary R11 feature
builds compile that module without the optional dependency. Commit
`40d8ef084181fb72a99a8931b7d5e3b1db7df160` introduces a separate
`gui20-module` compile feature activated by R11 and keeps actual GUI-20 mode
selection behind the `gui20` feature. The GUI-20 binary hash remained
`b336c28d199f1b20b2911c7b3bba151f166f3503b613989e01540d4de8383ab0` after
this wiring correction.

## Verification

All completed results below identify tested source
`40d8ef084181fb72a99a8931b7d5e3b1db7df160`.

| Command / scenario | Result |
|---|---|
| `cargo +nightly-2026-11-08 -Z bindeps test --manifest-path kernel/legacy-mediator/Cargo.toml` | 6 passed, 0 failed |
| `python kernel/scripts/test_verify_gui20_qemu.py` | 3 passed |
| `python -m py_compile kernel/scripts/verify_gui20_qemu.py kernel/scripts/test_verify_gui20_qemu.py tools/retro/generate_gui20_fixture.py` | Passed |
| `$env:PROTOOS_M01_SOURCE_SHA='40d8ef084181fb72a99a8931b7d5e3b1db7df160'; python kernel/scripts/build.py --mode gui20` (native PowerShell environment) | Passed; release kernel image 2,589,696 bytes; ELF SHA-256 `54ffda77ee24b035a8a264ba767ff61ddb926ea12ffac2f4f846d4146c926585`; 123 compiler warnings, mostly existing unrelated warnings |
| `python kernel/scripts/verify_gui20_qemu.py --source-sha 40d8ef084181fb72a99a8931b7d5e3b1db7df160 --evidence-dir docs/gui/evidence/gui-20` | PASS 7/7; QEMU exit 33 for each bounded case |
| `python kernel/scripts/verify_r11_qemu.py --case positive --source-sha 40d8ef084181fb72a99a8931b7d5e3b1db7df160 --evidence-dir docs/gui/evidence/gui-20/regressions/r11-positive` | PASS 1/1 |
| `python kernel/scripts/verify_gui18_qemu.py --case positive --source-sha 40d8ef084181fb72a99a8931b7d5e3b1db7df160 --evidence-dir docs/gui/evidence/gui-20/regressions/gui18-positive` | PASS 1/1 |
| `python kernel/scripts/verify_gui18_qemu.py --case selector-privilege --source-sha 40d8ef084181fb72a99a8931b7d5e3b1db7df160 --evidence-dir docs/gui/evidence/gui-20/regressions/gui18-selector-privilege` | PASS 1/1 |
| `python kernel/scripts/verify_r8_qemu.py --source-sha 40d8ef084181fb72a99a8931b7d5e3b1db7df160 --evidence-dir docs/gui/evidence/gui-20/regressions/r8` | Not run: runner requires QEMU 8.2.2; available executable is QEMU 11.1.0. It exited before starting a guest. |

The GUI-20 guest used QEMU 11.1.0, `pc-i440fx-8.2`, TCG single-thread,
one vCPU, 256 MiB RAM, `-nic none`, `-snapshot`, no host shares, and no device
passthrough. Each case had a 30-second host watchdog; observed case durations
were about 1.4 seconds. These are test-run timings, not performance claims.

The positive fixture completed seven operations and seven CPL3 resumptions,
returned application result 42, preserved virtual IF semantics, and recorded
output bytes `0x41`, `0x42`, `0x11`. Six negative scenarios—unauthorized port,
supervisor and unmapped OUTSB sources, REP OUTSB, unsupported instruction,
and exhausted budget—were rejected through controlled `#GP(0)` and cleanup.
All seven scenarios reported no mapping/lease leak. The complete serial logs,
fixture binaries, generation/build logs, verifier output, summaries, and
focused regression transcripts are under `docs/gui/evidence/gui-20/`. Its
69-entry manifest matches the committed file set; all 69 SHA-256 values were
recomputed from committed Git blobs with `git show HEAD:path` after evidence
commit `0d2aaf3423d142d86a00e74b990c6922ab99cf7c`.

## Scope and governance

This is feature-local R11/R2 experiment code. It introduces no permanent
exception API, public process/resource API, virtual interrupt controller,
scheduler, general decoder, DOS services, DPMI, commercial executable support,
or kernel architecture decision. No RAM/power efficiency or real-time timer
delivery claim is made. The QEMU main boot path remains functional as part of
the bounded kernel test image; **NOT APPLICABLE — no separate OS integration
boot path is in scope.**

Applicable decisions and contracts: AD-003 (bounded DOS compatibility
experiments), AD-005/AD-009 (prototype portfolio and evidence-driven workflow),
AD-006 (narrow prototype scope), AD-008 (core/auxiliary boundary), AD-010,
AD-011, AD-012 (ownership, isolation, and cleanup constraints), and AD-014/
AD-015 (hardware-enforced isolation and authority). None is expanded by this
experiment. OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open; GUI-20 selects no
permanent ABI, resource representation, memory policy, isolation mechanism,
or auxiliary execution/IPC design.

No commercial binaries were included. The synthetic fixture is self-authored.
No GitHub Actions were run or enabled. PR remains draft pending independent
review. The R8 regression needs a machine with the runner's pinned QEMU 8.2.2
before that result can be added.
