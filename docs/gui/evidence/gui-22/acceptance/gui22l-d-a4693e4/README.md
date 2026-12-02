# GUI-22L-D acceptance package

Tested source commit: `a4693e4e7324d89b0aecf4bf179d8dba34f6cfdc` on `codex/gui-22-dpmi-memory-descriptors` (PR #42).

The GUI-22 acceptance summary and raw serial/build/QEMU logs are in this directory. Component and platform regression evidence is in `../regressions/` under `*-a4693e4` names. `gui22l-d-results.json` records each suite result and SHA-256 values for every packaged file.

GUI-22L-D passed: two distinct CPL3 address spaces and LDTs alternated for 200 voluntary yields (100 per context); DOS and DPMI calls ran in both contexts; B's probes of A's live handle and selector were rejected; GP/x87/SSE witnesses survived each yield; both contexts terminated independently; final kernel resource counters matched the initial baseline. All five GUI-22 specimens and the M-01 cold baseline passed.

Regression results: R11 10/10, GUI-20 7/7, GUI-21 7/7, M-02 3/3 boots, M-03 9/9 boots, M-04 12/12 boots, M-04 rollback 6/6, `kernel/scripts` 121, `tools` 78, `tools/retro` 33 with one skip, M-02 host 8 and M-03 host 12. QEMU was Windows-native 11.1.0 under TCG. M-04 metadata records that the working tree had documentation/evidence files present during its run; the built source SHA is still the exact tested commit above.

Scope remains voluntary cooperative scheduling. Timer preemption and desktop/DOS-window lifecycle integration are not part of GUI-22L-D; G08 remains open for full GUI-22 acceptance.
