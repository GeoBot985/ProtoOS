# GUI-13 — Implementation and Evidence Report

**Disposition: PREPARATION COMPLETE; BOUNDED QEMU STARTUP REACHED THE TITLE MENU.**
**Branch:** `codex/gui-13-psycho-reference`
**PR:** [#33 — GUI-13: Psycho Pinball reference runtime analysis](https://github.com/GeoBot985/ProtoOS/pull/33), draft
**Integrated baseline:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f`
**Specification-first commit:** `92cd594ee17f7a11217f21018d8354edc4be3403`
**Implementation source SHA:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` (no ProtoOS source changed)
**GUI-13R changes:** documentation/evidence only; implementation source SHA above is unchanged.

## Result

The official FreeDOS 1.4 LiveCD booted under QEMU/WHPX and reached its DOS prompt. In a disposable 2 GiB qcow2 guest disk, the verified game transfer image was mounted read-only, and 120 archive files were copied to a guest-local `C:\PSYCHO` directory. With networking disabled, no host folder shares or device passthrough, and a host watchdog capped at 120 seconds, `PSYCHO.BAT` launched from its working directory. The guest displayed the Codemasters splash and Psycho Pinball title menu in roughly 25 seconds. The guest was stopped at the menu, before further interaction or gameplay.

This confirms startup through the title menu in this FreeDOS/QEMU/WHPX setup. It does **not** identify DOS/BIOS calls, prove which extender/provider was loaded, or establish gameplay, input, video-mode, timing, audio, or persistence requirements. The sibling `DOS4GW.EXE` was present in the staged package; whether `_P_.EXE` opened or used it remains unresolved. QEMU stderr contained `Ignoring request for interrupt vector 0`; no on-screen error was visible before the title menu.

QEMU's documented `-sandbox` control was tested but is unavailable in the installed Windows build. The run used WHPX hardware virtualization with no emulated network, host-shared directories, or passed-through host devices; both ISO media were read-only and guest writes were confined to an external disposable qcow2 overlay. This report records that concrete boundary and its limitation; it does not claim QEMU seccomp confinement or DOSBox-X instrumentation. The previously documented disk-only FreeDOS boot did not reach a prompt; the successful DOS prompt was provided by the verified LiveCD.

The official DOSBox-X 2026.10.01 Windows portable release was downloaded and pinned by the upstream release asset digest and local SHA-256. It was not launched: this host has no Windows Sandbox and cannot enumerate Hyper-V VMs, and the available WHPX QEMU build lacks `-sandbox`. No equivalent isolated Windows guest boundary was available for a second emulator run. Consequently, DOSBox-X-specific traces were not collected and no QEMU observation is presented as a DOSBox-X trace. The pinned package and candidate configuration remain outside the repository; see evidence files for exact hashes and the phase-two stop condition.

## Baseline, decisions, and scope

The GUI-13 branch continues from integrated baseline `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f`; the specification was committed first. No ProtoOS implementation, architecture contract, kernel, or GUI code changed. Commercial executables and game data remain outside Git; the repository contains only reports, machine-readable evidence, and two QEMU screenshots of the splash/menu.

Applicable decisions: AD-003 (isolation), AD-005/AD-009 (bounded evidence-led prototype), AD-006 (selective compatibility), AD-008 (core/auxiliary boundary), and AD-011 (claim-specific evidence). Open questions OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. This experiment selects no ProtoOS architecture or compatibility implementation.

## Acceptance gates

| Gate | Result | Evidence / limitation |
|---|---|---|
| G0 — Baseline | PASS | Exact integrated baseline retained; isolated branch; specification-first history preserved; no contract changes. |
| G1 — Environment | PASS with limitation | Official FreeDOS 1.4 LiveCD ZIP verified against the FreeDOS-published SHA-256; QEMU 11.1.0/WHPX; offline devices; disposable disk overlay. QEMU `-sandbox` unavailable in this Windows build. |
| G2 — Startup | PASS | `PSYCHO.BAT` attempted from `C:\PSYCHO`; Codemasters splash and Psycho Pinball title menu visible in about 25 seconds; stopped at title menu within the 120-second host watchdog. No installer executed. |
| G3 — Extender | PARTIAL / UNKNOWN | `DOS4GW.EXE` staged and hashed; `_P_.EXE` launched to menu. Actual companion open/load and DPMI/provider relationship were not instrumented. |
| G4 — DOS services and files | PARTIAL | Batch startup and guest-local staging are confirmed; individual DOS/BIOS calls and runtime resource opens remain unobserved. |
| G5 — Graphics and interaction | PARTIAL | Splash and title menu observed; exact VGA mode/registers, keyboard route, timing, audio, and gameplay remain unknown. |
| G6 — Compatibility and architecture | PARTIAL | Matrix upgrades only the startup state. DOSBox-X phase two is prepared by release pin but not run because an equivalent guest isolation boundary is unavailable. No architecture selected. |
| G7 — Verification and evidence | PASS for focused evidence | Existing 13 focused inspector tests pass (recorded before this runtime-only documentation update); FreeDOS checksums, QEMU setup/result, screenshots, and DOSBox-X pin recorded. No source changed and no historical regression matrix rerun. |

## Runtime setup and safety controls

- FreeDOS 1.4 LiveCD ZIP came from `https://download.freedos.org/1.4/FD14-LiveCD.zip`; its checksum was matched against `https://freedos.org/download/verify.txt`. Extracted `FD14LIVE.iso` was mounted read-only.
- Game archive: `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`, 6,376,670 bytes, SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c` (provenance still unverified). A bounded, path-checked extraction produced a read-only ISO with SHA-256 `4d82f08ccbd164f16ca28079a8bd4e2fccc0ef1cb8e7fb1ee37871463a47692e`.
- QEMU `11.1.0 (v11.1.0-12130-ge470268ff4)`, WHPX acceleration, 512 MiB RAM, one vCPU, 2 GiB virtual qcow2 disk with a disposable external overlay, `-nic none`, QMP bound only to `127.0.0.1`, and no shared folders or passthrough devices.
- A separate host watchdog targeted the QEMU process after 120 seconds. The run was manually stopped on reaching the title menu, before timeout.
- No game installer was run. The FreeDOS operating-system installer and `SYS C:` were used only inside the disposable guest while preparing the DOS environment. No game binary was run by Windows.

Exact media and executable fingerprints, launch settings, images, and observation classifications are recorded in `docs/gui/evidence/gui-13/`. No RAM high-water, power, latency, frame-rate, or gameplay measurements were collected. For ProtoOS integration, **NOT APPLICABLE — no kernel/boot path is in scope.**

## Next bounded step

To resolve whether startup loads the sibling DOS/4GW and to observe selected DOS/BIOS and file-open behavior, run the pinned DOSBox-X build only inside an equivalent isolated guest with networking disabled, no host folder shares/device passthrough, read-only game source media, a disposable writable guest disk, and a host-enforced 120-second limit. Current host tooling cannot establish that second boundary, so this report does not claim phase-two completion. If that boundary becomes available, trace only the unresolved startup/extender/file-open questions; do not extend into gameplay or compatibility implementation without separate evidence and owner decisions.
