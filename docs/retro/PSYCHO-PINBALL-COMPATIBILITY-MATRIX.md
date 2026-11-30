# GUI-12 — Psycho Pinball Compatibility Matrix

**Source SHA:** `dcfa951ff4b5a92d40b2436fdfe77cb5ae107fa9`  
**Game specimen:** not identified; all game-specific requirements remain unknown.

“Unknown” is intentional when no executable or trace supports a claim. Complexity describes a possible future ProtoOS effort and is not an implementation commitment. Priority values are provisional dependency buckets only.

| Capability | Game requirement | Evidence | Confidence | ProtoOS status | Candidate approach | Dependency | Complexity | Risk | Priority |
|---|---|---|---|---|---|---|---|---|---|
| DOS launch format | Unknown: COM, MZ, or wrapper | No verified game file | Unknown | COM subset only in GUI-11 | Identify exact launcher and binary; add a loader experiment only after evidence | Artifact identity | Low to high | Wrong entry point | P0 (provisional) |
| MZ header / relocations | Unknown | No executable bytes | Unknown | Static inspector parses MZ; runtime loader is absent from GUI lab | Design a bounded load plan after format confirmation | MZ artifact; memory ownership | Medium | Malformed input, relocation semantics | P0 (provisional) |
| LE/LX chained image | Unknown | No file/e_lfanew evidence | Unknown | Inspector validates limited header/table extents; no execution | Confirm chain and extender ownership; separate loader research | MZ inspection | High | LE/LX != DOS/4GW proof | P0 (if found) |
| Extender / DPMI | Unknown | No binary/dependency trace; raw extender strings are non-conclusive | Unknown | No general protected-mode DOS environment in GUI-11 | Identify extender first; separate service/transition experiments | Executable/dependency inventory | High | Large scope; isolation | P0/P1 (if required) |
| 386 instructions / CPU mode | Unknown | Public compatibility entry is not CPU trace | Unknown | DOS16 interpreter is a bounded 16-bit subset; kernel has separate x86-64 work | Determine actual instruction/mode requirements from static/runtime evidence | Binary identity, reference trace | High | Confusing interpreter with CPU execution | P0/P1 |
| DOS memory services | Unknown | No API trace | Unknown | Limited DOS calls for six COM specimens | Capture calls and arguments, then prioritize actual startup needs | Reference runtime | Medium-high | Hidden/indirect use | P0/P1 |
| BIOS services | Unknown | No interrupt trace | Unknown | Not evidenced as a general BIOS service environment for this application class | Instrument selected BIOS calls in reference runtime | Reference runtime | Medium | Trace incompleteness | P1 |
| Resource file loading | Unknown | No directory/config inspection | Unknown | No general DOS file system service set in GUI interpreter | Record open/read/seek/close and paths; model required read-only set | Provenance, file-I/O trace | Medium-high | Working directory and path assumptions | P1 |
| VGA mode selection | Unknown: Mode 13h or other | Community DOSBox support report only; no mode trace | Unknown | GUI-10/11 fixed Mode 13h frame path | Capture INT 10h and VGA register/memory behavior before extending | Reference runtime | Medium-high | Mode/register breadth | P1 |
| VGA DAC/palette | Unknown | No palette writes observed | Unknown | Fixed palette in existing demo path | Add only observed DAC behavior in a bounded prototype | VGA trace | Medium | Visual mismatch | P1/P2 |
| Planar/banked graphics | Unknown | No memory/register trace | Unknown | Existing Mode 13h aperture only | Inspect access modes, planes, banks and frame timing | VGA trace | High | Extending hardware surface prematurely | P1/P2 |
| Keyboard input | Unknown: BIOS/DOS/direct | No input trace | Unknown | Focused keyboard routing for existing DOS console/lab | Capture calls, scan-code expectations, make/break and simultaneous keys | Reference scenario | Medium | Responsiveness and key loss | P2 |
| PIT/timer/retrace timing | Unknown | No timer or retrace trace | Unknown | Cooperative DOS ticks at 10 Hz in GUI; not evidence of game suitability | Measure waits/polling/interrupt cadence in bounded game scene | Runtime instrumentation | Medium-high | Timing-sensitive simulation | P2 |
| Audio | Unknown: PC speaker/AdLib/SB/GUS | No hardware/service trace | Unknown | No sound emulation in GUI DOS lab | Verify sound-disabled startup, then identify essential device behavior | Reference runtime | High | DMA/IRQ and latency scope | P3 (provisional) |
| Saves/config writes | Unknown | No file inventory or I/O trace | Unknown | No general DOS writable filesystem | Identify paths, mutation behavior and safe persistence contract separately | File-I/O trace | Medium-high | Data loss/security boundary | P2/P3 |
| Coexistence / isolation | Unknown runtime model | No guest execution in ProtoOS | Existing DOS interpreter is trusted in-process experiment | No game process isolation claim | Require authorized isolation design before any untrusted execution | Architecture review, separate authorization | High | Memory safety and host integrity | P0 prerequisite |

## Candidate execution approaches

| Candidate | Evidence-backed fit today | Main advantages | Main risks | Current disposition |
|---|---|---|---|---|
| A — Extend DOS16 interpretation | It runs the current small COM catalog; no evidence it covers the game's likely code | Reuses diagnostic/session machinery and stays bounded | Full instruction and protected-mode semantics may become extensive; poor fit if extender requires broad CPU behavior | Keep as a candidate for narrow 16-bit startup-only needs, if evidence supports |
| B — Isolated native guest execution | ProtoOS has x86-64 kernel/CPL3 experiments, but no DOS guest contract or DOS extender environment | Native CPU instruction throughput; traps can virtualize selected interfaces | Segmentation, privilege, address-space, I/O, fault recovery and extender interaction remain unresolved | Requires a dedicated design and approval; no conclusion yet |
| C — Hybrid compatibility environment | Existing bounded DOS services and VGA presentation could inform selected shims; no game trace yet | Potentially combines native guest CPU with selective DOS/BIOS/video/audio services | Service boundary, timing, direct hardware access and fallback behavior can multiply scope | Most adaptable hypothesis, not a chosen architecture |

The GUI-12 evidence does not justify ranking these approaches as the permanent design. OQ-3 and other architecture questions remain open.
