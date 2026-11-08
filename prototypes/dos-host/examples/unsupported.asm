bits 16
org 100h
    mov ah, 30h
    int 21h
    mov ax, 4C00h
    int 21h
