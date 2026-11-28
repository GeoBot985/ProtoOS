# Preserved GUI-04C failed attempts

These are raw outputs from verification runs which failed before the final passing run. They are retained to show diagnosis and correction rather than being represented as successful tests.

| Attempt | Source SHA | Failure | Correction |
|---|---|---|---|
| `full-paint-assertion/` | `c4ee9d4477db19a058f2134886f32798cdd70e80` | Guest completed the interactions and QMP quit, but the stale verifier required two full-screen paints; the run observed three because both Settings and Notes theme changes caused full repaints. | Require exactly three full-screen repaints while retaining nonzero damage repaint and queue assertions. |
| `partial-serial-marker/` | `84ca8030b1152a5832a4ad7963a4124c7ee7c514` | Serial file ended with a minimize marker, but the verifier observed the marker prefix before the window ID and newline, then rejected the incomplete line. | Require a completed line in both single-marker and counted-marker waits; add four unit checks. |
| `notes-pointer-origin/` | `0096f612cd9801efb2e2f8b9efb0951fcba5bc6f` | Notes minimize and taskbar restore passed. The following theme menu click used the pre-restore pointer origin and timed out waiting for Start-menu open. | Track the pointer at the taskbar after restore, then execute the same menu interaction from that position. |

Each directory contains the original raw `gui.serial.log`, full host transcript, and tested source SHA. These attempts do not replace the final PASS evidence in the parent directory.
