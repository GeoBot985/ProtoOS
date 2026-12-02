# ProtoOS — GUI-21
## Protected-Mode DOS Service Mediation

**Status:** Authorized for Codex implementation  
**Baseline:** `ca04209b17d93b8b34c23b55bf5e91f1dec4c103`  
**Branch:** `codex/gui-21-protected-dos-services`  
**Type:** Bounded compatibility feasibility experiment  
**Target:** Self-authored 32-bit protected-mode LE application  
**Environment:** Native Windows/QEMU  
**Integration:** Draft PR, independent review, owner-controlled merge

---

## 1. Objective

Demonstrate that a native 32-bit CPL3 application can invoke selected DOS operating-system services using `INT 21h`, receive valid results and continue executing within ProtoOS's protected application environment.

The application must be able to:

- Query the emulated DOS version.
- Output a text string.
- Open a real file on an approved read-only filesystem.
- Read bytes from that file.
- Close the file.
- Terminate through the DOS service interface.

The implementation must preserve isolation, resource ownership and application execution state.

This experiment does not establish general DOS or DOS/4GW compatibility.

## 2. Existing capabilities and reuse

Inspect and reuse the accepted implementations wherever possible:

| Existing capability | Relevance |
|---|---|
| R6 DOS console services | Existing INT 21h semantics and text-output concepts |
| R8 native service trap | Existing protected application service boundary |
| S-01 FAT filesystem | Existing bounded read-only filesystem parser |
| GUI-07 File Explorer | Existing file navigation and read capabilities |
| R10/R11 LE execution | Application loading, mapping and lifecycle |
| GUI-18 relocation | Protected execution of relocated applications |
| GUI-20/20R mediation | Resumable exception handling and state preservation |

Do not duplicate an existing filesystem parser or construct a second independent filesystem subsystem.

Interpreter-specific DOS implementations may inform service semantics, but must not be assumed directly reusable for protected-mode execution.

## 3. Governance

Preserve the applicable architectural decisions, particularly AD-003, AD-005, AD-006, AD-008, AD-009, AD-010, AD-011, AD-014 and AD-015.

OQ-3, OQ-4, OQ-6, OQ-23 and OQ-30 remain open.

This experiment must not establish a permanent syscall ABI, filesystem API, handle representation, DOS compatibility-service placement or IPC mechanism.

Commit this specification before implementation.

Use an isolated worktree and leave unrelated artifacts untouched.

All 11 GitHub Actions workflows must remain disabled.

## 4. G0 — Integration assessment

Inspect the actual current source and document:

- The GUI-20 resumable exception-return mechanism.
- Existing IDT installation and restoration.
- The protected application's register-frame representation.
- Current read-only FAT implementation and storage access paths.
- Existing File Explorer file-read facilities.
- R11 application resource ownership and cleanup.
- Extended CPU-state preservation.
- Existing DOS interpreter service semantics.

Select the smallest integration path that provides genuine filesystem-backed reads.

Explicitly identify whether the existing filesystem can operate against a bounded read-only memory-backed volume or an existing boot-disk interface.

If genuine filesystem integration requires substantial new storage infrastructure, stop and report that blocker rather than silently replacing the filesystem with a hardcoded file table.

## 5. Service invocation mechanism

Introduce an experimental protected-mode `INT 21h` service boundary.

Preferred approach:

- Install a feature-local DPL3 interrupt gate for vector `0x21`.
- Route it through an appropriately validated saved-frame handler.
- Reuse the existing resumable application execution path.
- Restore the original IDT configuration during cleanup.

The existing protected-mode application remains at CPL3. The service handler executes through the trusted kernel boundary.

A direct DPL3 gate is distinct from GUI-20's `#GP` instruction mediation.

The processor saves the instruction pointer following an authorized software interrupt. Do not advance it again.

If another mechanism is proposed, explain why it is safer or more appropriate before implementing it.

Do not expose arbitrary IDT vectors to CPL3.

## 6. Supported DOS service subset

Implement only these six services:

