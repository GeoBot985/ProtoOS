#include <stdint.h>
__attribute__((noreturn, used)) void _start(uint64_t supervisor_address) {
    register uint64_t command __asm__("rax") = 5;
    __asm__ volatile ("int $0x82" : "+a"(command) : : "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "memory", "cc");
    for (volatile uint64_t spin = 0; spin < 20000000; ++spin) {
        __asm__ volatile ("pause");
    }
    volatile uint64_t *supervisor = (volatile uint64_t *)supervisor_address;
    uint64_t value = *supervisor;
    __asm__ volatile ("int3" : : "a"(value) : "memory");
    for (;;) __asm__ volatile ("pause");
}
