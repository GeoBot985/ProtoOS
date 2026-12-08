# REM-02 — Test Fixture Separation Results

## Acceptance

**D-02 status: ACCEPTED for the bounded x86-64 QEMU implementation.** The runtime no longer supplies the GUI-22 sample application's test witnesses or interprets its data as ordinary scheduler controls. Test-only observations and fault injection are behind explicit test configuration. Two independently authored LE specimens execute with independent content checks, and the affected GUI-21/GUI-22 profiles passed from one exact source revision.

The accepted implementation source is `594a70014a6b74609c7f7d1323959faa37e802de` (tree `5137916c19bca582ed457c8f5d7ca9f6e6cfc97c`). That revision is the branch head used by the acceptance commands below. The report and retained evidence are committed afterward; they do not change the tested implementation.

## Changes

- Removed the specimen-specific loader writes and normal-runtime interpretation of application data in the R10/R11 paths. Application bytes are left to the application except for documented loading operations such as relocations.
- Removed GUI-21's unconditional `TEST.TXT` startup dependency. Storage is checked when an application actually invokes a file service, and unavailable-file behavior remains a bounded DOS error.
- Kept GUI-22 test observations and the controlled fault fixture behind the explicit `gui22-test` build feature. Normal execution does not arm the specimen fault trigger or use the test progress and witness fields.
- Added separate no-file and DPMI-query specimens with distinct patterns in data bytes 160–195, a deterministic fixture generator, an exact-source QEMU runner, and a targeted host test.
- Preserved the two-context GUI-22 design, existing DOS/DPMI subset, current privilege and address-space model, and the accepted QEMU target. No scheduler, process model, filesystem, ABI, or hardware scope was added.

The change set from baseline `9ca44fe06a3fc1df4dcdf03454bacff7ebbf18d6` is limited to:

`fixtures/rem02-dpmi.asm`, `fixtures/rem02-no-file.asm`, `fixtures/retro-gui22-app.asm`, `kernel/core/Cargo.toml`, `kernel/core/src/arch/x86_64/gui.rs`, `gui21.rs`, `r10.rs`, `r11.rs`, `kernel/scripts/build.py`, `generate_rem02_specimen.py`, `gui21_evidence.py`, `run_rem02_specimens.py`, `verify_gui22_desktop_lifecycle.py`, `verify_gui22_qemu.py`, and `kernel/tests/test_rem02_specimen.py`.

## Verification

All acceptance builds and QEMU runs below use source SHA `594a70014a6b74609c7f7d1323959faa37e802de`, a clean tracked source tree, QEMU 11.1.0, and NASM 2.16.01. Build artifacts record the source SHA, source tree, mode, clean-source status, artifact digest, and (for desktop) FAT volume digest. The desktop execution manifest was independently validated offline by `verify_gui22_qemu.py`.

| Gate | Command or profile | Result |
|---|---|---|
| Targeted host tests | `python -m unittest kernel.tests.test_rem02_specimen` | PASS, 3 tests |
| GUI-22 host regression tests | `python -m unittest discover -s kernel/tests -p 'test_gui22*.py'` | PASS, 9 tests |
| Python syntax and patch hygiene | `python -m py_compile kernel/scripts/verify_gui22_desktop_lifecycle.py kernel/scripts/run_rem02_specimens.py kernel/scripts/verify_gui22_qemu.py kernel/scripts/verify_gui21_qemu.py` and `git diff --check` | PASS |
| Independent specimens | `python kernel/scripts/run_rem02_specimens.py --source-sha 594a70014a6b74609c7f7d1323959faa37e802de --evidence-dir docs/audit/remediation/rem-02-evidence/specimens-accepted --timeout 60` | PASS: no-file and DPMI specimens, paired execution, alternating yields, normal exits and cleanup |
| Data mutation negative control | Included in the independent-specimen runner | PASS: corrupted data produced exit `0x7f` for both contexts; valid specimens exited `0`; the verifier rejected the mismatch |
| GUI-21 QEMU regression | `python kernel/scripts/verify_gui21_qemu.py --source-sha 594a70014a6b74609c7f7d1323959faa37e802de --evidence-dir docs/audit/remediation/rem-02-evidence/gui21-accepted --timeout 45` | PASS, 7/7 cases |
| GUI-22 QEMU suite | `python kernel/scripts/run_gui22_acceptance.py --source-sha 594a70014a6b74609c7f7d1323959faa37e802de --evidence-dir docs/audit/remediation/rem-02-evidence/gui22-accepted --timeout 45 --with-preemption` | PASS: direct and preemption profiles; both required preemption cases present |
| GUI-22 direct profile | `python kernel/scripts/verify_gui22_qemu.py --evidence docs/audit/remediation/rem-02-evidence/gui22-accepted --source-sha 594a70014a6b74609c7f7d1323959faa37e802de --profile direct` | PASS |
| GUI-22 preemption profile | Same validator with `--profile preemption` | PASS |
| GUI-22 desktop profile | `python kernel/scripts/verify_gui22_qemu.py --evidence docs/audit/remediation/rem-02-evidence/desktop-accepted --source-sha 594a70014a6b74609c7f7d1323959faa37e802de --profile desktop` | PASS; image, fixture and execution manifest hashes verified |
| Desktop 20-cycle lifecycle | `python kernel/scripts/verify_gui22_desktop_lifecycle.py --phase lifecycle --fixture docs/audit/remediation/rem-02-evidence/desktop/fixtures/rem02-gui22-preemption.fixture.le --label rem02-clean-source-cycle20 --evidence-dir docs/audit/remediation/rem-02-evidence/desktop-accepted --build-image "$env:USERPROFILE\.cache\protoos-m01\artifacts\m01-bios.img"` | PASS |
| Test-only fault containment and relaunch | Same script with `--phase fault-relaunch`, fixture `docs/audit/remediation/rem-02-evidence/desktop-accepted/fixtures/rem02-gui22-fault.fixture.le`, label `rem02-clean-source-fault-relaunch`, and the same exact-source image | PASS: controlled context-1 fault, cleanup, slot relaunch and resumed progress |