| AH | Function | Required semantics |
|---|---|---|
| `30h` | Get DOS version | Return an explicitly chosen experimental version |
| `09h` | Display string | Read a bounded `$`-terminated application string |
| `3Dh` | Open file | Open an approved existing file for read-only access |
| `3Fh` | Read file | Read a bounded byte count into application-owned writable memory |
| `3Eh` | Close file | Release the application's file handle |
| `4Ch` | Terminate | Record exit status and perform complete cleanup |

Document the exact supported register conventions.

For this experimental flat 32-bit profile, explicitly define the use of EDX and ECX for pointers and counts, and BX for file handles.

The chosen conventions must be distinguished from conventional 16-bit DOS and any specific extender's actual interface.

Do not claim compatibility with all DOS/4GW applications.

## 7. Service result conventions

For file operations, implement the applicable DOS-style carry-flag convention:

- CF clear on success.
- CF set on recoverable service failure.
- AX contains the appropriate result or documented DOS error code.

The service handler may modify only the documented result registers and status flags.

Preserve the upper register portions where required by the selected experimental profile.

Maintain:

- Actual application CPL3.
- IOPL zero.
- Existing actual IF policy.
- Private application CR3.
- Application stack and segment selectors.
- Supported extended CPU state.

Recoverable errors must return to the application. They must not automatically terminate execution.

Invalid exception provenance or compromised execution state must use the controlled terminal failure path.

## 8. DOS version query — AH=30h

Return a documented fixed experimental DOS version.

Suggested version: DOS 6.22.

Define the exact AL, AH and other returned register values.

The value is a compatibility response, not a claim that ProtoOS implements DOS 6.22.

The positive specimen must check the expected returned version.

## 9. String output — AH=09h

Read a `$`-terminated string from validated application memory.

Requirements:

- Maximum string length of 256 bytes.
- Validate every accessed byte.
- Stop at the first `$`.
- Exclude the terminator from displayed output.
- Reject missing terminators within the permitted bound.
- Reject unauthorized or unmapped memory.
- Avoid partial output when validation fails.

Route the validated string to an existing bounded ProtoOS text-output capability.

A serial transcript is sufficient for this milestone if it represents the actual service output.

Do not require GUI integration or introduce a new terminal application.

If visible framebuffer output can be reused cheaply without changing GUI contracts, it may be retained as additional evidence.

## 10. Filesystem-backed file access

Create a deterministic, self-authored test FAT volume containing at least:

- `TEST.TXT`, with known text bytes.
- `DATA.BIN`, with known binary bytes including zero and non-ASCII values.
- An empty file.

The volume must be a valid filesystem image readable through the existing approved FAT implementation.

Use a supported FAT variant rather than assuming FAT16 or FAT32 support.

The fixture generator must independently record file lengths and SHA-256 values.

Attach the volume through an existing safe guest-access mechanism.

A bounded read-only memory-backed FAT image supplied through QEMU `fw_cfg` is acceptable if it reuses the actual filesystem parser.

If an existing storage interface can supply the volume safely with less integration work, prefer that interface.

No host folder shares or physical disk access.

No file writes.

No commercial game files.

## 11. Open file — AH=3Dh

Accept only read-only opens.

Validate:

- Supported access mode.
- Application-owned pathname memory.
- Bounded NUL-terminated pathname.
- Allowed DOS filename format.
- Approved filesystem namespace.
- File existence and readability.
- Available handle capacity.

Initially support a single controlled directory namespace and ordinary DOS 8.3 filenames.

Document case-handling behaviour.

Reject unsupported:

- Drive switching.
- Parent-directory traversal.
- Arbitrary absolute host paths.
- Device names.
- Wildcards.
- Write and read/write access.
- Unsupported sharing-mode flags.

On success, allocate an application-private file handle and return it.

On recoverable failure, return the documented DOS-style error result and resume the application.

## 12. Application-private handles

Use a small bounded handle table, for example four simultaneously open files.

Each handle must retain:

- Open/closed state.
- Owning application context.
- File identity or existing filesystem reference.
- Current file position.
- File length.
- Read-only access mode.

Do not expose kernel pointers or physical addresses as DOS handles.

Reserve or explicitly exclude conventional standard handles 0–4.

A closed handle must be rejected.

