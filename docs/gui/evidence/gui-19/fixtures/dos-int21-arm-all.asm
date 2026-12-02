bits 16
org 100h
start:
    mov ax, 0D01Ah
    int 2Fh
    cmp ax, 19D0h
    jne fail
    mov ax, 4C00h
    int 21h
fail:
    mov ax, 4C7Fh
    int 21h
