# GUI-05 failed verifier attempts

These raw verifier-console and guest serial logs preserve four failed native attempts. Intermediate PPM screenshots (about 2.7 MB each) are omitted; the failure transcripts and serial data are unchanged copies from the local evidence cache.

| Attempt | Source | Failure observed | Correction |
|---|---|---|---|
| 01 | `3921dd523d02bd648df57063ca03464bb0150536` | Timed out waiting for the Counter increment marker after the verifier used a hardcoded click point that no longer matched the guest's placed window. | Later verifier changes read actual app bounds from guest telemetry and derive input coordinates. |
| 02 | `1bcb12532757617352f6197a213e4a4f9ea081f7` | Verifier timed out waiting for the 15th application signal because it clicked a hardcoded Editor location after the guest placed windows elsewhere. | Verifier obtains live bounds from guest telemetry and derives click coordinates. |
| 03 | `37d109234fa89473e55d3718b82fed8c79ac44c3` | Verifier timed out waiting for three Notes resize markers; pointer origin did not match the actual window geometry. | Resize pointer location is derived from live bounds. |
| 04 | `2a23cf2775a0b0bcfd3e3956037a7f5344cd4c67` | Verifier timed out waiting for the next Notes interaction because it reused the pre-resize pointer origin. | The pointer is tracked after resize and subsequent interactions use the updated origin. |

Each attempt's `verifier-console.log` contains the actual command output and traceback, and `gui.serial.log` contains raw guest telemetry. The later full scenario passed at `346595f00418a4232215c422ff89e87b1bb40c4c`; see `../native-qemu/result.json` and the final serial log. No acceptance threshold was weakened.
