typedef unsigned int u32;

volatile u32 initialized_value = 0x13579bdfu;
extern volatile u32 zero_initialized_value;

__attribute__((used, noreturn)) void entry(void) {
    const u32 input_a = initialized_value;
    const u32 input_b = 0x2468ace0u;
#if defined(R3_MODE_FAULT_READ)
    u32 trap_result = *(volatile u32 *)0x00002000u;
    __asm__ volatile("int $0x84" : "+a"(trap_result) : : "memory");
#elif defined(R3_MODE_FAULT_WRITE)
    *(volatile u32 *)0x00002000u = input_b;
    u32 trap_result = input_b;
    __asm__ volatile("int $0x84" : "+a"(trap_result) : : "memory");
#endif
    const u32 zero_before = zero_initialized_value;
    initialized_value = input_a + 7u;
    zero_initialized_value = zero_before + (input_a ^ input_b) + initialized_value;
    u32 result = (zero_initialized_value + initialized_value) ^ 0x5a17c0deu;
#if defined(R3_MODE_WRONG_RESULT)
    result ^= 0x00000001u;
#endif
    __asm__ volatile("int $0x84" : "+a"(result) : : "memory");
    for (;;) {
        __asm__ volatile("pause" ::: "memory");
    }
}
