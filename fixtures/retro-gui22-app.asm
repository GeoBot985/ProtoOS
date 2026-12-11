bits 32
org 0

; One protected-mode specimen for DPMI discovery, owned memory, hardware LDT
; execution, and GUI-21 FAT file reads into that same DPMI block.
%define CODE_BASE 0x40000000
%define DATA_BASE 0x40010000
%define DPMI 0x31
%define DOS 0x21
%ifndef GUI22_NEGATIVE_MODE
%define GUI22_NEGATIVE_MODE 0
%endif
%ifndef GUI22_YIELD_COUNT
%define GUI22_YIELD_COUNT 0
%endif
%ifndef GUI22_TIMER_PREEMPT
%define GUI22_TIMER_PREEMPT 0
%endif
%ifndef GUI22_USER_FAULT_KIND
%define GUI22_USER_FAULT_KIND 0
%endif
%ifndef GUI22_BUDGET_EXHAUSTION
%define GUI22_BUDGET_EXHAUSTION 0
%endif
%ifndef GUI22_CPU_STATE_TEST
%define GUI22_CPU_STATE_TEST 0
%endif

entry:
    mov esi, 0                    ; R10 synthetic LE relocation witness (fixup at +1)
    nop
    nop
    nop
    cld
    mov [DATA_BASE + 200], eax    ; test-only entry register distinguishes paired runs
%if GUI22_CPU_STATE_TEST
    fxsave [DATA_BASE + 1024]     ; capture the actual initial protected x87/SSE state
    fnstcw [DATA_BASE + 2048]     ; independent direct x87 control-word witness
    stmxcsr [DATA_BASE + 2052]    ; independent direct SSE control/status witness
    mov dword [DATA_BASE + 1536], 0x53544154
%endif
    cmp eax, 1
    je .context_ready_b
    jmp .context_ready
.context_ready_b:
.context_ready:
    mov eax, 0x0400
    int DPMI
    jc failed
    cmp ax, 0x005a                 ; DPMI 0.9: AH=0, AL=90 decimal
    jne failed
    mov eax, 0x0003
    int DPMI
    jc failed
    cmp ax, 8
    jne failed
    mov eax, 0x7777                 ; unsupported operation is recoverable
    int DPMI
    jnc failed
    cmp ax, 0x8001
    jne failed

    mov eax, 0x0501                 ; zero-byte memory block is invalid
    xor ebx, ebx
    xor ecx, ecx
    int DPMI
    jnc failed
    cmp ax, 0x8021
    jne failed
    mov eax, 0x0501                 ; 17 pages exceeds the bounded block size
    mov ebx, 1
    mov ecx, 0x1000
    int DPMI
    jnc failed
    cmp ax, 0x8012
    jne failed
    mov eax, 0x0501                 ; maximum 32-bit request is rejected without overflow
    mov ebx, 0xffff
    mov ecx, 0xffff
    int DPMI
    jnc failed
    cmp ax, 0x8012
    jne failed
    xor esi, esi                    ; invalid memory handle
    xor edi, edi
    mov eax, 0x0502
    int DPMI
    jnc failed
    cmp ax, 0x8023                 ; DPMI invalid memory-block handle
    jne failed
    mov ebx, 7                      ; unallocated LDT null descriptor
    mov eax, 0x0001
    int DPMI
    jnc failed
    cmp ax, 0x8022
    jne failed
    mov ebx, 0x1b                   ; reserved GDT selector is not DPMI-owned
    mov eax, 0x0007
    int DPMI
    jnc failed
    cmp ax, 0x8022
    jne failed

    mov ecx, 15                     ; exhaust all bounded LDT entries
    xor eax, eax
    int DPMI
    jc failed
    mov [DATA_BASE + 96], ax
    mov ecx, 1
    xor eax, eax
    int DPMI
    jnc failed
    cmp ax, 0x8011
    jne failed
    movzx ebx, word [DATA_BASE + 96]
    mov ecx, 15
.free_all_ldt:
    mov eax, 0x0001
    int DPMI
    jc failed
    add bx, 8
    loop .free_all_ldt

    mov eax, 0x0501
    xor ebx, ebx
    mov ecx, 4096
    int DPMI
    jc failed
    movzx ebp, bx
    shl ebp, 16
    mov bp, cx                      ; ordinary linear pointer
    movzx esi, si
    shl esi, 16
    mov si, di                      ; task-owned DPMI handle
    mov [DATA_BASE + 80], ebp
    mov [DATA_BASE + 84], esi
    cmp dword [ebp], 0              ; pages are zeroed before CPL3 exposure
    jne failed
    mov dword [ebp], 0x51a22a5a
    cmp dword [ebp], 0x51a22a5a
    jne failed
