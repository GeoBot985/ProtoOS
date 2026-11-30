# GUI-13 — Execution Architecture Options

**Analysis source SHA:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` (no implementation changes)
**Evidence limit:** GUI-12R static file facts only; GUI-13 reference execution was blocked before launch.

No option is approved or selected here. Current runtime data cannot establish DOS/4GW loading, DPMI use, direct hardware access, or the actual DOS/BIOS service set.

| Option | Potential fit | Main requirements and risks | Current assessment |
|---|---|---|---|
| A — Extended 16-bit interpretation | Could model a bounded DOS stub and selected real-mode services. Existing GUI-11 COM interpreter is a separate narrow prototype. | The LE image declares 386 CPU metadata; instruction width, protected-mode transition, extender calls, and LE loader needs are unknown. A COM interpreter does not imply it can host this executable. | No evidence supports extending the current interpreter for this target. Keep it as a candidate only for a specifically bounded stub question. |
| B — Isolated native 386-compatible guest execution | Could execute suitable guest instructions while trapping privileged operations. | Needs a specified guest execution boundary, memory isolation, CPU mode/segmentation semantics, I/O privilege/traps, DOS/BIOS service virtualization, fault recovery, and confinement. x86-64 long-mode behavior cannot be assumed equivalent to native 386 protected mode. | No guest execution service contract or isolation design selected; substantial evidence and owner-approved architecture required. |
| C — Hybrid execution | Could use an interpreter for initialization and another mechanism for protected-mode code. | Requires well-defined transitions, shared guest memory/register state, DOS/BIOS service routing, exception ownership, and a security boundary. A bespoke hybrid risks expanding interfaces without evidence. | Not justified until a trace shows a concrete boundary and service set. |

## Evidence that would discriminate

One bounded startup trace in a compliant DOSBox-X guest should establish whether the companion DOS4GW file is opened/executed, the first relevant DOS/BIOS calls, and whether the LE entry is reached. If that succeeds, a single focused observation can identify the next concrete gap (video, input, timing, audio, or persistence). Do not run a broad benchmark or implement missing services as part of GUI-13.

## Current recommendation for the next experiment

First provide a disposable VM/Sandbox with networking disabled, no shared writable host directories, DOSBox-X installed and identifiable, and only a disposable staged copy of the specimen. The current host cannot satisfy this requirement. No runtime experiment, architecture change, or implementation follows until that environment exists.
