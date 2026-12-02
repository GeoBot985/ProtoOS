# DOS Compatibility Service Matrix

This matrix records the bounded protected-mode DOS service work accepted or tested in isolated GUI milestones. It is evidence navigation, not a permanent ProtoOS ABI or a promise of general DOS/DPMI compatibility.

| Interface | Implemented subset | Scope / evidence | Status |
|---|---|---|---|
| GUI-21R `INT 21h` | DOS version, bounded console output, file open/read/close and task termination | GUI-21 implementation report and seven-case Windows/QEMU acceptance | Previously accepted prerequisite |
| GUI-22 `INT 31h` discovery | `0400h` bounded 1.0 profile, `0003h` selector increment, predictable unsupported-call errors | GUI-22 implementation report and three positive/fault QEMU cases | Implemented in isolated branch; overall milestone partial |
| GUI-22 LDT | `0000h`, `0001h`, `0006h`, `0007h`, `0008h`; hardware LDT and allocation-bounded data descriptors | GUI-22 QEMU fixture executes real segment-relative CPL3 memory accesses; exhaustive bounds and limit fault remain partly unverified | Implemented in isolated branch |
| GUI-22 linear memory | `0501h`, `0502h`; zeroed, task-owned native frame leases and CPL3 mappings | GUI-22 combined DOS/DPMI specimen, exhaustion/invalid/stale-handle tests, and kernel cleanup counters | Implemented in isolated branch |

GUI-22 does not implement DOS/4GW startup, general DPMI, resizing, callbacks, real-mode simulation, arbitrary access rights, physical mappings, or GUI-window launch. See `docs/gui/GUI-22-SPECIFICATION.md` for acceptance requirements and `docs/gui/GUI-22-IMPLEMENTATION-REPORT.md` for tested outcomes and remaining gaps. The DPMI version result is deliberately limited and does not advertise full DPMI conformance.
