# ProtoOS GUI-04 — Unified Application Runtime

**Status:** GUI-04B through GUI-04D acceptance is complete on the preserved stacked review branches. GUI-04D passed at tested source `f7bdc9a52ff95f1fa4a6567f45169a722651ea44` on `codex/gui-04d-acceptance`. See [`GUI-04D-ACCEPTANCE-REPORT.md`](GUI-04D-ACCEPTANCE-REPORT.md) and its source-attributed evidence. All changes remain unmerged pending independent review.
**Implementation branch:** `codex/gui-04b-native-runtime`
**GUI-04A reviewed base:** `c4484ad5c5258808b76ac42df808de5ae072c071`
**GUI-03 integration baseline:** `3202f593de7e75c926844bb9a925182b668bda8e`
**Tested implementation source SHA:** `7c5d4ff90e185e4d32f99c9b91efd646033bbeb6`
**Execution environment:** Native Windows 11 x64 / QEMU 11.1.0 experimental acceptance evidence. This does not claim equivalence with Ubuntu/QEMU 8.2.2.

## Result

Counter, Calculator, and Text Editor now run as separate instances through one fixed-capacity `ApplicationRuntime<NativeApplication, 3, 21, 8>`. The desktop performs generic launch, association, focus, event forwarding, dispatch, rendering, close, and rollback operations. Application behavior and content rendering live in the application adapter module. The window manager remains authoritative for focus, stacking, visibility, geometry, and damage. The runtime is an in-process experiment, not a permanent application ABI.

The native acceptance sequence verified two independent Counter instances, two Calculator instances, and two Editor instances; arithmetic and editor state isolation; focused-input routing; movement; minimize/restore; close cleanup; continued operation of sibling instances; themes; exposed-region redraw; and stable idle behavior. The unchanged headless boot path also passed.

### GUI-04A foundation retained

The inherited GUI-04A runtime provides bounded definition registration, generation-bearing instance IDs, per-instance event queues, optional window associations, dispatch outcomes, stale-ID rejection, and close cleanup. Its hosted `App::run_at_bounds` path uses the same registration/instance/queue/dispatch/render lifecycle. GUI-04A's historical implementation source was `1d86167ef815dc072c55303f5c530a4aca689a76` and its 47-test/no_std evidence remains under `docs/gui/evidence/gui-04/`; those historical counts are distinct from the 52 current GUI tests run for GUI-04B.

## Implementation and review findings

- `gui/src/runtime.rs`: fixed-capacity instances and queues remain the sole application/window association authority. Runtime construction now uses a const empty-slot initializer.
- `gui/src/applications.rs`: a bounded enum adapter delegates Counter, Calculator, and Editor events and rendering to application-owned models.
- `gui/src/desktop.rs`: generic runtime integration and transactional launch/close handling replace the former singleton application state paths. Remaining application IDs, definitions, and the Calculator Start-menu launch mapping are registry/shell wiring only. Application business logic is not in the desktop. Window-manager policy and shell surfaces remain there.
- `kernel/core/src/arch/x86_64/gui.rs` and `kernel/scripts/verify_gui_qemu.py`: private experiment telemetry and fresh per-action semantic/framebuffer checks support native acceptance; no permanent kernel interface was added.

Launch rollback releases the instance if window creation fails and removes both window and instance if association/focus setup fails. Close removes the managed window and runtime instance, including pending events; an already-absent window still permits cleanup of an associated live instance. Stale generation-bearing IDs are rejected. Dispatch errors are contained to the target instance and do not redirect events to siblings.

### Initial double fault

The first GUI-04B QEMU boot double-faulted while constructing the runtime, before the input-ready marker. The original `core::array::from_fn` initializer built the 21-element runtime slot array through a runtime closure and a large temporary on the boot stack. The captured trace and symbolized frame pointed into the array initialization path. The correction added `InstanceSlot::empty()` and initialized the fixed array with `[const { InstanceSlot::empty() }; I]`, avoiding the runtime temporary. The boot stack size was not increased. The same GUI boot and input sequence then passed, and the final desktop state measured 13,648 bytes. This bounds the runtime object but is not a measurement of total stack headroom. The original failure log is preserved at `docs/gui/evidence/gui-04b/native-qemu/attempt-01/gui.serial.log`; the successful boot and later full interaction logs are beside it.

## Resource measurements

