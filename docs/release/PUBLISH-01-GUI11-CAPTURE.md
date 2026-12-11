# PUBLISH-01 DOS screenshot provenance

- Capture: `docs/screenshots/dos-hello.png` (1280×720 PNG)
- SHA-256: `4c61b59220ece69ba95f0fde169dcab582b01f1618513d37f50218f793ff2f2f`
- Source revision: `cb45f735193e46b9435bc80283c257dca2306209`
- QEMU: native Windows QEMU 11.1.0
- Profile: `kernel/gui`, normal production GUI; no `kernel/gui22-test` feature
- Build image SHA-256: `d97b1ba20c9075ea02ed50078b4c920af09837288a8ee33fd4fca6c94dc44684`
- Acceptance: `python tests/kernel/verify_gui11_qemu.py` — **PASS**

The image shows the guest DOS Hello output in the Compatibility Lab window. The complete run also accepted interactive keyboard input, VGA graphics updates, unsupported-opcode handling, relaunch, and concurrent native desktop activity. The temporary raw run logs remain in the owner machine's local cache; this concise provenance record and the representative screenshot are retained in the repository.
