# GUI-19 Protected-Mode State — GUI-19R

**Tested ProtoOS source SHA:** `e01dd22129d714e0ac12e660434f61984660065e`
**Classification:** `OBSERVED_RUNTIME` after the DOS/4GW banner; **not proven to be the LE application entry**.

| Field | Watchdog snapshot | Interpretation |
|---|---|---|
| CR0 | `0x00000011` | PE=1; paging bit PG=0 |
| CR3 / CR4 | `0x00000000` / `0x00000000` | Direct snapshot values |
| CPL | 0 | QEMU reports privileged level 0 |
| CS:EIP | `0x0160:0x086BD0F9` | CS descriptor shown as base 0, 4 GiB limit, access `0x00409B00`, 32-bit code, DPL0 |
| DS / ES / SS | `0x0168` | Each reported base 0, 4 GiB limit, access `0x00C09300`, DPL0 |
| FS / GS | `0x0000` / `0x0020` | Direct snapshot values |
| ESP / EFLAGS | `0x086FC3A8` / `0x00000212` | Direct snapshot values |
| GDT | base `0x08627810`, limit `0x3FFF` | Descriptor contents were not decoded |
| LDT | selector `0x0068`, base `0x08627810`, limit `0x3FFF` | Descriptor contents were not decoded |
| IDT | base `0x0000C260`, limit `0x07FF` | Direct snapshot values |
| TR | selector `0x0008`, base `0x00000580`, limit `0x67FFF` | Direct snapshot values |

These selector values are observed at the watchdog while the title menu was not reached. They cannot be attributed to the LE application, mapped to LE objects, or treated as stable application assignments. All seven Psycho Pinball selector-fixup runtime values and their descriptor bases/limits/access rights remain **UNRESOLVED**.

The final screen was black. The source-pinned QMP result is `docs/gui/evidence/gui-19/qemu-watchdog-result.json`; it includes the full register output. The low-memory dump used to find the self-authored hook was kept outside Git and is not part of this evidence package.
