typedef unsigned int u32;

volatile u32 initialized_value = 0x13579bdfu;
extern volatile u32 zero_initialized_value;

__attribute__((used, noreturn)) void entry(void) {
    const u32 input_a = initialized_value;
    const u32 input_b = 0x2468ace0u;
    const u32 zero_before = zero_initialized_value;
    initialized_value = input_a + 7u;
    zero_initialized_value = zero_before + (input_a ^ input_b) + initialized_value;
    u32 result = (zero_initialized_value + initialized_value) ^ 0x5a17c0deu;
    __asm__ volatile("int $0x84" : "+a"(result) : : "memory");
    for (;;) {
        __asm__ volatile("pause" ::: "memory");
    }
}
