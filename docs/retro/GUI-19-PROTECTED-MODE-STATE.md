# GUI-19 Protected-Mode State

**Tested source SHA:** `8885f9fce409c3a9bf561df2aad36c3a624ff378`
**Result:** `UNOBSERVED_FOR_PSYCHO_PINBALL`

No protected-mode state from Psycho Pinball or DOS/4GW was captured in GUI-19. The QEMU trace belongs to a DOS-only FreeDOS boot and contains hardware timer interrupt records. It is not evidence of the game's mode, selectors, descriptor tables, control registers, stack, paging, or entry registers.

| State item | Finding |
|---|---|
| Game LE entry CS:EIP | UNOBSERVED |
| Game SS:ESP / stack range | UNOBSERVED |
| CS/DS/ES/FS/GS selectors at handoff | UNOBSERVED |
| GDT/LDT contents or ownership | UNOBSERVED |
| CR0/CR3/CR4 and paging state at game entry | UNOBSERVED |
| DOS/4GW DPMI provider and descriptor allocation | UNOBSERVED |
| DOS-only FreeDOS hardware INT=0x08 trace state | Captured, but not attributable to Psycho Pinball and not a game handoff snapshot |

Do not substitute modeled selector assignments from GUI-17 or the self-authored GUI-18 specimen for observations of this commercial program.
