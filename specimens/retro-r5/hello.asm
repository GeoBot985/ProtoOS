bits 16
org 0x100

start:
    mov ax, 19
    add ax, strict word 23
    cmp ax, strict word 42
    jne failed

    mov dx, message
    mov ah, 0x09
    int 0x21
    mov ax, 0x4c2a
    int 0x21

failed:
    mov ax, 0x4cff
    int 0x21

message:
    db 'Hello from ProtoOS DOS', 13, 10, '$'
