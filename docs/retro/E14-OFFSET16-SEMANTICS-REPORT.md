# ProtoOS E14 — LE OFFSET16 Relocation Semantics Investigation

**Result: PARTIAL — the exact record, competing calculations, final runtime byte write, and relevant segment descriptors were captured. The code that produced the staged `0xE0` byte and the intended execution selector remain unresolved. E12 was not changed.**

**Branch:** `codex/retro-e14-offset16-semantics`

**Source base / tested source:** E13 `b9bc3e381960ea0357f17776096dd24ef375c4fa`
**Specimen:** Doom 1.9 shareware `DOOM.EXE`, 709,905 bytes, SHA-256 `b8020523561a5ad9706e009a52d61c578f37faafd85ac471962308406292ce27`, outside Git.

## Scope and governance

E14 is a host-only executable-format and DOSBox-X experiment. It made no kernel, boot-path, architecture-contract, E12, E13, `main`, or GitHub Actions changes. No ProtoOS loader, DPMI service, ABI, or DOS4GW implementation was created. Applicable decisions include AD-003 (isolation remains required), AD-005/AD-009 (bounded evidence-driven prototypes), AD-006 (selective compatibility, no Linux application ABI), AD-008 (does not settle implementation placement), and AD-011 (claims must match their evidence). OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. No architectural choice is made.

## Findings

### G0 — Inputs and baselines: PASS

The E14 worktree began clean at the specified E13 commit. The external game file matched the required byte count and SHA-256. E12 and E13 source, reports, evidence, and focused regression commands were reviewed. The E12 genuine-specimen operation was rerun and reproduced all 12,104 planned and independently verified records, including one OFFSET16. The E13 evidence remains a post-load correlation; it did not observe the relocation write.

### G1 — Format semantics: PARTIAL

IBM's *OS/2 16/32-bit OMF and LX Object Formats, Revision 8* defines source type `05h` as a 16-bit offset fixup, target flag `00h` as an internal reference, and the internal target offset as an offset into the named target object. Target flag `10h` selects a 32-bit target-offset field; flag `40h` selects a 16-bit object number. The document also says internal fixups can be ignored when objects load at their recorded addresses. These statements identify field types and target data, but do not, by themselves, settle how a DOS/4GW loader encodes a 16-bit source fixup when its target object's runtime base changes.

Open Watcom's `exeflat.h` independently names source value `0x05` `OSF_SOURCE_OFF_16` and target value `0x00` `OSF_TARGET_INTERNAL`. This corroborates record classification, not the loader's stored-value algorithm. No DOS/4GW loader source or independent runtime loader was available and executed in this investigation.

### G2 — Exact record and code context: PASS

E12's decoder identifies record 10969 at file offset `0x3F7D1` (`260049`). Its seven raw bytes are:

```text
05 00 0F 00 02 02 00
```

Decoded: source flags `05`, target flags `00`, logical page 70, signed page-relative source offset `+15`, source object 2 offset `0x0F`, source type OFFSET16, target object 2, target offset `0x0002`. The object number is one byte, target offset is a 16-bit word, additive is clear, and no optional source list is present. The reconstructed pre-fixup bytes are `02 00`. This is an internal OFFSET16 record, not a selector or pointer record. Object 2's LE flags are `0x1045` (readable, executable, preloaded pages, and 16:16 alias required); its big/default bit is clear, consistent with the 16-bit disassembly context.

The bounded 25-byte object sample disassembles in x86 16-bit mode. At object offset `0x0C`, bytes `2E 08 06 02 00` decode as `or byte ptr cs:[0x0002], al`; the record's two-byte destination at offset `0x0F` is that instruction's `disp16`. The runtime bytes instead decode the operand as `cs:[0xE002]`. This is instruction context only: E14 did not observe this instruction executing.

### G3 — Synthetic hypotheses: PASS for host calculations; no loader test

`tools/retro/e14_offset16.py` builds a seven-byte bounded internal OFFSET16 record independently of Doom and runs it through the existing strict E12 record decoder. It compares E12's object-relative calculation (H1) with an independently calculated low-16-bit runtime-linear value (H2):

