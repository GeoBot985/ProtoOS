bits 32
org 0

; Minimal supported-shape sample. It consumes only its own initialized data,
; compares every byte in the range formerly overwritten by the kernel, then
; exits through the existing DOS AH=4Ch service without opening a file.
%define DATA_BASE 0x40010000
%define CODE_BASE 0x40000000

entry:
    mov esi, 0                    ; relocation operand reserved by the LE fixture helper
    nop
    nop
    nop
    cld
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
    db 0xa0,0xa1,0xa2,0xa3,0xa4,0xa5,0xa6,0xa7
    db 0xa8,0xa9,0xaa,0xab,0xac,0xad,0xae,0xaf
    db 0xb0,0xb1,0xb2,0xb3,0xb4,0xb5,0xb6,0xb7
    db 0xb8,0xb9,0xba,0xbb,0xbc,0xbd,0xbe,0xbf
    db 0xc0,0xc1,0xc2,0xc3
expected_end:
