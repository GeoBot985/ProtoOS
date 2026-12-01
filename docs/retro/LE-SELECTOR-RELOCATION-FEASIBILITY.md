# GUI-17 — LE Selector Relocation Feasibility

**Tested source:** `46949aab2377226238f7c991a8ffa12dcae7f794`  
**Input:** Psycho Pinball `_P_.EXE`, SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`

## Specimen records

The independently decoded stream contains seven `selector16` records. Each record has source width 2, target object 2 and no target-offset field; target flags are `0x00`. They write a supplied selector value at these object-1 offsets:

| Record | Page | File offset | Object-1 destination | Source offset |
|---:|---:|---:|---:|---:|
| 12,186 | 44 | 99,152 | 178,937 | 2,809 |
| 12,522 | 46 | 101,726 | 184,974 | 654 |
| 12,524 | 46 | 101,736 | 186,081 | 1,761 |
| 12,523 | 46 | 101,731 | 186,110 | 1,790 |
| 13,309 | 50 | 108,789 | 203,162 | 2,458 |
| 13,308 | 50 | 108,784 | 203,192 | 2,488 |
| 13,307 | 50 | 108,779 | 203,222 | 2,518 |

All seven are structurally and semantically classified by the independent DOS LE parser and the GUI-16R stream. GUI-17 applies them only when the caller supplies a selector map. Two synthetic maps were used: `{1: 0x28, 2: 0x30}` and `{1: 0x38, 2: 0x40}`. Every selector destination was checked against that supplied value, and the write set was independently reconstructed.

## Boundary of the finding

This proves that the relocation routine can apply these records under an explicit object-to-selector mapping. The executable does not supply the runtime selector values in these records, and the experiment does not establish DOS/4GW's GDT/LDT layout, descriptor rights, selector allocation or runtime equivalence. Selector assignment remains an input contract for any future loader experiment; it is not chosen by this feasibility work.

No game or extender code was executed. The machine-readable record details and both synthetic placement results are in `docs/gui/evidence/gui-17/commercial-relocation.json`.
