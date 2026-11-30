# Psycho Pinball Runtime Compatibility Matrix — GUI-13

**Implementation source SHA:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` (unchanged; no GUI-13 code)
**Evidence state:** static GUI-12R findings retained; GUI-13 runtime not attempted because a compliant isolated DOSBox-X environment is unavailable.
**Specimen SHA-256:** `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c` (provenance unverified)

`NOT_OBSERVED` means instrumentation/execution produced no observation. It does not prove that a capability is unused.

| Capability / layer | Observed requirement | Evidence | Confidence / phase | ProtoOS support | Gap severity | Dependency | Candidate solution | Priority |
|---|---|---|---|---|---|---|---|---|
| Launcher / DOS shell | `psycho.bat` sets `BLASTER=A220 I5 D1`, starts `_P_.EXE` | Static batch text and GUI-12R archive hash | CONFIRMED_STATIC / pre-start | GUI-11 supports bounded COM fixtures; no general MZ/LE launcher | High | DOS batch/env, MZ load | First trace launch path in external reference | P0 evidence |
| DOS stub | MZ header with 96-byte header, 6 relocations, CS:IP `0000:030E`, SS:SP `02A5:0800`, min allocation 135 paragraphs | GUI-12R inspector JSON | CONFIRMED_STATIC / before LE | Static inspection only; GUI-11 does not generally load MZ | High | MZ loader and DOS services | Observe bounded stub behavior; no implementation selected | P0 |
| LE image and CPU declaration | LE image at `0x2a50`; CPU type 2 (386); 88 pages, 2 objects, 4096-byte pages | GUI-12R structural inspection | CONFIRMED_STATIC / image metadata | No LE execution | High | LE loader, memory/protection model | Determine runtime transition using instrumented reference | P0 |
| DOS4GW relationship | Companion executable is packaged; `_P_.EXE` contains DOS/4G string; launcher does not name companion | Static executable strings, archive and batch inventory | PROBABLE association; external load UNKNOWN / startup | No DOS/4GW or DPMI runtime | High | Extender loader and provider | Targeted file-open/loader observation | P0 |
| DPMI, XMS, EMS, protected-mode transition | Actual calls/provider/entry transition unknown | No runtime probe | UNKNOWN; NOT_OBSERVED / startup | No game extender environment | High | DOS extender and protected-mode services | Capture only supported targeted startup logs in DOSBox-X | P0 |
| DOS API | No observed function calls in GUI-13 | No runtime probe | UNKNOWN; NOT_OBSERVED / startup | Selected COM services only | High | DOS API surface | Instrument startup; classify each observed call | P1 |
| BIOS API | No observed BIOS interrupts | No runtime probe | UNKNOWN; NOT_OBSERVED / startup/game | Limited prototype-specific services | High | BIOS compatibility | Probe only where supported after startup | P1 |
| Resource files | Package has graphics, titles, FMV, sound and other data groups; actual opens unknown | Complete GUI-12R inventory | Package CONFIRMED_STATIC; dependency PROBABLE only | No general game file dependency model | Medium-high | DOS filesystem/path semantics | Capture path/open/read events | P1 |
| Writes and persistence | `control.bin`, `options.bin`, and high-score names are packaged; actual writes unknown | Archive inventory only | UNKNOWN; NOT_OBSERVED | No general writable DOS game filesystem | Medium | Safe writable guest copy and DOS file APIs | Inventory deltas only after startup is understood | P2 |
| Graphics mode/registers | No mode or VGA register observed | No runtime probe | UNKNOWN; NOT_OBSERVED / startup/game | GUI-11 has fixed Mode 13h path only | High | BIOS video/VGA operations | Observe mode selection then one bounded scene | P1 |
| Keyboard/input | No DOS/BIOS/port input route observed | No runtime probe | UNKNOWN; NOT_OBSERVED / menu/game | Prototype-specific key routing only | Medium-high | Keyboard services and key state | Observe menu and one control probe if gameplay starts | P2 |
| Timing/PIT/retrace | No timer or busy-wait behavior observed | No runtime probe | UNKNOWN; NOT_OBSERVED / game | Cooperative slices/ticks exist for separate prototype | Medium-high | Timer/PIT/retrace semantics | Targeted observation only after a stable scene | P2 |
| Audio / optional devices | Setup configuration offers “No Sound”, speaker, Sound Blaster and GUS options | Static config and batch data | Options CONFIRMED_STATIC; actual requirement UNKNOWN | No sound device emulation | Unresolved | Audio APIs, DMA/IRQ/device behavior | Begin future run with sound disabled; test only bounded phases | P3 |
| Isolation | No game execution occurred | Host availability checks | BLOCKED for this GUI-13 run | Process isolation is architectural requirement; prototype is not game sandbox | Critical prerequisite | Disposable guest with no network/shared writable host paths | Provide compliant isolated DOSBox-X VM | Before runtime |

## Layer-separated conclusion

- **DOS stub:** structural MZ facts only; its actual DOS calls were not observed.
- **Extender:** DOS/4G association is probable; external versus embedded relationship, DPMI calls, and transition are unresolved.
- **LE game image:** 386 CPU metadata is static format evidence, not observed instruction or hardware usage.
- **Optional peripherals:** no sound is a configuration choice; optionality in startup or gameplay is not established. Graphics/input/timing behavior is unknown.

The GUI-12R candidate execution comparison remains unchanged: extended interpretation, isolated native guest execution, and hybrid execution are all unselected pending runtime evidence and owner architecture decisions.
