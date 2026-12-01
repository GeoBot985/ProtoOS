# GUI-14 Compatibility Implications

**Evidence source:** GUI-14 source/spec pin `7fc847abbd6c84a08431fbc34a34843f7e28943a`; runtime and static evidence are versioned in `docs/gui/evidence/gui-14/`. This is an experiment report, not a loader, DPMI or execution contract.

## Findings and confidence

| Question | Finding | Confidence / limit |
|---|---|---|
| External extender | `DOS4GW.EXE` companion required for the observed startup path. | **Confirmed at companion-dependency level** by controlled A1/A2 comparison and explicit MZ stub failure. Actual DOS EXEC return and extender instruction stream untraced. |
| 386 protected mode | LE structure declares 386; DOS/4GW association makes protected-mode operation strongly indicated. | **Probable requirement**, runtime transition unobserved. |
| DOS and memory services | Stub contains candidate INT 21h memory, version and file operations. | Static candidates only. No runtime DOS, INT 2Fh, INT 31h, XMS or EMS calls captured. |
| LE handoff | LE metadata and entry fields are parseable. | Image mapping, relocation, selector setup and LE entry remain unresolved. |
| Visible startup | A1 reaches title menu; A2 fails when the companion name is unavailable. | Reproduced in bounded isolated guest runs; no claim about gameplay or other configurations. |

## Candidate execution approaches — no selection

1. **Extend the current DOS16 interpreter.** It aligns with the observed MZ/DOS entry, but this evidence already points toward an external 386 extender and LE image. Adding a DOS/4GW-compatible protected-mode path would be a substantial scope increase; a 16-bit interpreter alone is not a demonstrated sufficient route.
2. **Isolated native x86 guest execution.** Could reproduce legacy CPU and extender expectations in a containment boundary, but demands a safe guest/process boundary, memory ownership, I/O mediation and platform-specific x86 support. The experiment supplies no ProtoOS implementation or cost measurements.
3. **Hybrid loader and execution service.** Could keep file/format policy separate from CPU execution and DOS service mediation, but component placement and API are architectural questions. No evidence here chooses a privileged/service split or freezes an ABI.

No permanent loader, DPMI, DOS/4GW, process-execution or service contract is authorized by GUI-14. OQ-3 (permanent executable ABI/loading), OQ-4 (resource representation), OQ-6 (general memory mechanisms), OQ-23 (isolation implementation), and OQ-30 (service/IPC mechanisms) remain open beyond their previously approved bounded slices. AD-003's isolation intent and AD-005/AD-009's bounded prototype strategy remain applicable; AD-006 limits compatibility to deliberate targets; AD-008 does not decide placement; AD-011 requires claims to match evidence.

## One proposed next experiment (not started or authorized)

**Host-only LE image-layout validator for a small redistributable specimen.**

- **Objective:** verify LE header/object/page-map bounds and entry/stack references with malformed-file cases, without executing code.
- **Prerequisites:** separate owner authorization; a small self-authored or permissively licensed 386 LE specimen; parser scope and input limits fixed before implementation.
- **Pass:** valid specimen produces checked object/page ranges and entry/stack offsets; malformed offsets, overflows and truncated tables are rejected without out-of-bounds access.
- **Fail:** any accepted range exceeds input/object bounds, arithmetic wraps, or malformed input is accepted as a valid load plan.
- **Memory/execution boundary:** bounded host process and input cap; parser returns metadata only, allocates no guest address space, maps no executable pages and executes no instructions.
- **Risks:** LE subtleties may exceed a small validator; a valid fixture could bias interpretation toward one subset.
- **Exclusions:** no commercial binaries, no DOS/4GW implementation, no DOS calls, no ProtoOS loader or execution architecture, no kernel changes.

This recommendation tests the next strongest structural uncertainty without pretending to resolve the runtime handoff.
