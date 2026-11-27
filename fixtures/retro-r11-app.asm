bits 32
org 0

; R11 synthetic LE application code, linked into object 1 by the fixture
; generator. The immediate at file offset 1 has an LE OFFSET32 relocation to
; object 2 + 8; the kernel never injects code into the loaded image.

%ifndef R11_MODE
%define R11_MODE 0
%endif

entry:
    mov esi, 0                 ; LE fixup at object offset 1

%if R11_MODE = 2              ; N1: CPL3 write to RX code page
    mov byte [0x40001000], 0x90
    int 0x84                   ; unreachable if protection works
%elif R11_MODE = 3             ; N2: CPL3 read of supervisor-only sentinel
    mov edi, [esi + 16]
    mov eax, [edi]
    int 0x84                   ; unreachable if protection works
%elif R11_MODE = 4             ; N3: CPL3 write of supervisor-only sentinel
    mov edi, [esi + 16]
    mov dword [edi], 0xdeadbeef
    int 0x84                   ; unreachable if protection works
%elif R11_MODE = 5             ; N4: execute the writable/NX data page
    mov eax, 0x40010000
    jmp eax
%else
    mov dword [esi + 12], 0x52313145 ; app-written entry witness "E11R"
    mov eax, [esi]
    add eax, [esi + 4]
%if R11_MODE = 1
    inc eax                    ; wrong-result fixture: reports 43
%endif
    mov [esi + 8], eax          ; app-private result write
    int 0x84                    ; controlled completion trap
%endif
    hlt
