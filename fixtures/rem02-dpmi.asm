bits 32
org 0

; Independently authored service sample. It exercises the existing DPMI
; version query, preserves a different 36-byte data pattern, and exits normally.
%define DATA_BASE 0x40010000
%define CODE_BASE 0x40000000

entry:
    mov esi, 0                    ; relocation operand reserved by the LE fixture helper
    nop
    nop
    nop
    cld
    mov eax, 0x0400
    int 0x31
    jc failed
    cmp ax, 0x005a
    jne failed
    xor esi, esi
.check:
    mov al, [DATA_BASE + 160 + esi]
    cmp al, [CODE_BASE + expected + esi]
    jne failed
    inc esi
    cmp esi, expected_end - expected
    jb .check
    xor ebx, ebx
    jmp yield_start
failed:
    mov ebx, 0x7f
yield_start:
    mov ecx, 100
yield_loop:
    int 130
    loop yield_loop
    mov eax, 0x00004c00
    mov al, bl
    int 0x21

expected:
    db 0x40,0x43,0x46,0x49,0x4c,0x4f,0x52,0x55
    db 0x58,0x5b,0x5e,0x61,0x64,0x67,0x6a,0x6d
    db 0x70,0x73,0x76,0x79,0x7c,0x7f,0x82,0x85
    db 0x88,0x8b,0x8e,0x91,0x94,0x97,0x9a,0x9d
    db 0xa0,0xa3,0xa6,0xa9
expected_end:
