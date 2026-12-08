# ProtoOS E10 — DOS4GW Startup Execution and Service Tracing

**Result:** bounded trace completed; the DOS/4GW protected-mode hand-off is observed, but the full loader transition and return values are not captured.
**Source base:** `d89794e1f271360f4788c8a0ec0ab894dad24c36` (R9 reviewed HEAD)
**Experiment branch:** `codex/retro-e10-doom-startup-trace`
**Scope:** external DOSBox-X execution and tracing only. No ProtoOS kernel, loader, driver, ABI or architecture contract was changed.

## Findings

The verified Doom 1.9 shareware `DOOM.EXE` began at its MZ real-mode entry, made DOS startup and memory-management calls, then reached a CPU state with CR0.PE set and active GDT, IDT and LDT structures. The inspected state reports CPL 0, and selector `0070` is a DPL 0 descriptor. This is protected-mode execution inside DOSBox-X, **not** evidence of an isolated CPL3 game process. With an INT 31h breakpoint installed, the first inspected protected-mode register state was AX=`0006`, BX=`0070`; DPMI 0.9 defines function 0006h as Get Segment Base Address. This is a strong trace indication of an early descriptor query, but this capture does **not** contain a distinct breakpoint-hit banner, service return registers or an exhaustive DPMI call list. Treat the function identification as a register/specification interpretation, not a complete call/return trace.

The game proceeded after debugger breakpoints were removed. DOSBox-X logged reads from `DOOM1.WAD`, logged BIOS INT 10h selecting video mode 13h, and displayed live Doom gameplay. The run used a read-only game-directory mount and disabled sound. No BIOS INT 16h call appeared in the captured emulator log. Because input was not exercised and sound was disabled, keyboard and audio requirements remain unknown.

The trace answers the first practical blocker: Doom does not start as a simple DOS COM program. It begins with an MZ image and DOS startup behavior, enters a protected-mode environment using descriptors, and then relies on file loading plus VGA mode setup. ProtoOS has useful execution, graphics, keyboard and read-only filesystem building blocks, but not the MZ/LE/DOS4GW/DPMI compatibility path that connects them.

## G0–G2 — Environment and baseline

| Check | Result | Evidence |
|---|---|---|
| Starting source revision | PASS — exact R9 HEAD was checked out in the isolated worktree | Git HEAD before experiment: `d89794e1f271360f4788c8a0ec0ab894dad24c36` |
| Game specimen | PASS — `DOOM.EXE`, 709,905 bytes, SHA-256 `b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27`; `DOOM1.WAD`, 4,196,020 bytes, SHA-256 `1d7d43be501e67d927e415e0b8f3e29c3bf33075e859721816f652a526cac771` | Both files remained under `%LOCALAPPDATA%\ProtoOS\e10\game`, outside Git. These match the specimen hashes recorded by R9. |
| Emulator | PASS — official DOSBox-X v2026.10.01 release, 64-bit Windows build; source commit `b6abbd5980a885f5f310a4088c59a8688d1b116c` | Executable SHA-256 `5534a75e0bcb9c725af0f77ce6dec8db422c22552a3d1cacd68ed06badd02110d`; release archive SHA-256 `3c50915e63aefe35777d65ebb4391a06b4a2c2342e4c75cbee6bbda4c6916e33`. See [provenance](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/environment.json). |
| Host | PASS — Windows 11 Pro, build 26300, 64-bit; Python 3.13.17 | DOSBox-X was run from `%LOCALAPPDATA%`; no system installation or Windows feature changes were made. |
| Debugger transport | PASS — DOSBox-X debugger MCP connection over loopback `127.0.0.1:58991` | [raw debugger request/response transcript](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/debugger-transcript.jsonl) |
| Network/external drives | PASS — DOSBox-X network redirector, IPX, NE2000, automount and startup command disabled; only the specimen folder mounted read-only as C: | [captured configuration template](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/trace.conf.template) |
| Normal startup baseline | PASS — normal `DOOM.EXE -nosound` startup reached a recognizable in-game state; the subsequent trace run also reached gameplay after removing breakpoints | Observed in the DOSBox-X window. The trace window showed active first-person play, HUD and game scene. No screenshot or proprietary game asset is committed. |

