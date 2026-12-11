# Third-party license texts

This folder must contain the applicable full license texts for every third-party component included in the final binary distribution. The archive builder requires at least one license text here and the root `LICENSE`; the release remains blocked until both are populated and the owner-approved project license and dependency notices have been reviewed.

The [locked dependency inventory](../DEPENDENCY-LICENSE-AUDIT.md) lists the registry crates in the normal GUI build graph and their Cargo license expressions. The existing [`kernel/THIRD_PARTY_NOTICES.md`](../../../kernel/THIRD_PARTY_NOTICES.md) records bootloader provenance. Neither is, by itself, a complete text-license bundle or a completed binary redistribution audit.
