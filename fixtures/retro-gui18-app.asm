bits 32
org 0

; GUI-18 self-authored application. LE patches selector_operand with a
; selector for object 2 and cross_page_pointer with an OFFSET32 pointer to
; object 2+8. The latter four-byte operand begins at object-1 offset 4094.
%ifndef GUI18_MODE
%define GUI18_MODE 0
%endif

entry:
    mov eax, 0                   ; selector16 patches the low word at offset 1
%if GUI18_MODE = 5              ; invalid user assignment: kernel data selector
    mov ds, ax                   ; expected #GP before an application memory access
    int 0x84                     ; unreachable
%elif GUI18_MODE = 1             ; user write to the second RX code page
    mov ds, ax
    mov byte [0x40001000], 0x90
    int 0x84                     ; unreachable
%elif GUI18_MODE = 2             ; user read from the supervisor sentinel
    mov ds, ax
    mov edi, [0x40010018]
    mov eax, [edi]
    int 0x84                     ; unreachable
%elif GUI18_MODE = 3             ; user write to the supervisor sentinel
    mov ds, ax
    mov edi, [0x40010018]
    mov dword [edi], 0xdeadbeef
    int 0x84                     ; unreachable
%elif GUI18_MODE = 4             ; execute the writable/NX data page
    mov eax, 0x40010000
    jmp eax
%else
    mov ds, ax                   ; selector16 relocation is consumed by DS
    times 4093-($-$$) db 0x90
cross_page_pointer:
    mov ebx, 0                   ; OFFSET32 immediate bytes at offsets 4094..4097
    mov eax, [ebx]               ; DS base 0 + relocated linear pointer
    add eax, [0x4001000c]        ; second private input through the supplied DS
%if GUI18_MODE = 6
    inc eax                      ; wrong-result negative control
%endif
    mov [0x40010010], eax        ; application writes its private result
    int 0x84                     ; controlled completion trap
%endif
    hlt
