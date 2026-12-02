# GUI-19 Implementation Report — GUI-19R Reference Recovery

**Status:** PARTIAL — GUI-14 startup and the title menu were reproduced; the declared LE entry CPU handoff remains unobserved.
**Branch:** `codex/gui-19-dos4gw-runtime`
**Baseline:** `58d8f30d3c55972a05e4e5c9dc820d491c583dd5`
**Spec-first commit:** `eda6482cd17fc8414dafa0318301649b283953f3`
**Tested ProtoOS source SHA:** `e01dd22129d714e0ac12e660434f61984660065e`
**Initial evidence capture commit:** `da2258916decafd91b12ff260f456bc7826cf531`
**Report update:** follows the evidence commits and is documentation-only; see branch history.

## What changed and why

GUI-19R removed the guest-staging blocker by generating and host-verifying an ordinary 32 MiB raw image with an active 31 MiB FAT16 partition, then attaching it to FreeDOS through a disposable qcow2 overlay. The image contained all 120 verified Psycho Pinball archive files and self-authored fixtures before QEMU boot. FreeDOS confirmed the actual data drive was C:, reported `PSYCHODATA`, and listed the files.

QEMU `-d int,pcall` was tested against a self-authored COM that invoked INT 21h AH=30h, AH=09h, and AH=4Ch. Its trace remained empty, so it is not used as the DOS service tracer. A narrowly scoped self-authored real-mode INT 21h hook detected exactly one of each known call, captured entry register words, and verified the COM exit status. The hook's coverage limits are explicit.

The original `PSYCHO.BAT` then ran under the same isolated FreeDOS guest. The screen showed DOS/4GW Protected Mode Run-time Version 1.97. The frame later became black; the host watchdog captured the final state and issued QMP quit at 120.0295 seconds. No title menu or readable game error appeared. The final CPU snapshot shows PE=1 at CPL0, but is not attributed to the LE application entry. No external `DOS4GW.EXE` EXEC sequence, LE entry, application selector assignment, protected-mode service call, or resource-opening sequence is claimed.

