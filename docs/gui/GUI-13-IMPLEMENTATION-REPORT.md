# GUI-13 — Implementation and Evidence Report

**Disposition: PREPARATION COMPLETE; RUNTIME BLOCKED by unavailable isolation tooling.**
**Branch:** `codex/gui-13-psycho-reference`
**PR:** [#33 — GUI-13: Psycho Pinball reference runtime analysis](https://github.com/GeoBot985/ProtoOS/pull/33), draft
**Integrated baseline:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f`
**Specification-first commit:** `92cd594ee17f7a11217f21018d8354edc4be3403`
**Implementation source SHA:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` (no code changed in GUI-13)
**Evidence/report commit:** `e39985c0f26b012be8fc4ee89e389b6813cd12e0` (documentation/evidence only; PR metadata is recorded in the follow-up report edit).

## Result

GUI-13 confirmed the existing archive fingerprint and prepared a bounded reference setup and runtime analysis record. The archive remains an unverified local specimen; its filename/hash do not authenticate a commercial release. No installer or game binary was executed. Runtime requirements therefore remain unknown, and no runtime-dependent conclusion is upgraded from the GUI-12R static evidence.

The reference run could not safely start because this host has no DOSBox-X executable and no Windows Sandbox. Hyper-V VM enumeration is denied by host policy. QEMU is installed, but the available workspace contains no guest OS disk/image suitable for an isolated Windows VM; the existing ProtoOS BIOS build artifacts are not such a guest. WSL Ubuntu is stopped and was not used because its host integration does not establish the no-network/no-shared-writable-host isolation required by the specification.

Per the isolation gate, execution stops at preparation. No new package or emulator was installed, no host configuration was altered, and the archive was not extracted or run during GUI-13. The original archive remains untouched.

## Baseline, decisions, and scope

Remote `main` was verified at `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f`; PR #32 is merged with head `9ac394e11ca10b3cf41ebbfb0003e68ea235b922`. The GUI-13 branch descends from that exact integrated baseline, with the specification as its first branch commit. No architecture contracts or implementation code changed.

Applicable decisions: AD-003 (isolation), AD-005/AD-009 (bounded evidence-led prototype), AD-006 (selective compatibility), AD-008 (core/auxiliary boundary), and AD-011 (claim-specific evidence). Open questions OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. The comparison of interpreter, native guest, and hybrid approaches is analysis only; it selects no architecture.

## Acceptance gates

| Gate | Result | Evidence / limitation |
|---|---|---|
| G0 — Baseline | PASS | Exact integrated `main` and merged PR #32 verified; isolated branch; spec committed first; no contract changes. |
| G1 — Environment | PARTIAL | Local archive SHA reverified. No disposable isolated VM/Sandbox or DOSBox-X build is available, so DOSBox-X cannot be pinned and runtime staging is not performed. |
| G2 — Startup | BLOCKED | No launch attempted. Running in the ordinary Windows session would violate the specification's stop condition. |
| G3 — Extender | PARTIAL / UNKNOWN | GUI-12R static LE/DOS/4G evidence retained. External-versus-embedded DOS4GW relationship and transition remain unresolved. |
| G4 — DOS services and files | BLOCKED | No runtime logs; all runtime service and file-open claims remain unknown. |
| G5 — Graphics and interaction | BLOCKED | No runtime screen, mode, keyboard, or timing observation. |
| G6 — Compatibility and architecture | PARTIAL | Matrix preserves static facts and labels runtime requirements unknown; three execution approaches compared without selection. |
| G7 — Verification and evidence | PARTIAL | Source-pinned preparation evidence and SHA manifest; all 13 focused DOS inspector tests pass. Game runtime remains blocked; no GUI/kernel changes. |

## Commands and results

| Check | Result |
|---|---|
| `git ls-remote origin refs/heads/main` | PASS — `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` |
| `git merge-base --is-ancestor 1ef2dde... HEAD` | PASS — integrated baseline is an ancestor of GUI-13 branch |
| `gh pr view 32 --json ...` | PASS — PR #32 merged; expected GUI-12R head recorded |
| `Get-FileHash -Algorithm SHA256 ...Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip` | PASS — `FE6D039D5BEF2DD43D87C89B5DE656AB883EA089F2469B7508E5E6451097038C` |
| DOSBox-X executable lookup | NOT AVAILABLE |
| `Test-Path C:\Windows\System32\WindowsSandbox.exe` | False |
| `Get-VM` | BLOCKED — host authorization policy denied enumeration |
| QEMU executable lookup | PASS — installed at `C:\Program Files\qemu\qemu-system-x86_64.exe`; no suitable guest image found in the project workspace |
| `wsl --list --verbose` | Ubuntu-24.04 is stopped; not used as a substitute isolation boundary |
| `python -m unittest discover -s tools -p 'test_dos_executable_inspector.py' -v` | PASS — 13 focused inspector tests; output retained in evidence |
| Game runtime / native QEMU acceptance | NOT RUN — no safe DOSBox-X isolation environment; GUI-13 changed no ProtoOS code |
| GitHub Actions | Disabled globally; all 11 workflows report `disabled_manually`; no GUI-13 run reported |

## Evidence, measurements, and limits

Machine-readable environment, archive verification, candidate DOSBox-X config, runtime result, matrix, and manifest are under `docs/gui/evidence/gui-13/`. The config is explicitly a proposed template, not a validated DOSBox-X configuration: no DOSBox-X version is present to validate settings against. No game files were extracted into this branch. Commercial binaries/assets remain outside Git.

No RAM high-water, power, latency, frame-rate, or gameplay measurements exist. Do not treat `NOT_OBSERVED` as evidence of absence. No QEMU OS acceptance run is relevant because GUI-13 changed no ProtoOS implementation. **NOT APPLICABLE — no kernel/boot path is in scope.**

## Next bounded step

Provide or authorize a disposable guest with DOSBox-X installed, networking disabled, no shared writable host directories, and only a disposable copy of the hash-verified archive. Then resume at the initial startup phase with an externally enforced timeout and the candidate configuration, recording the actual DOSBox-X build and executable SHA before launch. This report does not authorize architecture or implementation changes.
