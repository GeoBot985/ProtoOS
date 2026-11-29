# GUI-04 Experimental Runtime Developer Notes

The API in `gui/src/runtime.rs` is an experimental in-process Rust library interface. It is not a permanent ProtoOS application ABI.

## Runtime types

- `RuntimeDefinition<S>` combines existing `ApplicationDefinition` metadata, descriptive `ApplicationCapabilities`, and an optional bounded factory returning application state `S`.
- `RuntimeApplication` adapts application-owned state and presentation. Implementations handle a normalized `Event`, update content bounds, render to a supplied `Surface`, and report their current bounds.
- `ApplicationRuntime<S, D, I, Q>` has compile-time capacities for definitions (`D`), live instances (`I`), and queued events per instance (`Q`). Its arrays are bounded and the runtime itself does not allocate.
- `InstanceId` is an opaque slot/generation identity. Treat it as a handle and propagate stale-ID errors rather than storing or manufacturing its fields.
- `ApplicationOutcome` reports state/view changes, optional title changes, close requests, and an optional existing widget `Action`. The caller remains responsible for applying UI policy and window-manager effects.

## Minimal lifecycle

1. Construct `ApplicationRuntime` with the desired fixed capacities.
2. Register a `RuntimeDefinition::new(metadata, capabilities, factory)`.
3. Call `create_instance(application_id)` to construct state, or `create_instance_with` when adapting an existing host-created view.
4. Optionally associate a nonzero `WindowId` with `associate_window`.
5. Post normalized input using `post_event`, then call `dispatch_next` in ordinary host context. Queue producers do not execute application callbacks.
6. Render through `render_content` when the host chooses, applying `ApplicationOutcome` to its presentation policy.
7. Call `close_instance`; the result reports the associated window and discarded queued-event count.

The event ring is bounded and reports `EventQueueFull`. Dispatch consumes a rejected event exactly once and reports `DispatchFailed`. Closed handles become stale; a reused slot has a different generation. These are library error semantics, not OS-level isolation or scheduling guarantees.

## Native GUI-04B/04C integration

The native GUI uses the fixed-capacity `NativeApplication` enum as the runtime's state type. `ApplicationRuntime<NativeApplication, 4, 21, 8>` registers Counter, Calculator, Editor, and Notes Viewer factories in `gui/src/desktop.rs`; the enum delegates behavior and rendering to the corresponding application adapters in `gui/src/applications.rs`.

`InteractiveDesktop` owns the runtime and calls it through generic lifecycle operations. The runtime owns the authoritative instance/window association. The window manager remains the only authority for focus, stacking, geometry, visibility, minimize/restore, and damage. The desktop handles shell controls and window policy, routes normalized application input to the selected instance, dispatches outside interrupt context, and applies outcomes. Failed multi-step launches roll back the partially created window and/or instance; close discards that instance's queued events and makes its generation-bearing ID stale.

Notes Viewer is an in-memory, read-only example using the reusable `ListView` and `TextViewport` controls in `gui/src/widgets.rs`. Its state, input behavior, resize handling, and rendering remain in the adapter. The desktop's application dispatch is generic; it does not have Notes-specific event or rendering cases.

The `NativeApplication` enum, definition registry, and capacities are experiment details. Adding another adapter requires updating that bounded enum and registry; ordinary application event behavior and rendering belong in the application module. This is registry wiring, not dynamic plugin loading, and does not establish a stable application API or ABI.

## GUI-04A boundaries

The hosted builder API and the native Counter/Calculator/Editor instances use this runtime. Window creation, stacking, global focus, hit testing, input decoding, compositor scheduling, OS resource authority, and process isolation remain outside it. Capability values are documentation metadata and do not grant or enforce authority.

See `GUI-04-RUNTIME-DESIGN.md` for baseline analysis, `GUI-04B-INTEGRATION-DESIGN.md` for native integration and capacity analysis, `GUI-04C-EXTENSIBILITY-REPORT.md` for the Notes Viewer extensibility proof, and `GUI-04-IMPLEMENTATION-REPORT.md` for GUI-04B results and shared limitations.

## GUI-04D stress coverage

The 21 app-instance capacity is the remaining bounded window capacity after shell-owned windows. The GUI-04D host stress test fills every slot across all four registered app types, rejects one additional launch, and then runs 100 heterogeneous create/close cycles. Every cycle saturates the eight-event per-instance queue, checks overflow, closes with queued events pending, rejects stale generation handles, and verifies reused slots start with an empty queue and new generation. This is verification of the existing experimental runtime; it does not establish a permanent app ABI or plugin mechanism.

## GUI-05 usability additions

The reusable `TextViewport` now wraps at whitespace when practical, preserves hard line breaks (including blank trailing lines), and splits only overlong words at Unicode scalar boundaries. Its borrowed text, fixed-capacity state and scroll clamping remain bounded. The shell renders the focused taskbar item using the existing focused theme state. New application windows choose the least-overlapping position among a fixed candidate set, with deterministic tie-breaking; the window manager still owns final bounds, focus, stacking and clipping. These are implementation details of this GUI experiment, not new application API/ABI or architecture contracts. See `GUI-05-DESIGN.md` and `GUI-05-IMPLEMENTATION-REPORT.md`.

## GUI-06 desktop shell facilities

The shell's five desktop shortcuts are fixed entries in `gui/src/icon.rs`; the four app shortcuts resolve through the existing application registry, while About opens a shell dialog. `MenuModel` in `gui/src/menu.rs` is fixed-capacity and shared by Start and desktop context menus. `Dialog` in `gui/src/dialog.rs` is a single modal overlay slot owned by `InteractiveDesktop`; it is not an application instance. The desktop shell handles selection, shortcut double-click timing, shell actions, menu/dialog priority, and focus policy. The existing window manager retains authority over app windows and the existing runtime remains the only app launch path.

The native GUI reports the bootloader's actual framebuffer dimensions and stride. Do not treat QEMU device mode requests as evidence of the mode selected by the current BIOS bootloader. The tested path selected 1280×720; the resolution probe and source investigation are documented in `GUI-06-RESOLUTION-REPORT.md`. These facilities remain internal experimental GUI implementation details, not permanent shell/widget contracts. See `GUI-06-DESIGN.md` and `GUI-06-IMPLEMENTATION-REPORT.md`.