The main-baseline case in the GUI-22 suite also booted successfully on the unchanged x86-64 QEMU boot path.

### Lifecycle and resource measurements

The exact-source desktop run recorded concurrent progress in both protected contexts; 20 independent context-1 terminations; 19 slot reuses; 21 owner-frame-zero observations; and 23 windows opened and closed. Keyboard IRQ and key decoding succeeded in the focused editor while protected contexts were running. The mouse path handled 138 pointer events from 2,016 IRQ bytes with zero queue drops.

After a 0.5-second quiet interval, the QMP sampler observed no change in the timer counter. The guest reported PIT status `0xb0`, count `0xff99`, PIC master IMR `0xf9` and ISR `0`; master IRR was `0x01` (a pending but masked IRQ0 request). Slave IMR was `0xef`, slave IRR and ISR were zero. This records hardware state without claiming that a pending masked request was absent.

GUI-22 direct preemption observed 240 timer IRQs and 221 involuntary switches in the kernel-termination case, with progress in both contexts. The contained-fault case observed 240 IRQs and 49 involuntary switches before the controlled fault and peer continuation. The configured quantum was 10 ms.

The desktop run measured a 92,086,272-byte peak QEMU working set and 1,665,949,696 bytes maximum sampled private bytes. Guest static measurements included 1 MiB guest RAM, 1,039,224 bytes for the machine model, 103,696 bytes for desktop/storage state, 4,744 bytes per application slot, and a 544-byte IRQ queue. These are bounded-run measurements; no power or energy measurement was performed, and they do not establish performance on physical hardware.

## Diagnostic findings and evidence

The first desktop attempts used the retained GUI-22 cycle fixture from the pre-REM-02 source. That fixture still expected the old kernel-injected marker at data offset 160, so the specimen reached its controlled failure gate. A subsequent current-source fixture also failed when built without the FAT test volume it requests through the existing file service. These were test-input/setup mismatches, not runtime defects. The accepted run uses a fixture regenerated from the current specimen source and an independently verified FAT volume. Earlier failed serial captures and step records are retained under `docs/audit/remediation/rem-02-evidence/desktop/` for diagnosis; they are not acceptance evidence.

Accepted artifacts and their manifests are stored in:

- `docs/audit/remediation/rem-02-evidence/specimens-accepted/`
- `docs/audit/remediation/rem-02-evidence/gui21-accepted/`
- `docs/audit/remediation/rem-02-evidence/gui22-accepted/`
- `docs/audit/remediation/rem-02-evidence/desktop-accepted/`

The desktop evidence includes the generated FAT image and its independent volume manifest; its SHA-256 matches `ramdisk_sha256` in the exact-source build result. Intermediate and failed evidence directories were kept separately and were not substituted for accepted artifacts.

## Decisions, limitations and housekeeping

The work addresses AUDIT-01D finding D-02. It follows the approved incremental verification workflow (AD-005 and AD-009) and does not expand the core service boundary (AD-008). No architectural decision or owner approval was needed. This acceptance is limited to the existing two-context x86-64 QEMU implementation; it is not evidence for Raspberry Pi 5, physical x86, other application formats, or broader DOS compatibility.

Generated acceptance artifacts total 43,072,064 bytes (approximately 41.1 MiB) across the four original accepted directories. Reusable compiler, NASM and QEMU installations were retained. Failed diagnostic evidence was kept in untracked worktree folders at initial REM-02 completion; the superseded copies were removed during REM-02R after confirming they were separate from accepted evidence. No historical accepted evidence, unrelated workspace, branch, or GUI-08 checkout was deleted or modified.

**GUI-23 remains suspended. REM-03 has not started.**

