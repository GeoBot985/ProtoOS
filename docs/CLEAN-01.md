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
| `ci` | 1 | 0 |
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
| `scripts` | 1 | 0 |
| `specimens` | 29 | 29 |
| `tests` | 0 | 83 |
| `tools` | 43 | 45 |

Before: 321,709,443 Git blob bytes. After: 209,152,058 working-copy bytes (including checkout line endings).
- Physical .rs lines: 42,639 before and 42,639 after.
- Physical .py lines: 24,305 before and 23,894 after.

Eighteen historical boot images were verified byte for byte against tracked-before.zip before removal. Restore a historical report and its original paths together by extracting the snapshot outside the active checkout. The GUI-22 profile fixtures remain available to the offline tests. The desktop FAT image and manifest now live under tests/fixtures/desktop. Untracked root object files were moved to the sibling archive for recovery.

Recommended follow-up: split the x86 GUI module by input, storage and session responsibilities before renaming historical M-03 and R-11 modules. Build warnings can represent feature-specific paths, so they need mode-by-mode review before deletion.

## Verification and remaining layout work

Both baseline and standard GUI builds passed from implementation commit
73945212c95b70f579b1b86fb2852219e1f96314. The Windows launcher verified the
FAT image digest and started a GUI-only x86-64 QEMU guest. Mouse and keyboard
input through the guest UI produced Calculator result 3, Text Editor text
HELLO, and the contents of TEST.TXT in Document Viewer. The VM remains running.

Host outcomes: 172 kernel Python tests passed using the retained S-01 manifest,
78 host tooling tests passed, 32 retro tests passed with 1 skipped, and 122
GUI Rust tests passed with dos-console enabled. S-01 volume regeneration needs
the pinned FAT tools and was not run successfully on this Windows host.

The tested implementation tree occupied 207,968,919 Git blob bytes compared
with 321,709,443 before CLEAN-01, a reduction of 113,740,524 bytes excluding Git
history and checkout line-ending expansion. Cargo clean removed 166 MiB of
GUI build products. Git rename and deletion entries provide the exact path list.

Historical reports and captured validator source remain at their original
paths where still needed for review. Some fixtures and specimens still live
beside their original consumers. The unexpected C-plus-private-use-colon
directory contains a local cache, wsl.localhost contains an Ubuntu-24.04
directory, and ProtoOS_Project_Foundation resembles a separate project
snapshot. Their ownership and recoverability need confirmation before removal.
Runtime dead-code review remains open. No operating-system source was changed.


## Final physical cleanup

Archive anchor: `fb4eab39135f0ca12d7f5438ab0c784daeadad30`. The sibling archive contains
`pre-physical-cleanup-fb4eab3.zip` (SHA-256
`625E83EC546B1FD2DF2567A265CBBD4CBAD6F85AD4CE6DD381D50CE3978B179A`).
Python's ZIP integrity check passed, and every relocated or removed tracked
path was checked against its archive index. For material archived earlier,
use `tracked-before.zip` or the earlier commit recorded above.

The physical cleanup moved the test inputs under `tests/fixtures/` and
archived historical captures, validator snapshots and the superseded Wine
experiment. The Wine smoke specimen remains a CI input. Current QEMU outputs
default to ignored `target/evidence/` paths. Existing FAT image bytes were
reused. Historical records describe their original layouts. Read or rerun
those records against the archived tree for their original context.

The local archive directory `local-directories-fb4eab3/` contains the
foundation snapshot (10 files, 51,827 bytes), the malformed C drive path
(1 P-08 wait-worker artifact, 23,080 bytes), and the empty WSL-shaped path.
File hashes matched across the moves.

### Storage and final tree

Baseline tracked blob bytes: 207,971,115. Final tracked checkout
bytes at measurement: 27,658,474, excluding Git history and local
caches. Checkout line endings account for some difference in the comparison.

| Root entry | Checkout bytes |
| --- | ---: |
| `tests` | 24,131,318 |
| `docs` | 1,427,693 |
| `kernel` | 814,205 |
| `gui` | 578,046 |
| `tools` | 381,943 |
| `fat` | 56,351 |
| `.github` | 54,491 |
| `pe32` | 51,630 |
| `dos16` | 50,788 |
| `specimens` | 37,454 |
| `fixtures` | 29,984 |
| `elf64` | 19,059 |
| `AGENTS.md` | 7,517 |
| `fwcfg` | 5,788 |
| `README.md` | 5,325 |
| `apps` | 3,516 |
| `.gitattributes` | 2,664 |
| `.gitignore` | 702 |

Largest remaining files:

- `tests/fixtures/gui22-profiles/gui22h-final-cycle20-r7.m01-bios.img` (8,881,152 bytes)
- `tests/fixtures/gui22-profiles/official-gui22/m01-bios.img` (6,784,000 bytes)
- `tests/fixtures/desktop/fat-volume.img` (4,194,304 bytes)
- `tests/fixtures/gui22-profiles/official-gui22/main-baseline-bios.img` (2,589,696 bytes)
- `tests/fixtures/gui22-profiles/gui22h-final-cycle20-r7.serial.log` (432,270 bytes)
- `gui/src/desktop.rs` (149,029 bytes)
- `kernel/core/src/arch/x86_64/r11.rs` (114,665 bytes)
- `docs/ARCHITECTURE_DECISIONS.md` (91,309 bytes)
- `tests/kernel/verify_gui_qemu.py` (89,784 bytes)
- `gui/src/applications.rs` (82,731 bytes)

Runtime source remains in its component directories. `apps/` holds native application source. `fixtures/` and `specimens/` hold compatibility inputs, some embedded by the runtime. Active Python tooling is under `tools/`, and Python tests and validators are under `tests/`. Rust unit tests remain alongside their components. Runtime refactoring is deferred to CLEAN-02.

The equivalent Git blob totals were 207,971,115 bytes before this pass
and 27,557,741 bytes at the tested cleanup commit, a reduction of
180,413,374 bytes. The supplemental ZIP occupies 17,211,102 bytes outside
the checkout. Existing Git history remains available.

    ProtoOS/
      .github/
      apps/
      docs/
      dos16/
      elf64/
      fat/
      fixtures/
      fwcfg/
      gui/
      kernel/
      pe32/
      specimens/
      tests/{fixtures,host,kernel,retro}/
      tools/

### Final verification

Tested cleanup commit: adec024c17e3c27e67ac3bbda49228c7e5e9fd3e.

- Kernel Python suite: 172 passed with S01_FIXTURE_DIR set to tests/fixtures/s01.
- Host Python suite: 78 passed. Retro suite: 32 passed, 1 skipped.
- The standalone E13 validator passed its consistency checks and preserved
  the original PARTIAL finding.
- The Windows launcher built the normal GUI with the existing FAT image.
  QEMU reached desktop ready. File Explorer opened through the Start menu
  and listed all three root entries. QEMU remains running.
- Git connectivity check passed. The tracked Python inventory is 36 tools
  and 79 test or validator modules. OS components contain zero Python files.
- AD-011 source attribution and retained evidence were preserved.
