# Psycho Pinball DOS/4GW Extender Analysis — GUI-14

**Source pin:** specification-first source commit `7fc847abbd6c84a08431fbc34a34843f7e28943a` (no ProtoOS implementation source changed in this milestone). Runtime evidence is committed separately.

## Finding

The external `DOS4GW.EXE` companion is **confirmed necessary for this observed startup path**, at the dependency level. In A1, the original guest package reached the Psycho Pinball title menu. In A2, the only guest-local change was renaming that companion to `DOS4GW.OFF`; the same `PSYCHO.BAT` launch stopped immediately with the DOS stub's `Stub exec failed: dos4gw.exe / No such file or directory`. The original archive and source files remained untouched.

This controlled pair establishes the stub's dependency on the companion for this path. QEMU's available WHPX trace produced empty files, so no DOS EXEC/open return was captured and no DOS/4GW instruction was observed executing. The result does not establish every invocation mode or prove the extender's internal path.

## Bounded MZ stub inspection

`_P_.EXE` is an MZ image with a 96-byte header and a DOS-declared image of 10,830 bytes ending at file offset `0x2A50`, where the LE header starts. Entry `0000:030E` maps to file offset `0x036E`; bytes `E9 CB 00` jump to module offset `0x03DC`. Header stack is `02A5:0800`, with six relocations. NDISASM 3.02 was used on bounded stub slices, outside Git.

Literal strings in the MZ image include `dos4gw.exe` at `0x26B6`, `Stub exec failed:` at `0x26C1`, and `No such file or directory` at `0x26DC`. These match the controlled A2 guest message. Candidate code includes stack setup near module offset `0x03FD`, INT 21h AH=4Ah near `0x0451`, AH=30h near `0x0489`, and file open/write/terminate sequences around `0x0553`–`0x057A`. A bounded byte scan found no common inline `INT 21h AH=4Bh` encodings in the declared MZ region; this does not rule out indirect calls, alternate encodings, or code reached through another path.

Instruction decoding is not a control-flow proof. The evidence does not determine how the stub discovers the LE header, prepares all extender arguments, or dispatches to the external image.

## LE structure and runtime boundary

The LE header declares CPU 386, 88 pages of 4096 bytes, two objects, entry object 1 at offset 213,668, and stack object 2 at offset 177,152. A DOS/4G marker is present in the file's LE/trailing region. This supports a 386 protected-mode application format and the DOS/4GW relationship. It is static structure only.

A1 reaching a menu does not identify the executing stage. A2's stub error supports `MZ_ENTRY_OBSERVED`. No extender instruction, protected-mode transition, LE image mapping, or LE entry was observed. The handoff remains `HANDOFF_UNRESOLVED`.

## Startup dependency graph

```text
PSYCHO.BAT
  └─ invokes _P_.EXE                         [static batch contents; launch observed]
      └─ MZ DOS stub                         [stub error observed in A2]
          └─ requires/attempts DOS4GW.EXE    [literal + controlled missing-file failure]
              └─ DOS/4GW runtime             [instructions not traced]
                  └─ LE image load/relocation [unobserved]
                      └─ LE entry             [unobserved]
                          └─ title menu       [observed in A1; internal path unknown]
```

The solid evidence is launcher invocation, explicit missing companion failure, and menu outcome with the original package. Arrows past the attempted companion invocation are a compatibility model, not traced instruction-level transitions.

## Evidence pointers

Machine details, run timestamps, hashes, outcomes and stage classification are in `docs/gui/evidence/gui-14/runtime-evidence.json`; static offsets are in `static-stub-findings.json`. Original-size screenshots show the menu and the missing-companion error. All game files and temporary disassemblies remain outside the repository.
