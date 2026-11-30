# ProtoOS GUI-00 — Window Identity and Geometry

**Status:** Host-tested in-memory abstraction; persistent storage is not implemented.

## Identity and ownership

Geometry belongs to the window manager. Application documents/domain state stay with the application. A placement is keyed by stable application identity and window role, such as `org.protoos.editor/main`; a window title is only display text. Restore is opt-in through `GeometryPolicy`:

- `RememberPositionAndSize`
- `RememberSizeOnly`
- `Disabled`

The prototype store is fixed-capacity and in-memory. It is not tied to a filesystem and does not survive restart. A minimized state is stored/restored as normal; maximized may be retained.

## Display correction

On restore, the current display bounds replace the old display ID. Saved dimensions shrink to fit current available bounds. At least a visible title strip remains on-screen and the title area remains vertically accessible. This handles a removed monitor, changed resolution and oversized saved geometry. Missing placement returns no saved value; the caller uses its configured default. Reset/global user preferences are future work.

## Storage boundary

No file format, path, OS storage service or write behavior is selected. A later persistence adapter must preserve AD-010 ownership, access, error, cancellation and failure-recovery guarantees. This prototype only tests save/restore/clamping logic in memory.
