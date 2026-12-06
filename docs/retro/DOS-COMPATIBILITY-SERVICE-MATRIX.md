# DOS Compatibility Service Matrix

This matrix records the bounded protected-mode DOS service work accepted or tested in isolated GUI milestones. It is evidence navigation, not a permanent ProtoOS ABI or a promise of general DOS/DPMI compatibility.

| Interface | Implemented subset | Scope / evidence | Status |
|---|---|---|---|
| GUI-21R `INT 21h` | DOS version, bounded console output, file open/read/close and task termination | GUI-21 implementation report and seven-case Windows/QEMU acceptance | Previously accepted prerequisite |
| GUI-22 `INT 31h` discovery | `0400h` bounded 0.9/32-bit profile, `0003h` selector increment, predictable unsupported-call errors | Final direct GUI-22 exact-source suite and implementation report; version/PIC-field restriction documented | PASS within bounded profile; overall GUI-22 scope accepted |
| GUI-22 LDT | `0000h`, `0001h`, `0006h`, `0007h`, `0008h`; hardware LDT and allocation-bounded data descriptors | Two mapped-page WHPX case proves in-range access and CPL3 #GP beyond the limit while page two remains mapped; final direct specimen matrix passes | PASS within bounded profile |
| GUI-22 linear memory | `0501h`, `0502h`; zeroed, task-owned native frame leases and CPL3 mappings | Combined DOS/DPMI case, released/stale access negatives, stale-handle and slot-reuse checks, cleanup counters | PASS within bounded profile |

GUI-22L-H desktop lifecycle and the comprehensive regression matrix passed at exact implementation source `97b87e902cf41bb68ebfb6a37583fd84b5173380`; see `docs/gui/GUI-22-IMPLEMENTATION-REPORT.md` and the source-attributed evidence directories `docs/gui/evidence/gui-22/acceptance/gui22l-h-final/` and `docs/gui/evidence/gui-22/regressions/gui22l-h-97b87e9/`. The status applies only to this bounded GUI-22/QEMU implementation and does not close any general architecture open question.

GUI-22 does not implement DOS/4GW startup, general DPMI, resizing, callbacks, real-mode simulation, arbitrary access rights or physical mappings. GUI-22L confirms all nine function codes in the approved table are required and corrects GUI-22R's count typo. See `docs/gui/GUI-22-SPECIFICATION.md` and `docs/gui/GUI-22-IMPLEMENTATION-REPORT.md` for the implemented subset and remaining gates. The DPMI version result is deliberately limited and does not advertise full DPMI conformance.