A handle from another application context must be rejected.

Do not introduce a permanent system-wide handle namespace.

If numeric handles are reused after closing, document that behaviour; do not claim stale-generation protection unless implemented.

## 13. Read file — AH=3Fh

Read from the actual filesystem-backed file associated with the supplied handle.

The operation must:

1. Validate handle ownership and open state.
2. Validate the requested byte count.
3. Validate the complete destination memory span.
4. Determine the available bytes before EOF.
5. Read through the existing FAT implementation.
6. Copy only the returned bytes into application-owned writable memory.
7. Advance the file position by the actual bytes read.
8. Return the actual byte count.
9. Resume application execution.

Use a maximum individual read size of 1,024 bytes for this experiment.

Larger requests must produce a documented recoverable error.

Support:

- Normal reads.
- Multiple sequential reads.
- Short reads at EOF.
- Zero bytes returned at EOF.
- Zero-length read requests.
- Binary data containing zero bytes.

Do not read beyond the file's declared length.

Do not derive the returned bytes from hardcoded filename-specific data.

## 14. Checked application memory access

Introduce or reuse narrow checked copy-in and copy-out helpers.

Validate:

- Arithmetic overflow.
- Entire requested address span.
- Application ownership.
- Relevant private address-space identity.
- Actual page presence and permissions.
- Every page touched by the requested span.
- Read versus write permissions.
- Segment interpretation where applicable.

Reject supervisor mappings, unmapped pages, stack guard pages and writes into executable read-only mappings.

Do not validate only the first byte or first page of a multi-byte operation.

Do not dereference unchecked application pointers in kernel code.

For successful reads crossing a page boundary, verify that both pages are application-owned and writable.

Where possible, reuse GUI-20's memory-validation concepts without creating an unnecessary permanent general-purpose kernel API.

## 15. Failure atomicity

For a rejected read:

- Destination memory must remain unchanged.
- File position must remain unchanged.
- Handle ownership must remain unchanged.
- No bytes may be exposed from unauthorized memory or storage.

Use bounded staging where necessary to ensure the operation can be validated before committing its effects.

A failed open must not consume a handle slot.

A failed close must not affect another handle.

Recoverable filesystem or argument errors must produce a controlled DOS-style result.

Do not treat every invalid application argument as a fatal protection violation when a recoverable service error can be returned safely.

## 16. Close file — AH=3Eh

Release the selected application-owned handle.

Demonstrate:

- Successful close.
- Invalid-handle rejection.
- Rejection of a subsequent read using the closed handle.
- Handle capacity becomes available again.

All underlying file references and experiment-local resources must be released appropriately.

## 17. Terminate application — AH=4Ch

Terminate the application using the supplied DOS exit status.

This must replace `INT 84h` as the positive GUI-21 specimen's normal completion interface.

The internal R11 cleanup mechanism may still be reused.

On termination:

- Record the exit code.
- Close all remaining application-owned file handles.
- Restore the kernel execution context.
- Restore original IDT state.
- Restore supported extended CPU state.
- Restore the expected kernel address-space root.
- Release application mappings and leases.
- Verify final resource accounting.

Test automatic cleanup of at least one file deliberately left open.

The application must not resume after successful termination.

## 18. Positive application specimen

Create an independently assembled, self-authored LE application.

The specimen must:

1. Invoke AH=30h and verify the version.
2. Invoke AH=09h to output a known string.
3. Open `TEST.TXT`.
4. Read the file in at least two successive operations.
5. Verify the exact returned bytes.
6. Verify the correct short-read or EOF behaviour.
7. Close the file.
8. Open `DATA.BIN`.
9. Read and verify binary content.
10. Exercise a zero-length read.
11. Leave the second file open deliberately.
12. Terminate through AH=4Ch with exit status 42.

Use actual application-side checks for returned register values and CF.

Perform ordinary native application instructions between service invocations.

Preserve distinctive general-purpose and supported extended-state sentinels across the service sequence.

The final result alone must not be the only indication of successful service execution.

## 19. Negative controls

Use a focused set of QEMU specimens covering:

### N1 — Recoverable DOS errors