The source-relative `size_probe` records: `Event`/`Option<Event>` 20/20 bytes; `WindowManager<24>` 1,848 bytes; Counter/Calculator/Editor models 296/16/72 bytes; `NativeApplication` 296 bytes; `RuntimeDefinition<NativeApplication>` 72 bytes; and `ApplicationRuntime<NativeApplication,3,21,8>` 11,136 bytes. Its 21 per-instance queues hold 8 events each (3,360 bytes of event payload). Native QEMU observed `InteractiveDesktop` state at 13,648 bytes and the input IRQ queue at 544 bytes. The framebuffer was 1280×720×3 bytes (2,764,800 bytes). The final interaction snapshot reported two full-screen paints, 617 damage paints, 41 idle composition calls, 26,415,768 pixels written, 313 processed input events, and zero dropped input events. These are static object sizes and experiment counters, not total OS RAM, power, or performance claims.

The detailed static measurement is in `docs/gui/evidence/gui-04b/resource-measurement.txt`; the actual QEMU snapshot is in `docs/gui/evidence/gui-04b/native-qemu/final/result.json`.

## Verification

All code and tests below are attributed to source `7c5d4ff90e185e4d32f99c9b91efd646033bbeb6`.

| Activity | Result |
|---|---|
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | PASS |
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 52 passed, 0 failed |
| `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | PASS |
| `cargo +nightly-2026-11-08 check --manifest-path gui/Cargo.toml --locked --no-default-features --target x86_64-unknown-none` | PASS |
| Python verifier byte-compilation and `git diff --check` | PASS |
| Native GUI QEMU interactive acceptance | PASS — semantic assertions and visual framebuffer differences validated; QMP exit 0, no timeout |
| Unchanged headless boot path | PASS — debug-exit 33 and strict M-01/M-02 markers |
| M-01 | PASS — 3 cold QEMU boots |
| M-02 | PASS — 3 source-attributed runs |
| M-03 | PASS — 9/9 boots (standard, idle, fault; 3 each) |
| M-04 | PASS — 12/12 application boots; rollback injection 6/6 |
| S-01 G0 | PASS — 3 cold boots |
| S-01 FAT/corruption guest matrix | PASS — 21 cases × 3 cold boots |
| FAT host and `x86_64-unknown-none` checks | PASS — 8 host integration/mutation tests; freestanding check passed |
| Retro R5 | PASS — 3 positive boots and 9 bounded negative cases |
| Retro R6 | PASS — G0 plus 4 input/failure scenarios |
| Retro R7 | PASS — interactive VGA/keyboard run and clean unsupported-mode rejection |
| GitHub Actions | NOT RUN, as required |

The initial FAT host-test command omitted `S01_FIXTURE_DIR` and failed before exercising the mutation case. Re-running with the existing generated fixture path passed all 8 host tests. No acceptance rule or source was changed to resolve that invocation error.

Raw commands, environment, structured results, serial logs, QEMU stdout/stderr, screenshots, and SHA-256 manifest are in `docs/gui/evidence/gui-04b/`. Earlier failed attempts are retained under `native-qemu/` with their causes and corrections in its README. Regression test results are source-attributed in their JSON records.

## Architecture and remaining limits

This work respects AD-002, AD-003, AD-004, AD-008, AD-010, AD-014, and AD-015. OQ-3, OQ-5, OQ-16, and OQ-30 remain open. No architecture decision or open-question register was changed. There is no process isolation, executable loading, IPC, persistence, plugin loading, new kernel service, or permanent GUI ABI. QEMU evidence is experimental native Windows/QEMU 11.1 evidence only. No GitHub Actions were run, PR #19 was not merged, and `main` was not modified.

**QEMU boot path:** PASS for both the native GUI acceptance image and the unchanged headless M-01/M-02 baseline. This remains an experimental feature-gated kernel GUI path, not a production desktop OS.

## GUI-04D acceptance closeout

The GUI-04B/04C reports above preserve their original tested commit attribution. GUI-04D adds only the heterogeneous 21-slot, 100-cycle stress-test strengthening in `gui/src/desktop.rs`; complete GUI, headless, shared regression, resource and local Windows/QEMU evidence is attributed to `f7bdc9a52ff95f1fa4a6567f45169a722651ea44` in [`GUI-04D-ACCEPTANCE-REPORT.md`](GUI-04D-ACCEPTANCE-REPORT.md). This native experiment does not claim Ubuntu/QEMU 8.2.2 equivalence. No architecture contract changed, and `main` remains untouched.

GUI-04 is complete through GUI-04D. The follow-on bounded desktop usability work is recorded separately in [`GUI-05-IMPLEMENTATION-REPORT.md`](GUI-05-IMPLEMENTATION-REPORT.md), tested at `346595f00418a4232215c422ff89e87b1bb40c4c`; it does not change the historical GUI-04 source attributions above.