### Gate results

| Gate | Result | Reason |
|---|---|---|
| G0 diagnostic environment | PASS | Pinned official DOSBox-X build, debugger protocol, log facilities and isolated read-only setup verified. |
| G1 specimen | PASS | Required executable and WAD hashes/sizes match R9. |
| G2 baseline | PASS | Normal startup reached recognizable gameplay with sound disabled. |
| G3 real-mode/extender trace | PARTIAL | MZ entry and real-to-protected-mode state were captured. Exact LE object/entry mapping and transition return state were not resolved. |
| G4 DOS/DPMI service inventory | PARTIAL | DOS INT 21h requests and a candidate INT 31h call were observed; full registers, return values and complete call inventory are unavailable. |
| G5 files/devices | PARTIAL | EXE/WAD I/O and BIOS mode 13h were observed. Keyboard was not exercised, audio was disabled, and direct VGA access was not conclusively traced. |
| G6 ProtoOS gap analysis | PASS (bounded) | Matrix compares the observed startup subset with completed R2/R5/R6/R7/R8/S-01 evidence and explicitly leaves unknowns open. |
| G7 next milestone | PASS (proposal only) | A bounded host-side LE/startup-call probe is specified; it is not started or authorized by this report. |

The debugger build's command set and loopback control protocol are documented by DOSBox-X in its versioned [`README.debugger`](https://github.com/joncampbell123/dosbox-x/blob/b6abbd5980a885f5f310a4088c59a8688d1b116c/README.debugger). This trace used its `BPINT`, `EV`, `CPU`, `GDT`, `LDT`, `IDT`, `RUN` and `BREAK` facilities plus the emulator's DOS and file-I/O logs. The official release is [DOSBox-X v2026.10.01](https://github.com/joncampbell123/dosbox-x/releases/tag/dosbox-x-v2026.10.01).

### Reproduction

From the repository root in PowerShell, with the exact release executable and R9 game files at the paths above:

```powershell
py -3 tools/retro/e10_dosboxx_debugger.py `
  --exe "$env:LOCALAPPDATA\ProtoOS\tools\dosbox-x-2026.10.01\bin\x64\Release\dosbox-x.exe" `
  --config "$env:LOCALAPPDATA\ProtoOS\e10\run-pm\trace.conf" `
  --cwd "$env:LOCALAPPDATA\ProtoOS\e10\run-pm" `
  --transcript "$env:LOCALAPPDATA\ProtoOS\e10\run-pm\mcp-transcript.jsonl"
```

The captured config is a template: replace `<E10_RUN_DIR>` and `<R9_GAME_DIR>` with the two local paths. It asks for DOSBox-X logs for INT 21h, file I/O and INT 10h, and launches `DEBUGBOX DOOM.EXE -nosound`. In the interactive MCP controller, the captured commands were `EV cs eip ax bx cx dx`, `CPU`, `BPINT 31`, `BPLIST`, `RUN`, `EV cs eip ax bx cx dx ds es ss esp`, `CPU`, `GDT`, `LDT`, `IDT`, `BREAK`, `BPDEL *`, then `RUN`; `:quit` closes the emulator. The ordinary baseline uses `DOOM.EXE -nosound` without `DEBUGBOX` or the MCP server.

## G3–G5 — Observed startup timeline

The original DOSBox-X emulator log remains local at `%LOCALAPPDATA%\ProtoOS\e10\run-pm\emulator.log`. Its size is 928,341 bytes and its SHA-256 is `91693df2fa11b4f0552ddb06770074329e0769a8206021397b25cdbad6065654`, matching the original recorded checksum. Review found the log header contains the Windows username and absolute paths, plus display-adapter and screen details, so the full log is not published. Instead, [`dosboxx-emulator-events.log`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/dosboxx-emulator-events.log) contains bounded verbatim ranges for every cited emulator-log event, with each source line's original line number preserved. Its header identifies the full local log and why it remains local. The numeric prefix is DOSBox-X's internal log clock; it is **not** treated as calibrated wall time. Debugger JSONL timestamps are host UTC timestamps.

| Seq. | Stage / interface | Observation | Interpretation / limits | Raw evidence |
|---:|---|---|---|---|
| 1 | DOSBox-X command shell | The debug command loads `DOOM.EXE` (`INT 21h/AH=4Bh` appears in emulator startup; the emulator file logger reads the MZ header and relocation data). | Emulator command shell/loader activity precedes the guest's captured MZ state. DOSBox-X's `DEBUGBOX` changes the launch path for diagnostics. | emulator log lines 816–848 |
| 2 | MZ / real mode | Debugger reports CS:IP=`0916:2372`; CPU reports CR0=`00000010`, VM=0. | This matches R9's file-header entry IP `2372h` after relocation to a runtime CS. The inspected MZ entry is real mode. | transcript records 2–3 |
| 3 | DOS INT 21h | `AH=4Ah`, `AL=CFh` (resize memory block); then `AH=30h` (DOS version query); repeated `AH=44h` (IOCTL); then `AH=30h` with AL=`D3h`; `AH=38h` (country information). | DOSBox-X logs function registers only partially. Service meanings are standard DOS AH-function interpretations; other registers and carry/result values were not recorded here. | emulator log lines 919–928; supplementary instruction fragment [`mz-int21-memory-resize-trace.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/mz-int21-memory-resize-trace.txt) |
| 4 | DOS INT 21h / executable file | DOS file logger records opening `DOOM.EXE`, reading 28 bytes, seeking to offset 512 and reading the image; subsequent reads include relocation/header data. | This is an actual observed file access, including loader parsing beyond the first header bytes. It does not prove the LE image's eventual mapped address or entry point. | emulator log lines 930–960 and 817–848 |
| 5 | Protected-mode transition / DPMI candidate | With `BPINT 31` installed, the state inspected after `RUN` changes from the real-mode MZ state to CR0=`00000011`, `CPL=0`, GDT base=`00007E50`, IDT base=`00007650`, LDT selector=`0068`; CS:EIP=`0070:5409`. Selector `0070` in the GDT dump has base `00011620`, limit `0000FFFF`, DPL 0. The inspected register state while the INT 31h breakpoint was configured is AX=`0006`, BX=`0070`. | PE is set and descriptor tables are live: protected mode was reached. **This inspected execution context is ring 0 and does not prove CPL3 isolation.** DPMI spec function AX=0006h means Get Segment Base Address; BX is the selector input. The debugger did not capture a distinct breakpoint-hit banner, post-call registers or service return status, so the request is a candidate interpretation. The log does not establish which file offset/object corresponds to `0070:5409`; R9's candidate LE offset `0x27ACC` remains unconfirmed as the actual entered app image. | transcript records 4–10 (first state record 7–8; breakpoint list 9; descriptor dump 10); DPMI function reference: [Open Watcom DPMI 1.0 specification](https://openwatcom.org/ftp/devel/docs/dpmi10.pdf) |
| 6 | DOS INT 21h / further extender setup | Later requests include `AH=35h` (get vector), `AH=25h` (set vector), `AH=33h` (get/set Ctrl-Break), further seek/read calls and `AH=4Ah` memory resizes. DOSBox-X also reports unknown BIOS INT 15h calls with `AX=BFDEh` twice and `AX=BF01h` once. | These are observed requests, not proof that each service is indispensable to every successful run. The emulator diagnostics did not prevent this run from continuing. | emulator log lines 942–945 and 17822–17903 |
| 7 | First observed WAD use | File-I/O log first shows reads/seeks from `DOOM1.WAD` at line 18814, after executable/extender startup. Many further reads follow. | The log identifies the file and operation but does not show DOS call registers/result for each WAD operation. No file writes were observed in the captured log. | emulator log lines 18814 onward |
| 8 | BIOS video | DOSBox-X logs `INT 10h: Set Video Mode 13` at line 22211. The visible game reached active Doom gameplay afterward. | BIOS mode 13h is directly observed as the first explicit guest video-mode request in this run. This does not rule out later/direct VGA register or memory access; the log is not a full hardware I/O trace. | emulator log line 22211; visible runtime observation |
| 9 | Keyboard/audio | No `INT 16h` text was found in this captured log. The game was launched with `-nosound`, and emulator sound devices were disabled. | Keyboard entry/polling is not validated; key input was not tested. Audio initialization/requirements are intentionally NOT TESTED. | emulator log search and captured config |

The attached MZ instruction fragment directly shows `INT 21h` with AX=`4ACFh` at `0916:23A0`, followed by execution continuing in real mode. It is a bounded instruction excerpt, not a full instruction trace.

DOSBox-X emitted emulator diagnostic warnings about internal memory slow-path handling and three unknown BIOS INT 15h requests (`BFDEh` twice and `BF01h` once). The emulator remained responsive, the game progressed, WAD data was read and active gameplay was displayed. These are recorded as emulator diagnostics, not silently counted as guest test failures or as evidence that ProtoOS needs the same internal implementation.

### Observed service inventory

| Request | Evidence / confidence | Startup interpretation |
|---|---|---|
| INT 21h / AH=4Ah | Direct DOSBox-X function log; initial AL=`CFh`, later AL values vary | Resize DOS memory block; memory management is used before/through extender setup. Exact requested sizes and returned sizes were not captured in the log. |
| INT 21h / AH=30h | Direct function log | DOS version query. |
| INT 21h / AH=44h | Direct repeated function log | IOCTL queries; exact subfunction/handle arguments and return values not captured. |
| INT 21h / AH=38h | Direct function log | Country information query. |
| INT 21h / AH=3Dh, 3Fh, 42h, 3Eh | Function plus emulator file-I/O records | Open, read, seek and close behavior; `DOOM.EXE` and `DOOM1.WAD` are observed files. The full register-level open mode/path/error sequence is unavailable. |
| INT 21h / AH=35h, 25h | Direct function log | Get/set interrupt vector. |
| INT 21h / AH=33h | Direct function log | Ctrl-Break state get/set. |
| INT 31h / AX=0006h, BX=0070h | Register state captured with a configured INT 31h breakpoint; DPMI function number interpreted using DPMI reference | Candidate Get Segment Base Address request for selector 0070h. No distinct hit banner or return value/status was recorded. This is one bounded observation, not a complete DPMI inventory. |
| INT 10h / AH=00h, AL=13h (interpreted from log text) | DOSBox-X logs “Set Video Mode 13” | VGA 320x200x256 mode setup request. Whether and when direct VGA register writes follow remains untested. |
| BIOS INT 15h / AX=BF01h | Emulator reports “Unknown call” | Extender or guest probe is plausible, but the caller was not captured and purpose is unknown; it is non-fatal in this run. |

Interpretation of INT 21h function numbers follows the DOS interrupt convention; the raw logger only prints AH/AL, not all inputs or results. DPMI function 0006h is named Get Segment Base Address in the [DPMI 0.9 specification](https://github.com/OpenRakis/Spice86/wiki/DPMI-0.9-Specs). No claim is made that this table is the complete Doom or DOS/4GW service set.

## G6 — ProtoOS compatibility gap analysis

“Observed” below means this trace captured the behavior. Existing support statements refer to completed experiment evidence and do not imply an approved permanent interface.

| Observed requirement | Runtime evidence | Existing ProtoOS support | Missing capability | Blocking stage |
|---|---|---|---|---|
| MZ DOS executable launch and DOS startup services | MZ entry, `INT 21h` memory resize/version/IOCTL/country calls | R5 has a bounded COM interpreter and R6 DOS-style text/keyboard experiments; neither is a DOS MZ loader or general DOS runtime | This executable's MZ loading, PSP/process setup and minimal DOS service behavior | **Blocking** before authentic Doom startup |
| DOS/4GW protected-mode setup, selector descriptors and DPMI call path | PE set; CPL 0; GDT/IDT/LDT present; first inspected INT 31h state is consistent with AX=0006h | R2 proves 32-bit compatibility-mode execution; R8 proves isolated CPL3 native execution and an experimental host trap | DOS/4GW/LE startup and the DPMI semantics needed for the observed path; actual LE image mapping and a safe transition from emulated ring-0 setup to an isolated ProtoOS application are unknown | **Blocking** before isolated Doom execution under ProtoOS |
| WAD open, seek and read | DOSBox-X file log shows `DOOM1.WAD` reads and seeks | S-01 provides bounded read-only FAT16/FAT32 parsing | Application-facing DOS path/handle/seek/read interface and a source for WAD bytes in the running environment | **Blocking** before Doom data-driven initialization |
| BIOS video mode 13h | DOSBox-X logs INT 10h mode 13 request; display reaches gameplay | R7 models VGA Mode 13h in its experimental path | Connect the observed guest video request to R7 behavior; direct VGA access requirement is unresolved | **Blocking** before visible Doom output; R7 is a relevant reusable model |
| Keyboard input | No guest INT 16h request observed; no input test | R6 has DOS text/keyboard interaction and R7 has keyboard/event support | Determine Doom's input path and bridge it to a running compatibility task | **Unknown** from this trace; later than startup/loading |
| Audio | Explicitly suppressed with `-nosound` and emulator audio disabled | No relevant audio support established for this milestone | Trace/implement whichever audio subset Doom selects without `-nosound` | **Later / not tested**; not required for this bounded startup proof |
| Allocation, timing and synchronization details | DOS memory resize and DPMI descriptor query indication; no full service return trace | R2/R8 cover execution/memory isolation foundations at their experimental scope | DOS/DPMI allocation, mapping and timing semantics; exact initial resource sizes and error paths | **Blocking** to reproduce the real extender startup; detailed requirements remain unknown |

The experiment does **not** establish that the game requires a full Linux ABI, Windows API, general DOS compatibility, a specific kernel/service placement, or any permanent DPMI ABI.

### Approach comparison (no architecture choice made)

| Approach | Effort and benefits | Risks / implications | E10 assessment |
|---|---|---|---|
| **A. Native 32-bit execution with targeted DOS/DPMI services** | Reuses R2 compatibility execution, R8 CPL3 isolation/trap, R6 DOS interaction, R7 VGA model and S-01 read-only parser. Potentially the most direct route to an isolated native game process and targeted semantics. | Requires MZ/LE loading, DOS/4GW bootstrap, selectors, allocation and service emulation. Service set is only partially observed. Prematurely freezing interfaces would exceed E10 authority. | Technically plausible but substantial; best evaluated after a host-only LE image-layout and service-return probe. |
| **B. Reuse an established DOS emulation component** | DOSBox-X demonstrates working Doom 1.9 startup/gameplay and contains mature DOS/DPMI/device behavior; fastest reference for behavior and possible short path to a compatibility demo. | Component licensing, codebase/language, host dependencies, integration, isolation and duplicated CPU/device models require separate due diligence. Embedding it could overwhelm ProtoOS's intended selective compatibility approach. | Strong behavioral oracle; viable fallback if native adaptation proves disproportionately costly. No component reuse is approved or implemented here. |
| **C. Hybrid real-mode emulation plus native protected-mode execution** | Could reuse a bounded real-mode/DOS front end while retaining native protected-mode app execution and ProtoOS isolation. | Requires a difficult state/ownership boundary between emulated DOS/extender state and native memory/descriptors/interrupts. The observed DPMI hand-off does not yet reveal a minimal stable boundary. | Attractive as a research hypothesis, but the present evidence is insufficient to justify the bridge. |

## G7 — Recommended next milestone

**Proposed, not authorized or started:** a small host-only **Doom LE image and startup-call probe**. Parse only the verified Doom executable's MZ and LE headers/object table/entry metadata, and use the diagnostic emulator to capture one complete first DPMI request/return (including carry/status and output registers) plus the first DOS file-open request for the WAD. Add malformed/truncated header cases. The acceptance question is: *Can we identify the actual protected-mode image entry and the smallest verified startup dependencies without implementing or integrating a ProtoOS loader?*

This is smaller and safer than starting a DOS4GW implementation, and it targets the two unresolved blocking facts: whether candidate LE offset `0x27ACC` is actually the running image entry, and what the first observed DPMI operation returns. After independent review, the owner can decide whether to authorize a bounded native loader/service prototype or evaluate an existing DOS component. No E11/R10 work is begun by this report.

## Limitations and verification status

- **PASS:** specimen hashes match R9; official pinned DOSBox-X release and executable hashes recorded.
- **PASS:** ordinary startup reached a recognizable running Doom state; the instrumented run also reached visible active gameplay.
- **PASS:** authentic real-mode MZ entry state, real-mode DOS memory-resize instruction fragment and subsequent protected-mode descriptor state captured.
- **PASS (bounded):** DOS INT 21h and file-I/O logs capture calls and actual EXE/WAD file activity; BIOS mode 13h request observed.
- **PARTIAL:** INT 31h breakpoint and state captured, but no return/status and no complete DPMI call inventory.
- **NOT DEMONSTRATED:** CPL3 isolation for Doom. The inspected DOSBox-X state is CPL 0; R8's CPL3 result is a ProtoOS foundation, not a Doom execution result.
- **NOT TESTED:** audio, interactive keyboard path, direct VGA I/O requirements, Doom shutdown/exit, dynamic behavior over a full level, other DOS/4GW applications.
- The diagnostic emulator was stopped by the operator after active gameplay via `:quit`; Doom's own normal termination and an emulator exit code were not tested.
- **NOT TESTED:** ProtoOS QEMU/kernel regressions. This experiment changes no kernel or shared ProtoOS runtime code; rerunning them would not provide relevant evidence.
- No game binary/WAD, emulator installation, Windows configuration, source code from DOSBox-X, or generated game files are included in the repository.
- RAM, CPU performance and power consumption were not measured; this was a qualitative startup trace and no ProtoOS runtime was under test.

## Applicable project decisions

The work follows AD-003/005/006/008/009/011/014 and the Founding Charter: it is a narrow external feasibility experiment, keeps unknown architecture decisions open, makes no general Linux ABI, does not select kernel-versus-service placement, and does not change a permanent contract. R2/R5/R6/R7/R8/S-01 are treated as bounded evidence, not blanket integration authorization. The kernel/boot path is **NOT APPLICABLE — no kernel or boot path is in scope**.

## Evidence index

- [`environment.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/environment.json) — host, emulator, release/source and specimen hashes.
- [`trace.conf.template`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/trace.conf.template) — isolated DOSBox-X configuration with path placeholders.
- [`debugger-transcript.jsonl`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/debugger-transcript.jsonl) — raw MCP debugger exchanges and UTC timestamps.
- [`dosboxx-emulator-events.log`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/dosboxx-emulator-events.log) — bounded verbatim extract of cited DOS, file-I/O, BIOS-video and emulator events, with original log line numbers. The full log stays local because its header contains host-identifying display/path details; its original SHA-256 is recorded in `environment.json`.
- [`mz-int21-memory-resize-trace.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/mz-int21-memory-resize-trace.txt) — bounded real-mode instruction excerpt around INT 21h/AH=4Ah.
- [`startup-events.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/startup-events.json) — machine-readable key event index and confidence labels.
- [`SHA256SUMS.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e10-doom-startup/SHA256SUMS.txt) — checksums for committed evidence files.
