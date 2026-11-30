# ProtoOS Retro — Local Virtualization Runbook

**Status:** SETUP PLAN — not executed on the developer's physical Windows machine by ChatGPT.  
**Starting commit:** `eee34b766e0f0015785f7e4ef7221185b6cafc5a` in the isolated Retro branch.  
**Purpose:** Boot the **existing ProtoOS kernel** for repeatable development. This does not run DOS inside DOS or implement DOS compatibility.

## A. Primary target — QEMU on the existing Ubuntu 24.04 WSL2 host

Use the existing tested QEMU/TCG model for regressions and source-attributed evidence, not a new VM disk image.

### One-time prerequisites

- Clone/check out the branch into a separate worktree on Windows. Prefer `git worktree add <path> experiment/retro-native-execution` from a current local clone, after fetching the branch.
- Ubuntu 24.04 inside WSL2 with `qemu-system-x86_64` **8.2.2**, Rust `nightly-2026-11-08`, `x86_64-unknown-none`, Python 3.12 and the existing build dependencies.
- Use Linux-local build/cache directories even when the source worktree lives on NTFS.
- Do not replace or delete the production ProtoOS worktree or evidence.

### Build / verify

From a Linux shell **in the Retro worktree root**, with the full SHA recorded by Windows Git where needed:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN=nightly-2026-11-08
export M01_CACHE_DIR="$HOME/.cache/protoos-retro/kernel"
export M01_EVIDENCE_DIR="$M01_CACHE_DIR/evidence"
export PROTOOS_M01_SOURCE_SHA="<40-character SHA of THIS worktree>"
python3 kernel/scripts/build.py --mode baseline
python3 kernel/scripts/run_qemu.py --runs 3 --timeout 20
```

Current test machine: `pc-i440fx-8.2`, 256 MiB RAM, one `qemu64` CPU, TCG single-thread, BIOS raw disk image, COM1 serial to a logfile, no network, `isa-debug-exit`. The strict test expects the QEMU-specific exit status 33. Its boot disk image is `$M01_CACHE_DIR/artifacts/m01-bios.img`. Preserve all raw QEMU outputs and artifacts.

For **interactive pixel output later**, use a separate bounded QEMU graphics experiment with a visible display. Do not silently modify the existing CI runner (which intentionally uses `-display none`).

## B. Secondary target — Windows Hyper-V Generation 1

Hyper-V Gen1 is a **distinct BIOS/IDE virtual hardware target**. It is not identical to QEMU's i440fx machine. This section is a smoke-test plan, not proof of bootability.

1. Check `Get-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V` and `Get-Command New-VM` from elevated Windows PowerShell. Only enable Hyper-V if required and desired; this may need a reboot.
2. With VM **powered off**, convert the **exact successful QEMU raw BIOS image** into fixed VHD format using an installed `qemu-img` (WSL or Windows version):

   ```bash
   qemu-img convert -f raw -O vpc -o subformat=fixed m01-bios.img ProtoOS-Retro.vhd
   qemu-img info ProtoOS-Retro.vhd
   ```

   Check resulting virtual size, BIOS sector layout, readability and that the conversion did not truncate the small boot image. Retain the raw image and its hash as the source of truth.
3. In **elevated PowerShell** create a no-network, one-vCPU Gen1 VM from an already converted VHD, adjusting paths:

   ```powershell
   $name = "ProtoOS-Retro"
   $disk = "C:\VMs\ProtoOS-Retro\ProtoOS-Retro.vhd"
   New-VM -Name $name -Generation 1 -MemoryStartupBytes 256MB -BootDevice VHD -VHDPath $disk
   Set-VMProcessor -VMName $name -Count 1
   Set-VMBios -VMName $name -StartupOrder @("IDE","CD","Floppy","LegacyNetworkAdapter")
   Start-VM -Name $name
   vmconnect.exe localhost $name
   ```

4. Capture boot/serial behavior. COM1 may be routed to a named pipe with `Set-VMComPort` and an attached listener; the current kernel's existing serial records and QEMU debug-exit **cannot be presumed equivalent** on Hyper-V. A black VM screen alone is not evidence of kernel failure because current ProtoOS prints its acceptance test results to serial.
5. Shut down/turn off the experimental VM after tests and preserve the converted VHD and outcome. If it does not boot, investigate image geometry, bootloader assumptions and Hyper-V device differences **without weakening the QEMU baseline**.

### Explicit limitations

This environment does not validate DOS .COM execution, x86 VM86, a legacy GPU, Windows 95 apps, 3D acceleration, USB/PS2 input, binary translation, nested virtualization, hardware drivers, persistent FAT writing or CPU power. Those are separate experiments.

**Do not run an existing legacy OS VM and mistake its behavior for ProtoOS Retro capability.**