Within one application execution:

- Open a nonexistent file.
- Attempt an unsupported write-mode open.
- Read using an invalid handle.
- Read using a closed handle.
- Attempt an unsupported DOS function.

Verify the expected CF/error result for each call and successful application continuation.

### N2 — Invalid memory

Test:

- Supervisor-memory pathname pointer.
- Unmapped pathname pointer.
- Supervisor-memory read destination.
- Executable read-only destination.
- Destination spanning a valid page and an invalid page.

Verify controlled rejection, unchanged destination bytes where observable, unchanged file position and continued execution.

### N3 — Bounds and resource exhaustion

Test:

- Missing string terminator.
- Oversized read request.
- Handle-table exhaustion.
- Recovery after closing a handle.

### N4 — Valid cross-page read

Read into an application-owned writable buffer spanning two mapped pages.

Verify exact bytes on both pages and correct file-position advancement.

### N5 — Unauthorized interrupt boundary

Verify that an unrelated, non-authorized software interrupt is not accepted as an INT 21h service request.

Use existing controlled fault-containment mechanisms.

Consolidate compatible negative cases into a small number of application specimens rather than one QEMU boot per argument variation.

Unexpected kernel crashes or host-watchdog timeouts are not passing negative controls.

## 20. Bounded execution

Introduce an explicit experiment-local service-call budget, suggested maximum 128 invocations.

Count successful and rejected requests.

On exhaustion, contain the application and release its resources.

Preserve the existing host-side QEMU watchdog.

The service-call budget does not establish a general scheduler or protection against non-faulting infinite loops.

No timer or scheduler redesign is authorized.

## 21. Extended-state and privileged-instruction compatibility

Reuse GUI-20R's accepted extended-state preservation mechanism where appropriate.

Do not silently omit it from the new INT 21h resumable path.

The supported x87/SSE state must survive service handling.

If practical, include one previously supported GUI-20 privileged instruction in a mixed service/mediation specimen.

This is an optional integration witness, not permission to expand the instruction subset.

Actual interrupt delivery, virtual interrupt shadow behaviour, AVX state and arbitrary foreign instruction support remain outside scope.

## 22. Host-side tests

Implement focused tests for:

- DOS function decoding.
- Supported calling conventions.
- CF and AX result handling.
- Filename validation.
- Handle allocation and release.
- Handle ownership.
- Invalid and closed handle rejection.
- Sequential file positions.
- EOF and short reads.
- Zero-length reads.
- Capacity exhaustion.
- Copy-in/copy-out span validation.
- Failure atomicity.
- Termination cleanup.
- Service-call budget.
- Evidence-validator rejection of corrupted transcripts.

Prefer pure logic tests for service and resource management.

Actual native invocation, resumable execution and memory isolation require QEMU evidence.

## 23. Focused regressions

Run the following against the exact tested source:

- GUI-20 positive mediation specimen.
- GUI-20 OUTSB supervisor-memory rejection.
- R11 positive execution.
- Relevant existing FAT filesystem host tests.
- Existing filesystem-read QEMU regression where available.

If shared exception-entry assembly is modified, also run an appropriate R2 positive and protection-fault regression.

If existing framebuffer or GUI functionality is modified, run the relevant narrow regression.

Do not run the complete historical matrix without a source-based justification.

Preserve original version-pinned test modes.

Use the established experimental native Windows/QEMU 11.1 path where appropriate.

## 24. Runtime evidence

Record machine-verifiable evidence for:

- Source and executable fixture hashes.
- Filesystem image hash.
- File lengths and content hashes.
- Application entry state.
- INT 21h vector and fault/trap provenance.
- Application CPL and CR3.
- Service function number.
- Relevant input registers.
- Returned register values.
- Returned CF.
- Handle allocation, ownership and release.
- Requested and actual read lengths.
- File position before and after.
- Destination memory validation.
- Actual returned data or its digest.
- Subsequent application execution witness.
- Extended-state preservation.
- Termination status.
- Automatic handle cleanup.
- Final mapping and lease accounting.

The validator must enforce operation ordering and identify contradictory, duplicated or missing events.

