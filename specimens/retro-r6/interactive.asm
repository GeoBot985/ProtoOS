BITS 16
ORG 0x100

start:
    mov dx, prompt
    mov ah, 0x09
    int 0x21

    mov ah, 0x01
    int 0x21
    push ax                 ; preserve the actual character returned in AL

    mov dl, 0x0d
    mov ah, 0x02
    int 0x21
    mov dl, 0x0a
    int 0x21

    mov dx, response
    mov ah, 0x09
    int 0x21
    pop dx                  ; DL receives the saved character
    mov ah, 0x02
    int 0x21

    mov dl, 0x0d
    mov ah, 0x02
    int 0x21
    mov dl, 0x0a
    int 0x21
    mov ah, 0x4c
    mov al, 0
    int 0x21

prompt:   db 'Press a key: $'
response: db 'You pressed: $'