%if GUI22_YIELD_COUNT > 0
    cmp dword [DATA_BASE + 200], 1
    jne .foreign_handle_done
    ; A's first live allocation has task-local handle 9. B probes that
    ; foreign identity while A is suspended, then confirms its own page is
    ; still mapped and unchanged.
    xor esi, esi
    mov edi, 9
    mov eax, 0x0502
    int DPMI
    jnc failed
    cmp ax, 0x8023
    jne failed
    cmp dword [ebp], 0x51a22a5a
    jne failed
.foreign_handle_done:
%endif

    mov eax, 0x0501                 ; 16 pages
    mov ebx, 1
    xor ecx, ecx
    int DPMI
    jc failed
    movzx eax, si
    shl eax, 16
    mov ax, di
    mov [DATA_BASE + 100], eax
    mov eax, 0x0501                 ; another 15 pages reaches the 32-page task budget
    xor ebx, ebx
    mov ecx, 0xf000
    int DPMI
    jc failed
    movzx eax, si
    shl eax, 16
    mov ax, di
    mov [DATA_BASE + 104], eax
    mov eax, 0x0501                 ; one more page would exceed 32 total
    xor ebx, ebx
    mov ecx, 4096
    int DPMI
    jnc failed
    cmp ax, 0x8012
    jne failed
    mov esi, [DATA_BASE + 100]
    mov di, si
    shr esi, 16
    mov eax, 0x0502
    int DPMI
    jc failed
    mov esi, [DATA_BASE + 104]
    mov di, si
    shr esi, 16
    mov eax, 0x0502
    int DPMI
    jc failed
    mov esi, [DATA_BASE + 100]      ; stale handle must not release reused storage
    mov di, si
    shr esi, 16
    mov eax, 0x0502
    int DPMI
    jnc failed
    cmp ax, 0x8023                 ; stale handle is invalid
    jne failed

    mov eax, 0x0000
    mov ecx, 1
%if GUI22_YIELD_COUNT > 0
    cmp dword [DATA_BASE + 200], 1
    jne .descriptor_count_ready
    mov ecx, 2
.descriptor_count_ready:
%endif
    int DPMI
    jc failed
    mov [DATA_BASE + 88], ax        ; real selector returned by CPL0 service
%if GUI22_YIELD_COUNT > 0
    cmp dword [DATA_BASE + 200], 1
    jne .descriptor_foreign_done
    ; Keep B's descriptor at LDT index 2, leaving A's live index-1 selector
    ; absent from B's independently backed LDT and metadata table.
    mov ebx, eax
    mov eax, 0x0001
    int DPMI
    jc failed
    add word [DATA_BASE + 88], 8
    mov ebx, 0x000f
    mov eax, 0x0006
    int DPMI
    jnc failed
    cmp ax, 0x8022
    jne failed
.descriptor_foreign_done:
%endif
    movzx ebx, word [DATA_BASE + 88]
    mov ecx, 0
    mov edx, 0x1000                 ; reject kernel-memory descriptor base
    mov eax, 0x0007
    int DPMI
    jnc failed
    cmp ax, 0x8025                 ; base outside this client allocation
    jne failed
    mov ebx, [DATA_BASE + 88]
    mov ecx, 0x0010
    xor edx, edx                    ; reject an excessive 1 MiB limit
    mov eax, 0x0008
    int DPMI
    jnc failed
    cmp ax, 0x8021
    jne failed
    mov ecx, ebp
    shr ecx, 16
    mov edx, ebp
    mov dx, bp
    mov eax, 0x0007                 ; descriptor base = owned block base
    int DPMI
    jc failed
    mov ebx, [DATA_BASE + 88]
    xor ecx, ecx
    mov edx, 4095
    mov eax, 0x0008                 ; byte granular 4 KiB limit
    int DPMI
    jc failed

%if GUI22_NEGATIVE_MODE = 1
    ; Allocate a neighboring page and prove flat addressing can read it while
    ; the segment descriptor below remains limited to the first page.
    mov eax, 0x0501
    xor ebx, ebx
    mov ecx, 4096
    int DPMI
    jc failed
    movzx edx, bx
    shl edx, 16
    mov dx, cx
    lea eax, [ebp + 4096]
    cmp edx, eax
    jne failed
    mov dword [edx], 0x22a55a91
    cmp dword [edx], 0x22a55a91
    jne failed
    mov [DATA_BASE + 112], dword 0x22a55a91
    mov ax, [DATA_BASE + 88]
    mov ds, ax
    mov eax, [4096]                 ; target page is mapped, but DS limit ends at 4095
    int 0x84                        ; if the load succeeds, this is a failed control
