# ProtoOS GUI-00 — Events, Tasks and Responsiveness

**Status:** Hosted state/event proof plus native prerequisite assessment. No new scheduler or process architecture.

## Event path

The application describes controls and responds to semantic actions. The toolkit receives key, pointer, resize and close events, updates toolkit-owned focus/pressed/edit state and marks only the affected bounds dirty. Application code receives actions such as `Activate(id)` or `TextChanged(id)`; it does not draw synchronously from a hardware interrupt.

The fixed-size queue and `TaskTracker` are bounded hosted prototypes. They record start, clamped progress, success, error or cancellation and reject a second terminal result. An application/UI owner applies task notices to widget state. A real background executor, I/O service, deadlines, CPU-bound worker scheduling and cancellation cleanup are not implemented.

## Waiting and idle behavior

`Compositor::compose_if_dirty` calls the scene painter only when a full-screen or bounded rectangle has been invalidated. It performs one initial full render, then a single partial repaint after damage; no loop timer or mandatory 60 FPS refresh exists. The hosted API can be placed behind a blocking event-source abstraction, so the UI waits when the queue is empty instead of polling. The prototype does not provide a general async executor.

Native M-01 has no GUI-specific blocking input/event source. R6 demonstrates a limited PS/2 polling adapter, not a reusable blocking event service. Therefore the native GUI demo performs one render and halts the vCPU. It has no keyboard, mouse, drag or live theme-switch interaction. This is an explicit G7 limitation. Native CPU idle percentage is not claimed; only the one-shot renderer/compositor behavior is counted.

AD-004 remains respected: this proposal does not defer useful work or introduce a global timer policy. AD-012 remains unchanged; no scheduling decision is inferred from hosted callbacks.

## Hangs and isolation

One-process application UI plus optional background work is the desired normal model. The current in-process hosted and kernel experiment cannot show an independent compositor surviving a hung application. Doing so needs scheduling and process isolation/communication boundaries under AD-003, AD-014 and AD-015; those mechanisms remain open and are not implemented here.
