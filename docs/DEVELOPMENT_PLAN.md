# ProtoOS — Evidence-Driven Development Plan

**Version:** 1.1 · **Updated:** 2026-11-08  
**Status:** Owner-approved development strategy (AD-005 as amended by AD-009). Specific new prototypes, contracts, and any OS construction still require separate authorisation.  
**Governing sources:** `FOUNDING_CHARTER.md`, `ARCHITECTURE_DECISIONS.md`, `OPEN_QUESTIONS.md`, `PROTOTYPE_PORTFOLIO.md`.

## 1. Strategy: a portfolio, not a progressively growing MVP

ProtoOS is first **researched through multiple small, independent, disposable prototypes**. We do not build a kernel to demonstrate one workload, force unrelated experiments to use a common API, or assume any prototype should become the production system.

The stages are:

1. **Explore with targeted prototypes:** run existing Windows/Linux/WSL/emulator/QEMU-hosted experiments to uncover unavoidable behaviour, performance costs, and risks.
2. **Synthesize evidence and approve architecture:** compare experiments, identify stable requirements, propose contracts and boundaries, explicitly decide what to build and how.
3. **Construct and integrate ProtoOS only after approval:** establish a small real bootable baseline, then continuously integrate selected, independently tested components.

Stages are decision gates, not a requirement to finish every prototype. Additional experiments can be started whenever an unanswered architectural question warrants them. Once an OS integration path is authorised and bootable, keep it regression-tested.

**Compatibility boundary:** Windows application support means reproducing necessary selected Windows behaviours. Wine is a reference and selective source-code donor, **not** a requirement to port the full Unix-hosted runtime. Never turn ProtoOS into a Linux/POSIX clone to accommodate Wine. Selected Linux driver source is a separate, driver-specific reuse experiment, not a general Linux userspace ABI.

## 2. Working cycle

**Explore → Decide → Design → Implement → Validate → Reassess.**

- **Explore:** State a hypothesis, alternatives, risk, and what observation would settle it.
- **Decide:** The owner authorises the experiment and, separately, any architectural choice. A passing test is not architecture approval.
- **Design:** Specify just enough of a temporary harness and interfaces to measure the hypothesis; **avoid premature permanent common contracts**.
- **Implement:** Build or adapt a minimal executable specimen. Reuse established code where it reduces experiment cost.
- **Validate:** Run actual code, including an adverse/failure case where informative; save versioned commands, logs and resource measurements as appropriate.
- **Reassess:** Stop, extend only to resolve a material uncertainty, or discard. Classify reusable **code**, reusable **design**, and **knowledge-only** results.

Do not confuse compilation with successful execution, or a hosted experiment with a verified kernel or bare-metal capability.

## 3. Stage A — Independent prototype portfolio (current)

**Objective:** Challenge ProtoOS's highest-risk assumptions before they harden into requirements or kernel decisions. See `PROTOTYPE_PORTFOLIO.md` for the full candidate register and status.

| Track | Core research question | Example bounded evidence |
|---|---|---|
| **DOS host** | What is needed to execute a small legacy binary with interactive text I/O? | Tiny .COM program, reproducible host-run input/output and lifecycle, explicit emulator limitations |
| **Windows host** (E-01) | Which Windows semantics are necessary, and can selected Wine code depend on a narrow native-style host interface? | Baseline Wine run (E-01A PASS on WSL2), then a real selectively adapted source path |
| **Driver host** (E-02) | Can selected Linux driver source run with narrow, explicit hardware/kernel assumptions? | Pinned driver source, observed callback/operation path, known missing dependencies |
| **Execution host** | Which execution, isolation, scheduling and memory behaviours are intrinsically required? | Focused hosted or emulated tests, costs and limits; no claim of native kernel isolation |
| **Storage host** | What resource, error, persistence and recovery semantics are required? | Bounded file operations with failure injection and lifecycle evidence |
| **Device host** | What I/O events, device discovery, lifecycle and interrupts must a host expose? | Simulated/physical device experiment with traceable event and ownership behaviour |
| **Portability/power** (E-03/E-04) | Which policies and contracts survive changing architecture/host, and when can idle wakeups be reduced? | Cross-host checks, workload traces, deadlines and limitations |

