# ProtoOS GUI-06E — Resolution Path Investigation

> Historical baseline report: the measurements below use the unmodified pinned BIOS bootloader. The follow-up feasibility experiment is complete; see [DISP-01](../display/DISP-01-HIGH-RESOLUTION-FEASIBILITY.md) for exact 2560×1440 guest execution and its limitations.

**Tested source:** `c02f72f8b3496bdf91bcdd94f09c1de08c648db7`

**Environment:** Windows 11 Pro x64, QEMU 11.1.0, BIOS boot image built by the pinned nightly toolchain.

**Structured probe:** [`evidence/gui-06/resolution-probe/resolution-probe.json`](evidence/gui-06/resolution-probe/resolution-probe.json)

## Display path inspected

The native GUI receives `FrameBufferInfo` from the existing bootloader handoff. The kernel GUI logs width, height, byte stride, bytes per pixel, format and byte length, then renders through the existing clipped `Surface` and framebuffer mapping. GUI-06 reads those same live values for Display Information; it does not substitute the requested mode or a guessed format.

The pinned dependency `bootloader-x86_64-bios-stage-2` version 0.11.17 contains an explicit TODO to load resolution limits from kernel configuration. Its BIOS stage currently fixes `max_width = 1280` and `max_height = 720`, then asks VESA for the best supported graphics mode not exceeding those maxima. QEMU's VGA device `xres`/`yres` request values did not override this bootloader selection. The actual guest and QMP PPM dimensions agreed on every probe.

## Native mode matrix

Each row is a separate cold QEMU boot. The probe asks QEMU for `VGA,xres=<requested>,yres=<requested>`, waits for the guest desktop-ready marker, then compares both the guest's display metadata and an actual QMP screenshot header. QEMU exited 0 via QMP for all five rows; no row timed out.

The helper's aggregate result is `PARTIAL` with process exit 1 because four requests did not match the selected framebuffer. This is the intended strict matrix result; the per-boot logs show that the emulator and guest did start and exit normally.

| Requested | Guest reported | QMP screenshot | Actual RGB888 framebuffer bytes | Verdict |
|---|---:|---:|---:|---|
| 800×600 | 1280×720 | 1280×720 | 2,764,800 | Requested mode NOT SELECTED |
| 1024×768 | 1280×720 | 1280×720 | 2,764,800 | Requested mode NOT SELECTED |
| 1280×720 | 1280×720 | 1280×720 | 2,764,800 | PASS |
| 1920×1080 | 1280×720 | 1280×720 | 2,764,800 | Requested mode NOT SELECTED |
| 2560×1440 | 1280×720 | 1280×720 | 2,764,800 | Requested mode NOT SELECTED |

The report labels only 1280×720 as a resolution match. A request string or device property is not treated as selected-mode evidence. The actual stride was 3,840 bytes, so the observed byte length is `3840 × 720 = 2,764,800` (decimal), with no inferred padding beyond the reported stride.

## Memory comparison

The target figures below are theoretical tightly packed 24-bit pixels, not measured allocations. Actual mode/stride/format must be read from the guest after selection.

| Resolution | Theoretical RGB888 bytes | Actual selected in this probe |
|---|---:|---|
| 800×600 | 1,440,000 | No |
| 1024×768 | 2,359,296 | No |
| 1280×720 | 2,764,800 | Yes; actual stride 3,840, actual bytes 2,764,800 |
| 1920×1080 | 6,220,800 | No |
| 2560×1440 | 11,059,200 | No |

An RGBX8888-style 2560×1440 buffer would be 14,745,600 bytes before any stride padding. This is a calculation, not a measured mode allocation.

## Limitation and next experiment

GUI-06 did not alter bootloader code, kernel memory contracts, or display architecture. The follow-up experiment proposed here has since been executed and is documented in DISP-01. It demonstrated that all five tested modes are available through this QEMU VBE setup when the pinned bootloader's existing selection ceiling is raised in an isolated local build; it did not approve a permanent bootloader fork or a display ABI.

The GUI's geometry tests exercise bounded small and large rectangles at the host layer. Native 2560×1440 layout and interactions were later exercised in the DISP-01 full GUI run; see its report and screenshots. The original full guest GUI scenario and screenshots at 1280×720 remain under `evidence/gui-06/native-qemu/`.
