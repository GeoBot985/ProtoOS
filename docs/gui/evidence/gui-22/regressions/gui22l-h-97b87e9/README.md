# GUI-22L-H exact-source regression results

Tested implementation source: `97b87e902cf41bb68ebfb6a37583fd84b5173380`.

This directory contains exact-source QEMU evidence for GUI-20, GUI-21, R11, M-02, M-03, M-04 and M-04 rollback, plus host test output. All QEMU cases used QEMU 11.1.0 on native Windows. The corresponding command results and structured validator JSON are retained beside raw serial, stdout and stderr captures.

| Suite | Result |
|---|---:|
| GUI-20 | PASS 7/7 |
| GUI-21 | PASS 7/7 |
| R11 | PASS 10/10 |
| M-02 | PASS 3/3 |
| M-03 | PASS 9/9: 3 standard, 3 idle, 3 fault |
| M-04 | PASS 12/12 |
| M-04 rollback injection | PASS 6/6 |
| GUI host | PASS 121 |
| `kernel/scripts` host | PASS 121 |
| tools | PASS 78 |
| Retro tools | PASS 33, 1 skipped |
| M-02 frame host | PASS 8 |
| M-03 lifecycle host | PASS 12 |
| documentation integrity | PASS local required-file and merge-marker check |

The lifecycle diagnostic logging did not break existing validators: direct GUI-22 validation reports each specimen and preemption run as PASS; the complete host validator discovery passes with the tracked S-01 fixture path configured. The direct validator still emits `SPECIMENS_PASS_MILESTONE_PARTIAL` because its scope omits the separately validated desktop lifecycle gate.
