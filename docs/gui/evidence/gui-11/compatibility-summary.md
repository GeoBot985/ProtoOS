# GUI-11 DOS Compatibility Results

Tested source commit: `2824f986da024d38022fc0c0f23684eb2e0376e2`

The six fixed catalog entries were statically hash-checked and dynamically executed by `protoos_dos16::Machine`. Negative specimens are reported as expected failures, not as compatible DOS applications.

| ID | Specimen | Observed outcome | Expectation | Instructions | Operations | Input bytes | Output bytes |
|---|---|---|---|---:|---:|---:|---:|
| COM-01 | COM-01 | TERMINATED | PASS | 9 | 34 | 0 | 24 |
| COM-02 | COM-02 | TERMINATED | PASS | 25 | 54 | 1 | 32 |
| COM-03 | COM-03 | TERMINATED | PASS | 70515 | 70522 | 7 | 0 |
| COM-04 | COM-04 | UNSUPPORTED_OPCODE | EXPECTED_FAILURE | 1 | 1 | 0 | 0 |
| COM-05 | COM-05 | UNSUPPORTED_DOS_SERVICE | EXPECTED_FAILURE | 2 | 2 | 0 | 0 |
| COM-06 | COM-06 | BUDGET_EXCEEDED | EXPECTED_FAILURE | 64 | 64 | 0 | 0 |

Static scan candidates are explicitly incomplete byte-pattern observations; see `static-inspection.json`.
