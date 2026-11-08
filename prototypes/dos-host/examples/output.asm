bits 16
org 100h
start:
    mov dx, message
    mov ah, 09h
    int 21h
    mov dl, '!'
    mov ah, 02h
    int 21h
    xor al, al
    mov ah, 4Ch
    int 21h
message db 'Output test: $'
