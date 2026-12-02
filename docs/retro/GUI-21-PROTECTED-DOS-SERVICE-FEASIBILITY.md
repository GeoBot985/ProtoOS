# GUI-21 Protected DOS Service Feasibility

**Tested source:** `ff63e0b6767b5de70273810479e44dc006a2abfd`  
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

The six service conventions were checked against the documented MS-DOS register descriptions in the [MS-DOS Encyclopedia, Section V](https://msarchive.pcjs.org/mspl13/msdos/encyclopedia/section5/) and termination behavior in [Section II](https://www.pcjs.org/documents/books/mspl13/msdos/encyclopedia/section2/):

| Service | Conventional result behavior | GUI-21 behavior and remaining difference |
|---|---|---|
| AH=`30h` version | AL is major version and AH minor version; optional OEM/serial fields are also described. | AX=`1606h` reports major 6, minor 22. This is a fixed experimental response; optional OEM/serial fields are not provided. |
| AH=`09h` display string | DS:DX points to a `$`-terminated string; the reference documents no result value. | EDX is a flat experimental pointer to at most 256 bytes of UTF-8. Successful call leaves EAX unchanged, clears CF and routes validated text to serial. Malformed spans/text return a deterministic error in AX with CF set and no partial output; that error channel is an experiment-local extension to a service documented as returning nothing. |
| AH=`3Dh` open | AL selects access/share mode, DS:DX names the file; success returns handle in AX with CF clear, failure returns error in AX with CF set. | Success returns the handle in AX and failure returns an error in AX; BX remains unchanged, and upper EAX is preserved. EDX is a flat 32-bit pointer and only root 8.3 read-only opens are accepted. The result convention is retained while pointer and access scope are narrowed. |
| AH=`3Fh` read | BX handle, CX count and DS:DX buffer; AX returns bytes read (zero at EOF), CF indicates errors. | Same result convention and BX ownership; ECX and EDX are 32-bit experimental operands. Reads are capped at 1,024 bytes and validated atomically. Empty-file/EOF reads return zero without copying stale staging-buffer contents. |
| AH=`3Eh` close | BX identifies handle; CF reports failure, while AX is documented as destroyed on success. | BX identifies the handle, CF reports status, and success deterministically returns AX=0. Returning zero is a deliberate deterministic choice where conventional DOS does not promise an AX result. |
| AH=`4Ch` terminate | AL is process return code; termination closes process files and does not return. | AL becomes the recorded status; only this experiment's application-owned handles are closed before R11 cleanup. It does not model a DOS PSP or process-wide DOS file table. |

For file services, success clears CF; recoverable failures set CF and place the DOS-style error code in AX. AH=`09h` success also clears CF as this experiment's uniform convention, although the reference describes no result. Result writes preserve upper EAX and unrelated saved registers. Handles 0–4 are excluded; handles 5–8 can be reused after close, without a stale-generation claim. The only owner context in this experiment is the active R11 private CR3. This register profile deliberately uses 32-bit flat pointers and a 32-bit read count instead of conventional 16-bit segmented operands; no additional service support is implied.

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

The positive specimen made 14 service calls. It checked the version response, output string, TEST.TXT bytes across two reads, short-read result, EOF result, close, a zero-length DATA.BIN read, the eight binary bytes, an EMPTY.BIN open/read/close cycle with an unchanged destination sentinel, x87/XMM0/MXCSR state, general-register sentinels, and exit status 42. It deliberately left DATA.BIN open; AH=`4Ch` closed it before the R11 private mapping cleanup. The xstate PASS marker is emitted only after the application compares its saved and live snapshots, writes its witness, and the kernel validates the witness and exact valid non-default MXCSR sentinel `0x3f80`.

Negative controls demonstrated:

- Recoverable missing-file, write-open, invalid/closed-handle, and unsupported-function results followed by application completion.
- Supervisor, unmapped, executable, and out-of-owned-span pointers rejected before copying. A valid read afterward started at the unchanged file offset.
- Missing string terminator, oversized read, four-handle capacity, fifth-handle rejection, close/reuse, and automatic cleanup.
- A valid eight-byte read starting two bytes before a page boundary and continuing to the next owned writable page.
- An unrelated `INT 30h` contained as a #GP rather than counted as an INT 21h service.
- Exact budget exhaustion at 128 counted requests without a 128th service effect.

## Remaining uncertainty

The service subset is tested only against generated caller code with the selected flat 32-bit register profile. It says nothing about different real-mode or protected-mode DOS ABIs, PSP state, DOS environment conventions, extender-specific file calls, or additional services. Actual IF remains disabled; interrupt delivery and virtual IF semantics are outside scope. General DPMI, timers, device services, GUI output and application compatibility are not demonstrated.

GUI-21R verification on source `ff63e0b6767b5de70273810479e44dc006a2abfd`: seven native Windows/QEMU scenarios passed; 10 service model tests and 8 positive/negative evidence-validator tests passed; the focused GUI-20 positive and R11 positive QEMU regressions each passed. The next feasibility question is whether a second independently authored caller can use this same narrow profile without relying on the fixture's assumptions. Independent review should compare the call contract and runtime transcripts before any new caller or service is attempted.
