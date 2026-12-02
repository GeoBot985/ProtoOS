# GUI-21 Protected DOS Service Feasibility

**Tested source:** `364566f8febe321c0132298b5a11131f4e5a37fc`  
**Baseline:** `ca04209b17d93b8b34c23b55bf5e91f1dec4c103`

## Question and finding

Can a native 32-bit CPL3 LE application issue a bounded `INT 21h`, receive selected trusted DOS-style services, continue executing, and terminate without leaving its isolated R11 execution context?

**Finding:** yes, for the self-authored specimen and the six-call subset in the GUI-21 specification. The experiment demonstrates actual vector-33 software interrupt delivery through a DPL3 gate, checked copy-in/copy-out against the application's private address space, read-only FAT-backed file access through S-01, resumable recoverable results, service-budget containment, extended-state preservation, and R11 cleanup.

This does not establish compatibility with commercial DOS applications, DOS/4GW, a particular extender ABI, or a permanent operating-system service boundary.

## Integration path found in source

- `fat/src/lib.rs` provides the existing bounded read-only FAT parser (`Volume::mount`, `open_file`, `seek`, and `read`). No filesystem parser was added.
- S-01 already maps the bootloader ramdisk at a supervisor-only, read-only, NX address. The boot image builder accepts `S01_RAMDISK_PATH`; the GUI-21 build path retains that input. A length is separately bounded to 64 MiB and sector alignment before mounting.
- GUI-21 calls the same parser over that mapping for each file operation. The application receives only a small numeric slot, not a pointer to the kernel parser, disk, or file object.
- R11 owns application image mappings, stack and private CR3. GUI-20's resumable exception entry already saves general registers and FXSAVE state before trusted Rust dispatch. GUI-21 reuses those mechanisms.
- Vector `0x21` is installed only during the experiment as a DPL3 gate and restored with the previous vector on exit. The return RIP saved by the CPU is used as-is.
- Calls from another vector are not treated as services. The unauthorized INT control reaches the existing contained #GP path; malformed service context is terminal.

The path is deliberately feature-local. The handle table, DOS register profile, RAM-disk adapter and test budget do not define a cross-application ABI or system-wide storage/handle API.

## Register and result profile

The tested flat protected-mode profile uses AH for function selection, EDX for a 32-bit user pointer, ECX for a 32-bit requested byte count, and BX for the four-slot per-application file handle. This is an explicit GUI-21 experiment convention; it is distinguished from conventional 16-bit DOS registers and any extender-specific interface.

AH=`30h` replies AX=`1606h`, representing a DOS 6.22 compatibility response only. AH=`09h` consumes a valid `$`-terminated UTF-8 string of at most 256 bytes and routes it to serial output after complete validation. AH=`3Dh` permits only read-only opens of a root-level 8.3 name; input is case-insensitive and stored uppercase. AH=`3Fh` reads at most 1,024 bytes and returns a short count or zero at EOF. AH=`3Eh` closes a slot. AH=`4Ch` records AL as exit status and does not resume the caller.

File-operation success clears CF; recoverable failures set CF and place the documented error in AX. Result writes preserve upper halves and unrelated saved registers. Handles 0–4 are excluded; handle 5–8 values can be reused after close, without a stale-generation claim. The only owner context in this experiment is the active R11 private CR3.

## Isolation, validation, and atomicity

The application remains CPL3, IOPL 0, and on its private CR3. Actual IF is clear in the tested profile. User pointers are accepted only within the current application data object or stack; every page in a nonempty span must be present, user-accessible, and NX, and write spans must be writable. This denies supervisor aliases, code pages, unmapped pages, stack guards, and spans extending beyond an owned object.

AH=`09h` copies to bounded staging before output, so malformed strings cannot cause partial visible output. AH=`3Fh` validates the full output span, reads only the requested amount into bounded staging, checks the parser's file length and returned count, copies the complete result, and then advances the saved file position. Rejected memory spans return an error without changing the file position or destination bytes in the valid portion of the cross-boundary control. Host tests cover span permissions and checked arithmetic; QEMU covers CPL3 mappings and the service return path.

Every call, including recoverable errors, counts against the per-application limit of 128. Requests 1–127 can be handled; request 128 is counted as rejected and contained before a service operation can change state. This is an experiment-local bound and is not an infinite-loop defense for ordinary non-faulting code.

## Self-authored test data

`tools/retro/generate_gui21_fat.py` constructs a raw 4 MiB FAT16 volume with a valid BPB, two FAT copies, root directory, and cluster chains. Its independent readback verifies BPB geometry, root entries, cluster boundaries, content, lengths, and SHA-256 before the volume is attached. The volume contains:

| File | Bytes | SHA-256 |
|---|---:|---|
| `TEST.TXT` | 39 | `153dc912013de686c4f0587e396a8b7f60093ddf638f014c9cbf5741c5563458` |
| `DATA.BIN` | 8 | `917695703459fb917504af39aca3003ec06b3b127ce4b187bd581e2c5a0373ed` |
| `EMPTY.BIN` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |

Image SHA-256: `ea8fd0d53635bd4efb13dba168ec768a8d671be1978aeccde29c926b3931cfc6`.

The volume is generated outside Git during acceptance and is not committed. The self-authored NASM application is compiled independently into an LE fixture and supplied via fw_cfg. No installer or commercial executable is involved.

## Runtime outcomes

The positive specimen made 12 service calls. It checked the version response, output string, TEST.TXT bytes across two reads, short-read result, EOF result, close, a zero-length DATA.BIN read, the eight binary bytes, x87/XMM/MXCSR state, general-register sentinels, and exit status 42. It deliberately left DATA.BIN open; AH=`4Ch` closed it before the R11 private mapping cleanup.

Negative controls demonstrated:

- Recoverable missing-file, write-open, invalid/closed-handle, and unsupported-function results followed by application completion.
- Supervisor, unmapped, executable, and out-of-owned-span pointers rejected before copying. A valid read afterward started at the unchanged file offset.
- Missing string terminator, oversized read, four-handle capacity, fifth-handle rejection, close/reuse, and automatic cleanup.
- A valid eight-byte read starting two bytes before a page boundary and continuing to the next owned writable page.
- An unrelated `INT 30h` contained as a #GP rather than counted as an INT 21h service.
- Exact budget exhaustion at 128 counted requests without a 128th service effect.

## Remaining uncertainty

The service subset is tested only against generated caller code with the selected flat 32-bit register profile. It says nothing about different real-mode or protected-mode DOS ABIs, PSP state, DOS environment conventions, extender-specific file calls, or additional services. Actual IF remains disabled; interrupt delivery and virtual IF semantics are outside scope. General DPMI, timers, device services, GUI output and application compatibility are not demonstrated.

The next feasibility question is whether a second independently authored caller can use this same narrow profile without relying on the fixture's assumptions. Independent review should compare the call contract and runtime transcripts before any new caller or service is attempted.
