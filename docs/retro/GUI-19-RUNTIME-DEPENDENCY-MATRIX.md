# GUI-19 Runtime Dependency Matrix — GUI-19R

**Status:** Partial runtime reconnaissance; no implementation decision.
**Tested ProtoOS source SHA:** `e01dd22129d714e0ac12e660434f61984660065e`
**Specimen archive:** `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c` (provenance unverified)

| Layer / question | GUI-19R observation | Confidence and limit | ProtoOS comparison / next evidence |
|---|---|---|---|
| DOS media and file access | FreeDOS read the generated FAT16 volume as C:; VOL/DIR succeeded. | OBSERVED_RUNTIME; archive and file hashes independently verified before QEMU. | Confirms guest staging only. No ProtoOS filesystem change. |
| DOS service instrumentation | Guest hook detected the three known control calls. QEMU `int,pcall` emitted an empty trace. | OBSERVED_RUNTIME for control; hook covers real-mode INT21 only. | Do not use zero game-hook counts to claim no DOS calls. Need protected-mode-aware service observation. |
| DOS/4GW runtime | Version 1.97 banner appeared after original PSYCHO.BAT launch. | OBSERVED_RUNTIME; external open/EXEC sequence not captured. | Does not establish a DOS/4GW execution contract in ProtoOS. |
| Protected mode | CR0.PE=1, CR0.PG=0; selectors CS=0160, DS/ES/SS=0168 at watchdog. | OBSERVED_RUNTIME after banner, CPL0. Not tied to LE entry. | ProtoOS GUI-18 already proves isolated CPL3 LE execution under x86-64 compatibility mode, but that does not imply DOS/4GW semantics. |
| GDT/LDT and selector fixups | GDT/LDT registers captured; descriptor contents and seven selector assignments unresolved. | Partial direct CPU-state observation only. | GUI-17 modeled assignments are not runtime evidence. Next experiment should break at actual LE entry. |
| DPMI / INT31 / INT2F | No calls identified during game startup. | UNOBSERVED; selected real-mode hook does not cover protected-mode DPMI. | Do not infer absence or provider. Need an isolated PM-aware tracer if work continues. |
| BIOS/video/keyboard/time | No calls identified. Final screen black; no title menu. | UNOBSERVED by selected hook; QEMU trace empty. | No VGA/input implementation is authorized by this evidence. |
| Resource opens / memory allocations | No game caller service calls captured after ARMALL. | UNOBSERVED, not absent. | Add only after a successful LE-entry/runtime trace. |
| Startup endpoint | DOS/4GW banner then black final framebuffer at the 120-second watchdog. | OBSERVED_RUNTIME. No readable error or title menu. | First material blocker is unresolved startup progress after extender banner. |

Existing ProtoOS capabilities remain distinct: LE layout validation, GUI-17 experimental relocation, GUI-18 genuine CPL3 execution, page protection, controlled fault capture, and cleanup do not provide DOS/4GW, DOS, or DPMI behavior. No DPMI host, DOS subsystem, BIOS emulation, or permanent compatibility architecture is selected.

**Next recommended investigation:** isolated debugger-controlled observation of DOS/4GW handoff and LE entry, with a named entry breakpoint; do not begin implementation until runtime requirements are established and the owner authorizes the next milestone.
