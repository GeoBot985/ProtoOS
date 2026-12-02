# ProtoOS — GUI-22
## Protected-mode DPMI Memory and Descriptor Services

### 1. Objective

Extend the existing protected DOS execution environment with a bounded implementation of DPMI memory and descriptor services through INT 31h.

Demonstrate that a 32-bit DOS protected-mode application can:

- Query the DPMI host.
- Allocate and release linear memory.
- Read and write allocated memory from ring 3.
- Allocate and release segment descriptors.
- Configure permitted segment bases and limits.
- Access allocated memory through an application-owned segment descriptor.
- Terminate without leaking resources.

All services must operate through ProtoOS's existing protected execution architecture.

This milestone establishes another prerequisite for eventual DOS/4GW compatibility. It does not attempt to run DOS/4GW itself.

### 2. Baseline and repository governance

Before implementation:

1. Read all authoritative architectural documents, approved decisions and relevant milestone reports.
2. Inspect the existing protected DOS implementation, memory manager, descriptor tables, interrupt dispatcher and task lifecycle.
3. Establish the accepted GUI-21R implementation as the dependency baseline.

Known repository state:

- GUI-21R tested source: `ff63e0b6767b5de70273810479e44dc006a2abfd`
- GUI-21R branch HEAD: `33943a24fb5149c94a7e13838b7a95f9555cf99a`
- Dependency: PR #41.
- Last reported main: `ca04209b17d93b8b34c23b55bf5e91f1dec4c103`

Verify these references against the repository.

If GUI-21R remains unmerged, create GUI-22 as a stacked branch on the accepted GUI-21R head.

Proposed branch:

`codex/gui-22-dpmi-memory-descriptors`

Do not merge existing pull requests or modify main.

Do not introduce or execute GitHub Actions.

### 3. Architectural requirements

The following principles are mandatory:

- Native ProtoOS memory management remains authoritative.
- DPMI is a compatibility interface, not an independent operating system.
- DOS applications continue executing at CPL3.
- All privileged operations remain under kernel control.
- Application resource ownership must be enforced.
- Existing architectural contracts remain authoritative.
- Compatibility-specific state must not contaminate unrelated kernel or GUI components.
- Existing native and DOS application behaviour must remain intact.

Do not embed DOSBox, FreeDOS, an external CPU emulator or another DPMI host.

Do not grant guest applications elevated privileges to simplify compatibility.

### 4. Required INT 31h services

Implement the following bounded subset using the documented DPMI register conventions.

| AX | Service |
|---|---|
| 0000h | Allocate LDT descriptors |
| 0001h | Free LDT descriptor |
| 0003h | Get selector increment |
| 0006h | Get segment base address |
| 0007h | Set segment base address |
| 0008h | Set segment limit |
| 0400h | Get DPMI version |
| 0501h | Allocate memory block |
| 0502h | Free memory block |

Use the DPMI specification as the authoritative compatibility reference for input registers, output registers, flags, alignment requirements and error conventions.

Reference:

https://ftp.delorie.com/djgpp/doc/dpmi/ch5.n.html

Do not invent an incompatible register ABI.

Document any intentional restriction relative to the original DPMI specification.

The version query must describe the implemented compatibility profile without implying full DPMI compliance. Do not advertise unimplemented capabilities.

### 5. INT 31h protected dispatch

Extend the existing interrupt infrastructure to support controlled INT 31h requests from protected DOS tasks.

Requirements:

- User-callable interrupt entry.
- Controlled transition into kernel execution.
- Correct task identification.
- Correct preservation of the application register frame.
- Correct carry-flag results.
- Preservation of registers and flags not modified by the documented service.
- Predictable failure for unsupported functions.
- Safe return to CPL3.

Reuse existing trap and interrupt abstractions wherever appropriate.

Do not create a duplicate execution engine.

Native applications must not inadvertently acquire DOS compatibility services.

### 6. Linear memory allocation

Implement application-owned memory blocks using the native ProtoOS memory management infrastructure.

Each allocation must have:

- An owning task.
- A linear base address.
- A requested size.
- An actual mapped size.
- A compatibility memory handle.
- Explicit lifecycle state.

The allocated memory must be genuinely accessible to the owning CPL3 application through its address space.

Returning an address without creating a valid accessible mapping is not sufficient.

Requirements:

- Zero-initialized memory before exposure to the application.
- Checked arithmetic for allocation sizes and page alignment.
- Bounded per-task resource consumption.
- Deterministic failure when resources are exhausted.
- Rejection of invalid, stale and foreign handles.
- No exposure of kernel memory or another application's memory.
- Correct unmapping and reclamation on release.
- No resource leaks after failed operations.

