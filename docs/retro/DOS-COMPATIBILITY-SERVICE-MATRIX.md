# DOS Compatibility Service Matrix

This matrix records the bounded protected-mode DOS service work accepted or tested in isolated GUI milestones. It is evidence navigation, not a permanent ProtoOS ABI or a promise of general DOS/DPMI compatibility.

| Interface | Implemented subset | Scope / evidence | Status |
|---|---|---|---|
| GUI-21R `INT 21h` | DOS version, bounded console output, file open/read/close and task termination | GUI-21 implementation report and seven-case Windows/QEMU acceptance | Previously accepted prerequisite |
| GUI-22 `INT 31h` discovery | `0400h` bounded 0.9/32-bit profile, `0003h` selector increment, predictable unsupported-call errors | GUI-22R exact-source build and Windows/QEMU evidence; version/PIC-field restriction documented | Implemented in isolated branch; overall milestone partial |
| GUI-22 LDT | `0000h`, `0001h`, `0006h`, `0007h`, `0008h`; hardware LDT and allocation-bounded data descriptors | Two mapped-page WHPX case proves in-range access and CPL3 #GP beyond the limit while page two remains mapped | Implemented in isolated branch |
| GUI-22 linear memory | `0501h`, `0502h`; zeroed, task-owned native frame leases and CPL3 mappings | Combined DOS/DPMI case, released/stale access negatives, stale-handle and slot-reuse checks, cleanup counters | Implemented in isolated branch |

GUI-22 does not implement DOS/4GW startup, general DPMI, resizing, callbacks, real-mode simulation, arbitrary access rights, physical mappings, or GUI-window launch. The approved service table lists nine function codes while GUI-22R R08 requests a count of eight; this conflict is preserved in the implementation report. See `docs/gui/GUI-22-SPECIFICATION.md` and `docs/gui/GUI-22-IMPLEMENTATION-REPORT.md` for the implemented subset and remaining gates. The DPMI version result is deliberately limited and does not advertise full DPMI conformance.
