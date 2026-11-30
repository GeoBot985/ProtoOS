# ProtoOS — GUI-10 Implementation Specification
## Windowed DOS VGA Mode 13h

**Status:** Approved specification; GUI-09 integration confirmed
**Dependency:** GUI-09 must first be merged into `main`
**Implementation baseline:** `6decf1813c3eb5c1b1048957b8c86f6cde9a7e24` (GUI-09 integrated into `main`)
**Implementation branch:** `codex/gui-10-windowed-vga`
**Environment:** Native Windows, pinned Rust toolchain and QEMU 11.1

## 1. Objective

Extend the existing ProtoOS DOS compatibility window system to execute and display an actual VGA Mode 13h DOS program inside a movable desktop window.

The application must:

1. Launch through the Start menu.
2. Execute the committed R7 `graphics.com` specimen.
3. Select VGA Mode 13h using the program's actual `INT 10h` instruction.
4. Draw into the existing interpreter's modeled memory at `A000:0000`.
5. Present those indexed pixels inside the GUI window.
6. Receive keyboard input from the focused GUI window.
7. Update the image when the DOS program moves its graphical object.
8. Allow normal desktop activity while the DOS program waits or executes.
9. Terminate through the program's existing DOS exit path.
10. Release its interpreter session correctly.

Do not simulate the graphics using native GUI drawing commands that bypass the program's video-memory writes.

**Acceptance principle:** The image must be derived from guest-written VGA memory.

## 2. Required starting baseline

GUI-09 PR #29 has been independently reviewed but, at specification preparation, has not yet been merged.

Before implementation:

- Confirm GUI-09 has been integrated into `main`.
- Confirm the exact new `main` SHA.
- Start GUI-10 from that SHA.
- Record it in the GUI-10 specification.
- Do not use the earlier GUI-08 baseline.
- Do not stack GUI-10 on an unmerged GUI-09 branch without separate approval.

The existing GUI-09 code provides resumable DOS execution, an input FIFO, a session lease and cooperative scheduling.

Preserve those implementations.

## 3. Existing R7 graphics functionality

Use:

- `specimens/retro-r7/graphics.asm`
- `specimens/retro-r7/graphics.com`
- `dos16/src/lib.rs`
- `kernel/core/src/arch/x86_64/r7.rs` as a reference for palette semantics and display conversion.

The R7 specimen already:

- Selects Mode 13h.
- Uses 320×200 visible graphics memory.
- Clears 64,000 visible bytes.
- Draws a 16×16 square.
- Accepts A/D/W/S keyboard input.
- Moves the square.
- Returns to text mode and exits when Escape is pressed.

Its existing reported initial position is `(152, 92)`.

It must remain independently assembled and byte-for-byte reproducible.

Do not rewrite the specimen in Rust.

## 4. Architecture

Required flow:

```text
DOS graphics.com
       |
       v
DOS16 interpreter
       |
       +-- CPU instruction execution
       +-- INT 10h video mode
       +-- INT 21h keyboard input
       +-- Guest VGA writes
       |
       v
Modeled VGA memory
A000:0000 — 64 KiB aperture
       |
       v
Bounded VGA snapshot / presentation adapter
       |
       v
Indexed-colour conversion
       |
       v
GUI surface renderer
       |
       v
Managed ProtoOS window
```

The guest must never receive a pointer to the native framebuffer.

The VGA memory remains inside `Machine`'s existing 1 MiB modeled memory.

The renderer reads a validated snapshot or a safely borrowed view of that memory.

Do not create a second DOS emulator, independent compositor or graphics device driver.

## 5. VGA display requirements

### 5.1 Framebuffer

Support:

- Logical resolution: 320×200.
- One byte per indexed pixel.
- 256 palette indices.
- Visible memory: 64,000 bytes.
- Modeled VGA aperture: 64 KiB.
- No additional DOS-visible video pages.

Use the existing checked guest-memory writes.

### 5.2 Palette

Reuse the fixed R7 palette-conversion semantics.

Preserve correct colours for the demonstrated EGA-compatible indices, including the red square's palette entry `0x0C`.

Do not implement VGA DAC programming.

The selected palette must be documented and unit-tested.

