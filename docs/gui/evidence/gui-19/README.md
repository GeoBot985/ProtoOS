# GUI-19 Evidence — Partial Result

This evidence records the DOS-only G0 probe. It does not contain a Psycho Pinball or DOS/4GW runtime trace: the game was never launched in GUI-19 because guest staging was not completed.

- `environment.json`: source/media/tool identities and isolation settings.
- `g0-result.json`: measured G0 result and limitations.
- `runtime-observations.json`: versioned GUI-19 schema with unavailable game observations explicitly marked.
- `qemu-tcg-dos-only.trace`: raw FreeDOS-only QEMU `-d int,pcall` output.
- `SHA256SUMS.txt`: digests for the evidence files, verified against committed Git blobs after commit.

No game binaries, proprietary assets, screenshots, or memory dumps are included. The local archive provenance remains unverified.
