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
