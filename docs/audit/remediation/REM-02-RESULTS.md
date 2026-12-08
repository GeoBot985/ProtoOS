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

Generated acceptance artifacts total 43,072,064 bytes (approximately 41.1 MiB) across the four accepted directories. Reusable compiler, NASM and QEMU installations were retained. Failed diagnostic evidence remains available in the worktree; it is not included in the accepted artifact directories. No historical evidence, unrelated workspace, branch, or GUI-08 checkout was deleted or modified.

**GUI-23 remains suspended. REM-03 has not started.**
