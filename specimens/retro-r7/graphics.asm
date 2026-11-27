bits 16
org 0x100

%macro DRAW_SQUARE 0
    mov di, 0
    mov cx, bp
%%row_offset:
    add di, 320
    loop %%row_offset
    add di, bx
    %rep 16
        mov cx, 16
        rep stosb
        add di, 304
    %endrep
%endmacro

start:
    mov ax, 0x0013
    int 0x10
    mov ax, 0xa000
    mov es, ax

    ; Clear the 320x200 visible portion through guest ES:DI writes.
    mov di, 0
    mov al, 0
    mov cx, 64000
    rep stosb

    mov bx, 152
    mov bp, 92
    mov al, 0x0c              ; VGA bright red palette entry
    DRAW_SQUARE

wait_for_key:
    mov ah, 0x08              ; DOS read-without-echo, bounded by host adapter
    int 0x21
    cmp ax, 0x001b            ; Escape
    jne .not_escape
    jmp exit_graphics
.not_escape:
    cmp ax, 0x0061            ; a
    jne .not_left
    jmp move_left
.not_left:
    cmp ax, 0x0064            ; d
    jne .not_right
    jmp move_right
.not_right:
    cmp ax, 0x0077            ; w
    jne .not_up
    jmp move_up
.not_up:
    cmp ax, 0x0073            ; s
    jne .not_down
    jmp move_down
.not_down:
    jmp wait_for_key          ; ignore other printable input

move_left:
    mov ax, bx
    cmp ax, 0
    jne .left_valid
    jmp wait_for_key
.left_valid:
    mov al, 0
    DRAW_SQUARE
    dec bx
    mov al, 0x0c
    DRAW_SQUARE
    jmp wait_for_key

move_right:
    mov ax, bx
    cmp ax, 304
    jne .right_valid
    jmp wait_for_key
.right_valid:
    mov al, 0
    DRAW_SQUARE
    inc bx
    mov al, 0x0c
    DRAW_SQUARE
    jmp wait_for_key

move_up:
    mov ax, bp
    cmp ax, 0
    jne .up_valid
    jmp wait_for_key
.up_valid:
    mov al, 0
    DRAW_SQUARE
    dec bp
    mov al, 0x0c
    DRAW_SQUARE
    jmp wait_for_key

move_down:
    mov ax, bp
    cmp ax, 184
    jne .down_valid
    jmp wait_for_key
.down_valid:
    mov al, 0
    DRAW_SQUARE
    inc bp
    mov al, 0x0c
    DRAW_SQUARE
    jmp wait_for_key

exit_graphics:
    mov ax, 0x0003
    int 0x10
    mov ax, 0x4c00
    int 0x21
