# GUI-22L-F/G — Desktop runtime handoff

- Tested source: `720f675af0554e9641ac00ac5abb7ae0576ae2cf`
- Result: PASS for the GUI-22L-F/G desktop handoff and DOS-window lifecycle smoke. This does not claim the final comprehensive GUI-22 matrix is complete.
- Platform: QEMU emulator version 11.1.0 (v11.1.0-12130-ge470268ff4); native Windows; one virtual CPU; TCG.
- Run: `python kernel/scripts/build.py --mode gui22-desktop` with `S01_RAMDISK_PATH` set to `fixtures/gui21-fat16.img`, followed by `python run-desktop-acceptance.py`. The build log records the pinned Rust toolchain and exact source SHA.

The serial transcript demonstrates the runtime-to-desktop handoff, two owner-bound DOS Lab windows, output routed to each matching context, repeated timer-driven quantum returns, QMP close of each owner window, cleanup and termination of both protected contexts, and runtime quiescence. The framebuffer is captured before the close sequence. The build, runner, command, generated fixtures, serial, QEMU stdout/stderr and validation files are retained here.

## Validation

- GUI host suite: 121 passed, 0 failed (`host-gui-tests.log`).
- Combined `gui22-desktop` kernel target check: PASS (`kernel-target-check.log`).
- Existing GUI-22 D specimens: all 6 build/boot cases PASS at this source in `../regressions/gui22-d-720f675/`; its legacy aggregate remains milestone-partial because G08 is validated separately here.
- GUI-20, GUI-21, direct R11, M-03, M-02 and M-04 were not rerun for F/G. GUI-22L-E acceptance was not reimplemented or repackaged.
- GitHub Actions were not run. PR #42 remains draft and unmerged.

`summary.json` contains marker counts and artifact hashes. `sha256sums.txt` records the packaged file hashes.
