# GUI-03 G0 — Native Input Feasibility

**Status:** PASS for a feature-gated QEMU experiment; no permanent input contract selected.
**Inspected source:** GUI-02 `3f19e4289994c26b810726d580aab0b6299be7a9`.

## Existing mechanisms

- The boot mode is the existing BIOS `pc-i440fx-8.2` QEMU machine with a virtual i8042/PS/2 keyboard and mouse. GUI-02 requests the existing bootloader framebuffer and uses its validated supervisor-writable/NX mapping.
- `kernel/core/src/arch/x86_64/exceptions.rs::install()` constructs the IDT and installs vectors 0–31 plus DPL3 test vectors 128/129. It does not install PS/2 IRQ vectors or enable hardware interrupts. The ordinary M-01 path has interrupts disabled at this point.
- R6 (`kernel/core/src/arch/x86_64/r6.rs::read_ps2_character_with_policy`) reads i8042 status/data ports `0x64/0x60` in a bounded-timer polling loop. It proves device access, not interrupt delivery or event waiting.
- M-03 (`m03.rs::initialize_pic`, `arm_timer`, `acknowledge_timer`; `exceptions.rs::install_m03_vectors`) remaps the dual 8259 PIC to vectors `0x20/0x28`, installs IRQ0, unmasks its timer, and sends EOI to port `0x20`. Its two-task scheduler is not invoked or changed by GUI-03.
- The GUI feature runs only after M-01/M-02 completion markers. Headless builds do not invoke the GUI adapter.

## Bounded implementation path

The GUI feature will install its own IDT gates for IRQ0, IRQ1 and IRQ12, remap/mask the PIC only after the GUI is entered, and enable the i8042 keyboard and auxiliary mouse with bounded controller waits. IRQ1/IRQ12 handlers will read at most one available byte, enqueue a compact `(device, byte)` record into a fixed-capacity single-vCPU queue, update overflow accounting, and acknowledge the PIC (slave then master for IRQ12). They will not decode packets, render, call widgets, allocate, wait for hardware, or write serial diagnostics.

The event loop will drain/decode outside interrupt context and redraw only accumulated damage. With no work it will test the queue with interrupts disabled and execute `sti; hlt`; the interrupt-shadow semantics make that check-to-sleep transition safe against a lost wakeup. A one-shot proof is not sufficient, so QMP will inject actual PS/2 keyboard and mouse input and the guest will emit event/state markers. IRQ0 will remain masked when no cooperative demonstration task is active; while active, a bounded periodic tick lets the UI process one work chunk between event checks and blocks with `hlt` between ticks/input.

## Constraints and unresolved matters

The queue assumes the assignment's single-vCPU QEMU configuration; it is not an SMP-safe permanent input queue. PS/2 Set-1 and three-byte mouse packets are temporary adapter details; international layouts and USB/tablet paths are outside this experiment. The bounded IRQ implementation is privileged GUI experiment code, not a decision that a production input service or compositor belongs in the kernel. OQ-5 scheduler policy, OQ-16 graphics/input protocols, OQ-30 component placement/communication and AD-014/AD-015 boundaries remain open. No approved architecture decision is changed.
