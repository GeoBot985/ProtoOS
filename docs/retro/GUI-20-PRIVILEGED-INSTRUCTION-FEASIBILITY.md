# GUI-20 — Privileged Instruction Mediation Feasibility

**Tested source:** `40d8ef084181fb72a99a8931b7d5e3b1db7df160`  
**Evidence:** `docs/gui/evidence/gui-20/`  
**Result:** Narrow virtual mediation and resumable CPL3 execution demonstrated.

## Supported specimen semantics

The bounded decoder accepts only the encodings below, without prefixes:

| Instruction form | Experimental behavior |
|---|---|
| `CLI`, `STI` | Update the application's virtual IF bit only. Actual IF remains controlled by the saved CPU frame and is not enabled by the application. |
| `IN AL,imm8`, `IN AL,DX` | Return fixed virtual input byte `0x5a`. |
| `OUT imm8,AL`, `OUT DX,AL` | Append AL to a private virtual output buffer only when the port is authorized. |
| `OUTSB` | Append one byte from an authorized application-owned user-readable span; advance ESI only on success. Flat DS and DF=0 are required. |

The output buffer holds 32 bytes and the successful-operation budget is 64.
No physical IN, OUT, or interrupt-state change occurs. Unsupported encodings,
prefixes, unauthorized ports, invalid source spans, invalid CPU/frame state,
and budget exhaustion are terminally rejected through the R11 cleanup path.
The decoder and mediator validate a complete operation before committing its
state or register effects.

## Runtime evidence

Native Windows/QEMU 11.1.0, TCG single-thread, `pc-i440fx-8.2`, 1 vCPU,
256 MiB, networking disabled, snapshot disk changes, no shared folders or
passthrough. Source-pinned verifier result: 7/7 cases passed with expected
debug-exit code 33. The positive self-authored specimen executed all seven
forms and resumed CPL3 after each; result EAX was 42, virtual IF was 1, and
virtual output was `41 42 11` hex. The six negative cases each produced the
expected controlled rejection and cleanup markers.

This establishes only the behavior of the synthetic specimen and bounded
mediator. It does not show that Psycho Pinball or DOS/4GW uses these operations,
that any real application can run, that timer interrupts are delivered while
the application runs, or that DOS compatibility is present. The exact results
and unfiltered serial logs are in `summary.json`, `verification-results.txt`,
and the per-case `*.serial.log` files in the evidence directory.

## Feasibility conclusion

The existing R11 private-address-space path can safely resume a narrowly
validated CPL3 frame after a supported `#GP(0)` operation, while retaining
terminal cleanup for unsupported cases. This is enough to support further
owner-directed feasibility work, but not to justify expanding the instruction
set or adopting a general emulator, DOS ABI, DPMI, or permanent compatibility
architecture. Those decisions remain open under OQ-3, OQ-4, OQ-6, OQ-23, and
OQ-30.
