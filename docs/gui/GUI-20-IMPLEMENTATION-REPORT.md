# GUI-20 — Legacy Privileged Instruction Mediation

**Status:** Bounded experimental implementation; draft review requested  
**Baseline:** `59be25bd501961f522491954e32cd0a60432ee62`  
**Specification-first commit:** `a4838efd26c01015a6b35d9eddd69240bcb75f7b`  
**Original implementation source:** `40d8ef084181fb72a99a8931b7d5e3b1db7df160`  
**GUI-20R tested source:** `245ab5838f31f17443fc4db39533f85415d5ac6f`  
**GUI-20R source commits:** `585471bd0c2c8b12453718cb259878cfc3d5eece`, `0bca968fbca0b0a4cb651802ef8f4c5afbe78e0f`, `245ab5838f31f17443fc4db39533f85415d5ac6f`  
**Evidence commit:** `512f1efc32455f1d6ff5630669f812f9d44e8da5` (documentation/evidence only; GUI-20R source remains `245ab5838f31f17443fc4db39533f85415d5ac6f`)

## Result

GUI-20 demonstrates bounded, resumable CPL3 `#GP(0)` mediation in the existing
R11 private address space. Accepted instructions update only the saved
application frame and private virtual-device state; rejected instructions
retain the R11 terminal cleanup path. This is an experiment, not DOS,
DOS/4GW, a permanent ABI, a general instruction emulator, or hardware
virtualization.

The decoder accepts only unprefixed `CLI`, `STI`, `IN AL,imm8`, `IN AL,DX`,
`OUT imm8,AL`, `OUT DX,AL`, and `OUTSB`. Input is the fixed byte `0x5a`;
output is a private 32-byte buffer; the successful-operation budget is 64.
No physical port I/O is issued. OUTSB requires a flat data selector, clear
direction flag, and a complete source span inside the application's
user-readable owned object. State and register updates are atomic on rejection.

GUI-20R preserves the supported x87/SSE extended state across the resumable
exception path. The R2 entry assembly saves the application FXSAVE image before
Rust dispatch and restores it immediately before `iretq`; terminal returns
restore the saved kernel image before R11 cleanup continues. `prepare_extended_state`
checks CPUID leaf 1 FXSR and SSE, requires 16-byte-aligned 512-byte buffers,
configures and reads back CR0.MP/NE with EM/TS clear, and CR4.OSFXSR/OSXMMEXCPT
set. CR4.OSXSAVE remains clear. This covers the FXSAVE legacy region: x87/MMX
aliased register bank, XMM0–XMM15 where available, and MXCSR. It does not
enable or preserve AVX/YMM, AVX-512/ZMM, or other XSAVE-managed state.

The self-authored positive specimen seeds x87, XMM0 and MXCSR sentinels,
captures aligned 512-byte FXSAVE images before and after mediation, and
compares the complete images. The tested configuration passed this check and
reported the state-preservation marker. The fixture does not test MMX
instructions, SIMD instructions beyond the sentinel setup, or floating-point
exception behavior.

## Verification

All GUI-20R source and focused QEMU results below are pinned to tested source
`245ab5838f31f17443fc4db39533f85415d5ac6f`. Documentation/evidence commits
follow that source and do not change it.

After evidence commit `512f1efc32455f1d6ff5630669f812f9d44e8da5`, all 152
manifest entries were recomputed against the staged Git blobs and the manifest
path set matched the complete staged evidence file set. The report update is
a separate documentation commit after that evidence commit.

| Command / scenario | Result |
|---|---|
| `python -m py_compile kernel/scripts/verify_gui20_qemu.py kernel/scripts/test_verify_gui20_qemu.py tools/retro/generate_gui20_fixture.py` | Passed |
| `python kernel/scripts/test_verify_gui20_qemu.py` | 12 passed, 0 failed; includes intentionally corrupted transcripts |
| `cargo +nightly-2026-11-08 -Z bindeps test --manifest-path kernel/legacy-mediator/Cargo.toml` | 6 passed, 0 failed |
| `python kernel/scripts/verify_gui20_qemu.py --source-sha 245ab5838f31f17443fc4db39533f85415d5ac6f --evidence-dir docs/gui/evidence/gui-20/review-hardening/gui20` | PASS 7/7 on native Windows/QEMU 11.1; bounded guest exits as expected |
| R8 native Windows/QEMU 11.1: `r8-positive`, `r8-fault-code-write` | Both passed; original runner assertions retained |
| R2 positive regression | PASS, 3 cold boots |
| R2 `r2-fault-read` regression | PASS, 3 cold boots; expected debug exit 33 |

R8's default QEMU 8.2.2 version-pinned mode is unchanged. The focused R8
regressions used its explicitly selected experimental native-Windows path
with QEMU 11.1. R2 was rerun because its shared compatibility exception
dispatcher changed. The M-03 regression was not rerun: the modified save/restore
path is confined to the R2 feature-gated dispatcher and does not modify M-03's
handler or shared M-03 mechanism.

The QEMU runs used `pc-i440fx-8.2`, TCG single-thread, one vCPU, 256 MiB guest
RAM, networking disabled, snapshot disk changes, no host shares and no device
passthrough. Guest RAM is a configuration value, not measured environment
usage. The 36-byte mediator state is distinct from the two 512-byte extended
state buffers (1,024 bytes total). The synthetic application's before/after
snapshots occupy another 1,024 bytes in its fixture data. Total execution
environment memory was not measured. Run times are test timings, not
performance claims.

The validator checks the exact seven-operation sequence and encodings,
decoded lengths and EIP advances, fault vector/error provenance, opcode-to-
operation mapping, stable application CR3/CPL, EAX/ESI semantics, virtual IF,
budget accounting, and continuation/terminal evidence. Resume EIP records are
later application execution witnesses at a subsequent trap or completion;
they are not direct observations at the immediate `iretq` return address.
The verifier's negative tests corrupt transcripts to confirm rejection.

The original QEMU 8.2.2 pin is retained where required. The R8 native path is
labelled experimental and does not replace the default pinned mode.

## Explicit limits and unsupported semantics

- Encodings and prefixes outside the seven listed privileged instruction
  forms are unsupported by the mediator and rejected. Ordinary non-privileged
  application instructions execute natively.
- No MMX instruction, AVX/YMM/ZMM, XSAVE-managed state, floating-point
  exception, timer delivery, physical interrupt enablement, or interrupt
  virtualization is implemented or claimed. The FXSAVE image includes the
  legacy x87/MMX-aliased register storage, but this is not MMX instruction
  support.
- Actual IF remains disabled in the application's CPU frame. CLI/STI only
  transition the virtual IF bit.
- DOS services, DPMI, DOS/4GW execution and commercial executable support are
  out of scope.
- The 36-byte mediator-state figure is not total execution-environment memory;
  total memory was not measured.

## Scope and governance

This remains feature-local R11/R2 experiment code. It adds no permanent
exception API, public process/resource API, virtual interrupt controller,
scheduler, general decoder, DOS services, DPMI, commercial executable
support, or kernel architecture decision.

Applicable decisions and contracts: AD-003, AD-005, AD-006, AD-008, AD-009,
AD-010, AD-011, AD-012, AD-014 and AD-015. The prototype remains bounded,
isolated and evidence-driven; it creates no permanent ABI or core/auxiliary
boundary change. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open.

No commercial binaries were included. The fixture is self-authored. No GitHub
Actions were run or enabled. PR #40 remains draft for independent review.
The main QEMU boot path is **NOT APPLICABLE — no kernel/boot path is in scope**
for this hosted prototype milestone.