GUI-19R2 first attempted an uninstrumented run from a builder-generated FAT16 volume. A mistyped `CD` command meant that the root copy of `PSYCHO.BAT` was launched from `C:\`; this run stalled after the DOS/4GW banner and is not a valid comparison of storage methods. The one permitted recovery attempt reused the exact GUI-14 RAM-drive arrangement: FreeDOS C: RAM drive, read-only game ISO at E:, copy to `C:\PSYCHO`, then the original batch from that directory. It reproduced the title menu. At the later 120-second watchdog capture, the guest had returned to the DOS prompt with `Access denied`; the cause is unknown.

The targeted LE-entry investigation derived object 1's runtime base as `0x08694000` from exact file-to-memory samples, placing the declared entry at `0x086C82A4`. The sample counts differ by capture: the uninstrumented 16 MiB menu dump yielded 116 principal-base and 16 secondary-base matches; the separate 256 KiB debugger dump yielded 110 and 15. These are unique 32-byte sample matches per dump, not page counts; individual differences are unexplained and the secondary cluster remains unresolved. A 32-byte entry signature matched at the calculated address. QEMU's loopback GDB stub and local LLDB were tried. LLDB did not support hardware breakpoints; its software breakpoint was resolved but never hit. A debugger interrupt at the title menu did capture CPL0 protected-mode execution at `_P_.EXE` object 1 offset `0x26B`, with exact code-byte matching. That state is not the declared LE entry. No DOS/4GW privilege requirement is inferred.

No ProtoOS kernel, GUI, loader, scheduler, DOS/4GW, or DPMI implementation changed. Commercial archive files, generated disk images, generated COM binaries, and guest memory dumps remain outside Git.

## Applicable decisions and contracts

AD-003 isolation, AD-005/AD-009 bounded evidence-led prototyping, AD-006 selective compatibility, AD-008 core/auxiliary boundary, and AD-011 claim-specific evidence apply. OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. No architecture or compatibility direction was selected.

## Results

- **R1:** PASS. Host-side MBR/BPB and FAT16 parsing succeeded. All 120 archive payload paths, sizes, and SHA-256 values matched the established inventory; all paths passed DOS 8.3 checks. The original archive hash remained `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`.
- **R2:** PASS. FreeDOS identified C: as `PSYCHODATA`, serial `1919-A001`, and successfully listed the staged files.
- **R3:** PASS. The known COM control produced `GUI-19 INT21 CONTROL OK` and returned exit code 42.
- **R4:** PASS via the guest hook; QEMU `int,pcall` failed this positive control. The hook verified AH30=1, AH09=1, AH4C=1 before its own output/exit and captured the control's entry registers. It cannot observe protected-mode DPMI or BIOS calls.
- **R5:** PASS for GUI-19R2's exact GUI-14 fallback. The original batch reached the title menu from `C:\PSYCHO` under the offline QEMU/WHPX setup. An earlier generated-volume attempt was confounded by a guest path-entry error. The fallback remained within a 120-second host watchdog; its later terminal state was `Access denied` at `C:\PSYCHO>`.
- **R6:** PARTIAL. Static/runtime matching identified `_P_.EXE` object 1 at `0x08694000`, with calculated LE entry `0x086C82A4`. The entry's bytes were present at that address, but LLDB's software breakpoint had zero hits and hardware breakpoints were unsupported. At a debugger interrupt on the title menu, EIP was `0x0869426B` (object 1 offset `0x26B`), CPL0, CR0 `0x11` (PE=1, PG=0). The GUI-19R2 evidence reports selector values for this menu-time state only; entry-time selectors/fixups remain unobserved. No DOS/4GW privilege requirement or cause for the later `Access denied` is claimed.
- **R7:** PASS. Original GUI-19R evidence was packaged in commits `da2258916decafd91b12ff260f456bc7826cf531` through `cf5bb9bb2a6aded24daf5d91cfcac9e31c501a71`. GUI-19R2 evidence payload is commit `34df39d7a6e7c82792697fab5e761b73029ee0d9`. At this report/manifest update, all 34 manifest entries match committed Git blobs and the evidence-tree path set is exact (the manifest excludes itself).

## Evidence and verification

Evidence is under `docs/gui/evidence/gui-19/`. The original TCG DOS-only result remains separate from GUI-19R/GUI-19R2 WHPX runs. The ProtoOS source under test remains `e01dd22129d714e0ac12e660434f61984660065e`; this follow-up changes only reports and evidence. `gui19r2-result.json`, `gui19r2-observation.txt`, and the added screenshots record drive mapping, the GUI-14 title-menu reproduction, the image match, and the breakpoint limitation. The raw guest memory windows contain commercial process memory and remain outside Git; their sizes and hashes are recorded without including their contents. The updated 34-entry evidence manifest is checked against committed Git blobs after finalization.

Commands and results:

- `python -m unittest -v test_build_data_volume.py` — **8 tests passed**, covering DOS 8.3 acceptance, path traversal, unsafe device output, source overwrite, and per-file/aggregate size limits.
- `build_data_volume.py` with the verified archive, inventory, NASM 3.02, and fixture sources — **PASS**. Rebuilt an external 32 MiB FAT16 image; reopened it and verified all 120 content hashes, directory entries, fixture bytes, partition fields, and free space. The reproducibility build is a separate image from the QEMU-run image because FAT timestamps differ.
- FreeDOS/QEMU WHPX staging and positive-control run — **PASS** for C: assignment, `VOL`/`DIR`, expected COM text/exit, and guest-hook observations.
- FreeDOS/QEMU WHPX `PSYCHO.BAT` run — **bounded attempt completed**; host watchdog QMP-quit at 120.0295 seconds; no title menu.
- GUI-19R2 generated-volume attempt — **confounded** by the failed directory change; DOS/4GW banner then black frame; watchdog stopped at 120.0324 seconds.
- GUI-19R2 GUI-14 RAM-drive retry — **title menu reached** within approximately 30 seconds; 120-second watchdog later captured `Access denied` and the DOS prompt.
- GUI-19R2 entry probe — **PARTIAL**; LLDB hardware breakpoints unavailable and software breakpoint not hit; object-1 state at menu captured and matched to `_P_.EXE`.
- GUI-19R2 host unit tests — **NOT RUN**; no builder/source code changed. Evidence JSON parsing passed; the manifest was verified against committed Git blobs after finalization.
- ProtoOS build/boot, GUI host tests, DOS workspace tests, historical GUI regressions, and full acceptance matrix — **NOT RUN**. No ProtoOS implementation changed and GUI-19R requested evidence-focused checks only.
- No GitHub Actions workflow was run or enabled. All 11 workflows were verified disabled before publishing.

The tested ProtoOS source stayed at `e01dd22129d714e0ac12e660434f61984660065e`; subsequent commits contain host tooling and evidence/report documentation only. No commercial binary or guest memory dump is committed.

## Resources and boot path

The guest used 512 MiB RAM and one vCPU. Host peak memory, power, latency, and performance were not measured. No ProtoOS kernel or boot-path code changed. **NOT APPLICABLE — no kernel/boot path is in scope.**

## Next evidence step

The next feasibility attempt should use a debugger that provides reliable load-aware or hardware breakpoints in an equally isolated reference guest, or a narrowly scoped DOS/4GW handoff probe. Do not infer entry state from the menu-time CPL0 snapshot or implement DOS/DPMI compatibility from this partial result.
