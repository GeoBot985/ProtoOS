typedef unsigned int DWORD;
typedef unsigned int UINT;

__declspec(dllimport) DWORD __stdcall GetTickCount(void);
__declspec(dllimport) __declspec(noreturn) void __stdcall ExitProcess(UINT);

__attribute__((used, noreturn)) void entry(void) {
    DWORD ticks = GetTickCount();
#if defined(R4_MODE_FAULT_READ)
    (void)*(volatile DWORD *)0x00002000u;
#endif
    DWORD result = ticks ^ 0x5A17C0DEu;
#if defined(R4_MODE_WRONG_RESULT)
    result ^= 1u;
#endif
#if defined(R4_MODE_INVALID_ORIGIN)
    __asm__ volatile("int $0x84" : "+a"(result) : : "memory");
#endif
    ExitProcess(result);
    __builtin_unreachable();
}

__attribute__((used)) volatile DWORD r4_data_anchor = 0x13579BDFu;
