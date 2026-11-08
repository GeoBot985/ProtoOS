bits 16
org 100h

start:
    mov dx, prompt
    mov ah, 09h
    int 21h

    mov ah, 01h
    int 21h                 ; AL receives the typed character; DOS echoes it
    mov bl, al
    inc bl                  ; genuine guest CPU work
    dec bl

    mov dx, response
    mov ah, 09h
    int 21h
    mov dl, bl
    mov ah, 02h
    int 21h
    mov dl, '!'
    mov ah, 02h
    int 21h

    mov dx, newline
    mov ah, 09h
    int 21h
    xor al, al
    mov ah, 4Ch
    int 21h

prompt   db 'Enter your initial: $'
response db 'Hello, $'
newline  db 13, 10, '$'
