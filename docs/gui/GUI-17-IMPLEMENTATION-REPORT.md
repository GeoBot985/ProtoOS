# GUI-17 — Complete LE Relocation Feasibility

**Outcome:** `RELOCATED_COMPLETE_SYNTHETIC_SELECTORS` for the inspected Psycho Pinball image, under the two explicit object placements and hypothetical selector maps recorded below. The image was materialized and relocated only in bounded, private Python bytearrays. This is not evidence that the image is DOS/4GW-executable or that the selectors match DOS/4GW.

## Source and evidence pins

- Baseline: `4aa49d94aabad87ae7f674edbde79fe638567265`.
- Specification-first commit: `e79776a5c8644923b4b197e8535875dfc4206695`.
- Implementation commits: `c95c6f77e7b5f65b20ee7ffb26794b4ebedf16d2`, `abaf45cfbd48cfed1495bb0cf3731d744eea09b0`, `e3aeb147101f35b605f1eabb18cb9a2c1e2bed03`, and `46949aab2377226238f7c991a8ffa12dcae7f794`.
- **Final tested source SHA:** `46949aab2377226238f7c991a8ffa12dcae7f794`.
- Subsequent commits contain only reports and evidence. `docs/gui/evidence/gui-17/SHA256SUMS.txt` pins those artifacts.

The commercial archive hash is `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`; `_P_.EXE` is 487,871 bytes with SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`. Both stayed outside Git. The evidence generator rechecks these hashes before analysis.

## Implementation

GUI-17 adds `tools/le_complete_relocation.py` as a separate planning, verification and application path that consumes the existing GUI-15 layout and GUI-16R decoded stream. It accepts only the complete specimen forms: internal `OFFSET32`, internal `selector16`, and exactly paired cross-page `OFFSET32`. It rejects incomplete coverage, unsupported flags/types/pages, invalid targets, invalid selector assignments, overlap, range overflow, malformed pairs and over-budget buffers before applying writes.

The planner maps all records to object-relative destinations, consolidates each verified two-record page crossing into one logical operation, checks write conflicts, and proves every record is accounted for exactly once. The application materializes zero-filled object bytearrays, applies the preflighted writes, checks every output site against a separately resolved write map, and compares every untouched byte with the pre-relocation object. The combined before/after object payload cap is 8 MiB; this specimen used 425,763 bytes per object set and 851,526 bytes for the before/after sets. Python interpreter overhead and process peak memory were not measured.

The new synthetic fixture exercises `OFFSET32`, selector16, a four-byte two-page crossing, two placement maps, two selector maps, zero-fill, and entry/stack metadata retention. It is generated from source and no commercial content is included.

## Psycho Pinball result

GUI-16R's complete decode accounts for 15,700 records / source rows across all 88 page streams (117,860 record bytes). GUI-17 resolves the 15,693 `OFFSET32` records, including 13 exact cross-page duplicate representations, and all seven internal selector16 records:

| Measure | Result |
|---|---:|
| Records accounted | 15,700 |
| Unique `OFFSET32` writes | 15,680 |
| Merged cross-page record pairs | 13 |
| Selector16 writes | 7 |
| Total logical writes | 15,687 |
| Unsupported / unresolved records | 0 / 0 |
| Conflicts | 0 |

The image was relocated twice. Placement A uses object bases `0x00100000` and `0x00140000`, with selectors `{1: 0x28, 2: 0x30}`. Placement B uses bases `0x00500000` and `0x00540000`, with selectors `{1: 0x38, 2: 0x40}`. Object placement and selector assignment are independent inputs. Each result is `RELOCATED_COMPLETE_SYNTHETIC_SELECTORS`.

The independent pinned `sp00nznet/pcrecomp` parser (`tools/le/le_parse.py`, commit `c15bbe6280b61a04baa62157c71962578f8f2827`, SHA-256 `4fd5e119881e0502179b7dc6b040a4fac277a532e9ef0c110412d530b9b470d8`) produced the same placed objects and matched 425,749 bytes at each placement, excluding the seven two-byte selector destinations that its flat-image builder deliberately leaves to the runtime. Its expected `OFFSET32` record set contains 15,680 writes after its own page-crossing de-duplication. GUI-17's separately reconstructed write-set digest matches its production plan at both placements. The external parser cites IBM's LX document; it is independent DOS LE implementation evidence, not a normative LE specification.

The selector experiment writes the supplied value for each target object. The seven real records target object 2 and contain no target-offset field. The evidence establishes complete relocation only under the hypothetical maps above; actual DOS/4GW selector values and runtime equivalence remain unestablished.

## Verification and safety

At the tested source SHA, these local Windows suites passed:

- `py -m unittest discover -s tools -p 'test_le_complete_relocation.py' -v` — 18 passed.
- `py -m unittest discover -s tools -p 'test_le_fixup_decoder.py' -v` — 26 passed.
- `py -m unittest discover -s tools -p 'test_le_image_layout.py' -v` — 17 passed.
- `py -m unittest discover -s tools -p 'test_dos_executable_inspector.py' -v` — 13 passed.

The archive and executable hashes were rechecked after the experiment. The source bytes were unchanged, no relocated commercial object bytes were written to disk, and no executable mapping or instruction execution occurred. No QEMU, DOSBox or DOS/4GW runtime was started. No GitHub Actions ran; all 11 workflows remain disabled.

## Governance and disposition

This bounded host experiment respects AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011. OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. No loader ABI, selector allocator, GDT/LDT, process-memory model, kernel integration, DOS/4GW runtime or protected-mode execution mechanism was selected. RAM payload size is bounded as stated; power, latency and system-performance measurements were not in scope. **NOT APPLICABLE — no kernel/boot path is in scope.**

The practical result is a relocation-ready image under explicitly modeled placements and selectors, not an execution-ready process. A next experiment could gather runtime selector assignment evidence from a pinned DOS/4GW reference under the already approved isolation conditions; this report does not start it.
