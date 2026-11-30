# ProtoOS GUI-00 — Decisions and Open Questions

This bounded GUI programme records proposals and implementation observations. It does not amend `ARCHITECTURE_DECISIONS.md` or resolve `OPEN_QUESTIONS.md`.

## Approved decisions respected

- **AD-001:** Rust-first; the renderer is safe Rust and `no_std`-checkable.
- **AD-002:** One shared foundation and interchangeable shell styling; both themes use the same renderer and widgets.
- **AD-003:** Applications must remain isolated; no isolation claim is made for this in-process prototype.
- **AD-004:** Demand-driven rendering; no periodic desktop paint loop or blanket app deferral.
- **AD-005 / AD-009:** A focused feature-gated prototype with explicit evidence, not an uncontrolled OS expansion.
- **AD-007:** Renderer is platform independent; native boot proof is x86-64 QEMU only.
- **AD-008:** GUI optional, not required for headless boot; this experiment reuses display support rather than adding broad core responsibilities.
- **AD-010 / AD-014 / AD-015:** Buffer borrows and temporary window/task state have bounded ownership; no general handles, IPC, service placement or process API is inferred.
- **AD-011:** Claims are separated into host-level code behavior and emulated-system framebuffer evidence.

## Prototype choices (not architecture approval)

- A mutable byte-slice `Surface` supports RGB888/BGR888/XRGB8888 with byte stride and safe clipping. It is a library detail for this proof, not a permanent pixel ABI.
- A small retained widget model and fixed-capacity manager are used to keep allocations absent and behavior testable.
- Static embedded data backs Classic and Blue themes until storage exists.
- The existing bootloader framebuffer is used only by a dedicated `gui` build mode after the existing page-table mapping has validated it.
- Hosted examples have a `std` boundary; the core package checks without `std` and has no third-party dependency.

## Remaining owner decisions

- Whether to adopt any persistent application GUI API or ABI, including C bindings.
- Whether window management/composition is a separate process/service or another placement, and the approved IPC/data-plane boundary.
- Application surface ownership/sharing/revocation/quota and compositor recovery.
- Native input event and wait contract; display service/device discovery.
- Persistent geometry storage, global user preferences and display identity.
- Async I/O, worker process/thread model, scheduling and cancellation semantics.
- Theme package format, external resource licensing and accessibility contract.
- Whether an x86-64 framebuffer experiment is enough to choose a later platform integration milestone.

OQ-16 graphics protocols, OQ-30 component/communication placement and AD-010 resource details remain open. No GUI-03, PR, merge, Actions run or later milestone is authorized.
