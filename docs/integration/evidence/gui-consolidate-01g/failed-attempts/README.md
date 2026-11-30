# Preserved Failed Attempts

These files are retained as diagnostic evidence. None is the final acceptance result; the successful final run is under the parent evidence directory.

| Attempt source | Observed failure | Classification and correction |
|---|---|---|
| `before-final-c505d6f` | Editor input after switching windows timed out waiting for the next app signal. | The prior app switch had issued `InputReset`; the harness needed a real field click after restoring/focusing the window. |
| `editor-focus-df0e763` | After the first field-focus fix, the next fixed taskbar coordinate focused Welcome (`0x1`) rather than Editor 2. | Harness taskbar-slot assumption; replaced with clicks on serial-reported title-bar and field coordinates. |
| `taskbar-and-nameerror-d073638` | The editor focus checks passed; the final GUI sample raised `NameError` for stale `demo_menu_top`. | Harness variable defect; now uses the layout-derived menu helper. |
| `second-viewer-selection-ca32fb1` | Desktop and double-click/large-file stream tests passed, but second-viewer navigation selected `PAGINATION`, so the README open assertion timed out. | Harness off-by-one from the initial no-selection state; changed the sequence to six Down presses for the sixth root entry. |

No guest or kernel defect was demonstrated by these failures. All four raw orchestrator logs and their associated serial transcripts are preserved unchanged here.
