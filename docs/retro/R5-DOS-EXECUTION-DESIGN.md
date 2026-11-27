# ProtoOS Retro R5 — DOS Execution Design

**Status:** Experimental implementation, isolated on `codex/retro-r5-dos-feasibility`  
**Authorization base:** `36f7a6b5aca3095ed31d96d37b6db3e5ce92aba8`  
**Tested implementation source:** `9a71c0727e22c9c7d16132623315c61b5be0ff9b`

## Scope

R5 tests one independently assembled DOS `.COM` application. A feature-gated, `no_std` interpreter executes its actual instruction bytes inside the booted ProtoOS x86-64 kernel. It is not native real-mode CPU execution, a DOS kernel, a DOS ABI decision, or a general compatibility subsystem.

## Runtime layout

```text
QEMU fw_cfg application bytes
        |
        v
R5-only ProtoOS entry (64-bit supervisor)
        |
        v
private protoos-dos16::Machine
  1 MiB address space; PSP at segment 1000h
  COM bytes at offset 0100h; initial SP=FFFEh
  instruction and output bounds
        |
        +-- decoded 16-bit x86 instructions
        +-- INT 21h AH=09h -> bounded captured output
        +-- INT 21h AH=4Ch -> AL exit status
        |
        v
result markers, measured resource-count equality, QEMU debug exit
```

The existing bounded `fw_cfg` transport supplies the file. The R5 feature selects one isolated test entry at compile time; the normal R2–R4 and M/S paths do not enable this feature. No permanent application, DOS-service, or kernel interface was added.

## Modeled machine state

- Registers: AX, CX, DX, BX, SP, BP, SI and DI; CS, DS, ES and SS; CF, ZF, SF and OF.
- A private 1 MiB byte array contains a minimal PSP at physical `0x10000`, entry bytes at physical `0x10100`, and the initialized stack. The measured `Machine` object is 1,049,152 bytes (1 MiB plus state and bounded output).
- Segment:offset translation is `segment * 16 + offset`. An address at or above 1 MiB is rejected. This is an explicit no-A20-wrap policy; address overflow never wraps into host memory.
- Instruction fetch is restricted to the loaded `.COM` image. Missing instruction operands and fetches beyond the file-backed bytes return `Truncated`; invalid segment/fetch addresses return a bounds error.
- The image maximum leaves the PSP and top-of-segment stack space disjoint. Host and guest execution are capped at 10,000 instructions; DOS string scanning and captured output are capped at 512 bytes.
- The `Machine` is static BSS in this experiment. R5 creates no dynamic page mappings. Before and after counters for existing memory leases are compared on both success and rejection; `RESOURCE|CLEAN|PASS` is emitted only when they are equal.

## Implemented instruction and service subset

| Group | Instructions | Semantics implemented |
|---|---|---|
| Immediate moves | `B8–BF`, `B0–B7` | 16-bit and high/low 8-bit register writes |
| Arithmetic/compare | `05`, `3D` | AX add and compare; CF, ZF, SF, OF updates |
| Branches | `74`, `75`, `EB` | Short JZ, JNZ and unconditional relative jump |
| Stack/no-op | `50–57`, `58–5F`, `90` | 16-bit register push/pop and NOP, with checked stack addresses |
| Segments/data | `8E`, `A0–A3` | Register-to-ES/SS/DS and byte/word moffs reads/writes |
| Software interrupt | `CD` | Only interrupt dispatch; unsupported vectors fail |
| DOS calls | `INT 21h`, AH=09h / AH=4Ch | Read `$`-terminated bytes from DS:DX; capture output; obtain exit code from AL |

All other opcodes and DOS functions fail explicitly. The supported subset is backed by direct unit cases for arithmetic flags, taken and untaken conditional branches, register-byte behavior, push/pop, segmented physical addressing, no-wrap bounds, instruction-fetch bounds, truncated input and DOS string limits. It is not a complete 8086 ISA implementation.

## Specimen

`specimens/retro-r5/hello.asm` is assembled by NASM 2.16.01 with `-f bin`; it has `BITS 16` and `ORG 0x100`. The committed 53-byte `hello.com` is compared byte-for-byte with the fresh assembly on every verifier run. Its entry instructions set AX to `0x13`, add `0x17`, compare with `0x2a`, conditionally branch to a failure exit, print the message using AH=09h, then exit with AH=4Ch and AL=`0x2a`. The successful path executes nine instructions. The failure branch exits with `0xff`.

## G0 alternatives and disposition

- **Native real mode:** rejected for this experiment. The existing boot is in x86-64 long mode; safely switching to real mode and back would affect kernel execution state, interrupt ownership and memory protection. DOS4GW protected-mode startup would need another monitor and is a separate scope.
- **Embedded interpreter:** selected. It keeps application bytes and modeled state bounded and host-independent, with no runtime dependency. The prototype is approximately 500 lines including tests and does only the work exercised here.
- **DOSBox/DOSBox-X components:** not imported. They provide broader CPU/DOS/BIOS/device behavior but bring frontend, DOS, device and host assumptions beyond this specimen and impose broader licensing/integration review. Existing project P-01 Unicorn results remain useful host-side comparison, not a ProtoOS guest implementation.

This selection gives knowledge about one `.COM` path; it does not decide long-term DOS support. Native real-mode execution is high-risk inside the current long-mode kernel. A complete DOSBox-derived subsystem is a much larger integration and licensing choice. A later DOS4GW experiment would require a separate owner-issued scope.

## Explicit limitations

The interpreter runs at the kernel's current privilege level; the experiment does not provide CPL3 isolation for interpreted instructions. DOS-visible INT 21h is private test behavior, not a permanent service. There is no BIOS, filesystem, DOS loader family, device emulation, A20 wrap, DOS extender, DOS4GW, graphics, audio, scheduling or cycle-accurate timing. No performance claim is made for real hardware or ordinary DOS workloads.
