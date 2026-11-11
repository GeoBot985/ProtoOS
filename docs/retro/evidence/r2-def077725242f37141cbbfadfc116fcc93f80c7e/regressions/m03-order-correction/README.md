# PR #13 correction evidence: M-03 event ordering

## Source runs inspected

- The failing hosted M-04/M-03 run is [43032046630](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046630), artifact `13861857216`. The run used the pre-correction validator on source `1364521709d14bc65d8854146bd2f3862d59df7e`. The raw `hosted-failed-standard-run-2.serial.log`, zero-byte QEMU stdout/stderr, build metadata and `hosted-failed-validation.log` are copied from its artifact. The original verifier raised before writing `m03-qemu-evidence.json`; `reconstructed-failed-validation.json` is explicitly a replay of the old and corrected validators against that retained serial, not a recovered original run JSON. It records the old validator's sole reason as `noncooperative-or-event-order`, while the corrected validator accepts the same transcript with exit 33, image SHA and serial SHA.
- A successful dedicated M-03 run on the same source is [43032046632](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046632), artifact `13861611318`. Its first standard serial transcript and complete evidence JSON are copied here.
- The same source passed the M-03 portion of the combined S-01 and M-01–M-04 run [43032046601](https://github.com/GeoBot985/ProtoOS/actions/runs/43032046601), artifact `13863229118`.

## Finding and correction

The failed transcript has a valid IRQ preemption before `M03|TASK|A|START`. That START marker is emitted later by the guest's first test trap; it does not mark the instant of CPL3 entry. The prior validator incorrectly required the first preemption marker to follow that later debug marker. The same transcript contains each task's required post-START preemption before its noncooperative completion, bounded runnable wait, event block, zero blocked-service evidence, signal and wake, and both orderly task completions. This confirms a test-harness order assumption. It does not establish a kernel scheduling defect.

The correction now requires at least one `A_TO_B` after task A's START and before A's noncooperative completion, and at least one `B_TO_A` after task B's START and before B's completion. It retains event identity and ordering, preemption counters, one-tick fairness, zero blocked service, task termination, timer/EOI accounting and debug-exit checks. Negative controls reject missing post-START preemptions, fairness violations, missing or duplicate event markers, absent zero-service evidence and missing termination. A kernel/scheduler change was not made.

The prior validator raised before writing structured evidence for the failed boot. The corrected validator writes an incomplete `FAIL` JSON record after each QEMU attempt before raising; the unit test verifies this behavior.

## Corrected local evidence

`local-d209649/` contains exact-source local evidence generated from commit `d20964989174e8e4d707b3ba8a14099b9f445beb` in WSL2 Ubuntu 24.04; its README records pinned tools and results. `r2/` contains the fixture, all 10 R2 validator controls and six modes × three cold boots (18/18). `s01-m01-m04/` contains the full 21-case × three-boot S-01 matrix plus M-01–M-04 evidence. Raw serial, QEMU stdout/stderr, per-mode builds and structured JSON are retained. Build products and caches remain outside the repository.

The host-side R2 correction rerun was dispatched as [43055342072](https://github.com/GeoBot985/ProtoOS/actions/runs/43055342072) and manually cancelled after it remained in Ubuntu package setup for over 13 minutes. Earlier cancelled checks show Ubuntu mirror DNS failures before QEMU starts. Treat these as runner setup failures, not test passes or guest failures. The updated bounded installer is tested against already-installed exact local versions without package-network access. New hosted checks for the correction commit `d20964989174e8e4d707b3ba8a14099b9f445beb` are tracked on [PR #13](https://github.com/GeoBot985/ProtoOS/pull/13); report their final outcomes separately.
