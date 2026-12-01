# GUI-18 — Protected-Mode Execution Feasibility

**Result:** `PASS` for the self-authored two-object 386 LE specimen using the existing R10/R11 path. A 32-bit CPL3 application consumed both the relocated cross-page `OFFSET32` pointer and an internal `selector16`, computed `42`, returned through the R11 completion gate, and released its resources. This is a narrow feasibility result, not general LE, DOS/4GW, or DOS application support.

## Evidence pins

- Integrated GUI-17 baseline: `fb64704cc8f7caae2404c9eb53cd7b524511c883` (`main` at branch creation).
- Specification-first commit: `e0d02678c588b142e2dd95d51792bd4abd70d04d`.
- R11 reuse assessment: `3c240e146f605ca10e1ec258fdb9ebd3c60d1870`.
- Tested implementation source: `56e41aa0eab96bdd752b372d364773ba0c3dfc4e`.
- Evidence and reports are committed separately after the tested source commit.
- Self-authored fixture: `specimens/retro-gui18/synthetic.le`, 12,655 bytes, SHA-256 `3c487a24081a62aa4656a123a23678b87bfe63964c74465956c883023682cb43`.

## Experiment

The specimen has two 8 KiB LE objects: a two-page executable code object and an 8 KiB writable data object with one initialized page and one zero-fill page. Its three raw fixup records represent two logical writes: one internal `selector16`, plus a four-byte `OFFSET32` represented by the verified adjacent-page pair. The OFFSET32 immediate begins at code offset 4094 and crosses the 4 KiB boundary. R10 preflights the records, coalesces the pair into one logical write, and applies each logical fixup once.

The application loads the selector fixup at entry and uses it to load `DS`. The existing selector `0x1b` resolves to the actual GDT descriptor `0x00cff2000000ffff`: present, DPL 3, writable data, 32-bit, base 0, effective limit `0xffffffff`. The LE object base is not treated as the descriptor base. With flat DS, the relocated linear pointer `0x40010008` reads the two fixture values (17 and 25); the program adds those values and stores `42` in its private data object.

The R11 controller verifies the cross-page relocated bytes before entry, while the application itself consumes the pointer and selector at CPL3. Serial/register evidence confirms CPL3, code selector `0x3b`, entry EIP `0x40000000`, the private CR3 at entry and completion, completion vector `0x84`, intact supervisor sentinel, restored kernel continuation, and allocator-count restoration.

## Boundaries and negative controls

The Rust LE parser now accepts only the tested OFFSET32 form (`source=0x07`, `target=0x10`) and internal selector16 form (`source=0x02`, `target=0x00`) in this feature, with width-aware bounds. Cross-page OFFSET32 records require exactly one matching adjacent-page continuation; malformed/missing/conflicting pairs and selector targets outside the declared object table are rejected before allocation.

QEMU controls covered code-page write, supervisor read, NX data execution, a DPL0 selector load from CPL3, invalid pair, invalid selector target, and injected failure after mapping. Every control completed through the bounded R11 controller with the expected fault/rejection and cleanup markers; no timeout was counted as a pass. An unchanged R11 positive case also passed.

## Outcomes and limits

- G0–G10: PASS for this bounded fixture and implementation. G3 uses the GUI-17 host reference at two placements/selector maps; the kernel QEMU run independently checks its resulting pointer/selector values and the guest consumes them.
- The selector result is specific to the existing flat user data descriptor and this specimen's linear placement. No selector allocator, GDT/LDT change, executable ABI, DOS service, DPMI, general LE loader, or commercial binary execution was added.
- QEMU was native Windows QEMU 11.1.0, `pc-i440fx-8.2`, TCG single-thread, one vCPU, 256 MiB. The run used `-nic none`, `-snapshot`, no shared folder, no passthrough, and a 60-second host watchdog per case. No physical hardware was used.
- Four LE object pages and one stack page were fixture payload mappings. The run does not measure total kernel/page-table memory, host peak RAM, power, latency, or performance.
- The GUI-18 M-01 QEMU boot path was exercised in all eight GUI-18 cases and the R11 positive regression. A separate historical/mainline boot matrix was not run; `main` was not modified.

## Governance

This stays within AD-003 isolation, AD-005/AD-009 bounded evidence-led prototyping, AD-010 ownership/lifecycle, and AD-011 verification. OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. No permanent execution architecture or broader compatibility claim is selected. GitHub Actions were not invoked; the repository's 11 workflows remain disabled.
