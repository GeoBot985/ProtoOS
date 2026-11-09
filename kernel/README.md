# ProtoOS M-01 Kernel Foundation

This is the first production-oriented, Rust-first no_std ProtoOS kernel baseline. The current implementation is deliberately limited to the approved x86-64 QEMU target and two fixed CPL3 verification contexts. The fixed traps, probe sequence and context handoffs are test-only; they do not define a syscall ABI, process model, scheduler, IPC or capability representation.

## Layout

- core/src/main.rs — boot orchestration and the fixed M-01 acceptance scenario.
- core/src/arch/x86_64/boot.rs — x86 CPU-state checks, serial diagnostics and QEMU debug exit.
- core/src/arch/x86_64/paging.rs — ProtoOS-owned supervisor root and the two isolated user roots.
- core/src/arch/x86_64/exceptions.rs — GDT, TSS, IDT, exception entry/dispatch and fixed test transitions.
- core/src/arch/x86_64/contexts.rs — static code/data/stack pages and fixed positive/negative probes.
- image/ — host-side BIOS image packaging around the pinned rust-osdev bootloader.
- scripts/ and tests/ — repeatable build/QEMU runner and host-side evidence validator.

The x86-specific code is isolated beneath core/src/arch/x86_64/. The central flow remains small and uses that target module directly; no speculative second-platform abstraction is introduced.

## Reproducible Linux/WSL verification

Requirements: Ubuntu 24.04; Rust nightly-2026-11-08 (rustc 1.102.0-nightly, target x86_64-unknown-none, rust-src, llvm-tools-preview); QEMU system x86 8.2.2; Python 3.12.

From the kernel directory, run:

    export PATH="$HOME/.cargo/bin:$PATH"
    export PROTOOS_M01_SOURCE_SHA="$(git rev-parse HEAD)"
    python3 scripts/build.py
    python3 -m unittest discover -s tests -v
    python3 scripts/run_qemu.py --runs 3 --timeout 20

When using a Windows-linked worktree from WSL, pass the source SHA from Windows Git because the linked .git file contains a Windows path:

    $m01Sha = (git -C 'C:\Users\Geo\Documents\Codex\ProtoOS.worktrees\m01' rev-parse HEAD).Trim()
    wsl.exe -u geo -- env "PROTOOS_M01_SOURCE_SHA=$m01Sha" bash -lc 'export PATH="$HOME/.cargo/bin:$PATH"; cd /mnt/c/Users/Geo/Documents/Codex/ProtoOS.worktrees/m01/kernel; set -o pipefail; python3 scripts/build.py 2>&1 | tee /home/geo/.cache/protoos-m01/evidence/build.log; python3 -m unittest discover -s tests -v 2>&1 | tee /home/geo/.cache/protoos-m01/evidence/validator-tests.log; python3 scripts/run_qemu.py --runs 3 --timeout 20 2>&1 | tee /home/geo/.cache/protoos-m01/evidence/qemu-runs.log'

Cargo output, generated BIOS image and raw run artifacts go under M01_CACHE_DIR, defaulting to $HOME/.cache/protoos-m01 on the Linux filesystem. They are not written to the production source tree. The runner pins its guest configuration to pc-i440fx-8.2, qemu64, one TCG vCPU, 256 MiB RAM, serial output and isa-debug-exit. Each run has a finite timeout and the runner permits exactly three repetitions.

The acceptance validator consumes actual serial output, QEMU stdout/stderr, and the process exit code. It checks unique roots and physical frames, all 12 ordered user accesses, all eight expected vector-14/CPL3 fault records and their CR2/error values, the privileged page-fault recovery, peer continuation in both directions, sentinel integrity, absence of failure/panic markers, and debug-exit status 33. tests/fixtures/m01-g4-run.txt is an actual QEMU serial capture used as the validator positive control. Negative controls mutate that capture to prove rejection of malformed evidence.

## Safety and limits

Unsafe boundaries include direct CR0/CR3/CR2/MSR access, descriptor-table loads, iretq, ISR stack/register handling, fixed page-table pointers, frame translation through the bootloader physical-memory view, and static page alignment. The implementation assumes the pinned bootloader's supplied BootInfo offsets are valid for the lifetime of the test; validates the kernel and stack mapping indices before switching CR3; keeps table/frame storage static for the whole boot; uses a dedicated ring-0 stack via TSS; disables interrupts before descriptor installation; and changes address-space roots only in the fixed single-CPU supervisor test flow. User PTEs are mapped user-accessible only for each context's code, data and stack; inherited supervisor subtrees have U/S cleared. This work does not validate SMP/TLB shootdown, DMA/IOMMU, malicious firmware, side channels, physical hardware, or a complete hostile-code threat model.

This baseline is not a general process system, allocator, scheduler, driver framework, storage/network stack, GUI, Wine host or Linux ABI. No RAM-efficiency, idle-power or energy claim is made. The configured guest memory is 256 MiB; see the milestone report for actual image and static-section measurements.
