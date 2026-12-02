bits 16
org 100h

%define NFUNCS 13
%define SAMPLES 4

start:
    push cs
    pop ds
    mov si, ready_msg
    call bios_puts
    mov ax, cs
    call bios_hex
    mov si, crlf
    call bios_puts

    ; Capture the vectors before replacing them.
    mov ax, 3521h
    int 21h
    mov [old21], bx
    mov ax, es
    mov [old21+2], ax
    mov ax, 352Fh
    int 21h
    mov [old2f], bx
    mov ax, es
    mov [old2f+2], ax

    ; Install only the DOS INT 21h service filter and our private INT 2Fh
    ; registration entry. The handler chains every unrelated call unchanged.
    push cs
    pop ds
    mov dx, int21_hook
    mov ax, 2521h
    int 21h
    mov dx, int2f_hook
    mov ax, 252Fh
    int 21h

    ; Keep the PSP and this small hook resident; no host services are used.
    mov dx, resident_end
    add dx, 15
    mov cl, 4
    shr dx, cl
    mov ax, 3100h
    int 21h

bios_puts:
    lodsb
    test al, al
    jz .done
    push ax
    push bx
    mov ah, 0Eh
    xor bh, bh
    mov bl, 07h
    int 10h
    pop bx
    pop ax
    jmp bios_puts
.done:
    ret

bios_hex:
    push ax
    push bx
    push cx
    mov bx, ax
    mov cx, 4
.hex_loop:
    rol bx, 4
    mov al, bl
    and al, 0Fh
    cmp al, 9
    jbe .digit
    add al, 'A' - 10
    jmp .emit
.digit:
    add al, '0'
.emit:
    push ax
    push bx
    mov ah, 0Eh
    xor bh, bh
    mov bl, 07h
    int 10h
    pop bx
    pop ax
    loop .hex_loop
    pop cx
    pop bx
    pop ax
    ret

; Record one representative for each of the first four calls per function,
; while retaining a total count. This is deliberately not an instruction
; tracer and does not call DOS recursively from the interrupt handler.
int21_hook:
    push bp
    mov bp, sp
    push ax
    push bx
    push cx
    push dx
    push si
    push di
    push ds
    push es

    mov ax, [ss:bp+4]       ; caller CS in the INT 21h frame
    mov bx, [cs:target_cs]
    or bx, bx
    jnz .match_specific
    cmp ax, [cs:exclude_cs]
    je .restore
    jmp .find_function
.match_specific:
    cmp ax, bx
    jne .restore
.find_function:
    mov ax, [ss:bp-2]       ; original AX
    mov al, ah
    xor ah, ah
    xor si, si
.scan_functions:
    cmp al, [cs:function_ids+si]
    je .function_found
    inc si
    cmp si, NFUNCS
    jb .scan_functions
    jmp .restore
.function_found:
    mov di, si
    shl di, 1
    add di, trace_counts
    mov ax, [cs:di]         ; old total is also this call's sample index
    cmp ax, 0FFFFh
    je .restore
    inc word [cs:di]
    cmp ax, SAMPLES
    jae .restore

    ; record offset = (function_index * SAMPLES + sample_index) * 16
    mov di, si
    shl di, 6
    mov bx, ax
    shl bx, 4
    add di, bx
    add di, trace_records
    mov ax, [ss:bp-2]
    mov [cs:di], ax
    mov ax, [ss:bp-4]
    mov [cs:di+2], ax
    mov ax, [ss:bp-6]
    mov [cs:di+4], ax
    mov ax, [ss:bp-8]
    mov [cs:di+6], ax
    mov ax, [ss:bp-14]
    mov [cs:di+8], ax
    mov ax, [ss:bp-16]
    mov [cs:di+10], ax
    mov ax, [ss:bp+4]
    mov [cs:di+12], ax
    mov ax, [ss:bp+2]
    mov [cs:di+14], ax
.restore:
    pop es
    pop ds
    pop di
    pop si
    pop dx
    pop cx
    pop bx
    pop ax
    pop bp
    jmp far [cs:old21]

; Private INT 2Fh protocol:
; AX=D019h scopes the positive control to its caller CS and clears counts.
; AX=D01Ah records all callers except its caller (game-start tracing).
int2f_hook:
    push bp
    mov bp, sp
    push ax
    cmp word [ss:bp-2], 0D019h
    je .scope_one
    cmp word [ss:bp-2], 0D01Ah
    je .scope_all
    cmp word [ss:bp-2], 0D01Bh
    je .query_count
    pop ax
    pop bp
    jmp far [cs:old2f]
.scope_one:
    mov ax, [ss:bp+4]
    mov [cs:target_cs], ax
    mov word [cs:exclude_cs], 0
    call clear_counts
    mov word [ss:bp-2], 019D0h
    jmp .return
.scope_all:
    mov ax, [ss:bp+4]
    mov [cs:target_cs], 0
    mov [cs:exclude_cs], ax
    call clear_counts
    mov word [ss:bp-2], 019D0h
.query_count:
    push bx
    push cx
    push di
    push si
    mov al, bl
    xor ah, ah
    xor si, si
.query_scan:
    cmp si, NFUNCS
    jae .query_missing
    cmp al, [cs:function_ids+si]
    je .query_found
    inc si
    jmp .query_scan
.query_found:
    mov di, si
    shl di, 1
    add di, trace_counts
    mov ax, [cs:di]
    mov [ss:bp-2], ax
    jmp .query_return
.query_missing:
    mov word [ss:bp-2], 0FFFFh
.query_return:
    pop si
    pop di
    pop cx
    pop bx
    pop ax
    pop bp
    iret
.return:
    pop ax
    pop bp
    iret

clear_counts:
    push ax
    push cx
    push di
    xor ax, ax
    mov cx, NFUNCS
    mov di, trace_counts
.clear_loop:
    mov [cs:di], ax
    add di, 2
    loop .clear_loop
    pop di
    pop cx
    pop ax
    ret

ready_msg db 'G19 HOOK SEG=',0
crlf db 13,10,0
old21 dw 0,0
old2f dw 0,0
target_cs dw 0
exclude_cs dw 0
function_ids db 09h,30h,31h,3Ch,3Dh,3Eh,3Fh,40h,48h,49h,4Ah,4Bh,4Ch

; Stable offsets let the host read only these numeric records via QMP.
times 0700h-($-$$) db 0
trace_counts times NFUNCS dw 0
trace_records times NFUNCS*SAMPLES*16 db 0
resident_end:

