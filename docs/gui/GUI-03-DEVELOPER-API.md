# GUI-03 Hosted Application API

GUI-03 adds a runnable, hosted Rust convenience layer over the existing toolkit. A basic application supplies identity, window title, content and semantic actions; it does not allocate a framebuffer, select a pixel format, render widgets, or write an event loop:

```rust
let result = App::new("org.protoos.hello")
    .window("Hello ProtoOS")
    .label("Welcome!")
    .button("Close", AppAction::Quit)
    .run_with_events([
        Event::Key { key: Key::Tab, pressed: true },
        Event::Key { key: Key::Enter, pressed: true },
    ])?;
assert!(result.quit_requested);
```

The example is exercised by `api::tests::hello_application_runs_and_returns_semantic_action_without_framebuffer_code`. `App::run()` executes the hosted lifecycle and initial render with an empty event stream; tests or a host adapter can use `run_with_events()`. `run_with_runtime()` wraps that lifecycle with in-memory geometry restore/save keyed by application identity and role. The builder uses fixed-capacity widgets and returns explicit capacity/geometry errors. A lower-level canvas widget remains available for custom drawing.

**Boundary:** this is a hosted reference runtime backed by a temporary in-memory RGB surface and a deterministic finite event stream. It is not a native Windows/Linux window, OS application launcher, persistent geometry service, process API, syscall or permanent ABI. The native ProtoOS desktop currently uses the shared widget/window model for its internal demonstration windows; it does not launch an `App` as a separate native process. Callbacks are represented as semantic `AppAction` values, avoiding arbitrary callbacks from IRQ context.

## Geometry example

The geometry test constructs a runtime, runs and destroys a Notes editor model at a resized placement, runs a separate Settings role under the same application identity, then recreates the editor. The editor restores its own resized placement while Settings gets its own default. Storage is memory-only and does not survive process/runtime destruction.