### 5.3 Scaling

Render the guest image inside the normal desktop window using nearest-neighbour scaling.

Preserve the period-correct 4:3 display aspect ratio, accounting for Mode 13h's non-square display pixels.

The default window should be large enough for readable graphics.

Suggested client display size: 640×480, subject to available desktop space.

When the window is smaller:

- Fit the complete image.
- Maintain aspect ratio.
- Use letterboxing where needed.
- Do not crop guest pixels.
- Do not draw outside the window's content rectangle.

Do not assume the desktop framebuffer is always 1280×720.

The compositor must respect its existing resolution, stride, clipping and pixel-format contracts.

## 6. Frame presentation and ownership

The existing GUI-09 interpreter workspace is approximately 1 MiB and must remain a singleton.

GUI-10 must not embed the interpreter inside the native application enum.

Use one of these bounded approaches:

**Preferred:** a single static 64,000-byte indexed framebuffer snapshot, owned by the active VGA session.

Alternatively, render from a borrowed guest-memory region if the existing ownership and execution guards make that safe without holding a machine lock during an expensive desktop render.

For GUI-10, use the preferred single static 64,000-byte indexed framebuffer snapshot. The active session generation owns its validity. Copy only when the guest VGA write counter has changed and the guest reaches an input-wait or termination boundary, while the workspace machine-access guard is held. Rendering uses this snapshot after releasing the guard. Keep the final snapshot available to the completed window, and invalidate it on session cancellation or relaunch. Never copy per instruction.

The snapshot approach must:

- Copy only validated visible VGA bytes.
- Copy while machine access is exclusively held.
- Keep snapshots associated with the correct session generation.
- Prevent a stale application from displaying another session's data.
- Avoid copying the framebuffer every guest instruction.
- Avoid duplicating the snapshot in each application instance.
- Reset or invalidate ownership on close/relaunch.

Snapshot production and desktop rendering must be separate operations.

Do not hold the interpreter workspace access guard while performing full GUI pixel rendering.

## 7. Graphics update scheduling

This is the most important performance requirement.

GUI-09 executes up to 32 operations per interpreter slice. At a 10 Hz scheduling rate, clearing 64,000 VGA bytes would require approximately 200 seconds before the first frame.

That is unacceptable for GUI-10.

Introduce a **separately bounded graphics execution profile**.

### 7.1 Execution allowance

A suggested starting allowance is 4,096 operation-equivalent steps per graphics slice, with an independently bounded total program budget sufficient for the R7 specimen.

The selected starting profile is **4,096 operation-equivalent steps per slice**, a **250,000-step cumulative guest budget**, and **one slice per GUI service opportunity (at most 10 Hz)**. At 10 Hz, the 64,000-byte clear portion of `REP STOSB` requires at most 16 slices, or approximately 1.6 seconds, excluding instruction overhead. Each slice returns control to the desktop. The cumulative allowance matches the existing R7 DOS host-test budget and remains bounded. We will record measured native slice time if the verifier exposes it; without that instrumentation, elapsed latency remains unmeasured.

Constraints:

- Keep GUI-09's existing text-console behaviour unchanged.
- Never bypass cumulative instruction accounting.
- Preserve suspension at DOS input.
- Preserve resumable `REP STOSB`.
- Do not create an unbounded loop inside the GUI event dispatcher.
- Do not make graphical execution synchronous until program termination.
- Do not spin while waiting for keyboard input.

Any graphics slice should return promptly enough that window movement, native input and other application events remain responsive.

Record the selected slice size and justification.

### 7.2 Frame update trigger

Prefer presenting a new frame when:

- The program reaches a keyboard-input wait after modifying graphics.
- A completed graphics-producing operation reaches a suitable defined presentation boundary.
- A session terminates and its final state needs rendering.

An explicit dirty marker or VGA-write counter may be used to prevent redundant copies.

Do not blindly copy 64,000 bytes and repaint the entire window on every timer tick.

The demonstration is event-driven; a 60 FPS rendering pipeline is not required.

### 7.3 Responsiveness

The desktop must remain functional while the 64,000-byte clear operation executes over multiple slices.

Verify native window input during initial graphics processing, not only after the first frame is complete.

