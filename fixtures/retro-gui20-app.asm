bits 32
org 0

; GUI-20 self-authored 32-bit specimen. The initial MOV ESI,imm32 operand is
; patched by the synthetic LE OFFSET32 record to the private data object.
%ifndef GUI20_MODE
%define GUI20_MODE 0
%endif

%define DATA_BASE 0x40010000
%define RESULT_ADDR (DATA_BASE + 16)

entry:
    mov esi, 0
%if GUI20_MODE = 0
    ; Self-authored extended-state control: x87 ST0, XMM0, and a non-default
    ; but valid MXCSR value. FXSAVE snapshots are 16-byte aligned in app data.
    fninit
    fld1
    mov dword [DATA_BASE + 96], 0x11223344
    mov dword [DATA_BASE + 100], 0x55667788
    mov dword [DATA_BASE + 104], 0x99aabbcc
    mov dword [DATA_BASE + 108], 0xddeeff00
    movdqu xmm0, [DATA_BASE + 96]
    mov dword [DATA_BASE + 112], 0x00003f80
    ldmxcsr [DATA_BASE + 112]
    fxsave [DATA_BASE + 128]
    mov ebx, 0x11223344
    mov ecx, 0x55667788
    mov ebp, 0x13572468
    mov edi, 0x24681357
    push dword 0xcafebabe
    cli
    inc dword [DATA_BASE + 40]
    add ebx, 1
    sti
    inc dword [DATA_BASE + 40]
    mov eax, 0x12345641
    out 0xe0, al
    inc dword [DATA_BASE + 40]
    mov dx, 0xe0
    mov al, 0x42
    out dx, al
    inc dword [DATA_BASE + 40]
    mov eax, 0xabcdef00
    in al, 0xe1
    inc dword [DATA_BASE + 40]
    cmp eax, 0xabcdef5a
    jne failed
    mov dx, 0xe1
    mov eax, 0x76543200
    in al, dx
    inc dword [DATA_BASE + 40]
    cmp eax, 0x7654325a
    jne failed
    mov dx, 0xe0
    outsb
    inc dword [DATA_BASE + 40]
    cmp esi, DATA_BASE + 9
    jne failed
    cmp ebx, 0x11223345
    jne failed
    cmp ecx, 0x55667788
    jne failed
    cmp ebp, 0x13572468
    jne failed
    cmp edi, 0x24681357
    jne failed
    cmp dx, 0xe0
    jne failed
    fxsave [DATA_BASE + 640]
    push esi
    push edi
    push ecx
    mov esi, DATA_BASE + 128
    mov edi, DATA_BASE + 640
    mov ecx, 512
    repe cmpsb
    pop ecx
    pop edi
    pop esi
    jne failed
    mov dword [DATA_BASE + 80], 0x58535441
    pop eax
    cmp eax, 0xcafebabe
    jne failed
    mov [DATA_BASE + 48], ebx
    mov [DATA_BASE + 52], ecx
    mov [DATA_BASE + 56], ebp
    mov [DATA_BASE + 60], edi
    mov [DATA_BASE + 64], edx
    mov [DATA_BASE + 68], esi
    mov dword [DATA_BASE + 72], 0x7654325a
    mov dword [DATA_BASE + 76], 0xcafebabe
    mov eax, 42
    mov [RESULT_ADDR], eax
    int 0x84
failed:
    mov eax, 0xdead0001
    int 0x84
%elif GUI20_MODE = 1
    mov dx, 0xe2
    mov al, 0x55
    out dx, al
%elif GUI20_MODE = 2
    mov dx, 0xe0
    mov esi, 0x10000000
    outsb
%elif GUI20_MODE = 3
    mov dx, 0xe0
    mov esi, 0x40030000
    outsb
%elif GUI20_MODE = 4
    mov dx, 0xe0
    rep outsb
%elif GUI20_MODE = 5
    hlt
%elif GUI20_MODE = 6
    mov ecx, 65
loop:
    cli
    inc dword [DATA_BASE + 40]
    dec ecx
    jnz loop
%endif
    int 0x84
