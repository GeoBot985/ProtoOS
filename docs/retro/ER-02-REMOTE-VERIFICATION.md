# ER-02 — Hosted Verification Readiness

**Purpose:** Record the remote R2 baseline and the CI-only preparation for the separately authorized R3 experiment. This document does not report R3 implementation or execution.

## R2 remote baseline

The `retro-r2-compat32.yml` workflow was dispatched on `goal/retro-r2-compat32` at source SHA `6d0c9fe525a658c58bcd3481c93215c576eaacda`.

- Workflow run: [45681531400](https://github.com/GeoBot985/ProtoOS/actions/runs/45681531400)
- Raw evidence artifact: [retro-r2-compat32-6d0c9fe525a658c58bcd3481c93215c576eaacda (artifact 15054896658)](https://github.com/GeoBot985/ProtoOS/actions/runs/45681531400/artifacts/15054896658)
- Runner: `ubuntu-24.04`
- QEMU package: `qemu-system-x86=1:8.2.2+ds-0ubuntu1.18`
- NASM: `2.16.01`
- Rust: `nightly-2026-11-08`, target `x86_64-unknown-none`, with `rust-src`, `llvm-tools-preview` and `rustfmt`
- Result: all six R2 modes passed their unchanged three-cold-boot validators; host validator controls and fixture reproduction passed; raw source-attributed evidence was uploaded.
- The workflow definition at the tested SHA remained unchanged. The job checked out `${{ github.sha }}` and used the existing pinned package helper.

The workflow artifact contains per-mode build logs, validation logs, structured run JSON, raw serial output, QEMU stdout/stderr, the fixture hash and source SHA. Download it from the run's **Artifacts** section. The fixture SHA-256 expected by the R2 report is `cf31a70bbb87279e624e7f5108069fb98c186d1828df6c5f1bd65b60802698cb`.

The artifact manifests identify the exact `6d0c9fe525a658c58bcd3481c93215c576eaacda` source in every mode. All 18 guest runs report `pass=true`, expected QEMU exit `33`, actual exit `33`, and `timed_out=false`; all six mode summaries report `PASS`. The recorded environment is QEMU `8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.18)`, NASM `2.16.01`, rustc `1.102.0-nightly (f5cedb83a 2026-11-07)` and Cargo `1.102.0-nightly (c07ac2c4d 2026-11-06)`.

## Prepared R3 hosted workflow

`.github/workflows/retro-r3-pe32.yml` is a CI-only scaffold based on the existing R2 workflow. It runs on GitHub-hosted Ubuntu 24.04, reuses the existing pinned package installer, pins the same Rust nightly and QEMU/NASM package, and never depends on WSL or Windows-local QEMU.

The manual `environment` suite verifies runner/tool versions and source identity. The `full` suite and pull-request trigger require R3 parser/test/verifier sources, run host parser tests and no-std checks, exercise verifier controls and the specimen builder, rerun all six unchanged R2 modes, then invoke the source-attributed R3 three-boot suite. A full run fails if its required R3 sources are absent; the environment-only run is not represented as R3 test success.

The workflow follows the R3 specification's planned paths and commands. Its full suite is intentionally **not run yet**, because R3 implementation has not begun. Before R3 guest implementation is ready, the engineer must ensure the fixture builder and verifier use the documented command-line interface in the workflow or adjust this workflow within the R3 implementation PR without weakening acceptance criteria.

## Scope and stop point

No R3 kernel/parser/specimen implementation, architecture decision, `main` change or R2 validator change is included. The R3 branch is prepared from the exact R2 goal SHA. R3 may begin under the separately issued assignment after owner review of this hosted R2 baseline and CI scaffold. The local WSL repair remains separate; hosted verification does not prove the local environment works.
