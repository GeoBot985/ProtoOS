# Psycho Pinball Runtime Dependency Analysis — GUI-13R

**Result: bounded FreeDOS 1.4/QEMU startup reached the title menu; detailed runtime tracing remains unresolved.**
**Implementation source SHA:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` (no ProtoOS source changed)
**Branch:** `codex/gui-13-psycho-reference`
**Specimen:** `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`, 6,376,670 bytes, SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`
**Provenance:** UNVERIFIED

## Reference environment and observed startup

Official FreeDOS 1.4 LiveCD media was verified by comparing the downloaded ZIP SHA-256 with the FreeDOS checksum page. The extracted ISO booted under QEMU 11.1.0 with WHPX acceleration and reached `D:\>`; the disk-only FreeDOS boot path did not reach a prompt. The VM used 512 MiB RAM, one vCPU, a 2 GiB qcow2 guest disk with disposable external overlay, `-nic none`, read-only LiveCD and game transfer ISOs, no host folder share, and no device passthrough. QEMU's `-sandbox` option is unsupported by this Windows binary. The configuration and exact fingerprints are in `docs/gui/evidence/gui-13/`.

The read-only game ISO was verified as volume `PSYCHOGAME`, then 120 files were copied inside the guest to `C:\PSYCHO`. From that directory `PSYCHO.BAT` was attempted. A host-side 120-second watchdog was active; the VM was stopped manually when the title menu appeared, roughly 25 seconds after launch. The first visible game screen was a Codemasters splash, followed by the Psycho Pinball title menu (`START GAME`, `OPTIONS`, `NO PLAYER`). The screenshots are `runtime-codemasters-splash.png` and `runtime-title-menu.png`.

No on-screen error appeared before the menu. QEMU stderr contained `Ignoring request for interrupt vector 0`; the warning's relationship to game startup is undetermined. The experiment stopped at the title menu. No option selection, gameplay, input, persistence, or audio behavior was tested.

## Static chain and limited runtime update

`psycho.bat` sets `BLASTER=A220 I5 D1` and invokes `_P_.EXE`. Its extracted guest copy was 487,871 bytes, SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`. A separate 265,420-byte `dos4gw.exe` candidate was present, SHA-256 `dd9f4f342533f99570475b62e53231a468de2e3d83e4fc31e80c27d3a7d6b49c`. `psycho.bat` does not explicitly name the companion. The launcher reached the menu, confirming this package starts under the tested FreeDOS/QEMU/WHPX setup, but no file-open or loader trace shows whether `DOS4GW.EXE` was opened or used. The external-versus-embedded extender relationship, DPMI provider/calls, and transfer to the LE entry remain unresolved.

The `DOS/4G` string and MZ+LE structure remain static observations. Do not interpret the screenshot as proof of extender internals. Likewise, resource files are known package contents; the individual files read during launch were not instrumented.

## Phase-two DOSBox-X pin and boundary

The official DOSBox-X 2026.10.01 Windows portable release was downloaded from the upstream GitHub release and verified against the release asset digest: `dosbox-x-mingw64-2026.10.01-portable.zip`, 46,509,846 bytes, SHA-256 `def2d84d4415fc26c77252839b4dafb6b476e3a4204b896292e6b05505ca8c59`; extracted `dosbox-x.exe` SHA-256 `7b549d74523e436d3813d8be1f3347aacb4cbf3ca08af717d3c82a1ab880ecef`. The binary was not launched. The current host has no Windows Sandbox, Hyper-V VM enumeration is denied, and QEMU does not support its `-sandbox` option, so an equivalent second isolated guest boundary was not available. DOSBox-X debugger traces were not collected. Its pinned package is in the local temporary analysis directory, outside Git; the repository retains only pin metadata and an unvalidated candidate config.

If an isolated Windows guest boundary becomes available, use a guest-local staging directory mounted read-only, disable network and shared folders/device passthrough, keep writes on a disposable guest disk, and enforce a 120-second host timeout. Limit instrumentation to the still-open questions: DOS4GW file open/load, selected DOS/BIOS service calls, and actual startup resource opens. Do not present QEMU observations as DOSBox-X traces.

## Runtime dependency findings

| Claim | Status |
|---|---|
| Archive identity by filename, size and SHA | CONFIRMED_STATIC; provenance UNVERIFIED |
| FreeDOS 1.4 LiveCD boot and DOS prompt | OBSERVED_RUNTIME under QEMU/WHPX |
| `PSYCHO.BAT` launch from `C:\PSYCHO` | OBSERVED_RUNTIME |
| Codemasters splash and Psycho Pinball title menu | OBSERVED_RUNTIME; roughly 25 seconds; bounded at menu |
| Visible startup error before menu | NONE OBSERVED in captured screens |
| QEMU stderr interrupt-vector warning | OBSERVED; game impact UNKNOWN |
| `DOS4GW.EXE` companion present and hashed | CONFIRMED_STATIC / guest staging |
| External DOS4GW opened or loaded by `_P_.EXE` | UNKNOWN; no trace |
| DOS/4GW provider, DPMI/XMS/EMS calls or LE handoff | UNKNOWN; not instrumented |
| Exact DOS/BIOS calls and runtime resource file reads | UNKNOWN; not instrumented |
| Video mode/registers, keyboard route, timing, audio, gameplay and writes | UNKNOWN; not tested |
| DOSBox-X run/debug trace | NOT RUN; equivalent isolated guest boundary unavailable |

These are findings about the identified local archive bytes in a single bounded reference setup, not an authenticity claim or ProtoOS compatibility claim. No permanent execution architecture or compatibility functionality is selected.