%elif GUI22_NEGATIVE_MODE = 2
    mov ebx, [DATA_BASE + 88]
    mov eax, 0x0001
    int DPMI
    jc failed
    mov esi, [DATA_BASE + 84]
    mov di, si
    shr esi, 16
    mov eax, 0x0502
    int DPMI
    jc failed
    mov eax, [ebp]                  ; released, unmapped dynamic page
    int 0x84                        ; unreachable: R11 must capture #PF
%elif GUI22_NEGATIVE_MODE = 3
    mov ebx, [DATA_BASE + 88]
    mov ax, [DATA_BASE + 88]
    mov ds, ax                      ; load the live hardware LDT descriptor
    mov eax, 0x0001
    int DPMI                         ; kernel clears DS before invalidating entry
    jc failed
    mov eax, [ds:0]                 ; a cached, freed selector must be unusable
    int 0x84                        ; unreachable: R11 must capture #GP
%endif

    mov ax, [DATA_BASE + 88]
    mov fs, ax
    mov eax, 0x6d337a19
    mov [fs:4], eax                 ; genuine CPL3 segment-relative write
    cmp [ebp + 4], eax             ; same owned linear bytes
    jne failed
    cmp [fs:4], eax                ; genuine CPL3 segment-relative read
    jne failed
    xor ax, ax
    mov fs, ax

%if GUI22_BUDGET_EXHAUSTION
    cmp dword [DATA_BASE + 200], 1
    jne .budget_exhaustion_done
    mov ecx, 160
.budget_exhaustion_loop:
    mov eax, 0x7777                 ; recoverable until the bounded 129th request
    int DPMI
    loop .budget_exhaustion_loop
.budget_exhaustion_done:
%endif

%if GUI22_TIMER_PREEMPT
    ; Exercise DOS and DPMI while the hardware timer scheduler is armed.
    ; The interrupt gates keep these kernel resource operations non-reentrant.
    mov eax, 0x3d00
    mov edx, DATA_BASE + 128
    int DOS
    jc failed
    movzx ebx, ax
    cmp dword [DATA_BASE + 180], 2
    je .timer_keep_file_open
    mov eax, 0x3e00
    int DOS
    jc failed
.timer_keep_file_open:
    ; The desktop-hosted fixture also exercises the kernel-to-window output
    ; handoff before entering its non-yielding computation loop.
    cmp dword [DATA_BASE + 180], 3
    jne .timer_output_done
    mov eax, 0x0900
    mov edx, DATA_BASE + 640
    int DOS
    jc failed
.timer_output_done:
    mov eax, 0x0400
    int DPMI
    jc failed
    mov dword [DATA_BASE + 184], 0
    mov ax, [DATA_BASE + 88]
    mov fs, ax
    cmp dword [DATA_BASE + 200], 1
    je .timer_context1_state
    mov ebx, 0x51a2c0de
    mov edi, 0x3e11b00b
    mov ebp, 0x6d337a19
    fld1
    fldpi
    mov eax, 0x2468ace0
    movd xmm0, eax
    mov eax, 0x13579bdf
    movd xmm1, eax
    jmp .timer_state_ready
.timer_context1_state:
    mov ebx, 0x51a2c0df
    mov edi, 0x3e11b00c
    mov ebp, 0x6d337a1a
    fldln2
    fldl2e
    mov eax, 0x2468ace1
    movd xmm0, eax
    mov eax, 0x13579bde
    movd xmm1, eax
.timer_state_ready:
.timer_cpu_bound:
    inc dword [DATA_BASE + 184]
    cmp dword [DATA_BASE + 200], 1
    je .timer_check_context1_state
    cmp ebx, 0x51a2c0de
    jne failed
    cmp edi, 0x3e11b00b
    jne failed
    cmp ebp, 0x6d337a19
    jne failed
    movd eax, xmm0
    cmp eax, 0x2468ace0
    jne failed
    movd eax, xmm1
    cmp eax, 0x13579bdf
    jne failed
    fldpi
    fcomip st0, st1
    jne failed
    fxch st1
    fld1
    fcomip st0, st1
    jne failed
    fxch st1
    jmp .timer_check_state_ready
