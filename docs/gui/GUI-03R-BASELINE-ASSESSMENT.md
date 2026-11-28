# GUI-03R G0 — Baseline Assessment

**Inspected base:** `codex/gui-03-interactive` at `37881f0309c017154ea8244fa0a3b01e918679f5`.
**Result:** PASS — bounded corrections are tied to concrete source paths; no ADR change is required.

## Reusable components

- `renderer.rs`, `damage.rs`, `theme.rs`, `layout.rs` and `geometry.rs` provide platform-neutral primitives.
- `window.rs::WindowManager` owns placement, focus, stacking, visibility and window lifecycle; the native scene already consumes its visible ordering.
- `app.rs::Application` supplies retained labels/buttons/text input/canvas with semantic events and dirty state. `api.rs::App` wraps a hosted memory-surface execution path.
- `input.rs` has an allocation-free IRQ queue and a single-vCPU PS/2 decoder. `kernel/.../gui.rs` limits device-vector/PIC setup to GUI mode and blocks with `sti; hlt` when idle.

## Demonstrated coupling and divergence

- `desktop.rs` is 1,371 lines and owns shell behavior, pointer capture, title/taskbar controls, scene drawing, text/counter state, calculator arithmetic, editor contents and hard-coded IDs for Welcome, Settings, Calculator, Editor and About.
- `activate_control`, `keyboard_controls`, `draw_managed_window`, `task_title`, `start_menu_item` and `calculator_controls` branch on individual IDs or control kinds. Adding a new app/control therefore edits shared desktop code.
- Native windows use direct app-specific drawing in `draw_managed_window`; `api::App` independently builds `app::Application`, renders into a newly allocated host buffer, and dispatches a finite event stream. The same app definition cannot currently run through both paths.
- `WindowManager` identifies a window only by `WindowId(u16)`, while `GeometryStore` keys application and role but has no instance identity. Desktop controls and capture also carry the window ID directly. App identity, app instance and window role are not represented end-to-end.
- Common button drawing exists in `app.rs`, but the native desktop separately lays out/hit-tests/draws controls, and native text editing stores another fixed byte buffer in `InteractiveDesktop`.

## Source-supported correctness risks

1. `Ps2Decoder::decode_mouse` casts each movement byte to `i8` and ignores packet sign bits 4/5. A data byte with bit 7 set but a clear sign flag is consequently interpreted in the wrong direction; sign-flagged zero and representable 9-bit boundary values are not reconstructed. The three-byte decoder drops non-sync bytes only when seeking a packet start; queue overflow resets the decoder, but malformed/interleaved partial packet recovery has no focused tests.
2. `KeyboardState` stores Ctrl and Alt as single booleans although Set-1 distinguishes left/right with `E0`; releasing one side can clear a modifier still held on the other. `E1` Pause handling is not a complete sequence state.
3. `WindowManager::next_z` saturates at `u32::MAX`, after which newly focused/opened windows can tie and lose deterministic top-order semantics. Opening focuses without damaging the formerly focused decoration. Pointer capture is separate desktop state, so lifecycle/reset transitions need an invariant test.
4. Fixed arrays are sized inconsistently for the requested exercise: desktop visible ordering is eight, while app/geometry/window capacities are separately hard-coded. Damage overflow correctly falls back to full-screen but overlap/20-window behavior is not tested.

## Bounded correction plan

1. Add packet-edge, modifier-pair, reset and queue-overflow tests, then correct PS/2 signed movement and keyboard side-state without changing semantic app keys.
2. Harden window z-order/focus/restore/capture behavior; add deterministic multi-window lifecycle and overlapping-scene tests.
3. Add a shared, fixed-capacity application-definition/runtime layer in the GUI crate. Keep application state/behavior in per-app modules and registration in one app catalog; make native desktop and hosted runtime call the same model/event/render operations.
4. Move shell, generic input/window interaction, app registry/runtime and scene painting into cohesive modules. Do not create OS process, ABI, IPC or service-placement decisions.
5. Add Counter as an independent app module, migrate Calculator and Editor behavior into app modules, use common widgets/state updates, then test hosted/native parity and 20-window lifecycle.
6. Run focused unit tests, one native GUI QEMU sequence and the unchanged headless validator. Record only actual evidence; leave unrelated Retro, storage and full regression matrices untouched.

## Governance boundary

AD-002 requires one shared optional GUI foundation but does not select a toolkit/API. AD-008, AD-014 and AD-015 do not place the experimental desktop/application runtime in a permanent kernel/service boundary. OQ-16 (graphical/input protocols), OQ-30 (detailed communication/placement), OQ-3 (native API/loading) and OQ-5 (scheduling mechanisms) remain open. GUI-03R may refactor this experimental Rust library and its GUI-only demonstration path; it does not promote its registry, identifiers, widget format, event representation or execution placement into contracts.
