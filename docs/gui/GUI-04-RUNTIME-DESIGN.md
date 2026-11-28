# GUI-04 G0 — Unified Application Runtime Design

**Status:** G0 design complete; implementation is limited to GUI-04A.  
**Baseline branch:** `codex/gui-03-interactive`  
**Baseline SHA:** `3202f593de7e75c926844bb9a925182b668bda8e`  
**GUI-03R integration:** PR #18 is merged into the baseline branch.  
**Scope boundary:** experimental in-process GUI library; this document defines no permanent OS application contract.

## 1. Findings from the baseline

The shared application metadata registry is `gui/src/applications.rs` (`ApplicationDefinition`, `BUILTIN_APPLICATIONS`, and `definition`). It supplies stable numeric IDs, identity strings, titles and Start-menu labels to both `api::App::from_definition` and the native desktop Start/taskbar path. It does not construct or own application instances.

The hosted convenience runner in `gui/src/api.rs` builds one retained `app::Application` view from a builder, renders into a temporary RGB surface, processes a finite event iterator, and returns semantic actions. At baseline it has no live-instance identity, event queue, close/reuse lifecycle or association with a native `WindowId`. Its `WindowGeometryRuntime` stores only memory-only geometry keyed by application identity and role.

The native `InteractiveDesktop` in `gui/src/desktop.rs` owns one `TextEditorApplication`, one `CalculatorApplication` and one `CounterApplication`. `control_at`, `activate_control`, `key_down`, `draw_interactive_scene` and `draw_managed_window` contain application-specific decisions. Calculator and Editor presentation are drawn directly in the desktop. Counter alone owns a retained `app::Application` view and is exercised through the same Counter behavior model by hosted tests and the native shell. Native windows use fixed IDs (`WELCOME` through `COUNTER`); `open_demo` focuses/restores the same ID instead of creating a separate instance.

The retained widget/view implementation is `gui/src/app.rs::Application`, with fixed widget capacity, per-view pressed/focused/input state, dynamic labels and semantic `Action`s. `gui/src/window.rs::WindowManager<N>` separately owns bounded window geometry, stacking, focus, visibility and close lifecycle; its `WindowId` is a `u16` wrapper. Input decoding is in `gui/src/input.rs`; normalized key/pointer/task events are in `gui/src/event.rs`. Rendering, surfaces and damage are in `renderer.rs`, `shell.rs` and `damage.rs`.

## 2. GUI-04A design

Add `gui/src/runtime.rs` as a generic, `no_std`-compatible owner of application definitions and live instances. The runtime is parameterized by one application-model type and fixed capacities for definitions, instances and queued events. It has no Counter, Calculator or Editor fields or branches. Adapt the existing hosted `App::run_at_bounds` loop in `gui/src/api.rs` to use this same registration, instance, event queue, dispatch outcome and rendering path, so GUI-04A does not leave a second hosted event runtime behind.

Each runtime definition wraps the existing `ApplicationDefinition` metadata and adds a declared capability bitset plus a bounded factory function. The factory constructs one application-owned model and its initial view/state. GUI-04A registers the existing Counter metadata and model as the reference implementation; later application migrations can use the same runtime without changing its lifecycle machinery.

An application model implements a small runtime-facing trait: handle one normalized `Event`, return a semantic `ApplicationOutcome`, update its content bounds, and render its content into a supplied `Surface`. The runtime does not expose framebuffer memory, hardware input, IRQ callbacks or OS calls. It returns outcomes to its caller; callers decide how to apply a title change, close request or repaint to the window manager/compositor.

`ApplicationRuntime<S, D, I, Q>` stores:

- A fixed array of at most `D` registered runtime definitions.
- A fixed array of at most `I` optional instance slots.
- For each live slot: the definition ID, a generation-bearing `InstanceId`, optional associated `WindowId`, current window title, application-owned state/view, and a fixed ring queue of at most `Q` normalized events.
- A monotonically advanced slot generation. Closing an instance clears its queued events and drops its state. A reused slot receives a new generation; a slot at generation exhaustion is retired rather than allowing a stale ID to become valid again.

The instance ID is an opaque `(slot, generation)` value. Runtime APIs validate it before reading or mutating state. A window can be associated with at most one live instance, `WindowId(0)` is rejected, and runtime lookup supports both instance-to-window and window-to-instance resolution. Window creation, stacking, focus and decorations remain the window manager's responsibility; GUI-04B will connect this association to native window lifecycle.

