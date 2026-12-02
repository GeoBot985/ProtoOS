# GUI-19 / GUI-19R Reference Evidence

This directory preserves three related evidence sets:

- `g0-result.json` and `qemu-tcg-dos-only.trace` are the earlier G0 FreeDOS-only TCG probe. The trace had 1,892 hardware timer INT 08 records and no software-interrupt records. It did not launch Psycho Pinball.
- `gui19r-result.json` and the `qemu-*`, `r1-*`, `int21-*`, and `psycho-*` files record GUI-19R. The generated FAT16 disk was verified on the host and read by FreeDOS as C:. A self-authored COM positive control showed QEMU `int,pcall` did not expose INT 21h calls; the bounded guest-local hook did detect and capture the three known control calls. The original `PSYCHO.BAT` was then launched under an automatically enforced 120-second host watchdog.
- `gui19r2-result.json`, `gui19r2-observation.txt`, and `gui19r2-*` screenshots record GUI-19R2. The first generated-volume launch was confounded by a mistyped guest directory change. The one GUI-14 RAM-drive reproduction reached the title menu. A loopback-only QEMU GDB stub and LLDB identified the runtime `_P_.EXE` object placement and a menu-time protected-mode state, but did not capture CS:EIP at the declared LE entry. The 116/16 versus 110/15 sample counts are explicitly tied to their separate 16 MiB and 256 KiB memory captures; they are capture-specific signature counts, not page counts. The secondary sample cluster and entry-time state remain unresolved.

## Evidence files

- `environment.json`: original G0 setup and GUI-19R run configuration.
- `r1-volume-verification.txt`: archive immutability, specimen hashes, MBR/FAT16 geometry, host verification, and guest drive confirmation.
- `int21-positive-control.txt`: expected and observed calls, entry registers, count verification, and hook limits.
- `psycho-startup-observation.txt`: bounded startup outcome and final protected-mode snapshot.
- `host_watchdog.py`: exact host timer source; it captures final screen/register state and issues QMP quit at the deadline.
- `qemu-watchdog-result.json`: direct host-watchdog QMP response and final register snapshot.
- `qemu-game-int-pcall.log`: zero-byte QEMU trace from the positive-control/game VM run.
- `qemu-game.stderr.txt`: QEMU diagnostic output for that run.
- `dos-int21-positive-control.bmp`: QEMU screen capture showing the self-authored control output and successful hook count check.
- `psycho-black-frame.bmp`: QEMU capture of the black framebuffer seen during startup.
- `psycho-watchdog-final.bmp`: final framebuffer at the host watchdog; the DOS/4GW banner is no longer visible.
- `fixtures/`: self-authored assembly and batch sources only; generated COM files are not committed.
- `build_data_volume.py`: bounded host-side FAT16 image builder, with archive/hash/path/size checks and verification on reopen.
- `test_build_data_volume.py`: focused path and size-bound tests.
- `requirements.txt`: pinned Python FAT tooling used to reproduce the generated disk.
- `SHA256SUMS.txt`: manifest of evidence files, verified against committed Git blobs.
- `gui19r2-generated-volume-attempt-screen.bmp`: initial generated-volume run showing the failed directory change and DOS/4GW banner.
- `gui19r2-game-volume-letter.bmp`: FreeDOS drive-letter check identifying the game ISO as E:.
- `gui19r2-ramdrive-staged-files.bmp`: C: RAM-drive directory listing after transfer.
- `gui19r2-title-menu.bmp`: title menu from the GUI-14 RAM-drive reproduction.
- `gui19r2-debug-menu.bmp`: title menu in the debugger-controlled run.
- `gui19r2-result.json`: source pin, volume/startup outcomes, object match, breakpoint results, CPU state, and runtime-memory artifact hashes.
- `gui19r2-observation.txt`: command/configuration and observation narrative, including unresolved interpretations.

The original commercial archive, extracted game files, generated game disk images, QEMU overlays, generated COM binaries, and guest memory dumps remain outside Git. The screenshots are visual evidence; no executable or raw commercial memory image is included. The archive's provenance is still unverified. No installer was executed, no physical host disk was mounted or formatted, and no ProtoOS implementation changed. The menu-time runtime state is not the LE entry state, and no DOS/4GW privilege requirement is inferred.
