# GUI-07 Test Matrix

**Tested source:** `7eedb1731cff0867884b9f6167100f7802ea9995`  
**Target:** Native Windows 11 / QEMU 11.1.0, x86-64  
**Classification:** Experimental acceptance evidence; not Ubuntu/QEMU 8.2.2 or physical-hardware evidence.

| Gate / area | Result | Evidence |
| --- | --- | --- |
| G0: inspect baseline, GUI/FAT coexistence and toolchain | PASS | `host/toolchain.json`, design and integration notes |
| G1: GUI and actual FAT image in one guest boot | PASS | `native-qemu/final-flow/result.json`, serial log |
| G2: bounded shared-parser filesystem adapter | PASS | GUI 88 tests; S-01 regression evidence |
| G3: Explorer navigation, selection, paging, independent instances and lifecycle | PASS | `native-qemu/final-flow/result.json` and screenshots |
| G4: text viewer, scrolling and bounded chunk reads | PASS | `native-qemu/final-flow/`; `native-qemu/large-document/` |
| G5: error states, capacity/resize robustness, idle behavior and resource observations | PASS with limitations | host tests, `native-qemu/unavailable/`, `resource-measurements/`; kernel stack peak not measured |
| G6: final native guest acceptance | PASS | Combined flow and separate large-document and negative scenarios, all at tested source SHA |
| G7: report, reproducible scripts and review package | PASS | This report, design, filesystem note, evidence README and checksums |
| GUI host tests | PASS | 88 passed |
| FAT parser host tests | PASS | 8 passed; includes FAT16/FAT32, MBR, malformed LFN fallback, I/O retry and corruption cases |
| GUI-07 / shared GUI / S-01 validator controls | PASS | 5 + 8 + 9 tests passed; 22 total |
| S-01 guest regression | PASS | 21 cases × 3 cold boots, plus exact-implementation 3-cold-boot FAT16 raw smoke; attribution note retained |
| M-01 to M-04 regressions | PASS | Existing captured native evidence: M-01 3, M-02 3, M-03 9, M-04 12 and 6 rollback boots |
| GitHub Actions | NOT RUN | Explicitly excluded; no workflow was triggered |
| Retro R5–R11 | NOT TESTED | Not required for this GUI-only integration |
| QEMU clean guest shutdown | NOT TESTED | Verifier terminates QEMU after the interaction loop; no shutdown path is claimed |
| Kernel stack high-water | NOT TESTED | No stack instrumentation was added |
| Filesystem write support, GUI-08, S-02 | OUT OF SCOPE | Not implemented |

## Exact focused commands

```powershell
cargo test --manifest-path gui/Cargo.toml --lib
$env:S01_FIXTURE_DIR = "$env:LOCALAPPDATA\ProtoOS\cache\r4-windows\s01-fixtures"
cargo test --manifest-path fat/Cargo.toml
Push-Location kernel/scripts
python -m unittest test_verify_gui07_qemu test_verify_gui_qemu test_verify_s01_qemu -v
Pop-Location
python -m py_compile kernel/scripts/verify_gui07_qemu.py kernel/scripts/verify_gui07_large_document.py kernel/scripts/verify_gui07_unavailable.py kernel/scripts/measure_gui07_state.py kernel/scripts/generate_gui07_fixture.py
```

The documentation-integrity workflow is a documentation check only. It was inspected but not executed in GitHub Actions.
