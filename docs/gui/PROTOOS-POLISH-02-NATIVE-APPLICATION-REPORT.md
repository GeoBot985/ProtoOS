# PROTOOS-POLISH-02 — Native application quality report

## Result

Improved the existing native applications without changing kernel architecture, permanent application contracts, or the filesystem contract. The main work is a navigable, read-only File Explorer; a bounded multiline temporary Text Editor; clearer wrapping in the read-only document viewer; and a four-operation integer Calculator with explicit errors.

The application source was validated in native Windows-hosted QEMU at 1280×720. The broad desktop/DOS acceptance passed at source revision `45e12615dd9842a6b93fc74de4eca9a57ace827c`; the FAT-backed GUI-07 run passed at `810c10f4351447b16a5daa663a0a37dfffff396d`. Production GUI sources did not change between those revisions. The report and screenshots are documentation-only additions after the tested source.

## Before and after captures

All captures are genuine 1280×720 QEMU guest screenshots. The baseline application source is `741f4bde3134b939aa1de6ce9b6970ba7d71917d`. The GUI-07 baseline capture used `829403772401b41b0d8457850abe35cce41d1ad7`, which only corrected stale acceptance-menu coordinates; it contains the same application source as the baseline commit.

### File Explorer

Before: placeholder `?FOLDER?`/`?FILE?` labels, symbolic toolbar glyphs that rendered as question marks, and sizes rounded to `0 KB`.

![Before: Explorer root listing](evidence/protoos-polish02/before-explorer-root.png)

After: readable folder/file types and primitive icons, column headings, byte-aware sizes, selected rows, explicit read-only status, and clearer Up/Refresh/page controls.

![After: Explorer root listing](evidence/protoos-polish02/after-explorer-root.png)

### Text Editor and Calculator

Before: the Editor was a single-line ASCII demo with no visible insertion caret. The Calculator exposed only `+` and had an undersized four-row button layout.

![Before: Editor](evidence/protoos-polish02/before-editor.png)

![Before: Calculator](evidence/protoos-polish02/before-calculator.png)

After: the Editor has a visible caret, multiline insertion, cursor navigation, selection, deletion, scrolling, and a visible unsaved state. The Calculator has a five-row layout with `+`, `−`, `×`, `÷`, sign toggle, clear, and equals.

![After: Editor](evidence/protoos-polish02/after-editor.png)

![After: Calculator](evidence/protoos-polish02/after-calculator.png)

### Read-only document viewer

Before and after native captures show files opened from the Explorer and the viewer's read-only label. The viewer now wraps long lines and includes wrapped rows in its bounded scroll calculations.

![Before: document viewer](evidence/protoos-polish02/before-document-viewer.png)

![After: document viewer](evidence/protoos-polish02/after-document-viewer.png)

## Changes

- **File Explorer:** toolbar buttons and location display; type/name/size columns; primitive folder/document icons; clipped long names and paths; nonzero sizes rendered in B/KB/MB; read-only badge and status; Up, Refresh, previous/next page; arrow-key selection with page-edge continuation; Enter and native pointer double-click opening; independent window state retained.
- **Text Editor:** increased the fixed buffer from 64 to 1,024 ASCII bytes; insert at caret; Left/Right/Up/Down/Home/End; Backspace/Delete; newline; Shift+arrow selection and Ctrl+A; click-to-position; visible caret; automatic horizontal/vertical caret visibility; explicit “Not saved” text and capacity indicator. There is no file-save action.
- **Calculator:** checked 32-bit signed integer add/subtract/multiply/divide; truncating integer division; sign toggle; backspace; repeated equals; explicit divide-by-zero and overflow display. The UI accepts keyboard digits/operators as well as mouse controls.
- **Document viewer:** wraps UTF-8 text to its client width and bounds vertical scrolling over wrapped rows while retaining bounded 4 KiB file chunks and read-only behavior.
- **Input:** Set-1 decoding for Home, End, and Delete, including extended-key prefixes.
- **Acceptance:** corrected GUI-07 menu coordinates for the 12-entry current Start menu, updated the Calculator control locations/action codes, and added guest-driven Explorer double-click and Editor cursor/newline/Delete acceptance.

