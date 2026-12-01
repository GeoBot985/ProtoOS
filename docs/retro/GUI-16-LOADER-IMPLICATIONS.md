# GUI-16 Loader Implications

**Source basis:** GUI-16 tested source `5f794af2b6030e853d8dda09bf93bb4fb33182a4`.

GUI-16 demonstrates that a small LE relocation subset can be decoded and applied to inert host buffers with explicit object placements. It does not demonstrate a process loader. The complete Psycho Pinball fixup stream has valid record extents but contains imports, entry-table references, chaining, alias flags, non-offset source forms, cross-page locations, internal-additive cases, and target references outside its two-object table.

## What a future loader would still need evidence for

1. An authoritative LE-specific account of additive internal target arithmetic and source-list semantics, including width and signedness.
2. A deliberate cross-page implementation that reads and writes the complete source span across associated object pages, or a principled rejection policy.
3. Validation and resolution of every target object/offset, import module/name/ordinal, and internal entry ordinal.
4. Defined alias and internal chaining behavior, plus selector and far-pointer construction.
5. An image-memory model covering placement, permissions, initialization, failure cleanup and isolation.
6. A protected-mode CPU and DOS/4GW/DPMI service path, established through separately authorized runtime evidence.

These are research dependencies, not architecture decisions. AD-003, AD-005/AD-009, AD-006, AD-008 and AD-011 continue to apply; OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open. GUI-16 does not select a loader, ABI, memory ownership model, service interface or component placement.

## Prioritized roadmap

| Priority | Next question | Why it is next |
|---|---|---|
| P0 | Find LE-specific authoritative confirmation for additive/source-list and boundary semantics | Prevents incorrect assumptions in the core record representation. |
| P0 | Explain the 29 out-of-table internal object references and six entry-ordinal targets | Whole-image relocation cannot be claimed while targets remain unresolved. |
| P1 | Independently cross-check decoder counts with a second LE-capable parser or debugger | Establishes confidence beyond one implementation. |
| P1 | Trace only if separately authorized and provenance/execution boundary has been reviewed | Would distinguish static possibilities from actual startup dependencies. |
| P2 | Reassess loader architecture only after semantics and runtime requirements are established | Avoids turning a host feasibility prototype into an implicit kernel/process design. |

No new DOS compatibility functionality is proposed here. No guest execution, QEMU acceptance, kernel change, or runtime/RAM/power measurement occurred. **NOT APPLICABLE — no kernel/boot path is in scope.**
