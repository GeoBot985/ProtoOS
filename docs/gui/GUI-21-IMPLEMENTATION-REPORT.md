# GUI-21 Implementation Report — Protected-Mode DOS Service Mediation

**Branch:** `codex/gui-21-protected-dos-services`  
**Baseline:** `ca04209b17d93b8b34c23b55bf5e91f1dec4c103`  
**Tested source:** `ff63e0b6767b5de70273810479e44dc006a2abfd`  
**Evidence payload commit:** `28db7cc006b9ec10451c6e7383b036ece937cf26`  
**GUI-21R evidence payload commit:** `31b3d05ec1c61716220abfa1f8f6e9e03f32f437`  
**Evidence packaging commits:** `7061df580ae4e93739fd18263117cd26746137bb`, `498f32ef595016d097c6c3de301b44eeac1c89c0`  
**Status:** bounded experiment complete; draft PR for independent review

## Result

A self-authored 32-bit LE application executed at CPL3 and made genuine software `INT 21h` calls through a feature-local DPL3 vector-33 gate. The application queried the experimental DOS 6.22 response, printed through the bounded serial text route, opened and read files from a real FAT16 image through the existing S-01 parser, recovered from DOS-style errors, crossed a data-page boundary, and terminated with status 42. R11 restored the kernel context and released application mappings and leases.

The experiment supports only the six specified calls: AH=`30h`, `09h`, `3Dh`, `3Fh`, `3Eh`, and `4Ch`. This does not establish general DOS, DOS/4GW, DPMI, or a permanent system-call ABI.

## Implemented behavior

- Installed a temporary DPL3 interrupt gate only for vector `0x21`; the previous vector is captured and restored with the R11 IDT state. Other user software interrupts remain subject to the existing controlled fault path.
- Kept the application at CPL3, IOPL 0, actual IF clear, and in its private CR3. The saved RIP already points after `INT`; the handler does not advance it.
- Reused GUI-20's validated FXSAVE/FXRSTOR path. The positive application preserved x87, XMM0, MXCSR, and general-register sentinels across service calls.
- Used the read-only `protoos-fat-ro` parser over the bootloader-provided read-only S-01 RAM-disk mapping. The 4 MiB FAT16 volume is generated locally and attached through the bootloader/fw_cfg path; no host directory share, physical disk, commercial file, or network is used.
- Added a four-slot application-owned handle table. Numeric handles start at 5, belong to the active private CR3, and may be reused after close. No stale-generation protection is claimed. Termination closes all still-open handles before R11 cleanup.
- Checked complete application-owned spans and every touched PTE for source and destination access. Reads are staged in a fixed 1,024-byte buffer and copied only after the complete destination span and filesystem result are validated. Read requests above 1,024 bytes fail recoverably.
- Bounded AH=`09h` strings to 256 bytes, requiring a terminator and valid UTF-8 text before emitting any bytes. File names are root-only ASCII DOS 8.3 names, normalized to uppercase; device names, paths, wildcards, drive prefixes, and non-read-only opens are rejected.
- Counted accepted and rejected calls against a 128-request experiment budget. The 128th request is contained before service effects; the evidence records 127 successes and one rejection.

The selected protected-mode register conventions are experimental: AH selects the operation; EDX carries a flat 32-bit pathname/string/destination pointer; ECX carries a 32-bit read count; BX carries a private file handle. AH=`3Dh` follows the documented result convention: success clears CF and returns the handle in AX; failure sets CF and returns an error in AX. BX is unchanged on both paths, and setting AX preserves the high word of EAX. The fixture proves this with distinct BX and upper-EAX sentinels. The other five service conventions and deliberate differences are recorded in the feasibility note. AH=`30h` returns AX=`1606h` (AL 6, AH 22). These are not claims about every 16-bit DOS caller or extender convention.

## Verification

GUI-21R runs below are pinned to tested source `ff63e0b6767b5de70273810479e44dc006a2abfd`. Native reference environment: Windows, QEMU 11.1.0 (`v11.1.0-12130-ge470268ff4`), `pc-i440fx-8.2`, qemu64, one TCG vCPU, 256 MiB configured guest RAM, networking disabled, disposable `-snapshot` disk changes, and a 90-second host watchdog for the seven-scenario run. The 256 MiB value is configured RAM, not measured consumption.

