bits 32
org 0

; Self-authored flat 32-bit protected-mode DOS-service specimen.
%ifndef GUI21_MODE
%define GUI21_MODE 0
%endif

%define DATA_BASE 0x40010000
%define CODE_BASE 0x40000000
%define SVC30 0x3000
%define SVC09 0x0900
%define SVC3D 0x3d00
%define SVC3F 0x3f00
%define SVC3E 0x3e00
%define SVC4C 0x4c00

entry:
    mov esi, 0                  ; R10 synthetic LE relocation witness
    cld
%if GUI21_MODE = 0
    jmp positive
%elif GUI21_MODE = 1
    jmp recoverable_errors
%elif GUI21_MODE = 2
    jmp invalid_memory
%elif GUI21_MODE = 3
    jmp bounds_handles
%elif GUI21_MODE = 4
    jmp cross_page
%elif GUI21_MODE = 5
    int 0x30                    ; must #GP, never be accepted as DOS service
    jmp failed
%elif GUI21_MODE = 6
    mov ecx, 129
.budget:
    mov eax, SVC30
    int 0x21
    dec ecx
    jnz .budget
    jmp failed                 ; request 128 must contain and not resume
%endif

positive:
    fninit
    fld1
    mov dword [DATA_BASE + 96], 0x11223344
    mov dword [DATA_BASE + 100], 0x55667788
    mov dword [DATA_BASE + 104], 0x99aabbcc
    mov dword [DATA_BASE + 108], 0xddeeff00
    movdqu xmm0, [DATA_BASE + 96]
    ldmxcsr [DATA_BASE + 112]
    fxsave [DATA_BASE + 1024]
    mov ebp, 0x13572468
    mov edi, 0x24681357
    mov ebx, 0xbabe6789
    mov ecx, 0x10293847
    mov edx, 0x56473829
    mov esi, 0x31415926
    mov edi, 0x27182818
    mov [DATA_BASE + 116], esp

    mov eax, 0xabcd3000
    int 0x21
    cmp eax, 0xabcd1606
    jne failed
    cmp ebx, 0xbabe6789
    jne failed
    cmp ecx, 0x10293847
    jne failed
    cmp edx, 0x56473829
    jne failed
    cmp esi, 0x31415926
    jne failed
    cmp edi, 0x27182818
    jne failed
    cmp ebp, 0x13572468
    jne failed
    cmp esp, [DATA_BASE + 116]
    jne failed
    mov eax, SVC09
    mov edx, DATA_BASE + 64
    int 0x21
    jc failed

    ; AH=3Dh must return the handle in AX and preserve BX plus upper EAX.
    mov ebx, 0x89abcdef
    mov eax, 0xa55a3d00
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    cmp eax, 0xa55a0005
    jne failed
    cmp ebx, 0x89abcdef
    jne failed
    mov [DATA_BASE + 200], ax
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 10
    mov edx, DATA_BASE + 256
    int 0x21
    jc failed
    cmp ax, 10
    jne failed
    push esi
    push edi
    push ecx
    mov esi, DATA_BASE + 256
    mov edi, CODE_BASE + expected_text
    mov ecx, 10
    repe cmpsb
    pop ecx
    pop edi
    pop esi
    jne failed

    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 64
    mov edx, DATA_BASE + 266
    int 0x21
    jc failed
    cmp ax, 29
    jne failed
    push esi
    push edi
    push ecx
    mov esi, DATA_BASE + 266
    mov edi, CODE_BASE + expected_text + 10
    mov ecx, 29
    repe cmpsb
    pop ecx
    pop edi
    pop esi
    jne failed
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, DATA_BASE + 300
    int 0x21
    jc failed
    test ax, ax
    jnz failed
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3E
    int 0x21
    jc failed
    test ax, ax
    jnz failed

    mov eax, SVC3D
    mov edx, DATA_BASE + 144
    int 0x21
    jc failed
    mov [DATA_BASE + 204], ax
    movzx ebx, word [DATA_BASE + 204]
    mov eax, SVC3F
    xor ecx, ecx
    mov edx, DATA_BASE + 512
    int 0x21
    jc failed
    test ax, ax
    jnz failed
    movzx ebx, word [DATA_BASE + 204]
    mov eax, SVC3F
    mov ecx, 8
    mov edx, DATA_BASE + 512
    int 0x21
    jc failed
    cmp ax, 8
    jne failed
    cmp dword [DATA_BASE + 512], 0xff804100
    jne failed
    cmp dword [DATA_BASE + 516], 0x00227f0a
    jne failed

    ; Empty-file read returns zero and must not copy stale kernel staging bytes.
    mov eax, SVC3D
    mov edx, DATA_BASE + 176
    int 0x21
    jc failed
    mov [DATA_BASE + 208], ax
    mov dword [DATA_BASE + 520], 0xdec0ad42
    movzx ebx, word [DATA_BASE + 208]
    mov eax, SVC3F
    mov ecx, 8
    mov edx, DATA_BASE + 520
    int 0x21
    jc failed
    test ax, ax
    jnz failed
    cmp dword [DATA_BASE + 520], 0xdec0ad42
    jne failed
    mov dword [DATA_BASE + 48], 0x454d5054 ; empty-file no-copy witness
    movzx ebx, word [DATA_BASE + 208]
    mov eax, SVC3E
    int 0x21
    jc failed
    test ax, ax
    jnz failed

    fxsave [DATA_BASE + 1536]
    push esi
    push edi
    push ecx
    mov esi, DATA_BASE + 1024
    mov edi, DATA_BASE + 1536
    mov ecx, 512
    repe cmpsb
    pop ecx
    pop edi
    pop esi
    jne failed
    cmp ebp, 0x13572468
    jne failed
    cmp dword [DATA_BASE + 40], 0
    jne failed
    mov dword [DATA_BASE + 40], 0x58323150 ; kernel-validated xstate witness
    mov dword [DATA_BASE + 44], 0x47505231 ; kernel-validated GPR witness
    mov eax, SVC4C | 42
    int 0x21
    jmp failed

