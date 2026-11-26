# R4 Win32 Import and Call Design

**Status at this revision:** G0 and G1 passed. The pinned hosted build compiled and independently inspected the real specimen, and the first hosted execution run passed the three positive modes and selected rejection modes. G4 rollback validation and G5 at the current source head remain incomplete; see `R4-WIN32-IMPORT-EXECUTION-REPORT.md`. R4 is not accepted yet.

## Scope

R4 is an isolated PE32 experiment on `codex/retro-r4-win32-imports`, based on goal branch source `20ed4b7b0daba9fb9cb4ea7210a332edcf0a8a20`. It exercises exactly `KERNEL32.DLL!GetTickCount` and `KERNEL32.DLL!ExitProcess`. It does not establish a Windows ABI, general import resolver, permanent system call, or new architecture contract. R2 and R3 `parse()` policy remains strict and continues to reject import directories.

## G1 parser

`pe32::parse_r4()` is a separate bounded entry point. It first uses the existing PE32 parser to validate the image, then accepts exactly one 40-byte import directory containing one descriptor plus a null descriptor, one ASCII case-insensitive `KERNEL32.DLL` name, and exactly two named imports. Both the ILT and IAT must contain exactly two matching unresolved name RVAs followed by null. The imports may be in either order; the output associates each IAT slot and fixed thunk address with its validated function identity.

All metadata RVAs are translated through file-backed sections. Parser structures are fixed-size and parsing allocates no memory. The implementation rejects unsupported directories, ordinals, duplicate or unknown functions, malformed or unterminated tables/names, non-file-backed metadata, executable metadata/IAT, bad alignment, and overlapping metadata. R4’s fixed thunk addresses are `0x40010000` (`GetTickCount`) and `0x40010010` (`ExitProcess`), outside the image window. Parsing does not map memory or patch an IAT.

The distinction is deliberate: `parse()` remains the R3 parser and rejects nonempty import/IAT directories. Only explicit `parse_r4()` opts into this import subset.

## G1 local evidence

Commands run from the R4 worktree:

- `cargo fmt --manifest-path pe32/Cargo.toml`
- `cargo test --manifest-path pe32/Cargo.toml` — PASS, 17 tests (including R4 acceptance/rejection and strict R3 behavior).
- `cargo check --manifest-path pe32/Cargo.toml --no-default-features` — PASS on the Windows host.
- `git diff --check` — PASS.

The pinned hosted check and no-std target check passed at parser-only commit `57f80a5f2dcd26ece00f1275237e700e3060b735`, in [run 45875497663](https://github.com/GeoBot985/ProtoOS/actions/runs/45875497663); that run also passed all unchanged R2/R3 modes and the R3 entry boundary test. The parser received additional checked-arithmetic, IAT-size compatibility and alignment tests after that run, so the final R4 workflow must repeat these checks at the final source SHA. The Windows host does not provide the pinned `x86_64-unknown-none` target. The real compiled specimen, mapped IAT patching, CPL3 calls and all R4 QEMU gates remain unverified.

## G0 baseline

The unchanged R3 workflow passed at source `20ed4b7b0daba9fb9cb4ea7210a332edcf0a8a20`: 18 R2 cold boots, 27 R3 suite boots, and three R3 entry-boundary boots. Raw workflow artifact and exact tool versions are recorded in `R4-G0-DESIGN.md`.