Use existing native allocation primitives. If those primitives are insufficient, introduce only the smallest architecturally consistent extension necessary.

Do not simulate successful allocation through bookkeeping alone.

### 7. Descriptor management

Implement application-owned LDT descriptor allocation and management.

Descriptors must correspond to actual protected-mode CPU descriptor semantics.

Requirements:

- Allocate a requested contiguous descriptor count where supported.
- Return valid application selectors.
- Implement the documented selector increment.
- Track descriptor ownership.
- Permit valid base-address queries and updates.
- Permit valid segment-limit updates.
- Release descriptors safely.
- Prevent modification of reserved descriptors.

The implementation must not allow application requests to create:

- Ring-0 descriptors.
- Call gates or task gates.
- Descriptors exposing privileged memory.
- Descriptors exposing another task's private memory.
- Unrestricted physical-memory access.

The allocation defaults and permitted descriptor properties must be explicitly documented.

Account for x86 descriptor granularity and effective segment limits. Validate the actual address range represented by a descriptor, not merely the requested unrounded limit.

Base and limit changes must preserve all applicable protection invariants.

An unconfigured descriptor must not expose unintended memory.

Use a genuine hardware-backed descriptor path. A software-only descriptor table that cannot be used by a guest CPU instruction does not satisfy acceptance.

### 8. Ownership and lifecycle

DPMI resources must belong to the protected DOS task that created them.

The kernel must reclaim them when the task:

- Exits normally.
- Encounters a fatal protected-mode exception.
- Is terminated through the existing task lifecycle.

Define and implement safe behaviour for:

- Descriptors referencing released memory.
- Releasing descriptors currently loaded into segment registers.
- Invalidating cached descriptor state where necessary.
- Reusing released memory and selector slots.
- Repeated allocation and release cycles.

Descriptor-table updates must account for the CPU's hidden segment-register descriptor caches.

Changing a descriptor-table entry alone must not be assumed to invalidate an already-loaded descriptor.

Paging and existing task isolation must remain effective regardless of descriptor contents.

### 9. Protected-mode test specimens

Create small, deterministic, repository-owned protected-mode test applications.

Use actual guest machine instructions rather than host-side simulation.

#### Specimen A — DPMI discovery

- Query the DPMI version.
- Query selector increment.
- Verify documented register outputs.
- Invoke an unsupported service.
- Verify controlled failure.
- Continue executing successfully.

#### Specimen B — Linear memory

- Allocate multiple blocks.
- Write distinct patterns from CPL3.
- Read back and verify those patterns.
- Verify zero-initialization.
- Release the allocations.
- Confirm resource reclamation.

#### Specimen C — Descriptor execution

- Allocate descriptors.
- Configure a valid base and limit.
- Load an allocated selector into a permitted segment register.
- Execute real segment-relative memory reads and writes.
- Verify correspondence with the underlying linear memory.
- Restore segment state.
- Release resources.

This specimen is mandatory. Descriptor bookkeeping alone is not sufficient evidence.

#### Specimen D — DOS and DPMI integration

Use GUI-21R file services together with GUI-22 memory services:

1. Allocate a DPMI memory block.
2. Open a known fixture file using INT 21h.
3. Read its contents into the allocated memory using INT 21h.
4. Verify the bytes through ordinary protected-mode memory access.
5. Verify the bytes through an allocated segment descriptor.
6. Close the file.
7. Release the descriptor and memory.
8. Exit normally.

This demonstrates that the compatibility services operate together through native ProtoOS infrastructure.

### 10. Negative and boundary tests

At minimum, cover:

| Test | Required outcome |
|---|---|
| Zero-size allocation | Documented, deterministic result |
| Oversized allocation | Controlled rejection |
| Arithmetic overflow | Controlled rejection |
| Memory exhaustion | No corruption or leak |
| Invalid memory handle | Controlled rejection |
| Repeated memory release | Controlled rejection |
| Foreign task memory handle | Rejected |
| Invalid selector | Controlled rejection |
| Foreign task selector | Rejected |
| Reserved descriptor modification | Rejected |
| Descriptor exhaustion | Controlled rejection |
| Excessive segment limit | Rejected when unsafe |
| Base-plus-limit overflow | Rejected |
| Kernel memory targeting | No privileged access |
| Foreign application memory targeting | No cross-task access |
| Access beyond segment limit | Controlled protection fault |
| Access to unmapped released memory | Controlled protection fault |
| Access through a previously loaded selector after release | No unauthorized memory access |
| Unsupported DPMI operation | Controlled failure |
| Non-DOS task invoking DPMI | Rejected according to task policy |
| Normal task exit with outstanding resources | Complete reclamation |
| Faulted task with outstanding resources | Complete reclamation |
| Repeated allocation and termination | Stable resource baseline |

