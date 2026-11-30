BITS 32
ORG 0x40001000

    mov dword [0x40003000], 0x52381026
    mov eax, [0x40003000]
    cmp eax, 0x52381026
    jne bad_readback

    mov eax, 1                 ; private experimental service call
    mov ebx, 0x40003000        ; checked private application data address
    int 0x84

    mov eax, 0xf0              ; controlled application termination
    int 0x84
    ud2

bad_readback:
    mov eax, 0xbad
    int 0x84
    ud2