| Target base | Offset | H1 object-relative | H2 low16(base + offset) | Distinguishes? |
|---:|---:|---:|---:|---|
| `0x60000` | `0x0002` | `0x0002` | `0x0002` | No |
| `0x61234` | `0x0002` | `0x0002` | `0x1236` | Yes |
| `0x1FE000` | `0x0002` | `0x0002` | `0xE002` | Yes |
| `0x120100` | `0x0010` | `0x0010` | `0x0110` | Yes |

Three unit tests also check record decode, truncation rejection, distinct expected values, and an explicit `NOT TESTED` loader status. These calculations distinguish hypotheses mathematically; they are not evidence of DOS/4GW or another loader's behavior.

### G4 — Runtime write: PARTIAL, direct final-copy evidence

DOSBox-X's existing linear memory-change breakpoint was set on `0x1FE010`, the high byte of record 10969's two-byte destination. Its startup baseline was `00`. It first caught unrelated writes `00 → 4D → 00`. After DOSBox-X read the final 1,277 bytes of `DOOM.EXE`, it caught `00 → E0` at the watched address. The captured 25-byte object at base `0x1FE000` then contained `02 E0` at offsets `0x0F–0x10`.

The CPU stopped immediately after the writing instruction. The observed instruction sequence was a 16-bit copy loop ending in `mov byte ptr es:[bx], al`; at the stop, CS:EIP was `0088:601B`, so the just-completed write was at `0088:6018`. AL was `E0`, BX was `0010`, and ES was `01D0`, whose observed base was `001FE000`. Thus `ES.base + BX = 001FE010`, and the final object-memory write of `E0` is directly observed. The source at `DS:1FAB` was separately sampled as `E0`.

This is direct evidence of the final byte copy into the runtime object, not the earlier operation that generated or prepared the staging byte. It does not establish whether the prior operation applied the LE fixup, used a selector rule, or performed another initialization adjustment. A second run watched the candidate staging address `0x187CDB` from startup: it caught an earlier unrelated `00 → EC` change during executable reads, then no further change at that address before the emulator proceeded to WAD reads. That attempt did not locate the staging transformation; see `runtime-stage-watch-attempt.txt`. DOSBox-X was intentionally stopped after capture; no guest process exit status is claimed. Exact bounded details are in `runtime-write-observation.json` and `runtime-write-events.txt`.

### G5 — Selector and address effects: PARTIAL

At the final-copy write, DOSBox-X reported CPL0, `CR0=0x11`, `CR3=0`, and paging disabled. The active code selector was `CS=0x0088`, base `0x17A660`, limit `0xB6EF`, DPL0; the 16-bit code context is consistent with the captured instructions. The read source was `DS=0x00A0`, base `0x186330`, limit `0x7CFF`; `DS.base + 0x1FAB = 0x187CDB`, where the sampled source byte was `E0`. The destination segment was `ES=0x01D0`, base `0x1FE000`, limit `0x1000`, DPL0.

The same capture's LDT showed selector `0x01CC`, base `0x1FE000`, limit `0x19`, DPL0, matching E13's object-2 descriptor. This is a different selector from copy destination `ES=0x01D0`. In the object code, the fixup supplies a 16-bit displacement under a CS override. If that instruction ran with the object-2 descriptor as CS, displacement `0xE002` exceeds its `0x19` limit. If run under a flat base-zero CS, its effective linear address would be `0xE002`, not `0x1FE002`. The experiment did not observe this instruction executing or establish its active selector, so the intended meaning of `0xE002` remains unresolved. Descriptor existence is not proof of use.

### G6 — E12 disposition: Outcome D, insufficient evidence

The runtime `0xE002` equals the low 16 bits of `0x1FE000 + 2`, but the captured final writer only copied a source byte that was already `E0`. H2 is therefore plausible but not demonstrated. H1 remains the value produced by E12's current object-relative model and differs from E13/E14 post-load bytes; neither the IBM field description nor this runtime write establishes which formula DOS/4GW used to prepare the source byte. H3 also remains possible. **No E12 code, tests, or historical claims were changed.**

