# GUI-19 Instrumentation Assessment — GUI-19R

**Tested ProtoOS source SHA:** `e01dd22129d714e0ac12e660434f61984660065e`
**Spec-first commit:** `eda6482cd17fc8414dafa0318301649b283953f3`
**Result:** QEMU `int,pcall` failed the software-interrupt positive control; a narrow self-authored guest INT 21h hook passed it.

## Reference setup

The earlier GUI-19 G0 probe used QEMU 11.1 TCG and reached FreeDOS `D:\>`. Its log contained hardware timer interrupts but no software interrupt records. GUI-19R then reused the known-good Windows/QEMU FreeDOS environment with WHPX: QEMU 11.1, machine `pc`, one vCPU, 512 MiB, `-nic none`, QMP on `127.0.0.1`, read-only FreeDOS LiveCD, no shares/passthrough, and a disposable qcow2 overlay over the generated external FAT16 image. QEMU's Windows `-sandbox` option remains unavailable and was not enabled.

## Feasibility results

| Method | Positive-control result | Decision and limits |
|---|---|---|
| QEMU `-d int,pcall` | The self-authored COM invoked INT 21h AH=30h, AH=09h and AH=4Ch, but the QEMU trace stayed 0 bytes. | Reject this trace configuration as a DOS service tracer. The older TCG boot trace is hardware timer output only. |
| Guest-local self-authored COM TSR | It reported exactly one each of AH=30h, AH=09h and AH=4Ch before its own output/exit. The hook captured entry registers and caller CS:IP. | Selected bounded alternative for real-mode INT 21h visibility. It changes the guest interrupt chain and cannot see protected-mode DPMI, BIOS, or direct hardware access. |
| QEMU HMP/QMP register snapshot | At the host watchdog, it exposed CR0, segment selectors, EIP/ESP, descriptor-table registers and descriptor attributes. | Useful for an extender-era state snapshot, but no symbol or breakpoint tied it to the LE entry. |
| DOSBox-X debugger / GDB | Not used. | No equivalent isolated DOSBox-X guest was available; building or running a host debugger would add an unapproved isolation exception or expand the task. |

The guest hook is narrowly scoped to selected INT 21h functions. Its private INT 2Fh calls are only a test/arming protocol. It is not a general DOS debugger and does not claim complete API coverage. The self-authored COM control is the positive control; commercial bytes were not patched.

## Gate outcome

- **R1–R3:** pass. A host-generated FAT16 partition contained the verified archive payload and self-authored fixtures before QEMU boot. FreeDOS independently read it as C: and showed the `PSYCHODATA` volume.
- **R4:** pass through the guest hook; fail through QEMU `int,pcall`. The hook's counters and captured register records match the known COM calls.
- **R5:** pass as a bounded launch attempt. The original `PSYCHO.BAT` ran under a host watchdog set to 120 seconds. The watchdog issued QMP quit after 120.0295 seconds.
- **R6:** partial. DOS/4GW 1.97 runtime text and a protected-mode CPU snapshot were observed. The LE application entry, external companion EXEC call, application selector assignments, title menu, and runtime service inventory were not established.
- **R7:** evidence package and manifest are verified against committed Git blobs; the implementation report records the evidence commit SHA.

No DOSBox-X trace is represented as a QEMU trace. The QEMU `-sandbox` option was not available. This instrumentation decision makes no ProtoOS architecture or implementation choice.

AD-003 isolation, AD-005/AD-009 bounded evidence-led prototypes, AD-006 selected compatibility, AD-008 core/auxiliary boundary, and AD-011 claim-specific evidence apply. OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open.
