# ProtoOS — Project Foundation and Development Plan

ProtoOS is an original, portable, Rust-first (not Rust-only) operating-system project. It uses an **evidence-led Prototype Portfolio**: separate, disposable experiments inform architecture before the owner authorises kernel construction. This repository does not contain an OS implementation. Wine is a Windows-compatibility reference and potential source-code donor, not a requirement to implement a Linux/POSIX clone.

## Project files

```text
ProtoOS/
├── AGENTS.md
├── README.md
├── .gitignore
├── .github/workflows/docs-integrity.yml
└── docs/
    ├── FOUNDING_CHARTER.md
    ├── ARCHITECTURE_DECISIONS.md
    ├── OPEN_QUESTIONS.md
    ├── DEVELOPMENT_PLAN.md
    ├── INDEPENDENT_REVIEW.md
    ├── DEVELOPMENT_ENVIRONMENT.md
    └── PROJECT_STATUS.md
```

## Governance

- `AGENTS.md` gives Codex the standing project instructions and required reading order.
- `docs/FOUNDING_CHARTER.md`, `docs/ARCHITECTURE_DECISIONS.md`, and `docs/OPEN_QUESTIONS.md` define the project vision, approved decisions, and unresolved questions.
- `docs/DEVELOPMENT_PLAN.md` describes portfolio-first evidence gathering and the later, separately approved integration gates.
- `docs/PROTOTYPE_PORTFOLIO.md` lists independent proposed experiment tracks, evidence standards, and stop criteria; individual prototypes still require authorisation.
- `docs/INDEPENDENT_REVIEW.md` explains how to inspect committed source, Git history, CI and test artifacts independently.
- `docs/PROJECT_STATUS.md` is a navigation aid, not evidence that code or tests work.
- `.github/workflows/docs-integrity.yml` checks documentation integrity only. A green result is not evidence that the OS builds or boots.

## Setting up a local Codex project

When using a fresh clone, open the repository root as the Codex project. Codex reads `AGENTS.md` as project instructions; it is directed to read the other required documents because they are not automatically loaded as instructions. Restart or open a new Codex session after changing project instructions.

The original foundation documents were intended to be copied into the root of the local ProtoOS project alongside `docs/`. If adapting them to another project folder, preserve the directory structure and review differences before replacing any existing files.

## Safeguards

The repository instructions require explicit owner approval for architecture changes, but agent instructions are not an immutable technical lock. Review diffs to foundational documents before merging, and use automated change-control checks where appropriate. Preserve existing architecture decisions and keep open questions unresolved until the owner decides them.

## First non-coding check

1. Confirm the repository is private and that the connected GitHub account can read it.
2. Ask ChatGPT to independently read `AGENTS.md`, `docs/ARCHITECTURE_DECISIONS.md`, and `docs/DEVELOPMENT_PLAN.md` from the connected repository and report the exact commit SHA.
3. Ask Codex to read the founding and development documents without editing them. Confirm its summary respects the exclusion of general Linux application compatibility.

## Quick verification prompt

Ask Codex:

> Read `AGENTS.md`, `docs/FOUNDING_CHARTER.md`, `docs/ARCHITECTURE_DECISIONS.md`, and `docs/OPEN_QUESTIONS.md`. Do not edit files. Summarize approved decisions, explicit exclusions, and five major unresolved architectural questions, citing the filenames. Confirm that general Linux userspace compatibility is out of scope.

If it cannot cite the files, check the project working directory and instruction discovery before issuing implementation tasks.
