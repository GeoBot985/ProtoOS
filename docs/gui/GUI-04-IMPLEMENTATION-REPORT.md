# ProtoOS GUI-04A — Unified Application Runtime Implementation

**Status:** GUI-04A implemented; isolated for independent review. GUI-04B/04C/04D not started.
**Branch:** `codex/gui-04-unified-app-runtime`
**Base:** `codex/gui-03-interactive` at `3202f593de7e75c926844bb9a925182b668bda8e`
**G0 design commit:** `b33f777f0a09a9ac37e14fd8abf5a9c17f17cbf9`
**Implementation source SHA:** `1d86167ef815dc072c55303f5c530a4aca689a76`.

## Scope and result

GUI-04A adds a reusable, bounded application runtime to the experimental GUI library. It owns application registration, per-instance state, generation-bearing opaque instance IDs, optional window associations, bounded per-instance event queues, dispatch outcomes, and close lifecycle. The runtime is generic over application state and has no Counter, Calculator, or Editor branches.

The existing hosted `App::run_at_bounds` path now uses the same registration, instance, queue, dispatch, semantic outcome, and render path. Its public run result, widget actions, geometry behavior, framebuffer checksum, and redraw accounting remain covered by the existing API tests. The Counter model implements the runtime adapter and is tested in two independently stateful instances.

The native `InteractiveDesktop` still contains application-specific lifecycle and presentation branches. Native migration is reserved for GUI-04B. GUI-04A does not claim the complete GUI-04 objective.

## Implemented behavior

- Fixed capacities for registered definitions, live instances, and each instance's event queue; no runtime heap allocation is required by the runtime itself.
- Registration rejects invalid/duplicate definitions and full capacity.
- Factory construction failure does not consume a live slot or alter other instances. A host may also supply preconstructed state for the existing hosted builder API.
- Each live instance receives a slot/generation ID. Close drops that instance's state, reports its associated window and pending-event count, increments its generation, and prevents stale IDs from addressing a reused slot. A generation-exhausted slot is retired.
- Window association is one-to-one among live instances; zero and duplicate IDs are rejected. Both lookup directions are provided.
- Queueing does not call application code. The host dispatches one event explicitly; dispatch failures are surfaced and the rejected event is consumed once.
- Outcomes expose state change, view invalidation, optional title change, close request, and the existing hosted semantic action. Capability bits are descriptive metadata only; they grant no authority and are not enforced permissions.

## Verification evidence

Tested implementation source commit: `1d86167ef815dc072c55303f5c530a4aca689a76`. The raw local command outputs and toolchain record are committed under `docs/gui/evidence/gui-04/`; no QEMU or GitHub Actions test is part of GUI-04A acceptance.

| Check | Result |
|---|---|
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | PASS after applying rustfmt |
| `git diff --check` | PASS |
| `cargo test --manifest-path gui/Cargo.toml --locked` | PASS — 47 unit tests; 0 failed; doc-tests 0 |
| `cargo check --manifest-path gui/Cargo.toml --locked --no-default-features` | PASS |
| `cargo +nightly-2026-11-08 check --manifest-path gui/Cargo.toml --locked --no-default-features --target x86_64-unknown-none` | PASS |
| QEMU/native GUI boot and input | NOT TESTED — not required for GUI-04A; native desktop remains unchanged |
| GitHub Actions | NOT RUN — no owner authorization; prior project instruction is to avoid hosted Actions |

Exact post-commit commands, toolchain versions, and raw output are recorded under `docs/gui/evidence/gui-04/`.

## Architecture and open questions

This work follows the experimental, contract-first GUI direction and does not change approved architecture. It is an in-process library mechanism, not an OS process launcher, executable loader, permanent app ABI, IPC facility, process-isolation mechanism, or kernel service. It makes no final kernel/service placement decision and does not resolve OQ-3, OQ-5, OQ-16, or OQ-30. The runtime's generic fixed-capacity parameterization and descriptive capabilities are experiment details, not approved permanent contracts.

Applicable decisions respected: AD-002, AD-003, AD-004, AD-008, AD-010, AD-014, and AD-015. No architecture decision or open-question register was edited.

**QEMU boot path:** NOT APPLICABLE — GUI-04A is an experimental hosted GUI library change; no kernel/boot path is in scope.