The implementation must not significantly regress normal GUI responsiveness.

## 8. DOS VGA application

Add one Start menu entry:

**DOS VGA Demo**

Window title:

**DOS — VGA Demo.COM**

Retain:

- DOS Hello.
- DOS Console.
- All existing native GUI applications.

The window must support normal move, focus, minimize, restore and close operations.

The VGA image must be presented through the shared GUI renderer and normal damage tracking.

No custom top-level framebuffer window is permitted.

## 9. Keyboard behaviour

Use the existing GUI keyboard event decoder and focused-window dispatch.

Map:

| Key | Guest input | Expected action |
|---|---|---|
| A | `0x61` | Move left |
| D | `0x64` | Move right |
| W | `0x77` | Move up |
| S | `0x73` | Move down |
| Escape | `0x1B` | Exit the DOS program |

**Important:** Existing GUI applications use Escape to request window closure. For the VGA application, Escape must instead be forwarded to DOS while the session is active.

The program itself must execute its exit instructions.

The normal window close button must still permit immediate cancellation.

Only focused-window input may reach DOS.

Ignore key releases. Unsupported keys must be handled deterministically.

No new keyboard device driver is authorized.

## 10. DOS termination

The R7 specimen performs:

1. Escape recognition.
2. `INT 10h` to restore Mode 03h.
3. `INT 21h`, AH=`4Ch`, to terminate.

Verify that sequence through interpreter state and call results.

After termination:

- Stop scheduling guest execution.
- Release the workspace lease.
- Preserve the final status and exit code in the GUI window.
- Do not continue accepting DOS movement input.
- Keep the desktop functional.

Closing the window during execution or input wait must cancel cleanly.

Reopening the application must load the original committed `.COM` bytes and reset video memory.

## 11. Required safety constraints

- One active interpreter workspace.
- No native-framebuffer pointers exposed to guest code.
- No unsupported DMA or physical VGA access.
- No guest access outside modeled memory.
- No heap allocation per pixel or instruction.
- No stale-session access to reused workspace memory.
- No unbounded spinlocks around rendering.
- No permanent kernel graphics or application ABI.
- No changes to memory isolation architecture.

Any implementation that requires weakening these constraints must stop for architectural review.

## 12. Required acceptance tests

### G0 — Design

Document the graphics execution profile, framebuffer snapshot ownership, renderer clipping, palette and refresh policy.

Commit the design before implementation.

### G1 — DOS interpreter

Verify:

- Mode 13h selection.
- Mode 03h restoration.
- VGA writes through checked memory.
- Correct 64,000-byte visible region.
- Preservation of R7 guest instructions.
- Slice-budget enforcement during `REP STOSB`.
- Cumulative budget across slices.
- Input suspension and resumption.
- Correct termination.
- Existing synchronous DOS tests remain valid.

### G2 — Framebuffer and palette

Verify:

- Indexed-pixel conversion.
- Red sprite colour.
- Black background.
- Image dimensions.
- 4:3 aspect preservation.
- Scaling.
- Letterboxing.
- Clipping at window boundaries.
- No out-of-bounds framebuffer writes.
- Snapshot generation consistency.

### G3 — GUI lifecycle

Verify:

- Start menu launch.
- Correct window identity.
- Moving.
- Focusing.
- Minimizing and restoring.
- Theme changes.
- Closing during execution.
- Closing while waiting.
- Clean relaunch.
- Native applications unaffected.
- GUI-08 and GUI-09 functionality retained.

### G4 — Native QEMU acceptance

Use native Windows and QEMU 11.1.

Required scenario:

1. Boot ProtoOS GUI.
2. Launch DOS VGA Demo.
3. Verify actual R7 `.COM` fixture loading.
4. Verify Mode 13h selection.
5. Verify execution advances across bounded slices.
6. While the initial framebuffer clear is progressing, interact with a native GUI window and verify that input is handled.
7. Verify the initial graphical frame appears.
8. Capture a screenshot.
9. Validate the initial square at `(152,92)` in guest coordinates.
10. Send four `D` presses.
11. Verify the square moves to `(156,92)`.
12. Send two `S` presses.
13. Verify the square moves to `(156,94)`.
14. Capture the final moved frame.
15. Verify the visible image and guest VGA-memory hash correspond.
16. Minimize and restore the window; verify that the image is preserved.
17. Change window focus and confirm keyboard input is not incorrectly delivered.
18. Refocus the DOS window.
19. Press Escape.
20. Verify return to Mode 03h and DOS termination.
21. Verify session cleanup.
22. Relaunch and confirm fresh initial graphics state.
23. Close the window while waiting and verify cancellation.
24. Confirm native desktop operation remains normal.

