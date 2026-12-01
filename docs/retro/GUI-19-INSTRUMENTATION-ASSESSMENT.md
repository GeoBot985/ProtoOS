# GUI-19 Instrumentation Assessment (G0)

**Branch:** `codex/gui-19-dos4gw-runtime`  
**Integrated baseline:** `58d8f30d3c55972a05e4e5c9dc820d491c583dd5`  
**Specification-first commit:** `eda6482cd17fc8414dafa0318301649b283953f3`  
**Decision:** use QEMU TCG's bounded interrupt/protected-call trace as the initial, minimally invasive runtime instrument. Do not launch the game until the DOS-only instrumentation probe and disposable-media setup are checked.

## Specimen and tool identity

The archive at `C:\Users\Geo\Downloads\Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip` is 6,376,670 bytes and matches the expected SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`. Existing temporary copies of `_P_.EXE`, `DOS4GW.EXE`, and `PSYCHO.BAT` match the recorded hashes `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`, `dd9f4f342533f99570475b62e53231a468de2e3d83e4fc31e80c27d3a7d6b49c`, and `ad70ad944d24dc5e4a813c4ba787c87efac2b1dec75001b5e2b4b0d90628b372`. These reads did not modify the source archive or executable copies.

The existing FreeDOS 1.4 media in the GUI-14 temporary reference directory match the prior verified hashes: download ZIP `2020ff6bb681967fd6eff8f51ad2e5cd5ab4421165948cef4246e4f7fcaf6339`, ISO `c48a9dcf4b8e22f44e268a9879745f0bd88c061195ac584e6ef2deb0477f81fb`. The read-only game transfer ISO is SHA-256 `e9bc9519eb9d03171949f831391f2f0bcc7f2366aec85f279530e20652a02248`. QEMU is 11.1.0, executable SHA-256 `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd`.

## Method comparison

| Method | Useful observations | Limits and disturbance | Decision |
|---|---|---|---|
| QEMU TCG `-d int,pcall` | TCG is available in the installed Windows QEMU; its logging catalogue includes software/hardware interrupt and x86 protected-call records. Records can include guest CPU state at interrupt/exception points. It can run the same offline FreeDOS guest and preserves an outer VM boundary. | The previous WHPX run produced empty logs; TCG is a different execution accelerator and may be slower. Logs do not inherently provide DOS function return values, complete instruction flow, or proof of the LE entry. | **Selected first.** Capture only `int,pcall` to avoid per-instruction trace volume. Pilot the DOS-only FreeDOS boot first; then use one 120-second bounded game run. Classify any unproven transfer as unresolved. |
| Guest-local DOS interrupt instrumentation | A small self-authored DOS hook could capture selected INT 21h/2Fh function arguments, returns, and caller CS:IP. It may clarify EXEC, file, and memory services if the extender routes them through real-mode DOS. | Hooking changes the guest's interrupt chain, can recurse or perturb startup, and does not cover protected-mode DPMI calls. DOS/4GW may replace or bypass hooks. | Not enabled in the initial run. Consider only as one targeted alternate if TCG traces show DOS entry but cannot resolve a specific DOS return or filename. Record the instrumentation effect and its coverage. |
| DOSBox-X debugger | Could expose DOS/BIOS calls and debugger-controlled CPU state. | GUI-13R verified the release but did not launch it: this host lacks an equivalent second guest boundary, and the installed QEMU Windows build has no `-sandbox`. Running it directly on Windows would cross the stated isolation boundary. | **Not selected / blocked** unless an equivalent isolated Windows guest becomes available. No DOSBox-X trace will be claimed. |

The TCG method is preferred because it observes the emulated CPU from the VMM without patching commercial bytes or installing a guest hook. A separate DOS hook is reserved for a specific observability gap, not added for general tracing. GDB is not installed on the host; no arbitrary-address breakpoints or register snapshots are claimed by this assessment.

## Reference boundary and stop rules

The game run will use the verified FreeDOS LiveCD and verified read-only game ISO, one vCPU, 512 MiB RAM, TCG single-thread, `-nic none`, no host folder shares or device passthrough, a new disposable qcow2 overlay, QMP bound to loopback, and a 120-second host watchdog. The original archive remains read-only. The unsupported QEMU `-sandbox` option will not be passed or described as enabled. No installer will run; launch `PSYCHO.BAT` and stop at the title menu, first failure, or watchdog.

The DOS-only probe will first establish that FreeDOS reaches its command prompt under TCG and that the trace file is nonempty and bounded. If it cannot boot or its trace provides no useful interrupt/protected-call evidence, do not launch the game with that instrument. Try at most one justified alternate (a narrowly scoped guest DOS hook) and stop if safe runtime observation is still unavailable. No direct Windows execution or host-level DOSBox-X run is authorized.

## G0 result (tested source `8885f9f`)

The DOS-only probe reached the visible FreeDOS 1.4 LiveCD `D:\>` prompt under QEMU 11.1.0, TCG single-thread, with the protections above. The QEMU log contains 761,250 bytes (15,382 lines; SHA-256 `5330e992ac53336844f495ebbb55dd2ac234eb3479d2c9ac86a6b0b59aa6e3b6`). It records 1,892 `Servicing hardware INT=0x08` events and no `Servicing software INT` events. The VM was stopped through loopback QMP before the 120-second host watchdog.

This passes the narrow boot-and-log feasibility check, but it does **not** establish DOS service-call visibility. The log is repetitive PIT hardware-interrupt state, not evidence of INT 21h/31h/2Fh calls, DOS/4GW execution, LE entry, or protected-mode game state. The trace and exact result are committed under `docs/gui/evidence/gui-19/`.

The instrumented game run was not reached. A bounded attempt found the LiveCD RAM drive at `C:` and no formatted DOS data volume; guest disk preparation did not complete within the setup watchdogs. One later setup attempt entered the FreeDOS installer flow and was stopped before an OS installation or any commercial binary execution. No GUI-19 DOS hook or DOSBox-X host run was attempted. Accordingly, G0 is **PARTIAL**, G1's VM boundary is established, and G2–G6 remain blocked/unobserved for this run.

Because the initial trace does not expose software interrupts, do not describe it as DOS API instrumentation. If a later authorized, isolated run can stage the game, use a narrowly scoped guest hook only for a named call-visibility question, or select a stronger isolated debugger. Do not infer runtime behavior from this DOS-only trace.

This is an instrumentation choice only. AD-003 isolation, AD-005/AD-009 bounded evidence, AD-006 selected compatibility, AD-008 unresolved placement, and AD-011 claim-specific verification apply. OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. No ProtoOS implementation or permanent compatibility architecture is authorized.
