# GUI-14 — Psycho Pinball DOS/4GW Startup Instrumentation

**Status:** Bounded experiments complete; runtime startup trace is partial. Draft PR requested for independent source/evidence review.

## Source and evidence pins

- Approved baseline: `30c50ed9c784ad4de52027f4061b8aff4f0af6cc`.
- Specification-first source commit: `7fc847abbd6c84a08431fbc34a34843f7e28943a`.
- No ProtoOS implementation source changed. Evidence/report changes are committed after the source pin; see Git history for evidence commit(s).
- Commercial binaries, extracted game files, full disk images, and substantial disassembly are not in the repository.

## Result

The original package reached the Psycho Pinball title menu in the A1 FreeDOS/QEMU guest. In A2, only the guest-local `DOS4GW.EXE` name was changed to `DOS4GW.OFF`; the same launcher failed immediately with `Stub exec failed: dos4gw.exe / No such file or directory`. This confirms a separate companion dependency for the observed startup path.

The highest supported execution classification is `MZ_ENTRY_OBSERVED`. The attempt did not observe DOS/4GW instructions, protected-mode entry, LE mapping, or the LE entry point. These remain unobserved and the handoff is `HANDOFF_UNRESOLVED`; no menu-based inference was used.

Targeted NDISASM and bounded byte/string inspection identify the MZ entry, candidate DOS memory/file calls, stub error text and LE metadata. These are static observations, not proof that each candidate instruction executed. QEMU WHPX `-d int,pcall` traces were empty. Detailed DOS, DPMI, XMS/EMS and loader traces were therefore not captured.

## Applicable decisions and open questions

The work follows AD-003 (isolation), AD-005/AD-009 (bounded independent prototype), AD-006 (selective compatibility), AD-008 (core/auxiliary boundary without placement assumptions), and AD-011 (claim-specific evidence). It makes no architectural choice and changes no permanent execution contract. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open beyond previously approved bounded work. The proposed LE validator is a recommendation only, not authorized implementation.

## Gate summary

| Gate | Result | Evidence |
|---|---|---|
| G0 | PASS | Correct `30c50ed9…` baseline, isolated branch/worktree, spec-first commit. |
| G1 | PASS | FreeDOS 1.4 media verified; offline read-only game transfer and disposable guest configuration recorded. |
| G2 | PASS | Controlled A1/A2 comparison; guest-local companion rename produced explicit stub failure. |
| G3 | PARTIAL | Bounded MZ entry, literals, candidate calls and LE fields recorded; no full control-flow reconstruction. |
| G4 | PARTIAL | QEMU `-d int,pcall` attempted, but WHPX logs were empty; runtime call coverage is unavailable. |
| G5 | PARTIAL | Highest supported stage is `MZ_ENTRY_OBSERVED`; runtime extender/protected-mode/LE handoff remains unresolved. |
| G6 | PASS | Compatibility implications, three unselected architecture alternatives and one narrow next experiment documented. |
| G7 | PASS | Source-pinned JSON, screenshots, raw QEMU stderr/empty trace files, manifest and verification notes are committed; no game payloads committed. |

## Verification performed

- Reverified the original archive hash before use; provenance remains unverified.
- Verified the official FreeDOS 1.4 LiveCD ZIP against its published SHA-256; recorded the extracted ISO hash.
- Validated and extracted the archive into a dedicated temporary directory with bounds/path checks; used a read-only transfer ISO.
- Ran two bounded QEMU/WHPX guests with a 120-second host watchdog, no network, no host shares/passthrough, read-only media and disposable overlays.
- A1 reached title menu and was manually stopped before the watchdog. A2 reached the explicit missing-companion error and was stopped after that first failure.
- Attempted QEMU `-d int,pcall`; both trace files were zero bytes. `-sandbox` was unavailable in this Windows QEMU build. No DOSBox-X execution was attempted without an equivalent isolated guest.
- NDISASM 3.02 targeted disassembly and bounded pattern scan completed; structured findings retain offsets and uncertainty.
- No ProtoOS host tests apply because implementation source did not change. No kernel or boot path is in scope.
- Evidence JSON validation, SHA-256 manifest verification and `git diff --check` are recorded in the evidence verification file after the evidence commit is prepared.

## Resource and performance evidence

The guest was configured with 512 MiB RAM and one vCPU. No host RAM peak, energy, timing benchmark or ProtoOS performance measurement was performed. The approximately 14-second A1 time to first visible result is an observation for this QEMU/WHPX configuration, not a performance claim.

## Scope and next question

No source functionality or architecture was implemented. One small host-only LE layout validator is proposed for a permissively licensed/self-authored fixture, subject to a separate owner authorization. The main QEMU boot path is **NOT APPLICABLE — no kernel/boot path is in scope**.
