# M-03 — Preemptive Execution and Event Lifecycle Foundation

**Status:** Bounded implementation, hosted validation, and controlled `main` integration complete.
**Branch:** `milestone/m03-execution-lifecycle`  
**Starting source:** `008d70d9135e42c1e63f02433e5ef013f7cd7972`  
**Locally tested implementation source:** `2a97de1f69665b3b2037b8c2b4e6813bc1572a89`
**Hosted PR source:** `58271480a2e430f6c2c6f2f523674cdcacbf654e`
**Integrated `main` source:** `5ff90d29838008b060821b124c1e8cb9691a2f0c` (PR #4)
**Target:** x86-64 QEMU 8.2.2, `pc-i440fx-8.2`, `qemu64`, one TCG vCPU, 256 MiB.

## Authority and boundary

AD-018 was registered by PR #3 and is present on `origin/main` at `008d70d9135e42c1e63f02433e5ef013f7cd7972`. The owner separately issued the M-03 implementation goal. This milestone exercises only AD-018's two fixed CPL3 tasks, four lifecycle states, bounded FIFO round robin, PIT/PIC IRQ0, one internal event with at most one waiter, no-runnable interrupt-driven idle, contained task termination, and M-02 scratch-lease cleanup.

The implementation adds no general process manager, permanent scheduler, public task/event API, syscall ABI, priority policy, IPC model, SMP support, ARM64 scheduler, Linux ABI, or broader resource policy. Architecture Decisions and Open Questions were not edited. OQ-4, OQ-5, OQ-6, OQ-7, OQ-25, OQ-26, OQ-27 and OQ-30 remain open.

Applicable decisions: AD-001, AD-003, AD-004, AD-005, AD-007, AD-008, AD-009, AD-010, AD-011, AD-012, AD-014, AD-015, AD-016, AD-017 and AD-018. The change preserves the independent M-01 protection and M-02 memory lifecycle paths.

## Implementation

### Task and context model

The test module creates exactly two task records. The shared deterministic lifecycle state machine supports `New`, `Ready`, `Running`, `Blocked` and `Terminated`; runnable membership and the single waiter are validated after transitions. Tasks have separate CR3 roots, separate 16 KiB kernel stacks, saved interrupt frames, FXSAVE64 areas, and one optional owner-tagged M-02 scratch lease. The 176-byte saved trap frame contains all general-purpose registers plus RIP, RSP, RFLAGS, CS, SS and the interrupt vector/error fields.

The initial user RSP is the top of that task's mapped user stack. Interrupt/trap frames remain on its private kernel stack. Before every resumed user return, the kernel verifies that the task is `Running`, has not terminated, and that its CR3 root and TSS `rsp0` select the same task. User return frames are checked for CPL3 selectors, IF/reserved RFLAGS bits, user-stack range and code-page RIP range. The two kernel stacks and the separate idle stack each have a checked 64-byte guard.

At startup, the test verifies FXSR/SSE support, CR0/CR4 policy, disables OSXSAVE so unsaved extended state is not enabled, initializes aligned 512-byte FXSAVE64 areas, and preserves x87, XMM and MXCSR state. Each task loads distinct x87, XMM, MXCSR and stable general-register sentinels. Native guest runs verify those values after CPU-bound preemption and resumption. The standard workload checks stable saved registers, RCX/RBX command sentinels and the saved user frame; it does not restart a task after a switch.

### Timer, interrupts and round robin

The bounded test remaps the legacy PIC to vectors 0x20–0x2f, masks it during setup, installs IRQ0 at vector 0x20, and programs PIT channel 0 in one-shot mode with divisor 11,931 (nominally about 100 Hz). IRQ0 is unmasked only while the test timer is armed. Each IRQ is acknowledged with a master-PIC EOI; guest IRQ and EOI totals must match. A consumed timer is rearmed only when ready work or an internal deadline remains.

The interrupt gate clears IF while the scheduler and queue are changed, and setup begins with `cli`, preventing maskable nested scheduling on the single CPU. The selected task's TSS `rsp0` is installed with its CR3 before returning to CPL3. The existing double-fault IST remains in place; vector 2 uses a dedicated NMI IST stack. NMI follows a bounded failure path and never schedules. Timer/trap save and restore use the selected task's saved frame and xstate, not an initial entry stub.

The standard native workload has long CPU-bound A and B loops with no voluntary yield before each task records its completion marker. The validator requires timer-driven A→B and B→A preemption, both task starts, B's non-cooperative completion before A's, both individual preemption counters, and a maximum observed ready wait of at most one tick. With two equal FIFO entries, each tick moves the current task behind its continuously-ready peer; the one-tick threshold is checked in both shared host state tests and guest evidence. This is only a two-task test bound, not a general fairness or latency guarantee.

### Event, idle and termination

The private event uses a checked monotonic generation and at most one waiter. The CPL3 test command enters through the DPL3 vector 0x82 gate. Since the interrupt gate clears IF on this single CPU, the generation comparison and `Running → Blocked` mutation are atomic against maskable interrupts. A signal advances the generation, readies and enqueues a blocked waiter once, and verifies the waiter's service counter did not advance while blocked. Host tests cover wake-before-block, block-then-wake, duplicate signal, signaling a runnable task, a terminated waiter, cancellation/termination while blocked, invalid identities and queue invariants.

The separate idle image mode blocks B, finishes A, confirms no task is ready while the deadline remains, reloads the one-shot timer, and enters the assembly `sti; hlt; cli` idle sequence. Only the timer interrupt path processes the pending deadline and makes B ready. This is separate from normal A-to-B signaling. It demonstrates interrupt-driven wakeup, not physical power savings or hardware idle residency.

Normal completion and a deliberate B CPL3 write to a supervisor-only page both terminate the selected task. The fault path records vector 14, CPL 3, CR2 and error code 7, verifies B's saved state, removes B from selection without returning through B's `iretq`, and resumes A. For each scratch lease, the code validates ownership, unmaps and invalidates the mapping before release, then confirms the stale lease is rejected. It reacquires a released frame with a newer generation, verifies every word is zero, releases it again and checks final M-02 accounting.

## Verification results

All local results below are source-attributed to `2a97de1f69665b3b2037b8c2b4e6813bc1572a89`. Build outputs, raw transcripts and caches stayed outside the tracked source tree under `/home/geo/.cache`.

| Gate | Result | Evidence |
|---|---|---|
| G0 authority/isolation | PASS | AD-018 read from `origin/main` at the starting SHA; isolated milestone branch; no architecture/OQ edits |
| G1 task lifecycle/isolation | PASS | Three standard boots; distinct CR3 and kernel-stack values; checked task transitions and user return frames |
| G2 CPU/x87/XMM/MXCSR state | PASS | Three standard boots; both tasks' distinct GPR/FP/SIMD state markers passed after timer preemption |
| G3 real IRQ0/PIC/EOI | PASS | All nine mode boots; observed IRQ0, one-shot divisor, equal IRQ/EOI counts, zero spurious timer IRQs and timer accounting |
| G4 non-cooperative round robin | PASS | Three standard boots; A→B/B→A timer preemptions, both CPU-bound completion markers, bounded one-tick runnable wait |
| G5 event block/wakeup | PASS | Three standard boots and 12 shared lifecycle tests; one block and one wake; zero blocked service; race/termination cases covered |
| G6 no-runnable idle | PASS | Three independent idle-mode boots; fresh timer deadline, `hlt`, IRQ0 wake, B ready and resumed |
| G7 completion/fault/cleanup | PASS | Three standard and three fault-mode boots; fault provenance, peer continuation, stale-lease rejection, zeroed reuse and accounting |
| G8 M-01/M-02 preservation | PASS | 25 existing validator tests, 12 M-03 lifecycle tests, 8 M-02 frame tests, three M-01 boots and three M-02 verification runs passed locally; M-01 and M-02 hosted regressions also passed on PR and integrated `main`. |
| G9 host/QEMU/evidence/CI | PASS | Strict nine-boot validator passed locally, on PR and integrated `main`; host suites and negative controls passed; raw logs and structured evidence were uploaded as workflow artifacts. |
| G10 resource/TCG measurements | PASS | Bounded counts and section comparison below; no physical power or latency claim |
| G11 controlled integration | PASS | PR #4 merged; integrated `main` revision and post-merge M-01/M-02/M-03/documentation workflows all passed. |

### Hosted workflow evidence

All four workflows below completed successfully on integrated `main` `5ff90d29838008b060821b124c1e8cb9691a2f0c`:

| Workflow | Result | Run and retained artifact |
|---|---|---|
| M-01 QEMU regression | PASS | [Run 42776128292](https://github.com/GeoBot985/ProtoOS/actions/runs/42776128292); [artifact](https://github.com/GeoBot985/ProtoOS/actions/runs/42776128292/artifacts/13744197394) `m01-qemu-5ff90d29838008b060821b124c1e8cb9691a2f0c` |
| M-02 memory lifecycle regression | PASS | [Run 42776128076](https://github.com/GeoBot985/ProtoOS/actions/runs/42776128076); [artifact](https://github.com/GeoBot985/ProtoOS/actions/runs/42776128076/artifacts/13743897653) `m02-memory-lifecycle-5ff90d29838008b060821b124c1e8cb9691a2f0c` |
| M-03 execution lifecycle | PASS | [Run 42776128182](https://github.com/GeoBot985/ProtoOS/actions/runs/42776128182); [artifact](https://github.com/GeoBot985/ProtoOS/actions/runs/42776128182/artifacts/13743359099) `m03-execution-lifecycle-5ff90d29838008b060821b124c1e8cb9691a2f0c` |
| Documentation integrity | PASS | [Run 42776128255](https://github.com/GeoBot985/ProtoOS/actions/runs/42776128255); documentation-only check, not functional test evidence |

The PR checks also passed at `58271480a2e430f6c2c6f2f523674cdcacbf654e`: [M-01 42775326679](https://github.com/GeoBot985/ProtoOS/actions/runs/42775326679), [M-02 42775326656](https://github.com/GeoBot985/ProtoOS/actions/runs/42775326656), [M-03 42775326821](https://github.com/GeoBot985/ProtoOS/actions/runs/42775326821), and [documentation integrity 42775326832](https://github.com/GeoBot985/ProtoOS/actions/runs/42775326832). The M-03 artifact contains raw serial/QEMU streams, build logs, hashes, and structured evidence for all nine boots.

### Native image identities and observed run metrics

Each required mode completed three independent cold boots, each within the 20-second per-run timeout and with QEMU debug exit 33. Image hashes were stable across all three same-mode runs:

| Mode | QEMU boots | BIOS image SHA-256 | Representative guest results |
|---|---:|---|---|
| Standard | 3/3 PASS | `9554edb3b6613800b95c79c4b47ea569a7e4da29ee13b890527286e0cbd69d9c` | 12 timer IRQs/EOIs, 7 A and 5 B preemptions, one block/wake, max ready wait 1 tick, zero spurious IRQs |
| Idle | 3/3 PASS | `fadefecd2b99473132d7aa9d978d78ea8e5c230c76a34493b47e7515c38946f2` | one idle entry/exit, IRQ-driven deadline wake, one block/wake, zero spurious IRQs |
| Fault | 3/3 PASS | `7b63c8bf72b0d00aad6d30d7db7926be0902955e64cf58980e15e32b95963f19` | 3 timer IRQs/EOIs; B fault vector 14/CPL3/error 7; A completed; zero spurious IRQs |

The standard representative run observed TSC deltas from `0x2730c44` to `0x180fd443` between timer observations. This is a QEMU/TCG counter observation that includes variable emulation and serial instrumentation; it is not a calibrated elapsed-time interval or real-time guarantee. PIT's nominal rate is derived from the 1,193,182 Hz input and divisor 11,931.

### Resource and section measurements

- Exactly 2 task records at 264 bytes each (528 bytes total).
- Two task kernel stacks: 32,768 bytes total; idle stack: 16,384 bytes; each has a 64-byte checked guard.
- Per-task FXSAVE64 storage: 1,024 bytes total; each task's area is 512 bytes and 16-byte aligned.
- Trap frame: 176 bytes. The fixed runtime also holds default, kernel and temporary trap FXSAVE areas.
- Peak concurrent M-02 test leases: 2; all released before M-03 returns.
- Representative standard run: 12 ticks/preemptions, 16 context switches, 7/5 service ticks A/B, one voluntary yield, one event block/wake.
- BIOS image remains 2,589,696 bytes in both baseline and M-03 modes because the boot image is fixed-size. The linked kernel ELF file grew from 171,016 to 192,896 bytes. `size -A` totals grew from 630,950 to 665,678 bytes (+34,728): `.text` +12,448, `.rodata` +2,000, `.bss` +18,336, with the remaining changes in relocation/data sections. M-03 code is linked in the baseline image too, although its run path is feature-disabled; baseline build emits unused-code warnings for that mode.

The metrics describe this fixed two-task QEMU experiment. They do not measure physical CPU power, energy, battery use, hardware idle residency, production memory reclamation, real-time latency, SMP behavior or scheduling performance.

## Reproduction and retained evidence

Use Ubuntu 24.04/WSL with the pinned nightly already documented in `docs/DEVELOPMENT_ENVIRONMENT.md`, QEMU 8.2.2 and the repository checkout. Keep Cargo targets and images under the Linux home directory:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN=nightly-2026-11-08
export M01_CACHE_DIR="$HOME/.cache/protoos-m03"
export M03_EVIDENCE_DIR="$M01_CACHE_DIR/evidence"
export PROTOOS_M01_SOURCE_SHA="$(git.exe -C "$(wslpath -w "$PWD")" rev-parse HEAD)"
rustc --edition 2024 --test kernel/tests/m03_lifecycle_host.rs -o "$M01_CACHE_DIR/m03-host-tests"
"$M01_CACHE_DIR/m03-host-tests"
rustc --edition 2024 --test kernel/tests/m02_frames_host.rs -o "$M01_CACHE_DIR/m02-frame-host-tests"
"$M01_CACHE_DIR/m02-frame-host-tests"
python3 kernel/scripts/verify_m03.py --runs-per-mode 3 --timeout 20
```

The runner builds all three modes, rejects a source SHA that differs from Git HEAD or build metadata, and writes the image, build logs, raw serial/QEMU stdout/stderr, hashes and structured result to the cache. It requires QEMU 8.2.2 and validates each guest transcript, mode, image identity, expected exit status, IRQ/EOI accounting, task terminal states and scenario-specific ordering. Its mutation controls reject incomplete or fabricated evidence.

The original regressions can be rerun against the same source revision with `python3 kernel/scripts/build.py`, `python3 kernel/scripts/run_qemu.py --runs 3 --timeout 20`, and `python3 kernel/scripts/verify_m02.py`. In the local source-attributed run, the M-01 validator passed all three boots and the M-02 verifier passed all three lifecycle runs. The M-03 GitHub Actions workflow runs formatting, host tests, validator controls and all nine mode boots for kernel/workflow changes on pull requests, for kernel/workflow changes on `main`, and by manual dispatch. Documentation-only edits use the separate documentation-integrity workflow, avoiding redundant QEMU runs. Successful PR and integrated-main artifacts are linked above.

## Completion and boundary

G0–G11 are complete within AD-018's bounded experiment scope. PR #4 merged after the exact-head M-01, M-02, M-03 and documentation-integrity checks passed. The same four checks then passed on integrated `main`; source and artifact references are recorded above.

No M-04 work is included or authorized by this record.