recoverable_errors:
    mov eax, SVC3D
    mov edx, DATA_BASE + 160
    int 0x21
    jnc failed
    cmp ax, 2
    jne failed
    mov eax, SVC3D | 1
    mov edx, DATA_BASE + 128
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    mov ebx, 0x7fff
    mov eax, SVC3F
    mov ecx, 1
    mov edx, DATA_BASE + 256
    int 0x21
    jnc failed
    cmp ax, 6
    jne failed
    mov eax, 0x7700
    int 0x21
    jnc failed
    cmp ax, 1
    jne failed
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 200], ax
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3E
    int 0x21
    jc failed
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 1
    mov edx, DATA_BASE + 256
    int 0x21
    jnc failed
    cmp ax, 6
    jne failed
    mov eax, SVC4C | 43
    int 0x21
    jmp failed

invalid_memory:
    mov eax, SVC3D
    mov edx, 0x1000             ; supervisor/outside application
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    mov eax, SVC3D
    mov edx, 0x50000000         ; unmapped pathname
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 200], ax
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, 0x1000             ; supervisor/outside application
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, 0x40000000         ; executable read-only code mapping
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, DATA_BASE + 8190   ; valid first page, invalid second page
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    cmp word [DATA_BASE + 8190], 0 ; failed copy leaves the valid tail unchanged
    jne failed
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, DATA_BASE + 256
    int 0x21
    jc failed
    cmp ax, 4
    jne failed
    cmp dword [DATA_BASE + 256], 0x746f7250
    jne failed
    mov eax, SVC4C | 44
    int 0x21
    jmp failed

bounds_handles:
    mov eax, SVC09
    mov edx, DATA_BASE + 2048
    int 0x21
    jnc failed
    cmp ax, 13
    jne failed
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 200], ax
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 1025
    mov edx, DATA_BASE + 256
    int 0x21
    jnc failed
    cmp ax, 13
    jne failed
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 204], ax
    ; Invalid close must not consume or disturb any other open handle.
    mov ebx, 0x7fff
    mov eax, SVC3E
    int 0x21
    jnc failed
    cmp ax, 6
    jne failed
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 1
    mov edx, DATA_BASE + 300
    int 0x21
    jc failed
    cmp ax, 1
    jne failed
    cmp byte [DATA_BASE + 300], 'P'
    jne failed
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 208], ax
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 212], ax
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jnc failed
    cmp ax, 4
    jne failed
    movzx ebx, word [DATA_BASE + 204]
    mov eax, SVC3E
    int 0x21
    jc failed
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    ; The slot closed above is reused; four remaining handles are auto-closed.
    mov eax, SVC4C | 45
    int 0x21
    jmp failed

cross_page:
    mov eax, SVC3D
    mov edx, DATA_BASE + 144
    int 0x21
    jc failed
    mov [DATA_BASE + 200], ax
    movzx ebx, word [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 8
    mov edx, DATA_BASE + 4092
    int 0x21
    jc failed
    cmp ax, 8
    jne failed
    cmp dword [DATA_BASE + 4092], 0xff804100
    jne failed
    cmp dword [DATA_BASE + 4096], 0x00227f0a
    jne failed
    mov eax, SVC4C | 46
    int 0x21
    jmp failed

failed:
    mov eax, 0xdead0021
    int 0x84

expected_text: db "ProtoOS GUI21 FAT service says hello.", 13, 10
