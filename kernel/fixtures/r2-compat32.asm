BITS 32
ORG 0x40001000

%define DATA_MODE  0x40003010
%define DATA_TARGET 0x40003014
%define DATA_RESULT 0x40003000
%define DATA_CS     0x40003008

start:
    mov eax, [DATA_MODE]
    cmp eax, 1
    je fault_read
    cmp eax, 2
    je fault_write
    cmp eax, 3
    je wrong_result

    mov dword [DATA_RESULT], 0x13579bdf
    mov eax, [DATA_RESULT]
    add eax, 0x01020304
    push eax
    pop edx
    cmp edx, eax
    jne wrong_result
    mov dword [DATA_RESULT], eax
    mov bx, cs
    movzx ebx, bx
    mov [DATA_CS], ebx
    int 0x84
halt:
    jmp halt

fault_read:
    mov ebx, [DATA_TARGET]
    mov eax, [ebx]
    int 0x84
    jmp halt

fault_write:
    mov ebx, [DATA_TARGET]
    mov dword [ebx], 0xdecafbad
    int 0x84
    jmp halt

wrong_result:
    mov eax, 0xdeadbeef
    int 0x84
    jmp halt
