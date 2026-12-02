# GUI-19 DOS/4GW Handoff Analysis — GUI-19R

**Tested ProtoOS source SHA:** `e01dd22129d714e0ac12e660434f61984660065e`
**Result:** DOS/4GW startup reached a protected-mode state, but the LE application entry was not identified before the host watchdog.

| Handoff question | Finding | Evidence and limit |
|---|---|---|
| Did the original launcher run? | `PSYCHO.BAT` was launched from the verified C: volume. | `psycho-startup-observation.txt`; no installer ran. |
| Was DOS/4GW runtime activity observed? | The screen displayed `DOS/4GW Protected Mode Run-time Version 1.97`. | Direct screen observation. This does not identify the exact external-file EXEC sequence. |
| Was `DOS4GW.EXE` opened or EXECed through DOS? | UNOBSERVED. | QEMU `int,pcall` was empty; the real-mode hook recorded no selected post-handoff INT 21h call. Lack of hook visibility is not proof the call did not occur. |
| Did the CPU enter protected mode? | Yes, a CPU snapshot after the banner has CR0.PE=1. | Direct QEMU HMP register output at the watchdog. The snapshot is not attributed to a specific module. |
| Was the LE entry reached? | UNOBSERVED. | No symbol, breakpoint, or trace established the LE entry point. Do not infer it from the DOS/4GW banner or protected-mode state. |
| Was the title menu reached? | No. | The final screen was black at host-watchdog expiration; no readable game error appeared. |

The fixed entry snapshot at timeout was EIP `0x086BD0F9`, CS `0x0160`, DS/ES/SS `0x0168`, CPL0. The same EIP appeared in earlier snapshots; ESI/EDI changed. CR0 was `0x00000011`, CR3/CR4 were zero. This establishes an observed protected-mode loop/state in the reference guest, not the LE entry or application code ownership.

The seven selector fixups remain unresolved. GUI-17 modeled selector values and GUI-18's self-authored CPL3 specimen do not establish Psycho Pinball's runtime descriptors.

**Recommended next investigation:** a single isolated debugger-controlled observation of the DOS/4GW-to-LE transition, with a breakpoint at the statically identified LE entry and descriptor snapshots. Do not start that milestone here; do not implement DPMI or DOS compatibility based on this partial trace.
