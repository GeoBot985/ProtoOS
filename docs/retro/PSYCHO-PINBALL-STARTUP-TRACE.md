# Psycho Pinball Startup Trace — GUI-14

## GUI-19 update

The GUI-19 TCG probe booted FreeDOS 1.4 to `D:\>` and captured a DOS-only `int,pcall` trace. It contains 1,892 hardware INT 08 records and zero software INT records. Psycho Pinball files were not staged into a DOS-formatted guest volume, so `PSYCHO.BAT` was **not** launched in GUI-19. This trace is not evidence about DOS4GW or game startup. See `docs/gui/evidence/gui-19/` and `docs/retro/GUI-19-DOS4GW-HANDOFF-ANALYSIS.md`.

**Source pin:** `7fc847abbd6c84a08431fbc34a34843f7e28943a`; no implementation source changes. See `docs/gui/evidence/gui-14/runtime-evidence.json` for structured run details and hashes.

## Controlled runs

Both runs used QEMU 11.1.0 with WHPX, one vCPU, 512 MiB guest RAM, FreeDOS 1.4 LiveCD, a read-only game transfer ISO, disabled networking, no host shares or passthrough, and fresh disposable qcow2 overlays. The copied game was staged on FreeDOS LiveCD's temporary RAM drive `C:`. A 120-second host watchdog bounded each launch. No installer ran and no Windows-host game execution occurred. QEMU's Windows build lacked `-sandbox`; that limitation is explicit and the other isolation controls remained in place.

| Run | Single relevant difference | Result |
|---|---|---|
| A1 | Original guest copy | `PSYCHO.BAT` showed Codemasters splash then title menu; manually stopped at menu before 120-second watchdog. |
| A2 | Guest-local rename `DOS4GW.EXE` → `DOS4GW.OFF` | Immediate `Stub exec failed: dos4gw.exe / No such file or directory`; stopped after first failure. |

The archive SHA-256 is `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c` (provenance unverified). `_P_.EXE` and `DOS4GW.EXE` hashes are recorded in the JSON. The evidence screenshots are `a1-title-menu.bmp` and `a2-missing-dos4gw.bmp`.

## Instrumentation attempted

QEMU was started with `-d int,pcall -D <per-run-log>` to attempt CPU interrupt and protected-call logging. Both WHPX trace files were zero bytes. Both QEMU stderr logs contain `Ignoring request for interrupt vector 0` (impact unknown). Therefore the attempt produced no usable DOS call sequence. Empty logs mean **unobserved**, not absent.

The Windows QEMU binary does not expose its documented `-sandbox` option. DOSBox-X was not launched because this task had no equivalent isolated guest boundary available for its use; direct host execution was excluded. QEMU/FreeDOS isolation was retained instead of changing engines or weakening the boundary to obtain traces.

## Stage assessment

- `MZ_ENTRY_OBSERVED`: supported by the stub-generated explicit failure in A2 and static MZ entry analysis.
- `EXTENDER_ACTIVITY_OBSERVED`: not established. The stub's failed companion execution is not extender execution.
- `PROTECTED_MODE_OBSERVED`: not established.
- `LE_IMAGE_LOAD_OBSERVED`: not established.
- `LE_ENTRY_OBSERVED`: not established.
- Overall handoff: `HANDOFF_UNRESOLVED`.

A1's title menu is a successful end result, not evidence that any particular intermediate stage was directly traced.

## Comparison with GUI-13

GUI-13 used the same FreeDOS/QEMU/WHPX family and reached the title menu while reporting DOS4GW load and service calls as unknown. GUI-14 reproduces that baseline and adds a controlled companion-unavailable case that now confirms an external companion dependency for the observed path. The detailed DOS/BIOS call set and LE handoff remain unknown. GUI-13 files are unchanged.
