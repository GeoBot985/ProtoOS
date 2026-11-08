# ProtoOS — Evidence-Driven Development Plan

**Version:** 1.0 · **Recorded:** 2026-11-08  
**Status:** Approved *development approach*; individual experiments, target ordering, contracts, and implementation milestones remain proposals until authorised.  
**Governing sources:** `FOUNDING_CHARTER.md`, `ARCHITECTURE_DECISIONS.md` (especially AD-005), `OPEN_QUESTIONS.md`.

## 1. Purpose and controlling principles

Build ProtoOS through **(1) pointed feasibility experiments → (2) a bootable skeleton and contracts → (3) contracted modules integrated continuously**.

This is **not** a one-shot OS blueprint. Phases may overlap when evidence warrants it; unresolved architectural questions require the owner's decision. The whole-system integration path should remain bootable once established. Every claim about portability, compatibility, memory use or power requires reproducible evidence.

**Scope boundaries:** ProtoOS is an original Rust-first, not Rust-only OS; Linux **driver source** may be adapted; Wine is the intended Windows application compatibility environment; **no general Linux application ABI**. Vulkan/Proton and retro x86 are later possibilities, not initial prerequisites. Real-metal Raspberry Pi 5 (ARM64, 4 GB) is a physical target. Security separates the sole human owner's unrestricted authority from application isolation.

## 2. The development cycle

**Explore → Decide → Design → Implement → Validate → Reassess.**

- **Explore:** Identify risks, constraints, alternatives and evidence needed.
- **Decide:** Record approved changes in the architecture decision register. No agent-approved architecture.
- **Design:** Specify a *meaningful* module contract: responsibility, inputs/outputs, failure behaviour, concurrency, resource ownership, optional platform capabilities and tests.
- **Implement:** Work in small reviewable increments, usually one Codex task at a time.
- **Validate:** Unit tests, integration/boot tests, and resource measurements where relevant.
- **Reassess:** Compare evidence to assumptions; propose revisions rather than concealing conflicts.

The cycle runs *within* each phase. Do not wait until Phase 3 to perform integration tests. Do not use a large stubbed skeleton as evidence of real capability.

## 3. Phase 1 — Targeted feasibility experiments

**Objective:** Challenge our highest-risk assumptions cheaply *before* they harden into permanent contracts.

**Rules:** Every experiment has one hypothesis, a minimal harness, reproducible commands, explicit pass/fail criteria, observed limitations, and a decision it can inform. Keep experimental code clearly separate from the production OS. A host-based proof is not a bare-metal proof, and one adapted driver is not universal Linux-driver compatibility.

| Proposed experiment | Question to answer | Minimum useful evidence | What it does **not** prove |
|---|---|---|---|
| E-01: Wine-host feasibility | Can selected Wine components use a narrow ProtoOS-style host contract without exposing a general Linux application ABI? | Dependency map, small compiled/working host adaptation, exact required OS services and blockers | Complete Wine or modern-browser compatibility |
| E-02: Linux-driver-source reuse | Can a pinned, representative Linux driver or meaningful driver portion compile and operate against a small emulated kernel API? | Upstream version and license, actual imported code, adapter calls, exercised device behaviour, logs and limitations | Arbitrary GPU/Wi-Fi drivers work |
| E-03: Platform portability | Can shared Rust logic run through different CPU/board adapters? | Builds and boot/console evidence for at least two *identified* QEMU architectures, plus differences catalogued | Ready-to-boot Raspberry Pi 5 hardware |
| E-04: Eco power policy | Can selective event blocking and deferred timers reduce wakeups without violating deadlines? | Repeatable workload, baseline and modified wakeup counts, task completion/latency checks | Measured battery savings on real hardware |

**Suggested ordering, not fixed:** Investigate E-01 and E-02 early because compatibility risk is existential to the envisioned application ecosystem. Start E-03 early enough to avoid architecture bias. E-04 may begin with a host simulator and later require actual hardware measurement.

**Phase 1 gate:** Document which assumptions passed, failed or remain untested; identify contract implications and owner decisions still required. Experiments can continue into later phases.

## 4. Phase 2 — Bootable skeleton and contract creation

**Objective:** Establish the thinnest **real** execution foundation in QEMU that exercises boundaries we intend to keep.

