# GUI-07 — Filesystem Explorer and Document Access Design

**Status:** Implemented for independent review
**Branch:** `codex/gui-07-file-explorer`
**Base:** GUI-06R `d66a1baf33496cff6d0af83b9a55b96b6b8c0ba7`
**Tested implementation:** `711559f550e45b137c22a8020a1ce5dbe967a47e`

## Scope and authority

GUI-07 connects the existing read-only S-01 FAT parser to the experimental in-process GUI runtime. The Explorer and document viewer are runtime-managed GUI applications backed by the FAT image supplied to the guest. They do not create a permanent filesystem ABI, IPC contract, storage service or application interface.

The work follows AD-002's shared GUI foundation, AD-003's isolation principles, AD-005/AD-009's bounded evidence process, AD-014/AD-015's protected-core and capability boundaries, and AD-020's read-only FAT16/FAT32 scope. It preserves the unresolved placement and ABI questions in `OPEN_QUESTIONS.md`. No approved architecture decision was changed.

## Data flow

1. QEMU supplies the deterministic FAT16 image through the existing ramdisk/bootloader path.
2. The existing post-CR3 S-01 mapping exposes the reserved backing frames only through its validated read-only, supervisor, NX view to the filesystem adapter.
3. GUI boot calls `s01_fs::run_gui`; `Volume::mount`, `enumerate_directory`, `open_file`, `seek`, and `read` remain the single FAT parser path.
4. A runtime-managed Explorer emits private GUI application signals for a bounded directory page, parent/navigation, refresh, or file open.
5. The adapter translates the request to an S-01 parser operation and returns one page of at most eight entries or a bounded text chunk.
6. Each runtime-owned document viewer stores its own path, file length, current offset, scroll position, and a 4 KiB chunk. It requests the next chunk only when the visible scroll reaches the loaded chunk's end.
7. The shell renders through the existing shared compositor and routes normal mouse and keyboard events. Closing an Explorer or viewer releases its runtime slot through the existing lifecycle.

## Bounded models and behavior

- Explorer page: eight entries, each preserving a bounded UTF-16 display name; path storage is limited to 260 bytes.
- Directory navigation is rooted in the mounted volume; invalid paths and unsupported path encodings return controlled model/adapter errors.
- The viewer accepts supported UTF-8 text, rejects binary/NUL and invalid UTF-8 input, and holds at most 4096 bytes at a time.
- Larger text documents are read through subsequent bounded parser calls. This experiment does not load the whole file into application state.
- The volume remains read-only. No write, create, delete, rename, format, repair, or writable filesystem operation was added.
- File Explorer is exposed from the desktop shortcut and Start menu. Multiple Explorer and viewer instances own separate runtime state.
- Missing ramdisk and invalid FAT mount cases leave the desktop alive and show a visible unavailable state.

## Deliberate limits

The guest demonstration uses one deterministic FAT16 ramdisk. The S-01 regression suite separately verifies FAT16, FAT32, MBR selection, corruption rejection, and read-only behavior. The GUI adapter accepts ASCII request paths; non-ASCII on-disk names may be displayed as unsupported but cannot currently be opened. The viewer supports only bounded UTF-8 text. Filesystem writes, persistent hardware storage, a general VFS, hotplug, process isolation, and permanent service/API placement remain outside GUI-07.

The implementation remains a private experiment in the current in-process GUI runtime. It makes no claim that this runtime provides process isolation or a permanent application ABI.
