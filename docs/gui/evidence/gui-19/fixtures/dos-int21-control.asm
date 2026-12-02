bits 16
org 100h
start:
    mov ax, 0D019h          ; tell the test-only INT 21h hook our CS
    int 2Fh
    cmp ax, 19D0h
    jne fail

    xor bx, bx
    xor cx, cx
    xor dx, dx
    mov ax, 3000h           ; INT 21h AH=30h: DOS version
    int 21h

    mov dx, message
    mov ax, 0900h           ; INT 21h AH=09h: print $-terminated string
    int 21h

    mov ax, 4C2Ah           ; INT 21h AH=4Ch: exit with code 42
    int 21h
fail:
    mov ax, 4C7Fh
    int 21h
message db 'GUI-19 INT21 CONTROL OK',13,10,'$'
