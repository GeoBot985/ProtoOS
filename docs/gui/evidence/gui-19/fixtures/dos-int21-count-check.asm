bits 16
org 100h
start:
    mov ax,0D01Bh
    mov bl,30h
    int 2Fh
    cmp ax,1
    jne fail
    mov ax,0D01Bh
    mov bl,09h
    int 2Fh
    cmp ax,1
    jne fail
    mov ax,0D01Bh
    mov bl,4Ch
    int 2Fh
    cmp ax,1
    jne fail
    mov dx,ok_msg
    mov ah,09h
    int 21h
    mov ax,4C00h
    int 21h
fail:
    mov dx,fail_msg
    mov ah,09h
    int 21h
    mov ax,4C7Fh
    int 21h
ok_msg db 'HOOK_COUNTS_OK 30=1 09=1 4C=1',13,10,'$'
fail_msg db 'HOOK_COUNTS_FAIL',13,10,'$'
