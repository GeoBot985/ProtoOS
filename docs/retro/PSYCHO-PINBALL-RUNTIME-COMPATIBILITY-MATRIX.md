# Psycho Pinball Runtime Compatibility Matrix — GUI-13R

**Implementation source SHA:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` (unchanged; no ProtoOS source changed)
**Evidence state:** bounded FreeDOS 1.4/QEMU/WHPX startup reached the title menu; DOS/BIOS/file-open tracing remains unavailable.
**Specimen SHA-256:** `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c` (provenance unverified)

`NOT_OBSERVED` means instrumentation/execution produced no observation. It does not prove that a capability is unused. QEMU observations apply only to the recorded setup and are not DOSBox-X debugger traces.

| Capability / layer | Observed requirement | Evidence | Confidence / phase | ProtoOS support | Gap severity | Dependency | Candidate solution | Priority |
|---|---|---|---|---|---|---|---|---|
| Launcher / DOS shell | `psycho.bat` sets `BLASTER=A220 I5 D1`, starts `_P_.EXE`; title menu reached | Static batch and bounded QEMU startup | CONFIRMED_STATIC + OBSERVED_RUNTIME / title menu | GUI-11 supports bounded COM fixtures; no general MZ/LE launcher | High | DOS batch/env, MZ load | Trace launcher/extender behavior in pinned isolated reference | P0 evidence |
| DOS stub | MZ header: 96 bytes, 6 relocations, CS:IP `0000:030E`, SS:SP `02A5:0800`, min allocation 135 paragraphs | GUI-12R inspector JSON | CONFIRMED_STATIC / before LE | Static inspection only; GUI-11 does not generally load MZ | High | MZ loader and DOS services | Observe bounded stub behavior; no implementation selected | P0 |
| LE image and CPU declaration | LE at `0x2a50`; CPU type 2 (386); 88 pages, 2 objects, 4096-byte pages | GUI-12R structural inspection | CONFIRMED_STATIC / image metadata | No LE execution | High | LE loader, memory/protection model | Determine runtime transition using instrumented reference | P0 |
| DOS4GW relationship | Companion executable packaged; `_P_.EXE` contains DOS/4G string; launcher does not name companion; menu reached | Static signatures, package inventory and QEMU screenshot; no loader trace | PROBABLE association; external load UNKNOWN / startup | No DOS/4GW or DPMI runtime | High | Extender loader and provider | Targeted file-open/loader observation in isolated DOSBox-X | P0 |
| DPMI, XMS, EMS, protected-mode transition | Startup succeeds to title menu in FreeDOS/QEMU; actual calls/provider/entry transition unknown | Bounded QEMU screen observation; no service trace | Startup OBSERVED; internals UNKNOWN | No game extender environment | High | DOS extender and protected-mode services | Capture selected startup services in isolated DOSBox-X | P0 |
| DOS API | Startup reaches title menu; individual calls not captured | Visible QEMU output; no API instrumentation | UNKNOWN / call-level | Selected COM services only | High | DOS API surface | Instrument only unresolved startup calls | P1 |
| BIOS API | Startup reaches title menu; BIOS interrupts not captured | Visible QEMU output; no API instrumentation | UNKNOWN / call-level | Limited prototype-specific services | High | BIOS compatibility | Instrument only unresolved startup calls | P1 |
| Resource files | Package contains graphics, titles, FMV, sound and other data; exact runtime opens unknown | Complete GUI-12R inventory; guest staging; no file-open trace | Package CONFIRMED_STATIC; runtime dependency UNKNOWN | No general game file dependency model | Medium-high | DOS filesystem/path semantics | Capture paths/opens for bounded startup only | P1 |
| Writes and persistence | Config/high-score data packaged; actual writes unknown | Archive inventory; no gameplay | UNKNOWN / not observed | No general writable DOS game filesystem | Medium | DOS file APIs and paths | Inspect deltas only after separate bounded probe | P2 |
| Graphics mode/registers | Splash and title-menu pixels observed; mode and register operations unknown | Captured guest screenshots; no VGA trace | Display output OBSERVED; mode/registers UNKNOWN | GUI-11 has fixed Mode 13h path only | High | BIOS video/VGA operations | Trace startup mode only if phase-two boundary is established | P1 |
| Keyboard/input | No game input route tested | Menu screenshot; launch command came from guest keyboard | UNKNOWN / menu/game | Prototype-specific key routing only | Medium-high | Keyboard services and key state | Probe one menu input only after instrumentation boundary exists | P2 |
| Timing/PIT/retrace | No timer or busy-wait behavior observed | No timing trace; only approximate startup duration | UNKNOWN / gameplay | Cooperative slices/ticks exist for separate prototype | Medium-high | Timer/PIT/retrace semantics | Targeted observation only after a stable scene | P2 |
| Audio / optional devices | Setup offers No Sound, speaker, Sound Blaster and GUS options; runtime requirement unknown | Static config and batch data; QEMU run did not test audio | Options CONFIRMED_STATIC; requirement UNKNOWN | No sound device emulation | Unresolved | Audio APIs, DMA/IRQ/device behavior | Defer audio probe until separately justified | P3 |
| Isolation | Game launched in QEMU/WHPX guest with no network, host shares, or passthrough; QEMU `-sandbox` unavailable | QEMU launch record and WHPX setup | Configuration OBSERVED; containment not penetration-tested | Prototype is not a game sandbox | Critical | Disposable guest and host timeout | Preserve VM boundary; equivalent guest boundary required for DOSBox-X | Before further tracing |

## Layer-separated conclusion

- **DOS stub:** structural MZ facts only; actual DOS calls remain unobserved. The game reached the title menu in this FreeDOS/QEMU/WHPX setup.
- **Extender:** DOS/4G association is probable; external-versus-embedded relationship, DPMI calls, and transition remain unresolved despite successful startup.
- **LE game image:** 386 CPU metadata is static format evidence, not observed instruction or hardware usage.
- **Resources and graphics:** data groups exist and visible pixels were produced; individual resource reads and VGA mode/register behavior were not captured.
- **Input, timing, audio, gameplay and writes:** remain unknown because the experiment stopped at the title menu.

The GUI-12R execution comparison remains unchanged: extended interpretation, isolated native guest execution, and hybrid execution are unselected pending detailed runtime evidence and owner architecture decisions. This QEMU run is not a DOSBox-X trace and does not prove ProtoOS compatibility.

## GUI-19 instrumentation update

GUI-19's DOS-only FreeDOS 1.4/QEMU TCG probe reached `D:\>` and saved `docs/gui/evidence/gui-19/qemu-tcg-dos-only.trace`. The trace records 1,892 hardware INT 08 events and zero software INT events. The game was not launched because DOS-formatted guest staging was not ready within the bounded setup attempts. Consequently, this trace adds **no** game/DOS4GW requirement evidence and does not upgrade any previously unresolved service, selector, memory, resource, or graphics claim. See `docs/retro/GUI-19-RUNTIME-DEPENDENCY-MATRIX.md` for the GUI-19 claim-by-claim status.
