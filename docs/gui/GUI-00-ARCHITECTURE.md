# ProtoOS GUI-00 — Architecture Proposal

**Status:** Experimental proposal; not a permanent architecture contract
**Baseline:** `codex/retro-r11-le-execution` at `0956a012e19eb6c5dbaf83d48842dcf85b2b1bf6`
**Applicable decisions:** AD-001, AD-002, AD-003, AD-004, AD-005, AD-007, AD-008, AD-009, AD-010, AD-011, AD-014, AD-015. No ADR or open question is changed here.

## G0 — Repository and integration inventory

The bounded x86-64 BIOS/QEMU boot already receives optional `BootInfo.framebuffer` metadata. `kernel/core/src/main.rs` captures that mapping before switching to ProtoOS page tables; `arch/x86_64/paging.rs` has a guarded, supervisor-writable, NX framebuffer mapping path used by R6/R7. R6 validates range, allocator ownership and mapping permissions before writing; its report records a 1280×720 QEMU display and PS/2 controller. R6 also polls a limited PS/2 keyboard path. R7 provides a bounded indexed VGA specimen, but that surface belongs to the DOS experiment and is not a native widget toolkit.

There is no reusable native application window manager, general input event service, native framebuffer abstraction, application task runtime, or saved window geometry. M-03 has timer/scheduler mechanisms, but this GUI goal must not expand them. The existing bootloader image builder accepts a per-image framebuffer size request. The renderer can therefore be attempted through a dedicated `gui` feature using the existing bootloader buffer and page-table checks, without changing the default boot mode or adding a boot protocol.

**G0 result: PASS.** The source inventory identifies a bounded native framebuffer path. PS/2 keyboard handling is device-specific polling rather than a blocking kernel event source. No approved architecture change is needed. If the mapped framebuffer is absent or has an unsupported format, the GUI experiment rejects or remains hosted; it does not invent a replacement display architecture.

## Comparative mechanisms

| System | Useful established mechanism | Cost or compatibility baggage for ProtoOS | Relevance to this proposal |
|---|---|---|---|
| Win32/GDI | System-owned windows, controls, input dispatch and invalid-region painting; applications paint in response to scheduled update messages. | Window procedures, message queues, class registration and Win32-specific behavior would make the native API unnecessarily compatibility-shaped. | Keep automatic event dispatch and damage invalidation; do not copy its API or message ABI. [Microsoft painting](https://learn.microsoft.com/en-us/windows/win32/learnwin32/painting-the-window), [update regions](https://learn.microsoft.com/en-us/windows/win32/gdi/when-to-draw-in-a-window). |
| X11 | A display server owns and multiplexes display/input resources for multiple clients; client/server separation is well established. | A large general protocol, server behavior and historical extensions are excessive for the first GUI proof. | Keep one authority for placement, focus and physical output as a logical boundary; leave transport and process placement open. [X.Org concepts](https://www.x.org/guide/concepts/). |
| Wayland | Clients submit surfaces; compositor owns global placement and other clients' surfaces are not exposed to clients. | Protocol negotiation, buffer lifecycle and a separate compositor integration are premature without IPC and process boundaries. | Use surface-oriented ownership and server-controlled placement as design constraints, not as an adopted Wayland protocol. [Wayland protocol model](https://wayland.freedesktop.org/docs/book/Protocol.html), [architecture](https://wayland.freedesktop.org/architecture.html). |
| LVGL | Small embedded toolkit, styles, layouts, events and software-rendering path connected through explicit display/input adapters. | Its periodic timer handler drives refresh, input reads and timers; adopting it would add a C dependency and timer model before memory and idle behavior are measured. | Reuse the separation of toolkit from display adapter and its small-footprint lessons; keep ProtoOS Rust-first and event/damage-driven. [LVGL overview](https://lvgl.io/docs/open/getting_started), [basics](https://lvgl.io/docs/open/getting_started/learn_the_basics). |
| Dear ImGui | Concise widget calls, portable core and renderer/platform backends producing draw data. | Its primary target is tooling and a caller-driven frame loop; typical usage rebuilds UI each frame and expects a platform/renderer backend. | Keep a concise developer layer and explicit adapters; choose retained widget state and event-triggered repaint for ordinary desktop apps. [Dear ImGui](https://github.com/ocornut/imgui), [backend responsibilities](https://github.com/ocornut/imgui/blob/master/docs/BACKENDS.md). |

The proposed blend uses retained application/widget state with an event-driven API, bounded damage, and a surface renderer. It takes the strong hardware-ownership boundary from server/compositor systems without committing to a wire protocol or separate process. A frame-loop API can remain an optional advanced tool, not the required application model.

## Proposed logical boundaries

```text
Application state and concise Rust view API
        │ semantic events / state updates
Widget toolkit and automatic layout
        │ themed draw operations, invalidation
Window manager and compositor (logical authority)
        │ bounded surfaces / damage regions
Software renderer
        │ pixel-buffer adapter
Bootloader framebuffer + existing mapping checks
```

- **Application:** owns document/domain state and callbacks; requests windows, controls and optional tasks.
- **Toolkit:** owns widget interaction state, focus traversal, layout and style lookup; dispatches semantic events without an application-authored message pump.
- **Window manager:** owns stable window identity, visibility, normal/maximized state, position, size, stacking, focus and window lifecycle.
- **Compositor:** combines visible surfaces and repaints only invalidated regions. It does no work while there is no damage.
- **Renderer:** bounded drawing into a caller-provided byte buffer; no display, window or input policy.
- **Theme:** declarative data for metrics and visual states; behavior is independent of theme.
- **Shell:** owns desktop background, taskbar, Start control and wallpaper; uses the same toolkit and renderer as applications.
- **Platform adapters:** expose actual display/input capabilities and reject unsupported formats cleanly.

These are logical separations only. GUI-01/02 use a feature-gated kernel call path for the demonstration and host-side Rust library tests. This placement is a temporary experiment, not an approval that GUI services belong in the kernel. No application process isolation or IPC is demonstrated by a shared in-process framebuffer prototype.

## Boundaries and portability

The first renderer supports RGB888, BGR888 and XRGB8888 supplied surfaces. It does not retain a raw framebuffer pointer. A caller owns the buffer for the lifetime of the borrowed `Surface`; the kernel adapter constructs that borrow only after range, ownership and page-permission checks. Hosted examples allocate their own buffers. The first native display target is the existing BIOS bootloader/QEMU x86-64 framebuffer only. The pure renderer has no x86, QEMU, OS, filesystem, scheduler, GPU or third-party dependency, and builds without `std`.

The current frame/event API is a library prototype, not an application ABI. Stable IDs, resource delegation and external surface sharing remain unresolved under AD-003/AD-010/AD-015.

## Open implementation questions

- Separate window server/compositor process versus another isolated service placement; control and pixel-data transport (OQ-30/AD-014/AD-015).
- Public native GUI API and ABI evolution/versioning.
- Surface authority, sharing, revocation, quotas, and failure recovery under AD-003/AD-010.
- Display discovery, multi-display coordinates, scaling, color management, and rotation.
- Hardware-accelerated backends and when they justify their memory/power cost.
- International text, shaping, IME, accessibility, clipboard and drag-and-drop.
- Persisted geometry storage backend and user override rules.
- Blocking event wait, task scheduling, worker isolation and cancellation implementation.
- Framebuffer/keyboard/mouse device services outside the current QEMU prototype.

The prototype resolves none of these as permanent decisions. See `GUI-00-DECISIONS-AND-OPEN-QUESTIONS.md`.
