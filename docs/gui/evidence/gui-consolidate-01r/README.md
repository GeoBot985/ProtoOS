GUI-CONSOLIDATE-01R native evidence

Tested guest implementation source: 33552fba87633949dd2f04c38fac734a3fe2b0fa
Host: native Windows 11; QEMU 11.1.0 (v11.1.0-12130-ge470268ff4)

result.json records the source SHA, build command, QEMU command and version, image and fixture hashes, seven guest assertions, process result, and screenshot hashes. build-result.json and build.log preserve build provenance and output. fixture-manifest.json and fixture-generation.log describe the separate 8 MiB FAT16 guest-data image. The BIOS image is the boot device; FAT16 is attached as guest data. Neither generated binary is committed here.

pagination-rendering-and-utf8-eof/ contains the raw final serial log and empty QEMU stdout/stderr. The interactive QEMU process exit status 1 is expected harness termination after assertions; it is not a guest shutdown status. All seven structured checks passed.

failed-attempts/ preserves the two verifier-only failures. Attempt 01 has its raw serial transcript and screenshot; it failed because the verifier used a marker offset captured after the selection event. Attempt 02's captured serial.log is empty (0 bytes); its screenshots and build/fixture logs remain. That attempt failed because the verifier sampled the offset after a synchronous EOF error. The harness offset handling was corrected and the final run passed; guest acceptance requirements were unchanged.

The focused host test logs record 99 GUI tests, the no-default-feature compile, 20 GUI verifier tests, 12 GUI-07 verifier tests, Python syntax and both formatting checks. SHA256SUMS.txt covers each file in this directory except itself. No GitHub Actions, full regression matrix, or GUI-08 work was performed.