| Verification | Result |
|---|---:|
| GUI-21 QEMU scenarios: positive, recoverable errors, invalid memory, bounds/handles, cross-page, unauthorized interrupt, budget | 7/7 passed |
| GUI-21 host model tests | 10 passed |
| GUI-21 evidence validator, including corrupted transcript tests | 8 passed |
| GUI-21 FAT16 builder test | 1 passed |
| Existing FAT parser host tests using the existing generated fixture set | 8 passed |
| Existing S-01 FAT16 raw-volume QEMU regression | 3/3 independent cold boots passed |
| R11 positive execution regression | 1/1 passed |
| GUI-20 positive mediation regression | 1/1 passed |
| R2 positive and supervisor-read protection-fault regressions | 3/3 cold boots each passed |
| Python syntax checks for the GUI-21 generator, runner, and validator | passed |

The positive specimen verified TEST.TXT in two reads (10 bytes, then a 29-byte short read), an EOF read returning zero, and DATA.BIN bytes including zero and non-ASCII values. It also opened EMPTY.BIN, returned zero bytes without changing the sentinel destination, checked the experimental version response and service text, and left DATA.BIN open for AH=`4Ch` cleanup. Before emitting the x87/XMM0/MXCSR/GPR preservation PASS witness, the application compared its post-call FXSAVE snapshot with the saved sentinels and wrote an application witness; the kernel then validated those witnesses and the explicit valid non-default MXCSR value `0x3f80`. The invalid-memory scenario rejected supervisor, executable, and valid-plus-invalid-span destinations without advancing the file position; a subsequent valid read began at offset zero. The bounds scenario demonstrated missing-terminator rejection, oversized-read rejection, four simultaneous handles, fifth-open rejection without slot consumption, an invalid close while two handles were open, unaffected use of the other handle, slot reuse after close, and automatic cleanup.

## Resource observations

- Test filesystem image: 4,194,304 bytes; image SHA-256 `ea8fd0d53635bd4efb13dba168ec768a8d671be1978aeccde29c926b3931cfc6`.
- Positive LE fixture: 8,545 bytes; assembled code 1,412 bytes; two 8 KiB image objects and a 4 KiB application stack are mapped for the R11 experiment.
- GUI-21 state: 200 bytes; handle table: 168 bytes; file-read staging: 1,024 bytes; string staging: 256 bytes; pathname staging: 13 bytes.
- Maximum simultaneous handles observed: four. Positive specimen left one open at termination; the bounds case left four open and all four were closed.
- Positive service calls: 14. Budget scenario: 128 requests counted, 127 successful and one rejected.
- R11 final mapping/lease accounting returned to the pre-load counts. No physical memory usage, filesystem throughput, or performance conclusion is inferred from QEMU timings.

## Scope and governance

The work reused S-01, R11 and GUI-20 mechanisms. It did not create a filesystem parser, kernel storage service, GUI integration, scheduler change, DPMI implementation, or permanent handle/service ABI. It leaves OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 open. Applicable project decisions AD-003, AD-005, AD-006, AD-008, AD-009, AD-010, AD-011, AD-014, and AD-015 remain respected; this is an isolated, evidence-driven host/QEMU prototype, not an architecture decision.

No changes were made to `main`. All 11 GitHub Actions workflows remain disabled. The original checkout and its unrelated untracked artifact were left untouched. RAM/power/performance measurement beyond configured resource bounds is not applicable to this prototype. **NOT APPLICABLE — no kernel/boot path change outside the existing R11 QEMU experiment is in scope.**

## Evidence

Raw QEMU transcripts, application LE fixtures, fixture-generation records, FAT file/image hashes, build logs, regression logs, structured results, and `SHA256SUMS.txt` are under [`docs/gui/evidence/gui-21/`](evidence/gui-21/). The tested source, evidence payload, evidence packaging, and this final report are committed separately so review can distinguish implementation from captured evidence and subsequent documentation.

The GUI-21R manifest was regenerated from the 147 evidence payload blobs committed at `31b3d05ec1c61716220abfa1f8f6e9e03f32f437`. A post-commit audit at report revision `436ca6b612ad5c5708efef580a200586114838b7` found all 147 paths present, zero unlisted files, and zero SHA-256 mismatches when recomputed from Git blob contents; the package has 148 tracked files including the manifest. The global `*.log` ignore rule is handled only by force-adding paths inside `docs/gui/evidence/gui-21/`. The tested GUI-21R source is `ff63e0b6767b5de70273810479e44dc006a2abfd`; later evidence and documentation commits are packaging-only.

## Limits and next feasibility question

There is no DOS PSP, environment block, EXEC, seek, file write, directory enumeration, standard-input handling, device-driver emulation, timer virtualization, general DPMI, or DOS/4GW runtime. The DOS-version reply and flat 32-bit register conventions are experiment-local. The next review question is whether an independently authored second protected-mode specimen can use these same six calls without relying on GUI-21's exact register assumptions; no compatibility expansion is started by this report.
