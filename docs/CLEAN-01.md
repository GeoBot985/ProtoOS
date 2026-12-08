# CLEAN-01 repository simplification

## Archive

The pre-cleanup snapshot is commit dabb98860c95756be9d3568d16113249affec69c.
On the owner machine, the sibling directory ProtoOS-CLEAN-01-archive contains
tracked-before.zip, the original prototypes directory and the prior worktree
preservation directory. The ZIP passed Python's archive integrity check.
Its SHA-256 is FABF5E891ECC287E3533AFBA8A58F5669AC0801F3F1B34B62C1C881D42959C62.

Historical prototype source is also recoverable from Git:

    git archive --format=zip --output=../ProtoOS-prototypes.zip dabb98860c95756be9d3568d16113249affec69c prototypes

The hosted DOS experiment has no references from active build, Rust, or CI code.
Current desktop storage and historical validator inputs still use files under docs.

## First cleanup increment

The root loses prototypes/ and the local worktree preservation directory.
It gains tests/kernel/ for the nine kernel Python host test modules and their
serial fixture. The standalone Rust host harnesses remain in kernel/tests/.
CI discovery commands now point at tests/kernel.

Python host discovery passed all 51 tests both before and after relocation.
This increment changes no runtime or build entry points and preserves AD-011
evidence attribution. No architectural decision or open question is resolved.

## Tracked inventory

Counts exclude Git history and untracked owner files.

| Root entry | Before files | After files |
| --- | ---: | ---: |
| `.gitattributes` | 1 | 1 |
| `.github` | 11 | 11 |
| `.gitignore` | 1 | 1 |
| `AGENTS.md` | 1 | 1 |
| `README.md` | 1 | 1 |
| `apps` | 4 | 4 |
| `ci` | 1 | 1 |
| `docs` | 6346 | 6327 |
| `dos16` | 3 | 3 |
| `elf64` | 3 | 3 |
| `fat` | 6 | 6 |
| `fixtures` | 7 | 7 |
| `fwcfg` | 3 | 3 |
| `gui` | 30 | 30 |
| `kernel` | 127 | 47 |
| `pe32` | 4 | 4 |
| `prototypes` | 18 | 0 |
| `scripts` | 1 | 1 |
| `specimens` | 29 | 29 |
| `tests` | 0 | 83 |
| `tools` | 43 | 42 |

Before: 321,709,443 Git blob bytes. After: 209,152,058 working-copy bytes (including checkout line endings).
- Physical .rs lines: 42,639 before and 42,639 after.
- Physical .py lines: 24,305 before and 23,894 after.

Eighteen historical boot images were verified byte for byte against tracked-before.zip before removal. Restore a historical report and its original paths together by extracting the snapshot outside the active checkout. The GUI-22 profile fixtures remain available to the offline tests. The desktop FAT image and manifest now live under tests/fixtures/desktop. Untracked root object files were moved to the sibling archive for recovery.

Recommended follow-up: split the x86 GUI module by input, storage and session responsibilities before renaming historical M-03 and R-11 modules. Build warnings can represent feature-specific paths, so they need mode-by-mode review before deletion.