These are **proposed areas, not a mandate to build every track**. Choose or stop experiments when they answer consequential questions. QEMU may host a prototype; a QEMU **kernel boot** remains a separately authorised experiment.

**Stage A evidence gate:** Maintain a succinct ledger of proved, disproved, untested and host-specific assumptions; record candidate contracts without promoting them to approved ABI or kernel obligations.

## 4. Stage B — Evidence synthesis and owner architecture decisions

Once a decision is sufficiently informed, compare relevant experiments and alternatives. Distinguish:

- Behaviour applications require from their environment.
- Historical implementation choices of Wine, DOS, Linux, existing drivers, or test hosts.
- Minimum genuine privileged mechanisms versus replaceable higher-level services.
- Costs in memory, latency, energy, portability, failure handling, security and engineering complexity.
- Code safe to reuse versus designs to recreate versus knowledge-only findings.

Present each proposed architectural decision with evidence, trade-offs, platform constraints and unresolved questions. **The owner decides** whether and when to authorise the first bootable ProtoOS milestone. No stage-A prototype implicitly triggers it. It is acceptable to defer architecture and run another bounded experiment.

## 5. Stage C — Separately approved OS construction and integration

AD-016 approves the bounded M-01 x86-64 QEMU foundation, and the owner separately issued its implementation goal after the AD-016 registration gate passed. M-01 is complete and integrated on main at `2bf463556d68ef157042bf03d58352e4ae04c3b1`, with local and hosted G0–G6 verification. This does not approve general OS construction beyond AD-016 or any later milestone.

Preserve the integrated M-01 baseline with focused module tests, QEMU regression checks and versioned evidence. A passing QEMU result is not proof of equivalent behavior on bare metal. Raspberry Pi 5 and other CPU architectures require separate platform validation. All M-01 exclusions and open questions remain in force.

## 6. Assignment contract for Codex

Each authorised experiment or implementation task must specify:

- **One question/goal** and why it matters; the exact scope and things deliberately excluded.
- **Permitted host** and temporary dependencies; applicable ADRs and open questions.
- **Observable acceptance criteria**, including error/failure behaviour when appropriate.
- **Reproducible evidence:** source/version pin, actual commands, logs, exit statuses, changed files, commit SHA, any relevant resource measurements.
- **Outcome and disposition:** PASS / FAIL / NOT TESTED; reusable code, reusable design or knowledge only; the next question that evidence enables.
- **Stop condition:** do not turn the experiment into an expanding product or OS; request approval for a separate major follow-up.

**Execution autonomy:** Codex should research, build, run, debug and retry within the authorised experiment without stopping after a plan. Escalate only genuine external blockers, architectural approvals and high-risk/destructive host changes. Do not fabricate a pass. One active task is normal; at most two independent tasks with separate worktrees/branches.

## 7. Testing, cost and independent review

Keep experimental code isolated from any eventual production OS tree. Use existing Windows/WSL/Linux/QEMU tooling whenever appropriate; avoid unnecessary VM or kernel creation. Focus tests on each edit and run broader integration tests at real gates. Measure RAM, latency, idle wakeups and power when the hypothesis requires it; do not infer hardware energy from kernel size.

Independent review is described in `INDEPENDENT_REVIEW.md`. ChatGPT can inspect pushed GitHub commits and supporting evidence but does not thereby execute Windows or local WSL tests. Keep `PROJECT_STATUS.md` as a navigational index, not a substitute for source and logs.

## 8. Change authority and next actions

Owner approval is mandatory for architectural decisions, new binding cross-prototype interfaces, or starting a ProtoOS kernel. AD-005's continuous OS integration obligation applies **after** the owner authorises bootable OS construction. `PROTOTYPE_PORTFOLIO.md` is a working catalogue of candidate experiments; adding an idea there does not authorise implementation.

**Current evidence:** E-01A Windows and local Wine 11.0 baseline are recorded as passing. E-01B host-service replacement is not demonstrated. M-00 and P-09 remain isolated evidence. AD-016 approves only the bounded M-01 foundation; its separately issued implementation goal completed with all gates passing and the work integrated on main at `2bf463556d68ef157042bf03d58352e4ae04c3b1`. No Wine-to-ProtoOS port has been built.

**Next selection:** No further milestone is selected or authorized. Any next production milestone requires separate explicit owner approval.
