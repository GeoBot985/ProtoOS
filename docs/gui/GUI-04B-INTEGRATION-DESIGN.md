# ProtoOS GUI-04B — Native Application Runtime Integration Design

**Gate:** G0 design complete; implementation may proceed through GUI-04B.6 only.
**Branch:** `codex/gui-04b-native-runtime`
**Base:** reviewed GUI-04A head `c4484ad5c5258808b76ac42df808de5ae072c071`
**GUI-04A tested implementation:** `1d86167ef815dc072c55303f5c530a4aca689a76`
**PR #19:** preserved, open and unmerged. `main` remains unchanged.

## 1. Current desktop paths

`gui/src/desktop.rs::InteractiveDesktop` currently owns singleton `TextEditorApplication`, `CalculatorApplication`, and `CounterApplication` fields. The shell's `ControlKind` contains Counter, Calculator, and Editor controls. `control_at`, `activate_control`, `key_down`, `keyboard_controls`, `draw_interactive_scene`, and `draw_managed_window` branch on the fixed IDs `COUNTER`, `CALCULATOR`, and `EDITOR`. `open_demo` reopens/focuses the same fixed ID, so the desktop cannot create a second instance. Counter's model uses the shared retained `Application` view; Calculator arithmetic and Editor text models live in `applications.rs`, but the shell currently interprets their controls and draws their content.

The existing `ApplicationRuntime<S,D,I,Q>` stores one `S` type per runtime. Its instance/window association is already bidirectional and stored in one place. `WindowManager<N>` owns window identity, bounds, stacking, visibility, focus and damage; it must continue to do so. Existing normalized input enters `InteractiveDesktop::handle` after decoding, and the native QEMU verifier injects PS/2 input through QMP.

Welcome, Settings, and About remain shell-owned surfaces. They may keep their existing fixed IDs and presentation. They are not ordinary runtime applications.

## 2. Heterogeneous runtime choice: application model enum

Choose **Option A**, a bounded `DesktopApplication` enum in the application-adapter layer (`applications.rs` or a small sibling module):

```rust
enum DesktopApplication {
    Counter(CounterApplication),
    Calculator(CalculatorInstance),
    Editor(EditorInstance),
}
```

The enum implements `RuntimeApplication` by delegating to each variant's application-owned behavior, bounds and renderer. Calculator and Editor instance wrappers contain their existing model plus only their per-instance presentation/input state. They do not call back into the desktop. Counter continues to use its existing retained widget view. Calculator and Editor rendering and control semantics move out of `desktop.rs` into their application adapter/model code; the desktop only sends normalized events and applies returned outcomes.

Option B would require a storage layout, alignment rules, function tables and safe initialization/drop logic for heterogeneous values. That increases unsafe/lifetime surface and duplicates what a closed, three-application experiment can express directly. The enum's measured size is 296 bytes on the pinned x86-64 Windows host because Counter's retained view is the largest variant. This bounded coupling is limited to this experimental GUI library and is not a plugin mechanism or permanent ABI.

## 3. Ownership, association and rollback

- **Application state, identity and queues:** `ApplicationRuntime<DesktopApplication, 3, 21, 8>` exclusively owns application instances, their generations, bounded event queues and the single authoritative `InstanceId` ↔ `WindowId` association.
- **Window and global desktop state:** `WindowManager<24>` remains authoritative for window existence, geometry, decorations' frame bounds, z-order, visibility, focus and close/minimize/restore state. It does not store an application-instance handle or a second identity map. The window's title is presentation metadata only.
- **Focus:** the window manager is the only focus owner. The desktop resolves its focused or pointer-hit window through `runtime.instance_for_window`. Application-local widget/editor focus remains inside that application instance.
- **Application events:** the desktop handles shell controls, title-bar controls, movement and resizing. It forwards normalized input targeted to a focused/hit-tested application window, then dispatches outside IRQ context. Pointer press/release capture remembers the same window and generation-bearing instance ID so focus changes cannot redirect a click.

Launch is a bounded transaction: construct an application instance; reserve a unique nonzero window ID; open the window; associate it with the instance; assign focus; invalidate the new frame. If window open fails, close the just-created instance. If association or explicit focus fails after open, close the new window and instance in reverse order and allow the window manager to restore its previous focus. A failed construction changes neither windows nor other instances. A failed launch produces an observable rejection, not an orphan instance/window.

Close first removes the managed window (releasing focus and adding damage), then closes the resolved runtime instance, which drops state and queued input and removes the association. If the manager reports that the window is already absent, still close a valid associated runtime instance; this is cleanup, not a successful visible close. A stale runtime handle is rejected and never routed to another app. With synchronous single-threaded GUI dispatch, no other event can observe the intermediate close steps. Tests will cover every injected/constructible failure point and preserve unrelated instances.

Resize updates runtime-owned content bounds from the window manager's accepted geometry and invalidates only that window. Minimize/restore retain the app instance/association; focus remains a window-manager concern. Dispatch failure consumes/reports the bad event according to GUI-04A semantics, preserves the instance for recovery/close, and does not affect siblings. Close requested by an app is applied by the desktop only after dispatch returns.

## 4. Capacity and memory budget

