# ProtoOS — Independent Code and Progress Review

**Version:** 1.0 · **Recorded:** 2026-11-08  
**Purpose:** Allow the owner and ChatGPT to inspect the *actual code and test evidence* without asking Codex what it did.

## 1. Source of truth and limits

| Source | Authoritative for | Important limitation |
|---|---|---|
| **Git commit / actual source tree** | What code and documentation are committed | Not automatically correct or tested |
| **Independent CI logs linked to commit SHA** | What tests were actually executed in that environment | Only as complete as the configured tests |
| **QEMU / real-device artifacts** | Observed behaviour for the identified build and target | Must be attributable to a source revision; simulation is not real power measurement |
| **`docs/PROJECT_STATUS.md`** | Human-readable progress navigation | May be outdated or mistaken; never the sole evidence |
| **Codex completion message** | Handoff summary and claims to verify | Not independent evidence |

**We will not claim verification from a status note alone.** Also, GitHub cannot show unpushed commits, local uncommitted changes or local test output unless explicitly uploaded.

## 2. Preferred inspection route: private GitHub repository

**Initial setup (owner, once):**

1. Create an **empty private** GitHub repository named `ProtoOS` (do not initialise a competing README if the local folder already has one).
2. In the *actual local ProtoOS project folder*, inspect `git status` and `git remote -v` before initialising anything.
3. If there is no Git repository yet, run `git init -b main` and commit the project files. If Git already exists, keep its history.
4. Add the new GitHub URL as `origin` only if an origin does not already exist, and `git push -u origin main` (or the current intended branch).
5. Grant ChatGPT's connected GitHub app access to the **specific private repository**, if required by GitHub app installation settings.
6. Tell ChatGPT the `owner/ProtoOS` repository name and the branch or commit to inspect. It should independently read files and commit/diff history and report a precise review scope.

**Examples for PowerShell, after creating the empty GitHub repository (adjust before running):**

```powershell
cd 'C:\path\to\ProtoOS'
git status
git remote -v
# Only if not already a Git repository:
git init -b main
# Review your changes and exclusions first:
git add AGENTS.md README.md docs .gitignore .github
git diff --cached --stat
git commit -m "Record ProtoOS foundation and development plan"
# Only if 'origin' is not already configured:
git remote add origin https://github.com/YOUR_USERNAME/ProtoOS.git
git push -u origin main
```

If `git status` or `git remote` shows an existing setup, do **not** blindly repeat `git init`, `git remote add` or create an unrelated history. Git authentication may open a browser or credential manager; do not paste credentials into chats.

**After each useful milestone:** commit and push the code/contract changes and tests. Include the commit SHA in the handoff. Separate branches/worktrees are optional for the second Codex session.

## 3. How ChatGPT conducts a direct review

Ask ChatGPT, for example:

> Independently inspect the connected GitHub repository `OWNER/ProtoOS` at commit `SHA`. Read the charter, approved decisions, development plan and relevant code. Compare with the previous reviewed commit. Tell me what is implemented versus stubbed; inspect the actual changed files, available CI/check results, and any test artifacts. Identify architecture violations, missing evidence, regressions and the most important next risk. Do not rely on Codex's report as evidence.

A meaningful report should contain:

1. **Repository and exact commit/ref** reviewed, whether the tree is current, and prior baseline if compared.
2. **Actual code areas and changes** seen, with paths and commits.
3. **Tests:** distinguish pass/fail/not run/unavailable; cite independently accessible logs or source-backed evidence.
4. **Architecture conformity:** affected ADRs, conflicts and open decisions.
5. **Behavioural evidence:** QEMU/real-metal smoke status and limitations, if available.
6. **Resource measurements:** RAM, wakeups, latency and energy only where measured.
7. **Uncertainties / next decision:** explicitly identify what cannot be determined from the repository.

GitHub source inspection is independent of Codex narrative; it is **not** equivalent to running QEMU locally. Actual test execution must come from CI or a separately supplied reproducible run.

## 4. Automated evidence: start small, grow with the OS

Initially `.github/workflows/docs-integrity.yml` checks only the existence of the founding documents and obvious file formatting/conflict-marker issues. **It does not test or boot ProtoOS.**

As components arrive, add *target-specific* jobs with stable names:

- **Host module tests:** rust unit/FFI tests for suitable components.
- **QEMU smoke (one supported target at a time):** boot the built image, observe an expected serial marker, enforce timeout/non-zero failure and retain console log.
- **Cross-platform check:** independent build/boot results for each claimed target.
- **Resource tests:** machine/VM specification, reproducible workload, methodology and baseline; avoid asserting power savings from QEMU wakeups alone.

For every test artifact, include an exact commit SHA, command/config, target, timestamps, exit status and logs. Publish concise output; don't bloat Codex prompts with successful full logs. When CI is unavailable or costly, use a repeatable local test command and attach its original output — state explicitly that it is owner-supplied rather than CI-verified.

**Do not use a green documentation job as evidence the kernel boots.**

## 5. Manual fallback: inspect a local snapshot

If the repository is unavailable to ChatGPT, create a snapshot from Git rather than summarising it via Codex:

```powershell
cd 'C:\path\to\ProtoOS'
git rev-parse HEAD
git status --short
git archive --format=zip --output=ProtoOS-source-snapshot.zip HEAD
```

Upload `ProtoOS-source-snapshot.zip` and copy the printed SHA and `git status --short` output into this chat. This ZIP includes committed tracked files at `HEAD`, **not** uncommitted edits or ignored files. If uncommitted work matters, either commit it first or provide a carefully reviewed separate patch. Include test logs separately, ideally named for the same commit. Never include credentials, tokens, `.env`, private keys, or personal data in a snapshot.

## 6. Codex handoff contract (not a substitute for inspection)

Each development report contains: goal, changed paths, commit SHA (or `UNCOMMITTED`), applicable ADRs, implemented-vs-stubbed status, exact tests run and outcomes, reproducible commands, boot status, resource evidence, and blockers. Codex must not label a skipped test as passing. Reports are convenient **indexes**, not proofs.

## 7. Privacy, cost, and access

- Prefer a **private** repository, and check which GitHub app installations have access.
- The GitHub connection must be able to read the repository; simply creating it on GitHub is not sufficient if access is restricted.
- Push only intentional code and evidence. Use `.gitignore` and review `git diff --cached` before first push.
- GitHub Actions usage, storage and private-repository availability depend on current account limits; avoid oversized artifacts or every-commit full emulator test suites.
- Do not push third-party binary blobs, full Wine trees or licensed driver code without deliberate license/repository policy review.

## 8. First acceptance test of the review mechanism

**Without asking Codex for any description**, ChatGPT must be able to:

1. Identify `owner/ProtoOS` and the commit SHA from the connected repository.
2. Read `AGENTS.md`, `docs/ARCHITECTURE_DECISIONS.md` and `docs/DEVELOPMENT_PLAN.md` directly.
3. Identify whether the repository has actual OS implementation yet, versus documents only.
4. Report CI jobs that have run and clearly label missing OS tests as **not yet available**.

Only after this test succeeds should we treat GitHub as an established independent review channel.
