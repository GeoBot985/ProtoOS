# GUI-20 — Privileged Instruction Mediation Feasibility

**Tested source:** `245ab5838f31f17443fc4db39533f85415d5ac6f`  
**Evidence:** `docs/gui/evidence/gui-20/`  
**Result:** Narrow virtual mediation and resumable CPL3 execution demonstrated, including preservation of tested FXSAVE legacy state.

## Supported specimen semantics

The bounded decoder accepts only these encodings, without prefixes:

| Instruction form | Experimental behavior |
|---|---|
| `CLI`, `STI` | Update the application's virtual IF bit. Actual IF remains disabled in the application frame. |
| `IN AL,imm8`, `IN AL,DX` | Return fixed virtual input byte `0x5a`. |
| `OUT imm8,AL`, `OUT DX,AL` | Append AL to a private virtual output buffer only when the port is authorized. |
| `OUTSB` | Append one byte from an authorized application-owned user-readable span; advance ESI only on success. Flat DS and DF=0 are required. |

The output buffer holds 32 bytes and the successful-operation budget is 64.
No physical IN, OUT, or interrupt-state change occurs. Unsupported encodings,
prefixes, unauthorized ports, invalid source spans, invalid CPU/frame state,
and budget exhaustion use controlled terminal rejection and R11 cleanup.
Rejected operations do not commit partial mediator or register changes.

## Extended state boundary

The R2 exception entry saves a 512-byte FXSAVE64 image before entering Rust
dispatch, restores it before resuming with `iretq`, and restores saved kernel
state on terminal return. The path checks CPUID leaf 1 FXSR/SSE support,
16-byte buffer alignment, CR0.MP/NE with EM/TS clear and CR4.OSFXSR/OSXMMEXCPT
set. OSXSAVE remains disabled.

The tested legacy image covers x87/MMX-aliased registers, XMM0–XMM15 where
supported, and MXCSR. A self-authored specimen seeds x87, XMM0 and MXCSR
sentinels and confirms its complete aligned 512-byte FXSAVE image is unchanged
across mediation. This does not enable or cover AVX/YMM/ZMM or other XSAVE
state, MMX instructions, SIMD operation semantics, or floating-point
exceptions.

## Runtime evidence

Native Windows/QEMU 11.1.0, TCG single-thread, `pc-i440fx-8.2`, 1 vCPU,
256 MiB configured guest RAM, networking disabled, snapshot disk changes, no
shared folders or passthrough. The GUI-20 verifier passed all 7 scenarios.
The positive fixture executed seven forms, returned application result 42,
preserved virtual IF behavior and emitted `41 42 11` hex. Six negative cases
produced the expected controlled rejection and cleanup evidence. The updated
transcript validator includes corrupted-transcript negative tests.

Focused regressions at the same source passed: R8 positive and code-write
fault using its explicit native-Windows/QEMU 11.1 experimental path; R2
positive and fault-read, each across 3 cold boots. The R8 runner's default
QEMU 8.2.2 pin and behavioral assertions remain unchanged. M-03 was not run
because its handler and shared mechanism were not modified or reused.

The application uses a CPU frame with IF disabled. Its `CLI` and `STI` only
change virtual IF. Resume EIP log entries are later application execution
witnesses observed at a subsequent trap/completion, not direct observations
at the immediate return instruction.

The mediator state is 36 bytes. The two runtime extended-state buffers total
1,024 bytes; the specimen's before/after snapshots use another 1,024 bytes of
fixture data. Configured guest RAM is 256 MiB, but total execution-environment
memory usage was not measured. Test durations are not performance evidence.

## Feasibility conclusion and limits

This establishes that the existing R11 private-address-space path can resume
a narrowly validated CPL3 frame after a supported `#GP(0)` operation while
preserving the tested FXSAVE legacy state and retaining terminal cleanup for
unsupported cases. It does not show that Psycho Pinball or DOS/4GW uses these
operations, that a real application can run, or that timer interrupts are
delivered while the application runs.

No general decoder, DOS ABI, DPMI, DOS service handling, virtual devices,
physical port access, AVX state, interrupt delivery, or commercial executable
support is claimed. Those decisions remain open under OQ-3, OQ-4, OQ-6,
OQ-23 and OQ-30. Evidence is source-pinned to
`245ab5838f31f17443fc4db39533f85415d5ac6f`; subsequent evidence/documentation
commits do not alter the tested source.
