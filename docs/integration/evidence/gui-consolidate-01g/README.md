# GUI-CONSOLIDATE-01G Evidence

This evidence records native Windows / QEMU 11.1.0 verification against tested source commit `14accd5db034bf470b9b2e3e232239f750ac4461` on `codex/gui-consolidate-01`.

- `aggregate.json` is the structured PASS summary for the baseline, full desktop, GUI-07R, and GUI-CONSOLIDATE-01R verifiers.
- `orchestrator.log` is the actual final acceptance command output.
- `counter-focused/` contains the focused real-QMP Counter result, raw serial, and open/value-1/value-2 screenshots.
- `full-desktop/` contains baseline and GUI raw serial logs, captured QEMU output, full structured results, QMP command details, and GUI screenshots.
- `gui07r/` contains both scenario results, raw serial/QEMU logs, fixture-generation provenance, and the double-click, three-chunk stream, backward stream, and independent-viewer screenshots.
- `correction/` and the GUI-07R pagination evidence contain the pagination and controlled EOF-error result/log/screenshots.
- `failed-attempts/` preserves the raw transcripts and orchestrator logs for the four failed harness attempts that led to the final corrections.
- `SHA256SUMS.txt` covers every evidence file except itself.

QEMU settings were `pc-i440fx-8.2`, `tcg,thread=single`, `qemu64`, one vCPU, 256 MiB, no network, and snapshot mode. Exact per-run commands, image hashes, source SHA, validation outcomes, and QEMU exit behavior are in the structured `result.json` files. The baseline's exit status 33 is the expected `isa-debug-exit` result; interactive GUI runs ended with clean QMP quit status 0, while the specialized scenario harnesses intentionally terminated their guest after assertions and report that status separately.

Generated BIOS/FAT images, fixture payloads, PPM intermediates, and compiler caches are intentionally omitted. Fixture and image hashes are retained in result records. See `../../GUI-CONSOLIDATE-01-PREMERGE.md`, Section 8, for the diagnosis and acceptance summary.