Changed paths across the task commits:

- `gui/src/applications.rs`
- `gui/src/applications/tests.rs`
- `gui/src/desktop/tests.rs`
- `gui/src/event.rs`
- `gui/src/file_explorer.rs`
- `gui/src/input.rs`
- `gui/src/widgets.rs`
- `tests/kernel/verify_gui07_qemu.py`
- `tests/kernel/verify_gui07_large_document.py`
- `tests/kernel/verify_gui07r_qemu.py`
- `tests/kernel/verify_gui07_unavailable.py`
- `tests/kernel/verify_gui_qemu.py`

## Validation

- `cargo test --manifest-path gui/Cargo.toml` — **109 passed, 0 failed** (doc tests: 0).
- `python -m pytest tests/kernel/test_verify_gui_qemu.py tests/kernel/test_verify_gui07_qemu.py tests/kernel/test_verify_gui07r.py -q` — **24 passed**.
- `python tests/kernel/verify_gui07_qemu.py` — **PASS** on native Windows with QEMU 11.1, GUI/FAT16 fixture hash `76f7da5afb61c01d9e7f99589ae3a5f718911b0b5179472c413bec4bf359b4cd`. Exercised navigation, page changes, two independent Explorers and viewers, document reads and scroll, unsupported binary rejection, double-click, Calculator 2+3=5, and the Editor's caret/newline/Delete sequence. QEMU's idle framebuffer difference was 0 pixels.
- `python tests/kernel/verify_gui_qemu.py` — **PASS** at revision `45e12615dd9842a6b93fc74de4eca9a57ace827c`; native baseline and GUI boots, windows, taskbar, themes, Notes, Calculator, Editor, and existing DOS flows passed. Guest input queue dropped **0** events; the captured guest framebuffer was 1280×720.
- Baseline versions of both native QEMU acceptance flows also passed before application changes.
- No release was created or published. No kernel/boot architecture or main boot path code was changed. **QEMU boot path: validated by the GUI and baseline boot cases above.**

## Decisions, evidence limits, and remaining bounds

This is app-layer work consistent with AD-002, AD-005/AD-009, AD-010/AD-011, and AD-020. It preserves the portfolio approach, the existing GUI runtime boundary, and read-only FAT access. No charter, architecture decision, or permanent contract changed. Open questions about native application ABI, storage implementation, scheduler policy, and GUI resource representation remain open. No owner architectural approval was needed.

There are no RAM, power, or performance claims: this task did not measure those properties. QEMU timing includes host TCG and is not a hardware performance result. The broad GUI acceptance's zero queue drops and unchanged idle framebuffer are behavioral checks, not efficiency measurements.

Current product limits:

- Explorer remains read-only. Its listing is delivered in fixed eight-entry pages; global sorting and Back/Forward history were not added. The listing source exposes no modified date. Non-ASCII paths remain unsupported by the existing adapter.
- Editor input is ASCII-only, bounded at 1 KiB, and temporary. It has no Save, clipboard, or undo feature. Selection is supported, but clipboard operations are not.
- Calculator uses signed 32-bit integers; division truncates toward zero. It has no decimal, scientific, or arbitrary-precision mode.
- Document viewer remains read-only, UTF-8-only, and chunked at 4 KiB. It rejects binary/control data and has no search, selection, or copy.
- Other native apps were regression-checked; this task did not expand their feature sets or redesign process isolation, scheduling, or the GUI lifecycle.

## Follow-up suggestions for owner review

For POLISH-03 planning only: consider a small per-Explorer Back/Forward history within the current path contract; decide whether any temporary editor should gain persistence (which would require explicit storage and write authorization); exercise a long-line viewer fixture in native QEMU; and collect user feedback on the fixed-width text/cursor presentation. This report does not start POLISH-03.
