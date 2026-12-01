# GUI-17 — Loader Readiness Assessment

**Tested source:** `46949aab2377226238f7c991a8ffa12dcae7f794`

## Readiness result

The inspected Psycho Pinball LE image is **relocation-ready only under the experiment's explicit model**: object placement addresses are supplied by the caller, and selector values are supplied by a separate caller-owned map. All decoded records in this specimen are accounted for and can be applied to bounded object buffers at two placements. A generated synthetic fixture also verifies deterministic relocations, zero-fill behavior, a cross-page continuation pair, selector writes, and entry/stack metadata retention.

This is not execution readiness. No selector allocator, descriptor-table layout, entry transition, DOS/4GW ABI, memory protection policy, page mapping model, exception path, interrupt behavior, or runtime ownership policy was selected or validated. The experiment does not execute bytes or validate a bootable loader.

## Evidence and resource bounds

See `docs/gui/GUI-17-IMPLEMENTATION-REPORT.md` and `docs/gui/evidence/gui-17/` for the pinned source, input hashes, parser reference, record accounting, placement runs, focused test output, and artifact manifest. Materialized object bytes are bounded to 8 MiB total for before and after images; the specimen uses 851,526 bytes per run excluding interpreter overhead. Peak process RAM, power, and timing were not measured.

## Next decision boundary

Any experiment that assigns real DOS/4GW selectors or performs an executable startup requires its own bounded scope and isolation conditions. This feasibility task authorizes no architecture, kernel, GUI, DOS16, or execution changes. AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011 remain respected; OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. **NOT APPLICABLE — no kernel/boot path is in scope.**