Use separate specimens for intentionally faulting operations so that each protection test has an independently verifiable outcome.

A rejected operation must not partially mutate ownership records, page mappings, descriptor state or allocation counters.

### 11. GUI integration

Execute the protected DOS specimens through the existing DOS application execution path.

Demonstrate:

- The DOS window remains responsive during application execution.
- Application output reaches the existing DOS window.
- Desktop interaction continues according to the current scheduling model.
- A guest protection fault does not crash the desktop.
- Closing or terminating a DOS application releases its DPMI resources.
- Subsequent DOS applications can launch successfully.

No new GUI widgets or desktop features are required.

### 12. Regression requirements

Run all applicable existing regressions, including:

- Protected-mode execution and trap handling.
- Protected DOS service tests.
- GUI-21R file service regressions.
- Register preservation and extended-state preservation tests.
- DOS application isolation.
- FAT filesystem regressions.
- GUI window lifecycle and input tests.
- Previously accepted native application tests.
- Documentation integrity.

Do not weaken an existing validator or change expected results merely to accommodate a regression introduced by GUI-22.

### 13. Acceptance evidence

Use the established native Windows/QEMU acceptance environment.

Record:

- Exact tested source commit.
- Build commands and toolchain versions.
- QEMU version and invocation.
- Boot-image identity and hash.
- Guest fixture identities and hashes.
- Complete serial logs.
- Validator output.
- Guest exit and fault outcomes.
- Memory and descriptor allocation counters.
- Resource baselines before and after each scenario.
- Evidence of actual CPL3 execution.
- Evidence of actual segment-relative CPU memory access.

The validator must check observable outcomes rather than merely accepting success markers printed by a specimen.

Where ownership or resource reclamation is asserted, include independent kernel-side evidence.

Do not classify host-side unit tests as equivalent to successful guest execution.

If the native environment is unavailable or guest execution cannot be validated, report PARTIAL or BLOCKED.

### 14. Completion gates

GUI-22 is accepted only when all gates pass.

| Gate | Requirement |
|---|---|
| G01 | Required INT 31h subset implemented |
| G02 | Real CPL3 memory allocation and access |
| G03 | Real protected-mode descriptor execution |
| G04 | Memory and selector ownership enforcement |
| G05 | Negative and boundary tests pass |
| G06 | Normal and abnormal exit reclamation |
| G07 | Combined INT 21h and INT 31h specimen passes |
| G08 | DOS window and desktop remain operational |
| G09 | Existing regression suite passes |
| G10 | Native QEMU evidence tied to exact source |
| G11 | Documentation and architectural integrity |

A failure in any mandatory gate prevents full acceptance.

### 15. Explicitly out of scope

- Full DPMI 0.9 or 1.0 compliance.
- DOS/4GW execution.
- Real-mode interrupt simulation.
- Real-mode callbacks.
- DOS extender loading and bootstrap.
- DPMI interrupt-vector management.
- Arbitrary descriptor access-rights manipulation.
- Physical-memory mapping.
- Memory block resizing.
- VGA or VESA enhancements.
- GPU acceleration.
- Windows application compatibility.
- Unrelated scheduler or GUI redesign.

Do not expand scope without owner approval.

### 16. Documentation and delivery

Create a GUI-22 milestone specification and execution report following the existing repository conventions.

Update the project status and compatibility service matrix.

Document:

- Implemented INT 31h functions.
- Register contracts.
- Compatibility limitations.
- Memory ownership model.
- Descriptor ownership model.
- Protection invariants.
- Resource lifecycle.
- Test results.
- Architectural changes and their justification.
- Outstanding prerequisites for DOS/4GW compatibility.

Commit and push the isolated branch.

Create a draft pull request against the appropriate dependency branch.

Report:

- PASS, PARTIAL, FAIL or BLOCKED.
- Tested source SHA.
- Final branch SHA.
- Pull request URL and base branch.
- Acceptance gate results.
- Regression results.
- Known limitations.
- Any architectural decisions requiring owner approval.
- Confirmation that main remains unchanged.

Do not merge the pull request.

Stop after completing GUI-22. Do not begin GUI-23.
