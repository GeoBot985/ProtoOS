# GUI-12R — Feasibility Roadmap

**Evidence source SHA:** `d33812b7c5ddc346c6ec9393360af072bad3a7f0`
**Static inventory:** completed for local ZIP SHA-256 `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`.
**Current disposition:** static launcher/format analysis is complete. GUI-13R performed one bounded FreeDOS/QEMU startup run and reached the title menu. The archive's provenance remains unverified, DOSBox-X tracing has not run, and no game installer was executed.

## GUI-13R update — 2026-11-30

The verified FreeDOS 1.4 LiveCD reached a DOS prompt in QEMU 11.1.0/WHPX. The game was copied from a read-only transfer ISO into a disposable guest disk and `PSYCHO.BAT` was launched with networking disabled, no host shares or passthrough devices, and a 120-second host watchdog. The Codemasters splash and title menu appeared in about 25 seconds; the probe stopped at the menu. See the GUI-13R implementation report and runtime evidence for fingerprints, command setup, screenshots, and limits. The QEMU build does not support `-sandbox`.

The official DOSBox-X 2026.10.01 portable package is pinned and hash-verified, but was not launched because this host has no equivalent isolated guest boundary. Do not treat QEMU as exposing DOSBox-X debugger calls. Keep DOS4GW loading, exact DOS/BIOS services, resource opens, VGA mode/registers, input, timing, audio, gameplay and writes unresolved.

**Revised next priority:** in an equivalent isolated guest only, run the pinned DOSBox-X build with a guest-local read-only game mount, no network/shares/passthrough, a disposable writable guest disk and a host-enforced 120-second timeout. Trace only DOS4GW load/open, selected startup DOS/BIOS calls and resource opens. Do not extend into gameplay or implementation without a specific evidentiary need.

## Dependency order and priority

1. **P0 — Verify source/release provenance.** Current archive name, size and SHA identify the bytes but do not authenticate their source. Record publisher/source evidence or owner confirmation and version evidence. If provenance cannot be established, stop game-specific runtime work and keep conclusions limited to the static file fingerprint.
2. **P0 — Resolve the DOS/4GW runtime relationship.** `_P_.EXE` is MZ + LE with CPU type 386 and a DOS/4G string; `dos4gw.exe` is a packaged MZ candidate with matching string signatures. `psycho.bat` names only `_P_.EXE`. A runtime file-open/loader observation is needed to determine whether the companion is loaded, redundant, or used by another path. Do not infer DPMI calls or services from names alone.
3. **P1 — Targeted DOSBox-X tracing.** Startup/menu is already observed in FreeDOS/QEMU, but DOS4GW loading, DOS/BIOS calls and individual resource opens are unresolved. DOSBox-X 2026.10.01 is pinned; run only inside an equivalent isolated guest with a 120-second host timeout. Do not run the installer or label QEMU output a DOSBox-X trace.
4. **P1 — Trace required resource and file behavior.** Determine the actual resources opened, DOS open/read/seek/close behavior, working directory, environment assumptions, and any configuration write attempts. Co-packaged files are candidates until observed.
5. **P1/P2 — Establish video, keyboard and timing behavior.** Only after a stable menu/table is reached, measure the relevant mode/register/framebuffer operations, keyboard path, simultaneous controls, timer/PIT/retrace use and bounded input response. A 386 declaration does not tell the instruction set actually exercised or the timing contract.
6. **P3 — Check audio optionality.** The configuration offers no sound and multiple devices. Test whether a bounded startup/menu/gameplay scenario works with audio disabled before proposing sound support. Keep device-specific requirements separate.
7. **Architecture synthesis — owner decision required.** Compare the interpreted, isolated native guest and hybrid candidates using the trace. No permanent execution model, ABI, DOS service boundary, VGA/audio design, or protection mechanism is selected by GUI-12R.

## Bounded candidate DOSBox-X setup (not executed)

If provenance is verified and a runtime observation is approved within this milestone, use a fresh disposable staging directory outside Git. Never point DOSBox-X at a writable original archive extraction. A candidate baseline is:

```ini
[dosbox]
machine=svga_s3
memsize=16

[cpu]
core=normal
cputype=386
cycles=fixed 12000

[sblaster]
sbtype=none

[gus]
gus=false

[autoexec]
mount -ro c <read-only-staged-install>
c:
set BLASTER=A220 I5 D1
psycho
```

Start with DOSBox-X `-time-limit 120`. Pin and record the DOSBox-X version/hash and full config before launch. The 386 CPU type is supported by the observed LE CPU field; the memory, machine, cycle cap and disabled audio values are experiment controls, not established game requirements. The read-only mount can make attempted save/config writes fail, which should be recorded as a limitation. DOSBox-X documents these CPU settings, `-conf`/`-time-limit`, `MOUNT -ro` and selected INT 21h/file-I/O logging options. [CPU settings](https://dosbox-x.com/wiki/Guide%3ACPU-settings-in-DOSBox%E2%80%90X), [command-line options](https://dosbox-x.com/wiki/DOSBox%E2%80%90X%E2%80%99s-Command%E2%80%90Line-Options), [read-only mount help](https://dosbox-x.com/doxygen/html/dos__programs_8cpp_source.html)

## Remaining experiments (not separate implementation authorization)

### E2 — Reference startup and loader/file-open observation

- **Objective:** resolve whether startup loads the companion `dos4gw.exe` and identify the first missing/required startup services or resources.
- **Prerequisites:** provenance/release assessment passes; pinned DOSBox-X; disposable read-only staged copy; no direct Windows execution.
- **Specimen:** exact archive SHA from the reconnaissance report.
- **Pass:** reproducible setup reaches a documented title/menu or a precise failure point; captures selected file opens and loader/DOS/BIOS/video observations.
- **Fail:** no launch or instrumentation cannot distinguish the companion loader path; record unresolved result.
- **Bound/exit:** one launch, at most 120 seconds; stop at title/menu or first unresolved initialization blocker; no installer or extended gameplay.
- **Implications:** updates only the relevant matrix rows; does not demonstrate ProtoOS compatibility.

### E3 — One requirement-specific behavior probe

- **Objective:** answer one concrete question revealed by E2 (one of VGA operation, key route, timing, no-sound startup, or persistence).
- **Prerequisites:** E2 reaches stable state and yields a specific unresolved dependency; provenance remains verified.
- **Pass:** one bounded observation resolves that question with a pinned setup and claim-limited evidence.
- **Fail:** tooling cannot expose the behavior; retain unknown status and stop rather than broadening the trace.
- **Bound/exit:** single question, short scenario, no full compatibility sweep.
- **Implications:** narrows a future proposal; no component is implemented or selected.

## Stop conditions

Stop runtime activity if provenance/release cannot be verified, the analysis becomes unbounded, game execution inside ProtoOS is required, or evidence suggests a permanent architecture decision is needed. Do not execute installers on Windows. Do not implement DOS/4GW, DPMI, a protected-mode DOS loader/process, new VGA modes, sound hardware, a general DOS filesystem, or game-specific engine behavior in GUI-12R.