| Hypothesis | Prediction for specimen | Evidence | Status |
|---|---:|---|---|
| H1 — object-relative | `0x0002` | E12 model; target field is object offset `2`; differs from observed loaded word | Not independently established |
| H2 — low 16 of runtime linear | `0xE002` | Matches E13/E14 loaded bytes and E14 final-copy source byte; generator not observed | Plausible, not proven |
| H3 — selector/runtime transformation or other | Unknown | Segment semantics at execution not captured | Unresolved |

### G7 — Focused verification: PASS / PARTIAL as recorded

- E11 parser tests: **PASS**, 4 tests.
- E12 relocation tests: **PASS**, 12 tests.
- E13 correlation tests: **PASS**, 8 tests.
- E14 synthetic hypothesis tests: **PASS**, 3 tests.
- E12 genuine specimen relocation/reconstruction: **PASS**, exit 0; all 12,104 records independently verified; specimen hash unchanged.
- E13 committed correlation replay: **PARTIAL**, expected exit 2; 13 samples, 10 matches and 3 mismatches representing the same unique OFFSET16 discrepancy.
- E13 evidence validator: **PASS**; E14 JSON parse, Python syntax, manifest checks and `git diff --check`: **PASS**.
- DOSBox-X final-byte memory write: **PASS as a bounded direct observation**; E14 semantics attribution: **NOT TESTED / unresolved**.
- QEMU, ProtoOS kernel, Doom execution under ProtoOS, E14 emulator process exit, and GitHub Actions: **NOT TESTED / NOT APPLICABLE**.

Exact reproducible commands, status codes, and captured stdout are in [`verification-results.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e14-offset16/verification-results.txt). Host and emulator provenance are in [`environment.json`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e14-offset16/environment.json). SHA-256 values for the byte-preserved E14 evidence artifacts are in [`SHA256SUMS.txt`](https://github.com/GeoBot985/ProtoOS/blob/fb4eab39135f0ca12d7f5438ab0c784daeadad30/docs/retro/evidence/e14-offset16/SHA256SUMS.txt).

## Recommended next narrow experiment

If the owner wants to resolve the remaining semantics, authorize a separate DOSBox-X instrumentation experiment that locates the earlier write which changes the staging byte from `00` to `E0`, then captures its source/target object context and selector state. A narrow write watch at the already observed source address may be a starting point, but E14's second-run attempt did not reproduce the relevant transition there; the address mapping must first be re-established. Separately, break on the object-2 instruction only if its execution can be observed without broad tracing, to identify the selector used and whether the instruction is reachable. Do not modify E12 based on H2's numerical match alone.

## Limitations and disposition

E14 resolves the record encoding, host-side predictions, final runtime byte write, and bounded segment state, but not the OFFSET16 generation rule or intended selector semantics. The DOSBox-X source checkout was used to inspect how its existing BPLM debugger detects changed bytes; the tested release executable is separately identified by its version and SHA-256. No game executable, WAD, full memory dump, full host log, or emulator binary is committed. **Disposition: KNOWLEDGE ONLY; partial runtime evidence.** No RAM, power, or ProtoOS performance measurement was part of this host-only question. **NOT APPLICABLE — no kernel/boot path is in scope.**

## References

- IBM, [OS/2 OMF and LX Object Formats, Revision 8](https://bitsavers.org/pdf/ibm/pc/os2/OS2_OMF_and_LX_Object_Formats_Revision_8_199406.pdf), LX fixup-record sections, pp. 78–80; object table and descriptor flags, pp. 66–67.
- Open Watcom, [`bld/watcom/h/exeflat.h`](https://github.com/open-watcom/open-watcom-v2/blob/master/bld/watcom/h/exeflat.h), `OSF_SOURCE_OFF_16`, `OSF_TARGET_INTERNAL`, and target flag definitions.
- DOSBox-X, [upstream repository](https://github.com/joncampbell123/dosbox-x); E14 debugger implementation inspected at source commit `b6abbd5980a885f5f310a4088c59a8688d1b116c`; tested release executable provenance is recorded separately in `environment.json`.
