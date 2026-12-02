# GUI-19 Implementation Report — GUI-19R Reference Recovery

**Status:** PARTIAL — staged startup reaches DOS/4GW protected mode, but not the title menu or a verified LE entry.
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

No ProtoOS kernel, GUI, loader, scheduler, DOS/4GW, or DPMI implementation changed. Commercial archive files, generated disk images, generated COM binaries, and guest memory dumps remain outside Git.

## Applicable decisions and contracts

AD-003 isolation, AD-005/AD-009 bounded evidence-led prototyping, AD-006 selective compatibility, AD-008 core/auxiliary boundary, and AD-011 claim-specific evidence apply. OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. No architecture or compatibility direction was selected.

## Results

- **R1:** PASS. Host-side MBR/BPB and FAT16 parsing succeeded. All 120 archive payload paths, sizes, and SHA-256 values matched the established inventory; all paths passed DOS 8.3 checks. The original archive hash remained `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`.
- **R2:** PASS. FreeDOS identified C: as `PSYCHODATA`, serial `1919-A001`, and successfully listed the staged files.
- **R3:** PASS. The known COM control produced `GUI-19 INT21 CONTROL OK` and returned exit code 42.
- **R4:** PASS via the guest hook; QEMU `int,pcall` failed this positive control. The hook verified AH30=1, AH09=1, AH4C=1 before its own output/exit and captured the control's entry registers. It cannot observe protected-mode DPMI or BIOS calls.
- **R5:** PASS as a bounded launch attempt. The original batch launched under an automatically enforced 120-second host watchdog.
- **R6:** PARTIAL. DOS/4GW's banner and an extender-era protected-mode snapshot are direct observations. The screen remained black at timeout; LE entry, title menu, game service inventory, and selector-fixup runtime values remain unresolved.
- **R7:** PASS. Evidence payload commit `da2258916decafd91b12ff260f456bc7826cf531`; final evidence package commit `cf5bb9bb2a6aded24daf5d91cfcac9e31c501a71` (watchdog source added at `f813b314cbac37a6cace86bb83a6762787953a6f`; manifest finalized at `cfd27da17f317ef3bce89b01fbdc505879926fd3`). All 27 manifest entries matched committed Git blob bytes, and the tree contained exactly the manifest-listed evidence files (excluding the manifest itself). This report update follows those evidence commits and changes documentation only.

## Evidence and verification

Evidence is under `docs/gui/evidence/gui-19/`. The original TCG DOS-only result remains separate from the GUI-19R WHPX launch. The final evidence package is commit `cf5bb9bb2a6aded24daf5d91cfcac9e31c501a71`; the source under test remains `e01dd22129d714e0ac12e660434f61984660065e`. The QEMU trace for the positive-control/game run is a committed zero-byte file. `qemu-watchdog-result.json`, screen captures, hook transcript, generated-volume report, fixture sources, builder, focused tests, and `SHA256SUMS.txt` preserve the observations. The manifest is checked by reading every listed path from the committed Git tree and hashing those blob bytes.

Commands and results:

- `python -m unittest -v test_build_data_volume.py` — **8 tests passed**, covering DOS 8.3 acceptance, path traversal, unsafe device output, source overwrite, and per-file/aggregate size limits.
- `build_data_volume.py` with the verified archive, inventory, NASM 3.02, and fixture sources — **PASS**. Rebuilt an external 32 MiB FAT16 image; reopened it and verified all 120 content hashes, directory entries, fixture bytes, partition fields, and free space. The reproducibility build is a separate image from the QEMU-run image because FAT timestamps differ.
- FreeDOS/QEMU WHPX staging and positive-control run — **PASS** for C: assignment, `VOL`/`DIR`, expected COM text/exit, and guest-hook observations.
- FreeDOS/QEMU WHPX `PSYCHO.BAT` run — **bounded attempt completed**; host watchdog QMP-quit at 120.0295 seconds; no title menu.
- ProtoOS build/boot, GUI host tests, DOS workspace tests, historical GUI regressions, and full acceptance matrix — **NOT RUN**. No ProtoOS implementation changed and GUI-19R requested evidence-focused checks only.
- No GitHub Actions workflow was run or enabled. All 11 workflows were verified disabled before publishing.

The tested ProtoOS source stayed at `e01dd22129d714e0ac12e660434f61984660065e`; subsequent commits contain host tooling and evidence/report documentation only. No commercial binary or guest memory dump is committed.

## Resources and boot path

The guest used 512 MiB RAM and one vCPU. Host peak memory, power, latency, and performance were not measured. No ProtoOS kernel or boot-path code changed. **NOT APPLICABLE — no kernel/boot path is in scope.**

## Next evidence step

If authorized as a separate milestone, use one isolated debugger-controlled breakpoint at the statically identified LE entry to capture the actual extender-to-LE handoff and descriptor assignments. Do not infer those details from the current CPL0 snapshot or implement DOS/DPMI compatibility from this partial result.
