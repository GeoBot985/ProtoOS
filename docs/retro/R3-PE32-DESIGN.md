# ProtoOS Retro R3 — PE32 Experimental Design

**Status:** Bounded experimental adapter; no permanent PE/Win32 ABI is introduced.  
**Authorized base:** `goal/retro-r2-compat32` at `20e3666cddec306bdb5e61a97ec37ed7838d39a8`.  
**Implementation branch:** `codex/retro-r3-pe32-implementation`.

## Scope and execution chain

R3 is restricted to an independently compiled, freestanding PE32/I386 console-style specimen with no CRT, imports, relocations, TLS, or Windows process environment. It validates and executes actual 32-bit x86 instructions under QEMU in compatibility mode at CPL3. This is not a Windows API implementation or general PE loader.

```text
PE32 file in named fw_cfg entry
  → bounded transport read
  → no_std parser and complete load plan
  → M-02 frame leases and supervisor alias copies
  → private R3 page tables (RO/NX headers, RX text, RW/NX data/BSS)
  → R2 compatibility transition (CS 0x3b, SS 0x1b)
  → specimen arithmetic and private int 0x84 trap
  → existing exception entry restores 64-bit continuation
  → validate result/context, remove mappings, release leases
```

## Parser and input restrictions

`pe32/` is a standalone `no_std`, `forbid(unsafe_code)` parser, patterned after the repository's bounded ELF parser. It uses checked offsets and arithmetic, fixed-size section/page arrays, and named error categories. It accepts only an I386 PE32 executable at fixed base `0x40000000`, with at most four sections, within a 64 KiB file and image window. It validates DOS/PE/COFF/optional headers, section table and ranges, alignment, entry location, page-level overlap and W^X. Nonempty import, relocation, TLS and other runtime-dependent directories are rejected as unsupported.

Host tests cover valid headers/sections and mutations for truncation, signatures, machine/type, header bounds, unsupported directories, fixed base, oversized image, alignment, bounds, overlap, W^X and entry violations. The compiled fixture is separately checked with pinned LLVM inspection tools and is passed back through the Rust parser to capture its plan.

## Mapping and ownership

The PE file enters the guest using the existing bounded named `fw_cfg` transport. The loader completes parsing before exposing any user mapping. It allocates frames through the existing M-02 lease API, zeroes pages, copies only validated file-backed ranges through the established supervisor physical alias, installs a private R3 page-table root, and validates effective leaf permissions and lease ownership. Header pages are read-only/NX, text is RX, initialized data and virtual-only `.r3bss` pages are RW/NX. A separate stack page is RW/NX with an unmapped guard. No final mapping is W+X. The low identity tree remains supervisor-only; R2 and M-04 address spaces are not reused.

Failure paths clear any installed PTEs, restore the kernel root, update mapping ownership, release leases in reverse order, and compare free/owned/mapped counts with the pre-run baseline. Selected acquisition, copy and map-validation failures exercise rollback.

## Entry, trap and isolation

The entry VA is derived from validated `ImageBase + AddressOfEntryPoint`. Before entry, the loader reads the mapped PE entry and completion instruction bytes under the private root and compares them with the source file. It then uses the existing R2 long-mode-to-compatibility `iretq` transition. No instruction interpretation or translation occurs.

The specimen reads initialized data, updates writable initialized and zero-filled data, computes a deterministic 32-bit result, then uses the private `int 0x84` completion convention. The kernel checks the trap vector, instruction origin, CS/CPL, SS, stack bounds and result, restores kernel state, verifies sentinels and releases all pages before success. Separate compiled variants attempt protected supervisor reads/writes or report a deliberately incorrect result; genuine faults must show vector 14, CR2 `0x2000` and the expected page-fault access bits. Malformed and unsupported PE payloads must be rejected before entry and leave no present user PTEs.

## Limits and unresolved architecture

R3 is a feature-gated Retro experiment, not a permanent execution contract. It does not provide PEB/TEB, Windows startup state, imports, DLLs, relocations, TLS, CRT, system calls, process handles, a general address-space allocator or Win32 services. It does not resolve OQ-3, OQ-4, OQ-6, OQ-23, OQ-25–OQ-27 or OQ-30. No kernel-versus-service placement decision follows from this experiment. R4 and further compatibility milestones remain unauthorized.
