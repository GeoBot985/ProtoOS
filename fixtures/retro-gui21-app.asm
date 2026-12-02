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
    mov dword [DATA_BASE + 80], 0x47553231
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
    fxsave [DATA_BASE + 1024]
    mov ebp, 0x13572468
    mov edi, 0x24681357

    mov eax, 0xabcd3000
    int 0x21
    cmp ax, 0x1606
    jne failed
    cmp ebp, 0x13572468
    jne failed
    mov eax, SVC09
    mov edx, DATA_BASE + 64
    int 0x21
    jc failed

    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 200], bx
    mov ebx, [DATA_BASE + 200]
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

    mov ebx, [DATA_BASE + 200]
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
    mov ebx, [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, DATA_BASE + 300
    int 0x21
    jc failed
    test ax, ax
    jnz failed
    mov ebx, [DATA_BASE + 200]
    mov eax, SVC3E
    int 0x21
    jc failed
    test ax, ax
    jnz failed

    mov eax, SVC3D
    mov edx, DATA_BASE + 144
    int 0x21
    jc failed
    mov [DATA_BASE + 204], bx
    mov ebx, [DATA_BASE + 204]
    mov eax, SVC3F
    xor ecx, ecx
    mov edx, DATA_BASE + 512
    int 0x21
    jc failed
    test ax, ax
    jnz failed
    mov ebx, [DATA_BASE + 204]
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
    mov eax, SVC09
    mov edx, DATA_BASE + 640
    int 0x21
    jc failed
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
    cmp edi, 0x24681357
    jne failed
    cmp esi, DATA_BASE + 8
    jne failed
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
    mov [DATA_BASE + 200], bx
    mov eax, SVC3E
    int 0x21
    jc failed
    mov ebx, [DATA_BASE + 200]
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
    mov [DATA_BASE + 200], bx
    mov ebx, [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, 0x1000             ; supervisor/outside application
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    mov ebx, [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, 0x40000000         ; executable read-only code mapping
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    mov ebx, [DATA_BASE + 200]
    mov eax, SVC3F
    mov ecx, 4
    mov edx, DATA_BASE + 8190   ; valid first page, invalid second page
    int 0x21
    jnc failed
    cmp ax, 5
    jne failed
    cmp word [DATA_BASE + 8190], 0 ; failed copy leaves the valid tail unchanged
    jne failed
    mov ebx, [DATA_BASE + 200]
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
    mov [DATA_BASE + 200], bx
    mov ebx, [DATA_BASE + 200]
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
    mov [DATA_BASE + 204], bx
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 208], bx
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov [DATA_BASE + 212], bx
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jnc failed
    cmp ax, 4
    jne failed
    mov ebx, [DATA_BASE + 204]
    mov eax, SVC3E
    int 0x21
    jc failed
    mov eax, SVC3D
    mov edx, DATA_BASE + 128
    int 0x21
    jc failed
    mov eax, SVC4C | 45
    int 0x21
    jmp failed

cross_page:
    mov eax, SVC3D
    mov edx, DATA_BASE + 144
    int 0x21
    jc failed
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
