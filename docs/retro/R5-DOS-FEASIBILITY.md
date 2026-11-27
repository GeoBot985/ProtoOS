# ProtoOS Retro R5 — DOS Execution Feasibility

**Status:** G0 recommendation — bounded interpreter is feasible; implementation authorized by the attached R5 goal.  
**Source baseline:** `36f7a6b5aca3095ed31d96d37b6db3e5ce92aba8`.

## Question and finding

Can ProtoOS execute one independently assembled DOS `.COM` program without leaving the existing x86-64 kernel environment or importing a full DOS/PC emulator? The smallest credible experiment is a private 16-bit interpreter in the already booted x86-64 guest. It runs actual instruction bytes and implements only the specimen's required DOS calls. This does not execute the guest on the physical CPU in real mode; it is instruction emulation inside ProtoOS.

## Alternatives

| Approach | Additional code / effort estimate | CPU overhead | Portability / isolation | Dependencies and risk | DOS4GW potential | Disposition |
|---|---|---|---|---|---|---|
| Native real-mode execution | High: must transition out of long mode, establish real-mode state/interrupts, preserve kernel state, then regain long mode; later protected-mode DOS4GW is a separate path | Near-native while executing, but mode transitions are costly and fragile | x86-only; kernel privilege boundary and interrupts are exposed to real-mode program | Conflicts with the running long-mode kernel, interrupt ownership, memory isolation and safe return; high redesign risk | Low without a separate protected-mode monitor | Reject for R5; knowledge only |
| Embedded 8086 subset interpreter | Roughly 300–700 Rust LOC for bounded registers/flags, segmented memory, decoding and two DOS services; isolate in one feature-gated module | Slower than native; specimen is tiny and instruction-budget bounded. No throughput claim | Host-independent and can run in kernel guest; emulated memory and services are bounded and contained | No runtime dependency; semantic correctness of supported opcodes and segment/address bounds are the main risks | Limited: real-mode DOS extender startup could be studied later, but 32-bit protected-mode support is a substantial separate CPU/host scope | **Select for R5**, provided G1–G4 validate real bytes and strict failure behavior |
| Reuse DOSBox/DOSBox-X components | Much larger than the specimen: CPU, DOS kernel, BIOS/device and platform layers; adaptation estimate is several thousand to tens of thousands LOC depending on pruning | Dynamic cores can be fast; interpreter is higher overhead | Mature cross-platform host emulator, but a guest port still needs subsystem isolation | DOSBox-X is GPL-2.0 and has extensive DOS/BIOS/device/frontend dependencies; importing it would violate the smallest-scope goal. DOSBox components also carry GPL obligations | Best expansion potential due to existing protected-mode CPU and DOS machinery, but it introduces the broadest subsystem | Do not import; knowledge only |

Estimates are planning ranges, not measurements. The selected interpreter does not select a permanent DOS ABI, kernel/service boundary, or compatibility architecture.

## Source review

- Existing portfolio experiment P-01 used Unicorn 2.1.4 on Windows and passed its host tests; Unicorn is useful as independent behavior evidence, but its host library is not an in-kernel dependency.
- 8086tiny is a portable C PC emulator under MIT, but its intended PC scope includes BIOS/devices and its compact implementation is difficult to audit as a narrowly bounded no-std kernel component. Source: [official 8086tiny repository](https://github.com/adriancable/8086tiny), [source/license header](https://github.com/adriancable/8086tiny/blob/master/8086tiny.c).
- DOSBox-X is GPL-2.0 and implements a much broader PC/DOS environment. Its CPU core is one part of that integrated system; importing it would bring DOS/BIOS/device assumptions beyond this experiment. Sources: [official DOSBox-X repository](https://github.com/joncampbell123/dosbox-x), [CPU core documentation](https://dosbox-x.com/doxygen/html/cpu_8cpp_source.html).

## Limits / risks

The experiment is intentionally not a BIOS emulator, complete DOS kernel, real-mode CPU transition, DOS4GW runtime, VGA/audio device, filesystem, or game compatibility layer. DOS-visible `INT 21h` is a private trap implemented by the test runtime, not a permanent OS service contract. Address wrapping/A20 behavior must be explicit and tested; the initial experiment will use a bounded 64 KiB segment window and reject out-of-range accesses rather than silently wrap host indices. Incorrect 8086 flag, stack, or branch semantics can produce false results, so the specimen is deliberately small and supported operations receive independently computed unit tests.