Differentiate immediate interrupt-return addresses from subsequent application execution witnesses.

Record recoverable DOS errors separately from terminal application faults.

## 25. Resource observations

Report:

- Configured guest RAM.
- Test filesystem image size.
- Application image and stack allocations.
- Handle-table size.
- Maximum simultaneous handles.
- Read staging-buffer size.
- Service implementation state size.
- Actual service counts.
- Successful and rejected calls.
- Final resource-accounting result.

Do not present configured guest RAM as measured memory consumption.

Do not infer physical filesystem throughput or real application performance from QEMU acceptance timings.

## 26. Explicit exclusions

GUI-21 must not implement:

- Commercial game execution.
- DOS4GW runtime execution.
- General DPMI support.
- INT 31h services.
- MZ executable loading.
- PSP or DOS environment construction.
- DOS EXEC.
- General process creation.
- Directory enumeration.
- File creation, deletion or writing.
- File seeking.
- Complete DOS pathname semantics.
- Standard-input handling.
- General device-driver emulation.
- VGA, sound or DMA emulation.
- Timer virtualization.
- General scheduler changes.
- Permanent filesystem or syscall ABI.
- Permanent compatibility-service placement.

Do not create a second filesystem parser.

Do not substitute hardcoded file contents for actual filesystem-backed file reads.

## 27. Deliverables

Create:

`docs/gui/GUI-21-IMPLEMENTATION-SPECIFICATION.md`

`docs/gui/GUI-21-IMPLEMENTATION-REPORT.md`

`docs/retro/GUI-21-DOS-SERVICE-INTEGRATION-ASSESSMENT.md`

`docs/retro/GUI-21-PROTECTED-DOS-SERVICE-FEASIBILITY.md`

`docs/gui/evidence/gui-21/`

Retain:

- Specification-first commit.
- Tested source SHA.
- Self-authored assembly fixtures.
- Reproducible FAT volume generator.
- File and volume hashes.
- Exact build and QEMU commands.
- Native tool versions and hashes.
- Host test results.
- Raw QEMU transcripts.
- Structured validation results.
- Focused regression evidence.
- Resource accounting.
- SHA-256 evidence manifest.

Verify every manifest-listed path and digest against committed Git blobs.

Ensure raw transcripts are retrievable from the pushed branch.

Keep source, evidence and final report commits distinguishable.

## 28. Acceptance gates

| Gate | Requirement |
|---|---|
| G0 | Correct baseline and spec-first commit |
| G1 | Source-based integration assessment |
| G2 | Genuine protected-mode INT 21h invocation |
| G3 | DOS version query and bounded string output |
| G4 | Actual read-only FAT-backed file open |
| G5 | Correct sequential file reads and EOF |
| G6 | Application-private handle ownership |
| G7 | Recoverable DOS error semantics |
| G8 | Checked memory access and failure atomicity |
| G9 | Valid cross-page file read |
| G10 | Native continuation and extended-state preservation |
| G11 | DOS termination and automatic handle cleanup |
| G12 | Focused regressions pass |
| G13 | Source-pinned evidence and manifest integrity |
| G14 | No unauthorized architecture expansion |

A hardcoded in-memory filename-to-byte mapping is insufficient for G4 and G5.

## 29. Stop conditions

Stop and report if:

- INT 21h cannot be exposed safely to CPL3.
- Correct native continuation cannot be established.
- Actual filesystem integration requires a substantial new storage subsystem.
- Application memory validation cannot be performed safely.
- Failed operations corrupt destination memory or file position.
- A file handle can expose another application's resources.
- Extended CPU state is corrupted.
- Resource cleanup fails.
- The experiment requires a permanent architectural decision.

Do not weaken isolation or validation to achieve a passing result.

## 30. Completion

GUI-21 succeeds when a self-authored protected-mode LE application uses genuine INT 21h requests to obtain operating-system services, reads real filesystem-backed data, handles recoverable errors, continues native execution and terminates with complete resource cleanup.

Push the isolated branch and open a draft PR.

Do not merge automatically.

Do not start GUI-22.

Conclude with demonstrated capabilities, unresolved limitations and one recommended next feasibility milestone.