Event delivery is bounded and two-step: the host queues normalized events for a valid instance, then asks the runtime to dispatch one pending event outside IRQ context. Closing with queued events destroys the instance and reports how many pending events were discarded; those events can never be delivered to a replacement instance. Application construction and dispatch errors are returned explicitly and do not mutate unrelated slots.

Outcomes report state change, view invalidation, optional title update and close request. No-action is representable without an allocation or callback. Capability declarations are metadata for this experiment; this stage does not grant OS authority or implement capability enforcement.

## 3. Responsibilities and event flow

For GUI-04A, the reusable library path is:

```text
normalized Event -> runtime instance lookup -> bounded per-instance queue
                 -> application model/widget view -> ApplicationOutcome
                 -> caller applies repaint/title/close request
```

The window manager remains responsible for hit testing and focus. The runtime receives events already selected for a target instance. The widget model owns control interaction state; application logic owns domain state; the runtime owns identity, registration, instance lifetime, association and delivery. No runtime handler executes arbitrary application code in IRQ context.

The native shell still follows its existing direct branches during GUI-04A. This is intentional staging: the hosted runner and a two-instance Counter test use the reusable runtime foundation, while GUI-04B is the authorized stage to migrate Counter, Calculator and Editor in the native shell and remove their desktop-specific behavior. GUI-04A does not claim that the overall GUI-04 primary objective is complete.

## 4. Error and capacity behavior

The runtime reports explicit errors for unknown definitions, duplicate registration, full definition/instance capacity, invalid or stale instance IDs, invalid/duplicate window associations, full event queues, construction failure and application event failure. Registration or failed construction leaves existing definitions/instances untouched. A rejected event is consumed exactly once and surfaced as an error; it is not silently retried against possibly changed application state. Closing one instance drops only that instance's state and pending events.

GUI-04A tests will cover unknown and duplicate registration, definition/instance capacity, two independent Counter states, correct instance/window lookup, duplicate and invalid association, per-instance event routing, close isolation, safe slot reuse and stale-ID rejection, pending-event discard, construction failure, dispatch failure, and recovery of unrelated instances after a failure.

## 5. Expected GUI-04A change set

- Add `gui/src/runtime.rs`: generic definitions, fixed-capacity registry/runtime, instance generations, event queues, associations, outcomes, errors and focused hosted tests.
- Update `gui/src/lib.rs`: export the runtime module.
- Update `gui/src/api.rs`: route hosted runner instances, event dispatch, semantic outcomes and repaint through the common runtime while preserving its public result and geometry behavior.
- Update `gui/src/applications.rs`: implement the runtime model adapter for the existing Counter model without changing Counter behavior.
- Add `docs/gui/GUI-04-RUNTIME-DESIGN.md` (this G0 design) and maintain `docs/gui/GUI-04-IMPLEMENTATION-REPORT.md`, `docs/gui/GUI-04-DEVELOPER-API.md`, and `docs/PROJECT_STATUS.md` with the GUI-04A evidence.
- No `kernel/`, `gui/src/desktop.rs`, window-manager policy or architecture decision changes are expected in GUI-04A. If an implementation need contradicts this list or requires a permanent contract, stop for owner direction.

## 6. Existing verification to preserve

GUI-04A ran the full hosted GUI crate suite (`cargo test --manifest-path gui/Cargo.toml --locked`, 47 passed), the library `no_std` check (`cargo check --manifest-path gui/Cargo.toml --locked --no-default-features`), and the pinned `x86_64-unknown-none` check. These preserve the existing window lifecycle, focus, damage/rendering, input and hosted API tests while adding runtime lifecycle tests. Native QEMU GUI interaction and broader M-01–M-04/S-01/Retro regressions are not GUI-04A acceptance requirements; they remain final integration-gate work. GitHub Actions were not run; see `GUI-04-IMPLEMENTATION-REPORT.md` for exact source SHA and output paths.

## 7. Architecture boundary

This implementation is an in-process Rust library experiment with fixed capacities and function-pointer construction. It is not a process launcher, executable loader, IPC mechanism, process-isolation facility, permanent application ABI, kernel display service or promise of unbounded application support. It does not decide whether future OS applications are processes or services, which app-facing ABI they use, how components are isolated, or how GUI services are placed. AD-002, AD-003, AD-004, AD-008, AD-010, AD-014 and AD-015 remain unchanged. OQ-3, OQ-5, OQ-16 and OQ-30 remain open.
