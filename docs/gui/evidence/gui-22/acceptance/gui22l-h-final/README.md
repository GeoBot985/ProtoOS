# GUI-22L-H final exact-source acceptance

Implementation source: `97b87e902cf41bb68ebfb6a37583fd84b5173380` (branch `codex/gui-22-dpmi-memory-descriptors`, PR #42). Environment: native Windows 11, QEMU 11.1.0, Rust nightly 1.102.0, x86-64 `pc-i440fx-8.2`, single TCG vCPU, 256 MiB guest RAM. No GitHub Actions were run.

## Desktop lifecycle result

`gui22h-final-cycle20-r7.validation.json` is PASS. It records 20 context-1 terminations, 19 fixed-slot reuses, 21 owner-frame-zero observations, 23 windows opened and closed, context-0 concurrent progress, keyboard IRQ/event delivery to focused editor app 4, 138 handled pointer events, 2,016 mouse IRQ bytes, and zero dropped queue entries. `gui22h-final-fault-relaunch.validation.json` records kind-2 contained-fault cleanup, context-1 relaunch, and 4,137,308 progress units after relaunch. r7 is the committed lifecycle run. Earlier r3–r6 diagnostic attempts remain preserved in the local worktree as historical debugging evidence; their duplicate disk images and captures are not needed to reproduce the accepted run.

The timer check uses PIT channel-0 read-back status `0xb0` (mode 0, OUT high, terminal count), masks IRQ0 (`IMR=0xf9`), observes PIC ISR 0, and compares QMP `info pic` through a 0.5 s quiet interval. Master IRR bit 0 remains pending while masked; it is preserved and reported. Timer state does not advance after quiescence. The check does not claim IRR is zero.

Image SHA-256: `592260f1233e449d1c8aeb8b965339671b18608e9a56a0c124dc619902a51a03`. Fixture SHA-256: `1d5b349f9922f883ec75e3e8915be589a42aa1ddc4e346dd971062426004eba0`. Serial SHA-256: `1ab331d003f852f05cac9a45eca2d94ce61e95cdf2f0fc59d328811cc6678cd6`.

## Direct GUI-22 result

`official-gui22/summary.json` is source-attributed PASS for the cold M-01 baseline, five DPMI specimens (combined, segment-limit, released-page, stale-selector, fault-with-open-file), and both preemption scenarios. Each preemption run records 240 timer IRQs and 221 involuntary switches. The runner-level label `SPECIMENS_PASS_MILESTONE_PARTIAL` means its direct specimen scope excludes the separately passing desktop G08 gate; it is not a failure of a specimen.

## Resource measurements

Guest static measurements from the lifecycle validation: desktop state/storage 103,696 bytes; machine state 1,049,224 bytes; guest RAM 1,048,576 bytes; IRQ queue 544 bytes; app slot 4,744 bytes. Host QEMU process peak working set: 92,696,576 bytes. Maximum sampled host private bytes: 1,666,392,064 bytes. These are process counters, not guest RAM or power/performance claims.

## Exact-source regression package

Sibling directory `../../regressions/gui22l-h-97b87e9/` contains raw output and validators:

- GUI-20 7/7, GUI-21 7/7, R11 10/10.
- M-02 three source-attributed boots; M-03 nine boots (3 standard, 3 idle, 3 fault).
- M-04 12/12 boots and six rollback-injection boots.
- GUI host 121, `kernel/scripts` host 121, tools 78, Retro tools 33 (one skipped), M-02 frame host 8, M-03 lifecycle host 12.
- Documentation integrity local required-file and merge-marker check PASS.

`kernel/scripts` discovery requires `S01_FIXTURE_DIR` to point at `docs/retro/evidence/r2-def077725242f37141cbbfadfc116fcc93f80c7e/regressions/s01`; without it the unrelated S-01 validator cannot import its fixture manifest. The successful run set this variable.

## Scope

GUI-22 acceptance passes for the bounded single-CPU x86-64 QEMU implementation. This does not resolve OQ-3/4/5/6/23/30 or create a permanent scheduler, DOS/DPMI ABI, or process contract. No physical hardware, power, calibrated performance, or general DOS compatibility claim is made. PR #42 remains draft and unmerged.