The existing shell has 24 managed-window slots and up to three shell-owned windows (Welcome, Settings, About). Therefore, the experiment reserves at most 21 application windows/instances, exactly the remaining window slots. Three definitions are registered (Counter, Calculator, Editor). Each per-instance queue holds at most eight events. The producer/desktop drains one normalized event synchronously; eight slots provide bounded burst tolerance and a testable overflow result without allocating an oversized backlog. Launch beyond the derived cap fails cleanly.

Measured with the checked-in G0 `size_probe` package using Rust 1.99.1 (`x86_64-pc-windows-msvc`), 64-bit pointers:

| Component | Measured size |
|---|---:|
| `Event` / `Option<Event>` | 20 / 20 bytes |
| `Window` | 64 bytes |
| `WindowManager<24>` | 1,848 bytes |
| Counter / Calculator model / Editor model | 296 / 16 / 72 bytes |
| planned three-variant app enum | 296 bytes |
| `RuntimeDefinition<DesktopApplication>` | 72 bytes |
| `ApplicationRuntime<DesktopApplication, 3, 21, 8>` | 11,136 bytes |
| current complete `InteractiveDesktop` baseline | 2,888 bytes |

The runtime total includes the three-definition registry, 21 instance slots, all application enum storage, association/title/generation metadata, and 21 × 8 optional queued events. The explicit queue payload alone is 21 × 8 × 20 = 3,360 bytes. The runtime replaces the current 384 bytes of singleton Counter/Calculator/Editor models; before small shell-field changes, the projected desktop object is 2,888 − 384 + 11,136 = 13,640 bytes, about 10.8 KiB more than baseline. The final compiled `size_of::<InteractiveDesktop>()` is reported below. No screen-sized framebuffer is owned by this object; the existing renderer receives its surface from the kernel GUI experiment.

**Final native measurement:** the compiled `InteractiveDesktop` state measured 13,648 bytes (8 bytes above the pre-migration projection), and its input IRQ queue measured 544 bytes. These are fixed/static object sizes; they do not include the separate 2,764,800-byte 1280×720×3 framebuffer mapping or total kernel memory. QEMU's final interaction snapshot counted 2 full-screen paints, 617 damage paints, 41 idle composition calls, 26,415,768 pixels written, 313 processed input events, and 0 dropped events. The measurement and raw run data are source-attributed in `docs/gui/evidence/gui-04b/native-qemu/final/result.json`.

The first GUI-04B boot double-faulted while initializing the 21 fixed runtime slots, before the input-ready marker. The initial `core::array::from_fn` construction produced a large runtime temporary on the boot stack. The trace and symbolized frame implicated the array-initialization path. Replacing it with a const empty-slot initializer removed that runtime construction temporary; the stack size was left unchanged. The final native GUI boot and full interaction sequence passed. No complete stack-headroom measurement is claimed; the original and corrected runs are preserved in the evidence directory.

Evidence and a reproducible source-relative probe are in `docs/gui/evidence/gui-04b/size_probe/` and `resource-measurement.txt`. This is static object-size evidence, not total kernel RAM, stack headroom, heap usage, or a power measurement. The existing QEMU GUI target has 256 MiB; no efficiency claim is made from that VM configuration.

## 5. Staged implementation and acceptance

1. **B.1 generic bridge:** enum adapter, runtime-backed dynamic app windows, authoritative association, focus/input routing, transactional launch/close, and failure/lifecycle tests. Keep shell-owned surfaces and window policy in the desktop.
2. **B.2 Counter:** route retained-view behavior through the runtime; prove two independent native instances, exactly one increment per activation, focus/geometry/minimize/restore/close isolation. Do not start Calculator/Editor migration until B.2 passes.
3. **B.3 Calculator:** move its presentation and arithmetic event handling to its runtime adapter; prove multiple-instance arithmetic/focus/isolation and saturating semantics.
4. **B.4 Editor:** move input editing/presentation to its runtime adapter; preserve 64-byte bounded buffer and independent state; verify focus routing, backspace, unsupported characters, overflow and close with pending events.
5. **B.5 cleanup:** remove obsolete app branches/fields from `desktop.rs` without removing Welcome/Settings/About, Start menu, taskbar, global controls or window policy.
6. **B.6 validation:** focused tests, no_std/pinned target checks, GUI native interactive and headless QEMU acceptance, all applicable M-01–M-04/S-01 and Retro R5/R6/R7 regressions, and source-attributed evidence.

The QEMU acceptance must use fresh per-action output/sample baselines so an old marker or unchanged framebuffer cannot satisfy a later step. It must capture visual and serial evidence for Counter isolation, Calculator arithmetic, Editor input, focus switching, window movement/minimize/restore, close cleanup and stable idle. Existing GUI-03 and headless expectations remain intact. Host tests do not substitute for guest execution. Native Windows/QEMU 11.1 evidence must be labelled separately from Ubuntu/QEMU 8.2.2. GitHub Actions will not be triggered.

## 6. Governance boundary

This design is within the owner-issued GUI-04B experiment. It selects only a temporary in-process enum adapter and derived local capacities. It does not establish an application ABI, process/isolation model, scheduler, IPC, plugin system, file persistence, kernel service, or final component placement. AD-002, AD-003, AD-004, AD-008, AD-010, AD-014 and AD-015 remain unchanged; OQ-3, OQ-5, OQ-16 and OQ-30 remain open. No owner-level architecture decision is required by this bounded design.
