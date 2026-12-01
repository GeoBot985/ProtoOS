# GUI-19 Runtime Dependency Matrix

**Status:** Partial; game launch blocked before execution.
**Tested source SHA:** `8885f9fce409c3a9bf561df2aad36c3a624ff378`
**Specimen archive SHA-256:** `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c` (provenance unverified)

| Layer / question | GUI-19 finding | Confidence and limit | ProtoOS gap / next evidence |
|---|---|---|---|
| FreeDOS guest boot | FreeDOS 1.4 LiveCD reached `D:\>` under QEMU 11.1 TCG | OBSERVED_RUNTIME, DOS-only probe | Does not establish game compatibility |
| DOS interrupt trace | 1,892 hardware INT 08 records; zero software INT records in the DOS-only trace | OBSERVED for this boot and QEMU configuration only | TCG `-d int,pcall` did not expose DOS service calls; targeted guest hook may be needed |
| `PSYCHO.BAT` / MZ stub | Not run in GUI-19 | UNOBSERVED in this experiment; GUI-13 startup remains historical WHPX evidence | Run from staged guest volume with instrumentation |
| External DOS/4GW | Not run in GUI-19 | UNOBSERVED here; GUI-14's rename experiment separately supports external companion dependency | Observe open/EXEC or extender handoff in a safe guest |
| DPMI host and INT 31h | No game run; no software INT records | UNOBSERVED, not absent | Capture selected calls and identify caller/provider only with direct evidence |
| LE entry and protected state | No game run | UNOBSERVED | Capture entry CS:EIP, stack and selectors if a controlled debugger can expose them |
| DOS/BIOS services | DOS-only trace did not record software interrupts | UNOBSERVED for the game | Do not claim no use; improve instrumentation coverage |
| Resource opens / memory allocations | No game run | UNOBSERVED | Instrument only after a successful staged launch |
| Graphics, input, timing, audio | No game run | UNOBSERVED | Outside current result; no compatibility implementation authorized |

Previous GUI-13 title-menu evidence remains a separate FreeDOS/QEMU/WHPX observation with no call tracing. It does not upgrade GUI-19's runtime handoff claims.
