# ProtoOS GUI-00 — Developer API Proposal

**Status:** Experimental reference; no permanent ABI approved.
**Source:** The runnable Rust prototype is `gui/`; its names and fixed-capacity data model are provisional.

## Goal

A simple application defines its interface and meaningful callbacks. The toolkit owns painting, event routing, focus, resize invalidation and cleanup. Ordinary applications do not write a window-procedure/message-dispatch loop. Custom drawing and explicit invalidation remain available through the same renderer.

## Runnable Rust prototype

`gui/examples/hello.rs` uses the current fixed-capacity API:

```rust
let mut app = Application::<4>::new(
    "org.protoos.hello", "Hello ProtoOS", Rect::new(20, 20, 420, 260)
)?;
app.label("Welcome to ProtoOS")?;
app.button(1, "Close")?;
app.render(&mut surface, Theme::BLUE);
let action = app.handle(close_event, Theme::BLUE);
```

The host example constructs a pixel surface because no native process/window service exists yet. An eventual ordinary application should not construct a framebuffer or call `render`; a proposed convenience surface is:

```rust
let mut app = gui::App::new("org.protoos.hello");
let window = app.window("Hello ProtoOS");
window.column(|ui| {
    ui.label("Welcome to ProtoOS");
    ui.button("Close", app.quit);
});
app.run();
```

That pseudocode describes the desired 5–10-line experience. It is not implemented syntax, not a selected async runtime, and not a public ABI.

## Abstraction catalogue

| Abstraction | Proposed responsibility | Prototype status |
|---|---|---|
| `Application` | Stable application identity, app-owned state, window creation and action delivery. | Small fixed-capacity Rust view prototype; no process identity. |
| `Window` | Stable role/identity, title, normal bounds/state, visibility and close/move/resize events. | Bounded manager and a one-window host view. |
| `Widget` | Label, button, input, menu or custom canvas behavior/state. | Label, button, ASCII text input and custom draw callback. |
| `Container` / `Layout` | Row, column, grid, stack, padding, spacing, flex and min/max bounds. | Fixed-slice row/column/grid helpers; advanced nested builder not implemented. |
| `Button` | Focusable, hover/pressed/disabled style and activation event. | Focus/pressed state and semantic `Action::Activate`. |
| `Label` | Read-only text. | Basic 5×7 ASCII bitmap font. |
| `TextInput` | Editable text model, cursor/selection and keyboard events. | Bounded 64-byte ASCII edit buffer; no cursor navigation or Unicode. |
| `Menu` | Keyboard/pointer navigation and semantic commands. | Design only. |
| `Canvas` | App-owned drawing callback, clipping and explicit invalidation. | Bounded surface callback. |
| `Event` / callback | Semantic input, resize, close and task notices. | Fixed-size typed event and action enums. |
| `Task` / future | Start, progress, completion, error, cancellation and cleanup. | UI-side bounded lifecycle state tracker; no worker executor. |
| `Theme` / style | Data-only colors, metrics, fonts and visual states. | Two built-in static data themes, state lookup. |
| `WindowKey` / geometry | Stable app identity + window role; optional placement memory. | In-memory fixed-capacity geometry store. |

## Layout and progressive complexity

Ordinary controls use automatic row/column/grid distribution, padding, spacing and flex sizing. Absolute `Rect` remains available for games, canvas content and the current prototype. The layout helpers accept caller-provided output slices, validate capacity and do not allocate.

The simple API is retained and event-driven. The advanced API exposes a borrowed bounded surface, custom drawing callbacks, raw semantic input and explicit invalidation. Both use the same pixel formats and renderer. This does not introduce two rendering engines.

## Example applications

- **Hello:** one window, welcome label and close action (`gui/examples/hello.rs`).
- **Calculator:** four-function 4×4 grid, application-owned display/model state (`gui/examples/calculator.rs`).
- **Text editor:** text field, keyboard event and save action placeholder (`gui/examples/editor.rs`). File I/O and a full editor are deliberately absent.
- **Custom canvas:** bounded custom drawing callback (`gui/examples/canvas.rs`).

The examples render in a hosted buffer. Only the desktop composition itself is additionally integrated with the QEMU framebuffer. Hosted interaction proves the library state/action path, not native app-process isolation.

## C interface direction

A future C interface may wrap opaque app/window/widget handles and semantic event callbacks after ownership, lifetime, error, cancellation and versioning semantics are approved. This milestone does not export a C ABI or assume Rust trait objects cross process boundaries.
