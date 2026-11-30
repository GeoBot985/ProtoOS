# Retained GUI-06 Verifier Failures

These raw guest logs are retained so the successful result does not erase the test-driver debugging history.

1. `attempt-1-source-24dc33b.serial.log` — the initial context-menu probe clicked `(1000, 500)`, which the actual screenshot showed was inside the lower-right Calculator window left open by the GUI-05 scene. The shell correctly routed the right-click to that window rather than opening a desktop menu. The verifier was changed to target an uncovered point `(850, 300)`; no guest behavior or acceptance condition was weakened.
2. `attempt-2-source-17c7279.serial.log` — the uncovered context menu opened, but its Refresh click still used the old absolute `(1015, 521)` target. The run was stopped after the raw serial trace confirmed the open menu. The verifier now derives the Refresh row point from the actual menu origin. This corrected full scenario passed at source `c02f72f8b3496bdf91bcdd94f09c1de08c648db7`.

The first attempt timed out waiting for a menu that correctly did not open. The second attempt was intentionally stopped while debugging and is not counted as a passing or failing guest acceptance result. These were verifier coordinate assumptions, not kernel failures.
