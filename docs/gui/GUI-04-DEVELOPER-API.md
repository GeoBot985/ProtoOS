# GUI-04A Runtime Developer Notes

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

## GUI-04A boundaries

The hosted builder API is routed through this runtime. The native `InteractiveDesktop` still uses its existing direct Counter/Calculator/Editor paths; their migration is GUI-04B. Window creation, stacking, focus, hit testing, input decoding, compositor scheduling, OS resource authority, and process isolation remain outside this runtime. Capability values are documentation metadata and do not grant or enforce authority.

See `GUI-04-RUNTIME-DESIGN.md` for baseline analysis and `GUI-04-IMPLEMENTATION-REPORT.md` for tested scope and limitations.