**Suggested vertical slice (requires design approval before coding):**
1. Select the first target architecture, VM machine model and boot path.
2. Produce a reproducible kernel image and observable serial/console output.
3. Add minimal, tested memory and execution mechanisms actually needed for the first system contract.
4. Define and exercise a small platform contract with a real adapter, not only mocks.
5. Add a reproducible QEMU boot/smoke check tied to the exact commit.
6. Introduce a second platform adapter when interface assumptions are ready for testing.

**Do not precommit:** kernel model, IPC mechanism, ABI, file layout, service graph, driver placement, or graphics protocol. These remain open until discussed.

**Phase 2 gate:** A repeatably bootable integrated image with clearly identified real vs provisional components, independently reproducible checks, and a documented set of supported platform capabilities.

## 5. Phase 3 — Contracted module construction

**Objective:** Add real capabilities to the integrated OS via independently testable modules and small vertical slices.

A prospective module progresses through:

1. **Contract proposal and owner review** (for new architectural boundaries).
2. **Minimal working implementation** against the existing system.
3. **Focused module tests** including failure behaviour and resource handling.
4. **System integration and QEMU smoke test** on applicable platforms.
5. **Measured evidence** of functionality, RAM/wakeups/latency if relevant.
6. **Owner review and record** of open issues and future work.

Examples of future workstreams (not build-order commitments): process isolation; IPC; FAT32 and later NTFS; native device access; Linux driver adapters; Wine host port; display/compositor and Windows-inspired shell; presence-aware power management; networking; native applications; real Raspberry Pi support. Vulkan/Proton remain optional future work.

**Phase 3 is ongoing**, not a single massive final integration event.

## 6. Task contract: small, evidence-producing Codex assignments

Each authorised coding task should name:

- **Goal / user-visible capability:** one precise objective.
- **Scope and non-goals:** files/modules to touch, exclusions, and unresolved choices Codex must escalate.
- **Applicable ADRs/contracts:** exact references, not vague statements.
- **Acceptance tests:** repeatable commands, expected results and failure modes.
- **Resource expectations:** measurements, or an explanation why not yet measurable.
- **Evidence output:** commit SHA, changed paths, concise test log paths, observable boot/device result.
- **Handoff:** what is now true, what remains unproven, and next likely question.

**No false-green reports:** mark tests **PASS / FAIL / NOT RUN / NOT AVAILABLE**. Missing evidence is **unknown**, not a pass.

## 7. Testing and token economy

- One normal Codex task/session. At most two independent sessions, with separate branches/worktrees and a deliberate merge.
- Host unit tests when they are meaningful, focused QEMU integration checks when platform behaviour matters, real-metal tests when supported.
- Prefer *focused tests on each edit*, broader smoke tests when integrating. A full regression suite runs at meaningful gates and before release, not reflexively after every tiny file change.
- Record exact commands, versions/target, exit code, test result and commit. Keep logs and test artifacts accessible without Codex prose.
- Never trade away correctness, process isolation or legitimate-work deadlines to meet an arbitrary efficiency target.
- Keep the default/main branch bootable after the boot baseline exists; an explicit experimental branch may be broken while the experiment is in progress.

## 8. Independent project visibility and review

**Mandatory companion:** [`INDEPENDENT_REVIEW.md`](INDEPENDENT_REVIEW.md).

Use Git commits and, preferably, an owner-controlled **private GitHub repository** as the primary review interface. ChatGPT can inspect committed/pushed source, contracts, diffs and available CI evidence through its GitHub connection independently of Codex summaries. Uncommitted local work is **not visible** through GitHub. A local snapshot ZIP is the fallback, with a recorded commit and dirty-tree state.

A brief `PROJECT_STATUS.md` helps navigation but is **not** proof of implementation. Evidence must point to actual commits, code paths, tests, logs or artifacts. Preserve secrets and licensed third-party material appropriately.

## 9. Change control

The owner may change any decision deliberately. Codex must never change the charter, decision status, or shared contract merely to make an implementation pass. Flag conflicts and seek approval; record supersession and consequences. The plan itself is living, and updates must distinguish **approved strategy** from **proposed milestone**.

## 10. Immediate non-coding next steps

- Make the ProtoOS folder a versioned repository and push an initial private remote, if the owner chooses GitHub.
- Verify ChatGPT's GitHub connection can read the repository and its actual files.
- Establish the status/evidence format and first independent review.
- Agree on the first feasibility experiment before authorising any OS implementation.