The verifier must establish actual guest execution, not simply the presence of a coloured rectangle on screen.

### G5 — Focused regressions

Run:

- DOS16 host tests.
- GUI host tests.
- GUI-08 and GUI-09 focused regressions.
- GUI-10 verifier tests.
- Relevant formatting and Python syntax checks.
- One focused native Windows/QEMU acceptance scenario.

No complete historical regression matrix.

No GitHub Actions.

### G6 — Resource and responsiveness measurements

Record:

- Interpreter workspace size.
- VGA snapshot size.
- Per-window VGA adapter size.
- Native GUI application slot size.
- Input FIFO size.
- Guest operation budget per slice.
- Cumulative instruction count.
- Frame copies and presentations.
- Total pixels drawn or repainted where measurable.
- Input queue drops.
- Guest progress while GUI input is serviced.
- Workspace state after termination.
- Configured guest RAM.

Report unmeasured metrics as unmeasured.

Do not claim calibrated FPS, latency, power or physical memory high-water without supporting measurements.

### G7 — Evidence and documentation

Create:

`docs/gui/GUI-10-WINDOWED-VGA-SPEC.md`

`docs/gui/GUI-10-IMPLEMENTATION-REPORT.md`

`docs/gui/evidence/gui-10/`

Evidence must include:

- Exact tested SHA.
- Build and toolchain provenance.
- Native QEMU commands.
- Raw serial output.
- Guest VGA frame hashes.
- Screenshots.
- Structured results.
- SHA-256 manifest.
- PASS/FAIL per acceptance gate.

Do not overwrite historical R7 evidence.

## 13. Explicit exclusions

GUI-10 does not authorize:

- DOS4GW.
- DPMI.
- Native real-mode execution.
- General VGA hardware emulation.
- Programmable VGA DAC.
- VBE/SVGA.
- Planar graphics modes.
- Sound Blaster/AdLib audio.
- DOS filesystem services.
- Arbitrary DOS game launching.
- Multiple concurrent DOS interpreter machines.
- General-purpose graphics acceleration.
- Shader-based upscaling.
- AI rendering or enhancement.
- A permanent graphics API or process model.

These remain future milestones.

## 14. Stop conditions

Stop and report if:

- R7 cannot run incrementally without breaking existing DOS semantics.
- Initial frame generation cannot be bounded sufficiently for desktop responsiveness.
- Memory ownership requires copying the 1 MiB interpreter into application state.
- The renderer needs unsafe access to guest memory outside the defined access guard.
- Desktop focus isolation fails.
- Session cancellation can race with framebuffer copying.
- Existing GUI-09 behaviour regresses.
- Implementation requires a permanent architecture decision.

Do not solve an architectural blocker by silently expanding scope.

## 15. Development and integration policy

- Confirm GUI-09 is merged before starting.
- Record the precise new `main` SHA.
- Create branch `codex/gui-10-windowed-vga`.
- Commit specification first.
- Implement only the bounded scope.
- Use existing native Windows/QEMU verification.
- Preserve unrelated workspace artifacts.
- Keep all 11 GitHub Actions workflows disabled.
- Do not modify `main` directly.
- Push the completed branch and open a draft PR.
- Do not merge without independent review and owner approval.

## 16. Definition of done

GUI-10 is complete when a real R7 DOS `.COM` application executes inside the ProtoOS desktop, writes graphics into its modeled VGA memory, displays that memory through the shared renderer, responds to focused keyboard input, and terminates cleanly, while native desktop applications remain responsive.

**All gates G0–G7 must pass.**

The result is an experimental windowed Mode 13h compatibility path, not general DOS gaming support.