## REM-02R — Independent review follow-up

The implementation and affected QEMU paths were retested from clean source commit `dbe56af4fab77c62d57eb1d87b699149219e6c5c` (tree `7023d4dafa2c885f588e9ed7151db1275de38fdc`). This follow-up preserves the original accepted evidence above and records the definitive REM-02R evidence separately under `docs/audit/remediation/rem-02-evidence/r2-accepted/dbe56af4fab77c62d57eb1d87b699149219e6c5c/`. Earlier focused runs from source commit `d5b4c9629b57a85dcfc5e67a71250a53f8f0cb60` remain under the parent `r2-accepted/` directory as historical evidence; they are not used as the final source attribution.

### R1 — Explicit test configuration: PASS

`build.py` no longer enables `gui22-test` implicitly for either `gui22` or `gui22-desktop`. The new `--gui22-test` option is required to select the diagnostic and controlled-test feature. A test yield override is rejected unless the caller also opts into `--gui22-test`. Build-result metadata now records `effective_build_features`, alongside the exact Cargo command, source SHA/tree, clean-source status, and artifact hashes. The direct acceptance runner, REM-02 specimen runner, and desktop lifecycle runner now explicitly select or require the test feature.

The normal `gui22` build recorded only `kernel/gui22` (image SHA-256 `8b1e0222cf442818e33ebd4d64b11c9eb48c8ee219470edb6936079e59c0c8ab`). The normal `gui22-desktop` build recorded only `kernel/gui22-desktop` (image SHA-256 `e83d9881f7d3fc46f80080c8f0b83174408232121aad27c6b5676b5cf28279b7`). Both were built from the exact source commit above.

A freshly generated no-file specimen ran on the normal, non-test `gui22` image. Both bounded contexts exited with status zero and cleanup markers; the run did not emit application-witness markers or request a file service. This demonstrates application-owned data handling and normal termination without the old specimen-witness dependency or a `TEST.TXT` startup requirement. The explicit test-profile acceptance run then passed the direct and preemption profiles, including controlled `fault-with-open-file` and `preempt-fault-containment`; the latter recorded 240 timer IRQs and 49 involuntary switches before the controlled fault path completed. Its result remains **PARTIAL** at milestone level because the independent GUI-22 desktop/DOS-window gate is outside that runner.

### R2 — Distinct concurrent specimen images: NOT TESTED

The current bounded loader accepts one application image through the `opt/org.protoos/application` firmware configuration entry. In the paired startup path, it stores that single `Plan` for context 0, passes the same plan to `prepare_gui22_peer`, and stores a copy of the same plan for context 1 (`kernel/core/src/arch/x86_64/r11.rs:607-649`). Later desktop slot launches take a window ID and select the corresponding stored plan; they do not accept a new image or fixture (`kernel/core/src/arch/x86_64/r11.rs:1957-2015`). The existing implementation therefore supports concurrent execution of two separate contexts using the same loaded specimen, but does not provide a path to load two different application images into those contexts.

Launching distinct REM-02 specimens concurrently would require a new per-launch image selection/loading interface. That is outside this bounded correction and no loader or process-management redesign was authorized. Accordingly, the distinct-image concurrency portion of T04 is explicitly **NOT TESTED**. The prior independent no-file and DPMI specimens were run separately and their accepted results remain valid; they do not establish concurrent execution of different images.

### REM-02R evidence and cleanup

Focused host coverage passed: 12 tests across `test_build_features`, GUI-22 provenance/manifest, and REM-02 specimen tests. Python compilation and `git diff --check` passed. The normal-profile no-file run passed its recorded artifact, metadata, exit-status, no-witness, and no-file-service assertions. The explicit test-profile preemption/fault suite passed the offline GUI-22 validator. The main baseline QEMU case also passed during the affected GUI-22 acceptance run. No kernel runtime source was changed in REM-02R; no new RAM, power, or performance measurement was made.

Fresh source-attributed build metadata, images, fixture, serial output, QEMU outputs and summaries are retained in the new `r2-accepted/<tested-source-sha>/` directory. Prior accepted evidence directories were not overwritten. The scoped `git clean` removed 114,764,878 bytes of superseded untracked diagnostic captures. `cargo clean` removed approximately 1.70 GiB from the two REM-02R-only Cargo target trees. It retained 15,849,620 bytes of generated build-result, ELF and image files in those task-specific cache directories: Cargo refused to clean the cache roots because they lack its required `CACHEDIR.TAG`, and the environment rejected direct file-removal commands. No further deletion was attempted. The original accepted evidence remains intact, and this cleanup changed no source or accepted artifacts.

The follow-up respects D-02 and the incremental verification approach in AD-005/AD-009. No architectural decision was made. The exact limitation on distinct-image concurrency remains documented rather than being filled by an unauthorized architectural expansion. REM-03 has not started; GUI-23 remains suspended.
