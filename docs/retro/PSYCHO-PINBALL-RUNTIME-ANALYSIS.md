# Psycho Pinball Runtime Dependency Analysis — GUI-13

**Result: runtime probe BLOCKED before execution.**
**Implementation source SHA:** `1ef2ddeac50dce3ea3b7891cbf775d66b7ce268f` (GUI-13 is documentation/evidence only)
**GUI-13 branch:** `codex/gui-13-psycho-reference`
**Spec-first commit:** `92cd594ee17f7a11217f21018d8354edc4be3403`
**Specimen:** `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip`, SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`
**Provenance:** UNVERIFIED

## Preparation findings

The archive is the existing local 6,376,670-byte ZIP previously inventoried as 120 entries with 11,937,247 declared expanded bytes. GUI-13 independently rechecked the archive SHA-256 against the GUI-12R record. The specimen is identified by bytes only; neither archive name nor hash establishes publisher, release, or provenance.

No executable from the archive was launched. No files were newly extracted or copied during GUI-13. Previously recorded static evidence remains the sole basis for the package and launcher findings.

## Isolation decision

The specified execution boundary is unavailable on this host:

- DOSBox-X is not installed or discoverable on PATH.
- Windows Sandbox is absent (`WindowsSandbox.exe` not found).
- Hyper-V tooling exists, but `Get-VM` returned an authorization-policy denial; no VM can be confirmed or selected.
- QEMU is installed, but no guest OS disk/image suitable for a disposable Windows VM was found in the project workspace. Existing ProtoOS BIOS build images are not guest OS images and are not used for this purpose.
- WSL Ubuntu 24.04 is stopped. WSL host integration was not accepted as satisfying the explicit no-network, no-shared-writable-host isolation conditions.

Accordingly no DOSBox-X version, build, source, executable hash, CPU profile, guest memory, or runtime log exists. No attempt was made to execute the game directly on Windows. This is the required stop-at-preparation outcome, not a game startup failure.

## Static launch chain retained from GUI-12R

The archive's `psycho.bat` sets `BLASTER=A220 I5 D1` then invokes `_P_.EXE`. The main executable is 487,871 bytes, SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`, with MZ plus a structurally located LE image; LE CPU metadata declares 386. A DOS/4G string occurs in `_P_.EXE`. A separate 265,420-byte `dos4gw.exe` candidate is packaged (SHA-256 `dd9f4f342533f99570475b62e53231a468de2e3d83e4fc31e80c27d3a7d6b49c`). The batch launch does not explicitly invoke that sibling. External loading, embedded runtime behavior, DPMI provider, and handoff to the LE entry point remain unresolved.

The package includes graphics/title/FMV/sound/other resources. These are package contents, not observed runtime dependencies. The `sound` setup offers a no-sound choice, but actual silent startup/gameplay has not been observed.

## Runtime observations

There are none. Specifically, GUI-13 did not observe:

- title/menu/gameplay state or a startup error;
- DOS4GW file open/execute, DPMI/XMS/EMS use, or LE entry transfer;
- DOS/BIOS calls, resource reads, writes, or working-directory behavior;
- VGA mode/register use, keyboard service/port behavior, timing, or sound initialization.

These items are UNKNOWN or NOT_OBSERVED, not absent. No runtime phase was reached, so the starting state is “not attempted.”

## Candidate, unvalidated DOSBox-X setup

`docs/gui/evidence/gui-13/dosbox-x-candidate.conf` preserves the conservative values in the approved specification. It is a candidate only. It must be validated against a pinned DOSBox-X build inside a disposable guest before use. The current C: mount path is an illustrative guest path and must be replaced by the actual isolated guest staging path. A read-only mount and a host-enforced timeout remain the starting controls. No installer is in scope.

## Evidence labels

| Claim | Status |
|---|---|
| Archive fingerprint matches GUI-12R | CONFIRMED_STATIC |
| `_P_.EXE` has MZ + LE structure and declared 386 CPU metadata | CONFIRMED_STATIC |
| `psycho.bat` launches `_P_.EXE` after setting BLASTER | CONFIRMED_STATIC |
| DOS/4GW association | PROBABLE from static signatures; external loading UNKNOWN |
| Actual DOS/BIOS service requirements | UNKNOWN; NOT_OBSERVED |
| Exact game resource opens and writes | UNKNOWN; NOT_OBSERVED |
| Graphics, input, timing, audio runtime behavior | UNKNOWN; NOT_OBSERVED |
| Game startup outcome | BLOCKED; launch not attempted |

## Architecture implication

GUI-13 supplies no new evidence that selects extended 16-bit interpretation, isolated native 386-compatible guest execution, or a hybrid. The unchanged GUI-12R comparison remains the current analysis. Next step is only to establish a disposable isolated DOSBox-X guest and then run the one bounded startup probe. No ProtoOS compatibility feature is authorized by these findings.
