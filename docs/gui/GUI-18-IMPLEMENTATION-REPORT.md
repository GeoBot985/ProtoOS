# GUI-18 — Isolated 386 Protected-Mode Execution

**Disposition:** bounded feasibility experiment passed; branch is submitted as a draft PR for independent review. It is not a general DOS/4GW or LE execution environment.

## Source and evidence pins

- GUI-17 integrated baseline: `fb64704cc8f7caae2404c9eb53cd7b524511c883`.
- Specification-first commit: `e0d02678c588b142e2dd95d51792bd4abd70d04d`.
- R11 reuse assessment commit: `3c240e146f605ca10e1ec258fdb9ebd3c60d1870`.
- **Tested source SHA:** `56e41aa0eab96bdd752b372d364773ba0c3dfc4e`.
- **Corrected evidence packaging commit:** `dd79ac802b7aea88b92738e660dffb6cbe6effc9`.
- A later report-only commit records the tree audit; neither evidence correction nor report update changes the tested source.
- Generated LE fixture SHA-256: `3c487a24081a62aa4656a123a23678b87bfe63964c74465956c883023682cb43`.

## Changes

The R10 feature-local LE parser and staging path gained bounded internal selector16 support, width-aware relocation writes, raw-record accounting, and strict matching continuation checks for page-crossing OFFSET32 records. R11 gained GUI-18-only plan validation, actual GDT descriptor inspection, a feature-local selector mapping, and expected #GP capture/restoration. The self-authored fixture generator emits the two-object image and focused malformed/fault variants. The application consumes both relocation results in CPL3 and returns `42` through the existing R11 completion mechanism.

The implementation reuses the existing private page-table root, RX code, RW/NX data, guarded stack, supervisor sentinel, completion trap, fault controller, and allocator cleanup. No commercial files were used. No permanent architecture contract, kernel interface, scheduler, ARM path, GDT/LDT allocator, DOS/DPMI service, or general executable ABI was changed.

## Verification performed at the tested source

- `py -m unittest test_le_image_layout test_le_fixup_decoder test_le_complete_relocation test_dos_executable_inspector tools.retro.test_gui18_fixture -v` with `PYTHONPATH=tools` — **76 passed**. This covers GUI-15 layout, GUI-16R decoding, GUI-17 relocation/reference behavior, DOS inspector, and the GUI-18 fixture/reference.
- `rustc +nightly-2026-11-08 --edition=2024 --test kernel/scripts/r10_le32_tests.rs ...` — **13 passed**.
- `py -m unittest tools.retro.test_r11_fixture -v` with the installed NASM directory on `PATH` — **3 passed**.
- `py -m py_compile kernel/scripts/verify_gui18_qemu.py kernel/scripts/build.py tools/retro/generate_r11_fixture.py tools/retro/test_gui18_fixture.py` — passed.
- `py kernel/scripts/verify_gui18_qemu.py --source-sha 56e41aa0eab96bdd752b372d364773ba0c3dfc4e --evidence-dir docs/gui/evidence/gui-18/qemu --nasm <installed NASM>` — **8/8 passed**: positive, code-page write, supervisor read, NX data execution, selector privilege violation, invalid pair, invalid selector, and failure after mapping.
- `py kernel/scripts/verify_r11_qemu.py --source-sha 56e41aa0eab96bdd752b372d364773ba0c3dfc4e --case positive --evidence-dir docs/gui/evidence/gui-18/r11-positive --nasm <installed NASM>` — **1/1 passed**, unchanged R11 positive regression.
- `git diff --check` — passed before the source commit.

The QEMU evidence records the exact commands, QEMU executable SHA-256 `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd`, QEMU version, fixture and kernel hashes, watchdog, exit codes, and raw serial output. All successful QEMU exits were the expected `isa-debug-exit` code 33; no case timed out.

## Evidence packaging correction

The initial commit included 19 of the 73 manifest-listed evidence files. The remaining 54 `.log` files were present locally but excluded by the repository-wide `*.log` ignore rule. Eight committed text files also had manifest digests based on Windows checkout line endings instead of Git blob bytes. The correction adds only `docs/gui/evidence/gui-18/**/*.log` as a `.gitignore` exception and applies byte-preserving `-text` attributes only under `docs/gui/evidence/gui-18/**`.

At evidence commit `dd79ac802b7aea88b92738e660dffb6cbe6effc9`, the Git tree contains all 73 manifest entries plus the manifest itself. A byte-level audit read each object with `git show <commit>:<path>` and verified **73/73 SHA-256 entries**. It also matched both JSON summaries' fixture and serial hashes against the committed blobs, confirmed expected exit code 33 and no timeouts, and checked the required outcome markers: positive result `42` and vector `0x84`; selector #GP vector `0x0d`/error `0x10`; invalid-pair and invalid-selector rejection before allocation; post-map cleanup; and unchanged R11 positive completion/result/cleanup. The raw transcripts are committed at `docs/gui/evidence/gui-18/qemu/positive.serial.log`, `selector-privilege.serial.log`, `invalid-pair.serial.log`, `invalid-selector.serial.log`, `fail-after-map.serial.log`, and `r11-positive/positive.serial.log`.

## Resource, isolation, and boot evidence

The fixture has four 4 KiB object pages (three initialized and one zero-filled) plus one 4 KiB stack page. QEMU ran with 256 MiB configured RAM, one TCG vCPU, no networking, snapshot disk changes, no host sharing, and no device passthrough. Full kernel/page-table use, host peak RAM, power, latency, and performance were not measured.

The GUI-18 M-01 QEMU boot path was exercised by the acceptance cases and unchanged R11 positive regression. A separate historical/mainline boot matrix was not run. `main` remains unchanged. No GitHub Actions were run; all 11 workflows remain disabled.

## Governance and review

Applicable decisions: AD-003, AD-005, AD-009, AD-010, AD-011. Deliberately open questions OQ-3, OQ-4, OQ-6, OQ-23, and OQ-30 remain open. **NOT APPLICABLE — this milestone does not change a permanent boot path or production kernel architecture.** This result is limited to a reproducible, self-authored protected-mode specimen. Independent source/evidence review is required before any integration decision.
