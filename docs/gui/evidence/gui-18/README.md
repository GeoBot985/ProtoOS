# GUI-18 evidence bundle

- Integrated baseline: `fb64704cc8f7caae2404c9eb53cd7b524511c883`.
- Tested source: `56e41aa0eab96bdd752b372d364773ba0c3dfc4e`.
- Spec-first commit: `e0d02678c588b142e2dd95d51792bd4abd70d04d`.
- R11 assessment commit: `3c240e146f605ca10e1ec258fdb9ebd3c60d1870`.
- Source fixture: `specimens/retro-gui18/synthetic.le`, 12,655 bytes, SHA-256 `3c487a24081a62aa4656a123a23678b87bfe63964c74465956c883023682cb43`.
- Final acceptance: GUI-18 QEMU 8/8; unchanged R11 positive QEMU 1/1; host tests 76 + Rust parser tests 13 + R11 fixture tests 3.
- QEMU: native Windows QEMU 11.1.0, executable SHA-256 `47d57a6072e0bb3bd98f87926eb129eb1736dfe818c67b3b81ef7ce4edd0b3cd`; 256 MiB, one TCG vCPU, 60-second host timeout, network disabled, QEMU snapshot changes, no host shares or passthrough.

`qemu/summary.json` records every case's command, exit code, fixture/kernel hashes, and raw serial/stdout/stderr hashes. `qemu/host-reference.json` records the GUI-17 reference relocation at two object placements and selector maps. `r11-positive/summary.json` records the unchanged R11 positive regression. The adjacent `.log` files contain the raw serial transcripts, build output, fixture generation output, and QEMU stdout/stderr; the `.txt` files contain actual local test output. The narrowly scoped `.gitignore` exception includes only logs under this GUI-18 evidence directory. No QEMU timeout is counted as success; all controlled exits use the expected debug-exit code 33.

The SHA-256 manifest is generated and verified against Git tree blob bytes, so the digests describe the committed files rather than checkout-specific line endings.

Commercial executables and archives are not part of this evidence. The generated binary fixtures are self-authored and reproducible from `fixtures/retro-gui18-app.asm` and `tools/retro/generate_r11_fixture.py`.

`SHA256SUMS.txt` covers every other file in this bundle. The implementation report and feasibility report are committed alongside this evidence in the evidence-only commit after the tested source commit.
