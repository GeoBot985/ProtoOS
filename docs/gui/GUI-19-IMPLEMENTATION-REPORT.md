# GUI-19 Implementation Report — DOS/4GW Runtime Reconnaissance

**Status:** PARTIAL / BLOCKED BEFORE GAME LAUNCH
**Branch:** `codex/gui-19-dos4gw-runtime`
**Baseline:** `58d8f30d3c55972a05e4e5c9dc820d491c583dd5`
**Specification-first commit:** `eda6482cd17fc8414dafa0318301649b283953f3`
**Tested source/evidence input SHA:** `8885f9fce409c3a9bf561df2aad36c3a624ff378`
**Evidence package commit:** `03d9facdda0bc3ee416cb842b4fa3cb085cc4c8f`
**Implementation changes:** None. GUI-19 is limited to host-side reference preparation and evidence; no ProtoOS source or architecture changed.

## What changed and why

Committed the GUI-19 specification first, then recorded the instrumentation feasibility assessment and its measured DOS-only result. The report preserves the key limit: QEMU TCG booted FreeDOS and produced interrupt state, but it did not expose software DOS interrupts, and the game was not launched. GUI-19 therefore does not claim a DOS/4GW handoff, protected-mode state, service inventory, or new game dependency.

The DOS-only raw trace is committed at `docs/gui/evidence/gui-19/qemu-tcg-dos-only.trace`. It is 761,250 bytes, 15,382 lines, SHA-256 `5330e992ac53336844f495ebbb55dd2ac234eb3479d2c9ac86a6b0b59aa6e3b6`. It contains 1,892 `Servicing hardware INT=0x08` records and no `Servicing software INT` records. The on-screen FreeDOS 1.4 LiveCD prompt `D:\>` was observed. QEMU was configured with TCG single-thread, one vCPU, 512 MiB, `-nic none`, read-only FreeDOS/game ISOs, a new disposable qcow2 overlay, and QMP on loopback. QEMU's Windows `-sandbox` option was unavailable and was not enabled.

The game was not reached because the blank disposable disk did not provide a DOS-formatted staging volume. Attempts to prepare the disk reached FreeDOS partition/format flows but did not complete guest staging within their watchdogs. One attempt entered the official FreeDOS installer UI; it was stopped before installation completed. No installer or commercial game binary ran on Windows, and no commercial game binary ran in the guest during GUI-19.

## Applicable decisions and contracts

AD-003 isolation, AD-005/AD-009 bounded evidence-led prototyping, AD-006 selective compatibility, AD-008 core/auxiliary boundary, and AD-011 claim-specific evidence apply. OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. No architectural choice or compatibility implementation was made.

## Verification performed

- Specimen archive, `_P_.EXE`, `DOS4GW.EXE`, FreeDOS ISO, and transfer ISO hashes were read and verified against the established values. The local transfer ISO hashes to `e9bc9519eb9d03171949f831391f2f0bcc7f2366aec85f279530e20652a02248`; an older GUI-13 runtime JSON contains a conflicting digest, which GUI-19 does not silently reuse.
- QEMU 11.1.0 executable hash: `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd`.
- TCG DOS-only prompt/log probe: PASS for boot and nonempty log; FAIL for software DOS-interrupt visibility.
- DOS4GW/game runtime attempt: NOT RUN; the DOS guest data volume was not prepared.
- Host unit tests and native QEMU game acceptance: NOT RUN; no GUI-19 tooling or ProtoOS executable code was introduced, and the commercial guest launch gate was not reached.
- QEMU -sandbox: probed previously, unsupported in this Windows build; not claimed enabled.

## Evidence and source pinning

The DOS-only result JSON, environment record, trace, handoff analysis, protected-state classification, dependency matrix, and SHA-256 manifest are under `docs/gui/evidence/gui-19/` and `docs/retro/`. At evidence package commit `03d9facdda0bc3ee416cb842b4fa3cb085cc4c8f`, all five manifest entries were read from the Git tree and verified **5/5**. `8885f9fce409c3a9bf561df2aad36c3a624ff378` is the source/evidence input used for the experiment; `03d9fac` and subsequent commits contain documentation and evidence only. No commercial binaries, screenshots of game assets, or memory dumps were committed.

## Resources, actions, and boot path

QEMU was configured with 512 MiB guest RAM and one vCPU. Host peak memory, power, latency, and performance were not measured. No ProtoOS kernel or boot-path code changed. **NOT APPLICABLE — no kernel/boot path is in scope.** GitHub Actions were not run; all 11 workflows must remain disabled.

## Next evidence step

Prepare a verified, disposable FreeDOS data volume before beginning the next 120-second game watchdog. Run one instrumented startup. If QEMU still does not expose software interrupts, try only a bounded guest-local hook for a named service-call question. Keep G3–G6 unresolved until direct runtime evidence exists. Independent review should treat this milestone as partial.