.timer_check_context1_state:
    cmp ebx, 0x51a2c0df
    jne failed
    cmp edi, 0x3e11b00c
    jne failed
    cmp ebp, 0x6d337a1a
    jne failed
    movd eax, xmm0
    cmp eax, 0x2468ace1
    jne failed
    movd eax, xmm1
    cmp eax, 0x13579bde
    jne failed
    fldl2e
    fcomip st0, st1
    jne failed
    fxch st1
    fldln2
    fcomip st0, st1
    jne failed
    fxch st1
.timer_check_state_ready:
    cmp dword [fs:4], 0x6d337a19
    jne failed
    cmp esp, 0x40020ff0
    jne failed
    mov dword [DATA_BASE + 192], 0x47555354
    cmp dword [DATA_BASE + 180], 2
    jne .timer_cpu_bound
    cmp dword [DATA_BASE + 200], 1
    jne .timer_cpu_bound
    inc dword [DATA_BASE + 204]
    cmp dword [DATA_BASE + 204], 10000000
    jae .timer_fault
    jmp .timer_cpu_bound
.timer_fault:
%if GUI22_USER_FAULT_KIND = 1
    mov eax, 0x60000000
    jmp eax                          ; out-of-image CPL3 instruction-fetch #PF
%elif GUI22_USER_FAULT_KIND = 2
    mov esp, 0x60000000
    mov eax, [esp]                   ; CPL3 #PF with an invalid saved user RSP
%else
    mov eax, [0x60000000]         ; controlled CPL3 #PF with DPMI/LDT state live
    jmp failed
%endif
%endif

%if GUI22_YIELD_COUNT > 0
    ; Bounded experimental execution yield (INT 82h). Register and private
    ; x87/SIMD witnesses must survive the kernel continuation and iret resume.
    fld1
    fld1
    mov eax, [DATA_BASE + 164]
    mov ebx, [DATA_BASE + 168]
    mov esi, [DATA_BASE + 172]
    movd xmm0, esi
    mov ecx, GUI22_YIELD_COUNT
.yield_context:
    int 130
    cmp eax, [DATA_BASE + 164]
    jne failed
    cmp ebx, [DATA_BASE + 168]
    jne failed
    movd edx, xmm0
    cmp edx, [DATA_BASE + 172]
    jne failed
    fcomi st0, st1
    jne failed
    loop .yield_context
    fstp st0
    fstp st0
%endif

    ; DOS AH=3Dh opens the fixture; AH=3Fh writes it directly into the DPMI
    ; block through the GUI-21 user-span validator and native FAT parser.
    mov eax, 0x3d00
    mov edx, DATA_BASE + 128
    int DOS
    jc failed
    mov [DATA_BASE + 92], ax
%if GUI22_NEGATIVE_MODE = 4
    ; Keep the DOS handle, dynamic block and configured descriptor live at
    ; the instant the contained protection fault occurs.
    mov ax, [DATA_BASE + 88]
    mov ds, ax
    mov eax, [4096]
    int 0x84
%endif
    movzx ebx, ax
    mov ecx, 39
    mov edx, ebp
    mov eax, 0x3f00
    int DOS
    jc failed
    cmp ax, 39
    jne failed
    cmp dword [ebp], 0x746f7250    ; "Proto"
    jne failed
    mov ax, [DATA_BASE + 88]
    mov fs, ax
    cmp dword [fs:0], 0x746f7250   ; same bytes through the real LDT selector
    jne failed
    xor ax, ax
    mov fs, ax
    movzx ebx, word [DATA_BASE + 92]
    mov eax, 0x3e00
    int DOS
    jc failed

    mov ebx, [DATA_BASE + 88]
    mov eax, 0x0001
    int DPMI
    jc failed
    mov esi, [DATA_BASE + 84]
    mov di, si
    shr esi, 16
    mov eax, 0x0502
    int DPMI
    jc failed

    mov eax, 0x0501                 ; leave one owned block outstanding at normal exit
    xor ebx, ebx
    mov ecx, 4096
    int DPMI
    jc failed
    mov eax, 0x0000                 ; and one not-present selector for task cleanup
    mov ecx, 1
    int DPMI
    jc failed
    mov eax, 0x4c00 | 46             ; GUI-21 terminal scenario 4
    int DOS
failed:
    mov eax, 0xdead0022
    int 0x84

path: db "TEST.TXT", 0
