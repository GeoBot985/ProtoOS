# GUI-03 G0 — Native Input Architecture and Result

**Result:** PASS for the bounded GUI-only, single-vCPU QEMU experiment. No permanent input contract is selected.

## Existing platform path

- The existing BIOS `pc-i440fx-8.2` guest exposes an i8042 PS/2 keyboard and mouse. The bootloader-provided framebuffer remains supervisor-writable and NX; GUI-03 validates its range/mapping before constructing the renderer surface.
- `exceptions.rs::install()` establishes the ordinary exception/test IDT but does not install the GUI hardware vectors. `m03.rs` contains the existing 8259 remap/timer patterns, while R6 only polls the i8042 in a bounded loop; neither previously delivered native GUI input.
- GUI mode alone installs IDT vectors 32/33/44, remaps/masks the 8259 PIC and configures the PS/2 devices. Headless mode does not install the GUI vectors or alter GUI input state. Existing M-03 scheduling code is not used or changed.

## Implemented path

```text
PS/2 IRQ1 / IRQ12 -> bounded byte read -> fixed single-vCPU queue
    -> Set-1 / synchronized three-byte mouse decoding -> GUI events
    -> WindowManager and shell state -> clipped damage composition -> framebuffer
```

IRQ handlers preserve general and floating-point state, read at most one byte, update the bounded queue/counters, acknowledge the PIC (slave before master for IRQ12), and do no allocation, rendering, serial logging, waits or widget callbacks. Decoding and dispatch occur in the GUI loop. Queue overflow is counted; the decoder receives an explicit reset so stale partial packets and logical button state are discarded instead of leaving a stuck drag/button. Mouse coordinates are clamped to the screen; PS/2 packet sync, sign and overflow bits are checked.

The idle path checks pending input with interrupts disabled and uses `sti; hlt` to close the check-to-sleep race. The demonstration's periodic timer is unmasked only while cooperative work remains and is masked again at completion. Thus timer ticks serve bounded progress; normal idle waits for interrupts rather than polling or continuously painting.

## Findings and limits

1. **Keyboard IRQs:** feasible through the i8042 IRQ1 and GUI-only vector 33.
2. **Mouse IRQs:** auxiliary-device initialization plus IRQ12/vector 44 is feasible on the configured QEMU machine.
3. **Acknowledgement:** GUI adapter sends master EOI for IRQ1 and slave then master EOI for IRQ12.
4. **Wake from idle:** `sti; hlt` is used after an atomic pending-queue check; QMP-injected input was delivered in native QEMU.
5. **Allocation-free queuing:** fixed-capacity atomics; measured state is 544 bytes and the final run dropped zero events.
6. **Unchanged non-GUI interrupts:** GUI vector/PIC setup is entered only in GUI mode; the unchanged headless M-01/M-02 boot validator passed.
7. **Single-vCPU restriction:** queue producer/consumer assumptions rely on the authorized one-vCPU QEMU configuration. SMP-safe input is not claimed.

Temporary details include PS/2, Set-1, a basic US layout, three-byte mouse packets, x86 IRQ routing, and a GUI-only timer for progress. USB/tablet input, international layouts, SMP synchronization, production device ownership, an input ABI, and kernel-versus-service placement remain open. AD-001–AD-008, AD-010/011 and AD-014/015 remain unchanged; OQ-5, OQ-16 and OQ-30 remain open. Nothing here selects a permanent architecture.
