# ProtoOS — Founding Project Documents

This is the **documentation foundation only** for the ProtoOS project. It contains no operating-system implementation and commits the project to no immediate development milestone.

## Installation

Copy `AGENTS.md` into the **root of the ProtoOS Codex project/repository**, and copy the `docs/` folder alongside it:

```text
ProtoOS/
├── AGENTS.md
└── docs/
    ├── FOUNDING_CHARTER.md
    ├── ARCHITECTURE_DECISIONS.md
    └── OPEN_QUESTIONS.md
```

Read and review the documents before treating the first capture as final. They are intended to preserve earlier explicit owner choices while distinguishing genuine open questions.

Codex reads `AGENTS.md` as project instructions when a new session starts in the repository. The additional documents are **not automatically loaded as instructions**: `AGENTS.md` explicitly directs Codex to read them. Restart Codex/open a new session after placing or changing project instructions. Project instruction files must remain within Codex's instruction budget.

## Safeguard

The repository instructions require **explicit owner approval** for architecture changes, but agent instructions are not an immutable technical lock. Review diffs to foundational documents before merging, and consider adding automated change-control checks once implementation begins.

## Quick verification prompt

Ask Codex:

> Read `AGENTS.md`, `docs/FOUNDING_CHARTER.md`, `docs/ARCHITECTURE_DECISIONS.md`, and `docs/OPEN_QUESTIONS.md`. Do not edit files. Summarize approved decisions, explicit exclusions, and five major unresolved architectural questions, citing the filenames. Confirm that general Linux userspace compatibility is out of scope.

If it cannot cite the files, check the project working directory and instruction discovery before issuing implementation tasks.
